// SPDX-License-Identifier: MIT
//! Controller readers on Windows, running only while the Controller page is open:
//! - Xbox (and anything that presents itself as one): XInput, loaded at runtime from
//!   xinput1_4.dll, polled when the page asks. Battery and rumble through the same API.
//! - PlayStation DualShock 4 / DualSense: their HID input reports through Raw Input on a
//!   message-only window in its own thread, parsed by `core::pad`.
//! Nothing here sends input to games.

use aimjuster::core::pad::{self, PadState};
use std::collections::HashMap;
use std::sync::Mutex;

/// One connected controller as the page shows it.
#[derive(Debug, Clone)]
pub struct Pad {
    pub id: String,
    pub state: PadState,
    /// XInput slot (rumble and battery work through it).
    pub xinput_slot: Option<u32>,
}

#[cfg(windows)]
pub(super) mod xinput {
    #![allow(non_snake_case)]
    use std::sync::OnceLock;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct Gamepad {
        pub wButtons: u16,
        pub bLeftTrigger: u8,
        pub bRightTrigger: u8,
        pub sThumbLX: i16,
        pub sThumbLY: i16,
        pub sThumbRX: i16,
        pub sThumbRY: i16,
    }
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct State {
        pub dwPacketNumber: u32,
        pub Gamepad: Gamepad,
    }
    #[repr(C)]
    pub struct Vibration {
        pub left: u16,
        pub right: u16,
    }
    #[repr(C)]
    #[derive(Default)]
    pub struct Battery {
        pub kind: u8,
        pub level: u8,
    }
    type GetState = unsafe extern "system" fn(u32, *mut State) -> u32;
    type SetState = unsafe extern "system" fn(u32, *mut Vibration) -> u32;
    type GetBattery = unsafe extern "system" fn(u32, u8, *mut Battery) -> u32;
    pub struct Api {
        pub get: GetState,
        pub set: SetState,
        pub battery: Option<GetBattery>,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(name: *const u16) -> isize;
        fn GetProcAddress(m: isize, name: *const u8) -> *const core::ffi::c_void;
    }

    /// XInput, if this Windows has it (loaded once, at first use).
    pub fn api() -> Option<&'static Api> {
        static API: OnceLock<Option<Api>> = OnceLock::new();
        API.get_or_init(|| {
            for dll in ["xinput1_4.dll", "xinput9_1_0.dll"] {
                let w: Vec<u16> = dll.encode_utf16().chain([0]).collect();
                // SAFETY: loading a system DLL by name and looking up its documented exports.
                unsafe {
                    let m = LoadLibraryW(w.as_ptr());
                    if m == 0 {
                        continue;
                    }
                    let g = GetProcAddress(m, b"XInputGetState\0".as_ptr());
                    let s = GetProcAddress(m, b"XInputSetState\0".as_ptr());
                    let b = GetProcAddress(m, b"XInputGetBatteryInformation\0".as_ptr());
                    if g.is_null() || s.is_null() {
                        continue;
                    }
                    return Some(Api { get: std::mem::transmute::<_, GetState>(g), set: std::mem::transmute::<_, SetState>(s), battery: (!b.is_null()).then(|| std::mem::transmute::<_, GetBattery>(b)) });
                }
            }
            None
        })
        .as_ref()
    }
}

#[cfg(windows)]
mod hid {
    #![allow(non_snake_case)]
    use crate::app::rawinput::ffi::*;
    use aimjuster::core::pad::{self, PadState};
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::{Arc, Mutex};

    #[link(name = "user32")]
    extern "system" {
        fn GetRawInputDeviceInfoW(dev: isize, cmd: u32, data: *mut core::ffi::c_void, size: *mut u32) -> u32;
    }
    const RIDI_DEVICEINFO: u32 = 0x2000_000b;
    const RIM_TYPEHID: u32 = 2;

    #[repr(C)]
    struct DeviceInfoHid {
        cbSize: u32,
        dwType: u32,
        vendor: u32,
        product: u32,
        version: u32,
        usage_page: u16,
        usage: u16,
        _pad: [u32; 2],
    }

    pub type Shared = Arc<Mutex<HashMap<isize, PadState>>>;

    thread_local! {
        static SINK: std::cell::RefCell<Option<(Shared, HashMap<isize, Option<pad::PadKind>>)>> = const { std::cell::RefCell::new(None) };
    }

    unsafe extern "system" fn proc_(h: HWND, m: u32, w: usize, l: isize) -> isize {
        if m == WM_INPUT {
            let mut size = 0u32;
            GetRawInputData(l, RID_INPUT, std::ptr::null_mut(), &mut size, HEADER_SIZE);
            if size > 0 && size < 4096 {
                let mut buf = vec![0u8; size as usize];
                if GetRawInputData(l, RID_INPUT, buf.as_mut_ptr() as *mut _, &mut size, HEADER_SIZE) == size {
                    let kind = u32::from_ne_bytes(buf[0..4].try_into().unwrap());
                    let dev = isize::from_ne_bytes(buf[8..16].try_into().unwrap());
                    if kind == RIM_TYPEHID && buf.len() > 32 {
                        let each = u32::from_ne_bytes(buf[24..28].try_into().unwrap()) as usize;
                        let count = u32::from_ne_bytes(buf[28..32].try_into().unwrap()) as usize;
                        SINK.with(|s| {
                            if let Some((shared, kinds)) = s.borrow_mut().as_mut() {
                                let k = *kinds.entry(dev).or_insert_with(|| {
                                    let mut info = DeviceInfoHid { cbSize: std::mem::size_of::<DeviceInfoHid>() as u32, dwType: 0, vendor: 0, product: 0, version: 0, usage_page: 0, usage: 0, _pad: [0; 2] };
                                    let mut sz = info.cbSize;
                                    let ok = GetRawInputDeviceInfoW(dev, RIDI_DEVICEINFO, &mut info as *mut _ as *mut _, &mut sz) != u32::MAX;
                                    if ok && info.dwType == RIM_TYPEHID && info.vendor == 0x054C {
                                        pad::sony_kind(info.product as u16)
                                    } else {
                                        None
                                    }
                                });
                                if let Some(k) = k {
                                    for i in 0..count {
                                        let start = 32 + i * each;
                                        let Some(r) = buf.get(start..start + each) else { break };
                                        let parsed = match k {
                                            pad::PadKind::DualShock4 => pad::parse_ds4(r),
                                            pad::PadKind::DualSense => pad::parse_dualsense(r),
                                            pad::PadKind::Xbox => None,
                                        };
                                        if let (Some(p), Ok(mut map)) = (parsed, shared.lock()) {
                                            map.insert(dev, p);
                                        }
                                    }
                                }
                            }
                        });
                    }
                }
            }
            return DefWindowProcW(h, m, w, l);
        }
        wndproc(h, m, w, l)
    }

    pub struct Reader {
        pub pads: Shared,
        hwnd: Arc<AtomicIsize>,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl Reader {
        pub fn start() -> Reader {
            let pads: Shared = Arc::new(Mutex::new(HashMap::new()));
            let hwnd = Arc::new(AtomicIsize::new(0));
            let (p2, h2) = (pads.clone(), hwnd.clone());
            let thread = std::thread::Builder::new()
                .name("aimjuster-pads".into())
                .spawn(move || {
                    // SAFETY: a message-only window owned by this thread; raw input for game
                    // controllers (usage page 1, usages 4 and 5) delivered to it in the background.
                    unsafe {
                        let class: Vec<u16> = "AimJusterPads".encode_utf16().chain([0]).collect();
                        let inst = GetModuleHandleW(std::ptr::null());
                        let wc = WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, style: 0, lpfnWndProc: Some(proc_), cbClsExtra: 0, cbWndExtra: 0, hInstance: inst, hIcon: 0, hCursor: 0, hbrBackground: 0, lpszMenuName: std::ptr::null(), lpszClassName: class.as_ptr(), hIconSm: 0 };
                        RegisterClassExW(&wc);
                        let h = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE, 0, inst, std::ptr::null_mut());
                        if h == 0 {
                            return;
                        }
                        SINK.with(|s| *s.borrow_mut() = Some((p2, HashMap::new())));
                        let devs = [RAWINPUTDEVICE { usUsagePage: 1, usUsage: 5, dwFlags: RIDEV_INPUTSINK, hwndTarget: h }, RAWINPUTDEVICE { usUsagePage: 1, usUsage: 4, dwFlags: RIDEV_INPUTSINK, hwndTarget: h }];
                        RegisterRawInputDevices(devs.as_ptr(), 2, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
                        h2.store(h, Ordering::SeqCst);
                        let mut msg: MSG = std::mem::zeroed();
                        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                            TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }
                        let off = [RAWINPUTDEVICE { usUsagePage: 1, usUsage: 5, dwFlags: RIDEV_REMOVE, hwndTarget: 0 }, RAWINPUTDEVICE { usUsagePage: 1, usUsage: 4, dwFlags: RIDEV_REMOVE, hwndTarget: 0 }];
                        RegisterRawInputDevices(off.as_ptr(), 2, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
                        SINK.with(|s| *s.borrow_mut() = None);
                    }
                })
                .ok();
            Reader { pads, hwnd, thread }
        }
    }

    impl Drop for Reader {
        fn drop(&mut self) {
            let h = self.hwnd.load(Ordering::SeqCst);
            if h != 0 {
                // SAFETY: closing our own message-only window ends its thread's loop.
                unsafe { PostMessageW(h, WM_CLOSE, 0, 0) };
            }
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }
}

/// Reads every controller while it lives (start it when the page opens, drop it when it closes).
pub struct PadReader {
    #[cfg(windows)]
    hid: hid::Reader,
    /// Sony pads that stopped sending (unplugged) are forgotten after this long.
    seen: Mutex<HashMap<isize, (PadState, std::time::Instant)>>,
}

impl PadReader {
    pub fn start() -> PadReader {
        PadReader {
            #[cfg(windows)]
            hid: hid::Reader::start(),
            seen: Mutex::new(HashMap::new()),
        }
    }

    pub fn xinput_available() -> bool {
        #[cfg(windows)]
        {
            xinput::api().is_some()
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    /// Every connected controller now.
    pub fn pads(&self) -> Vec<Pad> {
        let mut out = Vec::new();
        #[cfg(windows)]
        {
            if let Some(api) = xinput::api() {
                for slot in 0..4u32 {
                    let mut st = xinput::State::default();
                    // SAFETY: XInputGetState writes one XINPUT_STATE.
                    if unsafe { (api.get)(slot, &mut st) } == 0 {
                        let g = st.Gamepad;
                        let mut s = pad::from_xinput(g.wButtons, g.bLeftTrigger, g.bRightTrigger, g.sThumbLX, g.sThumbLY, g.sThumbRX, g.sThumbRY);
                        if let Some(b) = api.battery {
                            let mut bi = xinput::Battery::default();
                            // SAFETY: writes one XINPUT_BATTERY_INFORMATION.
                            if unsafe { b(slot, 0, &mut bi) } == 0 {
                                s.wired = bi.kind == 1;
                                s.battery = if bi.kind == 1 { None } else { Some([5u8, 30, 65, 100][bi.level.min(3) as usize]) };
                            }
                        }
                        out.push(Pad { id: format!("Xbox slot {}", slot + 1), state: s, xinput_slot: Some(slot) });
                    }
                }
            }
            let now = std::time::Instant::now();
            if let (Ok(fresh), Ok(mut seen)) = (self.hid.pads.lock(), self.seen.lock()) {
                for (dev, s) in fresh.iter() {
                    seen.insert(*dev, (*s, now));
                }
                seen.retain(|_, (_, t)| now.duration_since(*t).as_secs_f32() < 3.0);
                let mut ids: Vec<_> = seen.keys().copied().collect();
                ids.sort();
                for (i, dev) in ids.into_iter().enumerate() {
                    if let Some((s, _)) = seen.get(&dev) {
                        out.push(Pad { id: format!("{} {}", s.kind.name(), i + 1), state: *s, xinput_slot: None });
                    }
                }
            }
            if let Ok(mut fresh) = self.hid.pads.lock() {
                fresh.clear();
            }
        }
        out
    }

    /// Rumble an Xbox controller (0..1 per motor); 0, 0 stops it.
    pub fn rumble(slot: u32, left: f32, right: f32) {
        #[cfg(windows)]
        if let Some(api) = xinput::api() {
            let mut v = xinput::Vibration { left: (left.clamp(0.0, 1.0) * 65535.0) as u16, right: (right.clamp(0.0, 1.0) * 65535.0) as u16 };
            // SAFETY: XInputSetState reads one XINPUT_VIBRATION.
            unsafe { (api.set)(slot, &mut v) };
        }
        #[cfg(not(windows))]
        let _ = (slot, left, right);
    }
}

/// `--pad-check`: start both readers for two seconds and list what answers (no input is sent).
pub fn pad_check() -> String {
    let r = PadReader::start();
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let pads = r.pads();
    let mut lines = vec![format!("XInput: {}", if PadReader::xinput_available() { "available" } else { "not found on this Windows" })];
    if pads.is_empty() {
        lines.push("no controller answered (none connected, or switched off)".into());
    }
    for p in pads {
        let s = p.state;
        lines.push(format!("{}: left stick ({:+.2}, {:+.2}), right ({:+.2}, {:+.2}), triggers {:.2}/{:.2}, buttons {:#06x}, battery {:?}", p.id, s.lx, s.ly, s.rx, s.ry, s.lt, s.rt, s.buttons, s.battery));
    }
    drop(r);
    lines.push("readers stopped".into());
    lines.join("\n")
}
