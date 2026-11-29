// SPDX-License-Identifier: MIT
//! Raw mouse input on Windows: `WM_INPUT` on a message-only window in its own thread, every report
//! stamped with the high-resolution performance counter. This sees the exact counts the mouse (and
//! any driver such as Raw Accel) sends — no Windows pointer acceleration, no screen-edge clamping,
//! no frame-rate quantisation. Capture only runs while a trainer is open.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RawEvent {
    /// Seconds on the performance-counter clock (same clock as [`now`]).
    pub t: f64,
    pub dx: i32,
    pub dy: i32,
    /// Raw Input button flags (RI_MOUSE_*).
    pub buttons: u16,
    /// Raw Input device handle (0 = not from a physical device, e.g. sent by software).
    pub device: isize,
}

pub const LEFT_DOWN: u16 = 0x0001;

#[cfg(windows)]
pub(crate) mod ffi {
    #![allow(non_snake_case, clippy::upper_case_acronyms)]
    pub type HWND = isize;
    pub type WNDPROC = unsafe extern "system" fn(HWND, u32, usize, isize) -> isize;

    #[repr(C)]
    pub struct WNDCLASSEXW {
        pub cbSize: u32,
        pub style: u32,
        pub lpfnWndProc: Option<WNDPROC>,
        pub cbClsExtra: i32,
        pub cbWndExtra: i32,
        pub hInstance: isize,
        pub hIcon: isize,
        pub hCursor: isize,
        pub hbrBackground: isize,
        pub lpszMenuName: *const u16,
        pub lpszClassName: *const u16,
        pub hIconSm: isize,
    }

    #[repr(C)]
    pub struct MSG {
        pub hwnd: HWND,
        pub message: u32,
        pub wParam: usize,
        pub lParam: isize,
        pub time: u32,
        pub pt_x: i32,
        pub pt_y: i32,
        pub lPrivate: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct RAWINPUTDEVICE {
        pub usUsagePage: u16,
        pub usUsage: u16,
        pub dwFlags: u32,
        pub hwndTarget: HWND,
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn RegisterClassExW(c: *const WNDCLASSEXW) -> u16;
        pub fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: HWND, menu: isize, inst: isize, param: *mut core::ffi::c_void) -> HWND;
        pub fn DefWindowProcW(h: HWND, m: u32, w: usize, l: isize) -> isize;
        pub fn GetMessageW(msg: *mut MSG, h: HWND, min: u32, max: u32) -> i32;
        pub fn TranslateMessage(msg: *const MSG) -> i32;
        pub fn DispatchMessageW(msg: *const MSG) -> isize;
        pub fn PostMessageW(h: HWND, m: u32, w: usize, l: isize) -> i32;
        pub fn DestroyWindow(h: HWND) -> i32;
        pub fn PostQuitMessage(code: i32);
        pub fn RegisterRawInputDevices(d: *const RAWINPUTDEVICE, n: u32, size: u32) -> i32;
        pub fn GetRegisteredRawInputDevices(d: *mut RAWINPUTDEVICE, n: *mut u32, size: u32) -> u32;
        pub fn GetRawInputData(h: isize, cmd: u32, data: *mut core::ffi::c_void, size: *mut u32, header: u32) -> u32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetModuleHandleW(name: *const u16) -> isize;
        pub fn QueryPerformanceCounter(c: *mut i64) -> i32;
        pub fn QueryPerformanceFrequency(f: *mut i64) -> i32;
    }

    pub const WM_INPUT: u32 = 0x00FF;
    pub const WM_CLOSE: u32 = 0x0010;
    pub const WM_DESTROY: u32 = 0x0002;
    pub const RID_INPUT: u32 = 0x1000_0003;
    pub const RIM_TYPEMOUSE: u32 = 0;
    pub const RIDEV_INPUTSINK: u32 = 0x0000_0100;
    pub const RIDEV_REMOVE: u32 = 0x0000_0001;
    pub const HWND_MESSAGE: HWND = -3;
    pub const MOUSE_MOVE_ABSOLUTE: u16 = 0x01;
    pub const HEADER_SIZE: u32 = 24; // RAWINPUTHEADER on 64-bit

    pub unsafe extern "system" fn wndproc(h: HWND, m: u32, w: usize, l: isize) -> isize {
        match m {
            WM_CLOSE => {
                DestroyWindow(h);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

/// Seconds on the performance-counter clock.
pub fn now() -> f64 {
    #[cfg(windows)]
    {
        use std::sync::OnceLock;
        static FREQ: OnceLock<f64> = OnceLock::new();
        let f = *FREQ.get_or_init(|| {
            let mut f = 0i64;
            // SAFETY: writes one i64.
            unsafe { ffi::QueryPerformanceFrequency(&mut f) };
            f.max(1) as f64
        });
        let mut c = 0i64;
        // SAFETY: writes one i64.
        unsafe { ffi::QueryPerformanceCounter(&mut c) };
        c as f64 / f
    }
    #[cfg(not(windows))]
    {
        use std::sync::OnceLock;
        static START: OnceLock<std::time::Instant> = OnceLock::new();
        START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
    }
}

/// A running capture. Dropping it stops the thread and unregisters raw input.
pub struct RawCapture {
    events: Arc<Mutex<Vec<RawEvent>>>,
    #[cfg_attr(not(windows), allow(dead_code))]
    hwnd: Arc<AtomicIsize>,
    thread: Option<std::thread::JoinHandle<()>>,
    /// Linux and macOS: tells the reader threads to stop.
    #[cfg(not(windows))]
    stop: Arc<std::sync::atomic::AtomicBool>,
    /// Linux and macOS: extra reader threads (one per mouse on Linux).
    #[cfg(not(windows))]
    threads: Vec<std::thread::JoinHandle<()>>,
}

/// How the mouse is read on this system, for the Calibrate page ("" until a capture started).
static INPUT_NOTE: Mutex<String> = Mutex::new(String::new());

fn set_note(s: &str) {
    if let Ok(mut n) = INPUT_NOTE.lock() {
        *n = s.to_string();
    }
}

/// How the mouse was read by the last capture: exact counts, or the window fallback and why.
pub fn input_note() -> String {
    INPUT_NOTE.lock().map(|n| n.clone()).unwrap_or_default()
}

/// Linux and macOS fallback: captures that read the window's own mouse movement. The app feeds
/// them every frame from egui's raw motion events ([`feed_window`]).
#[cfg(not(windows))]
static WINDOW_SUBSCRIBERS: Mutex<Vec<Arc<Mutex<Vec<RawEvent>>>>> = Mutex::new(Vec::new());
#[cfg(not(windows))]
static WINDOW_FRACTION: Mutex<(f64, f64)> = Mutex::new((0.0, 0.0));

/// Linux and macOS: pass this frame's mouse motion and left clicks to window-fallback captures.
/// X11 (raw motion) and Wayland (relative pointer) give unaccelerated counts; macOS gives the
/// pointer's own, accelerated movement, which is why macOS reads the mouse through IOKit first.
#[cfg(not(windows))]
pub fn feed_window(ctx: &egui::Context) {
    let subs: Vec<Arc<Mutex<Vec<RawEvent>>>> = match WINDOW_SUBSCRIBERS.lock() {
        Ok(s) if !s.is_empty() => s.clone(),
        _ => return,
    };
    let (mut mx, mut my, mut down, mut up) = (0.0f64, 0.0f64, false, false);
    ctx.input(|i| {
        for e in &i.events {
            match e {
                egui::Event::MouseMoved(v) => {
                    mx += v.x as f64;
                    my += v.y as f64;
                }
                egui::Event::PointerButton { button: egui::PointerButton::Primary, pressed, .. } => {
                    if *pressed {
                        down = true;
                    } else {
                        up = true;
                    }
                }
                _ => {}
            }
        }
    });
    ctx.request_repaint();
    if mx == 0.0 && my == 0.0 && !down && !up {
        return;
    }
    // Whole counts out, the fraction carried to the next frame.
    let (dx, dy) = match WINDOW_FRACTION.lock() {
        Ok(mut f) => {
            f.0 += mx;
            f.1 += my;
            let (dx, dy) = (f.0.trunc(), f.1.trunc());
            f.0 -= dx;
            f.1 -= dy;
            (dx as i32, dy as i32)
        }
        Err(_) => (mx as i32, my as i32),
    };
    let t = now();
    let mut evs = Vec::new();
    if dx != 0 || dy != 0 {
        evs.push(RawEvent { t, dx, dy, buttons: 0, device: 1 });
    }
    if down {
        evs.push(RawEvent { t, dx: 0, dy: 0, buttons: LEFT_DOWN, device: 1 });
    }
    if up {
        evs.push(RawEvent { t, dx: 0, dy: 0, buttons: 0x0002, device: 1 });
    }
    for s in subs {
        if let Ok(mut v) = s.lock() {
            if v.len() < 2_000_000 {
                v.extend_from_slice(&evs);
            }
        }
    }
}

impl RawCapture {
    #[cfg(windows)]
    pub fn start() -> Result<RawCapture, String> {
        use ffi::*;
        let events = Arc::new(Mutex::new(Vec::with_capacity(16384)));
        let hwnd = Arc::new(AtomicIsize::new(0));
        let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
        let ev = events.clone();
        let hw = hwnd.clone();
        let thread = std::thread::Builder::new()
            .name("aimjuster-rawinput".into())
            .spawn(move || {
                let class: Vec<u16> = "AimJusterRawInput\0".encode_utf16().collect();
                // SAFETY: plain Win32 calls with valid, live pointers for their duration.
                unsafe {
                    let inst = GetModuleHandleW(std::ptr::null());
                    let wc = WNDCLASSEXW {
                        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                        style: 0,
                        lpfnWndProc: Some(wndproc),
                        cbClsExtra: 0,
                        cbWndExtra: 0,
                        hInstance: inst,
                        hIcon: 0,
                        hCursor: 0,
                        hbrBackground: 0,
                        lpszMenuName: std::ptr::null(),
                        lpszClassName: class.as_ptr(),
                        hIconSm: 0,
                    };
                    RegisterClassExW(&wc); // may already exist from an earlier capture: fine
                    let h = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE, 0, inst, std::ptr::null_mut());
                    if h == 0 {
                        let _ = tx.send(Err("Couldn't create the raw input window.".into()));
                        return;
                    }
                    let dev = RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: 0x02, dwFlags: RIDEV_INPUTSINK, hwndTarget: h };
                    if RegisterRawInputDevices(&dev, 1, std::mem::size_of::<RAWINPUTDEVICE>() as u32) == 0 {
                        DestroyWindow(h);
                        let _ = tx.send(Err("Windows refused raw mouse input.".into()));
                        return;
                    }
                    hw.store(h, Ordering::SeqCst);
                    set_note("Windows Raw Input: exact mouse counts");
                    let _ = tx.send(Ok(()));
                    let mut buf = [0u8; 128];
                    let mut msg: MSG = std::mem::zeroed();
                    while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                        if msg.message == WM_INPUT {
                            let t = now();
                            let mut size = buf.len() as u32;
                            let got = GetRawInputData(msg.lParam, RID_INPUT, buf.as_mut_ptr() as *mut _, &mut size, HEADER_SIZE);
                            if got != u32::MAX && got >= HEADER_SIZE + 24 {
                                let rd32 = |o: usize| u32::from_le_bytes([buf[o], buf[o + 1], buf[o + 2], buf[o + 3]]);
                                let rd16 = |o: usize| u16::from_le_bytes([buf[o], buf[o + 1]]);
                                if rd32(0) == RIM_TYPEMOUSE {
                                    let m = HEADER_SIZE as usize;
                                    let flags = rd16(m);
                                    let buttons = rd16(m + 4);
                                    let dx = rd32(m + 12) as i32;
                                    let dy = rd32(m + 16) as i32;
                                    if flags & MOUSE_MOVE_ABSOLUTE == 0 && (dx != 0 || dy != 0 || buttons != 0) {
                                        if let Ok(mut v) = ev.lock() {
                                            if v.len() < 2_000_000 {
                                                v.push(RawEvent { t, dx, dy, buttons, device: u64::from_le_bytes([buf[8], buf[9], buf[10], buf[11], buf[12], buf[13], buf[14], buf[15]]) as isize });
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    // Windows keeps one raw-input receiver per program. Unregister only if it is
                    // still this capture: a newer one (trainer, learning, live graph) took over
                    // otherwise, and removing would cut it off.
                    let mut regs = [RAWINPUTDEVICE { usUsagePage: 0, usUsage: 0, dwFlags: 0, hwndTarget: 0 }; 8];
                    let mut n = regs.len() as u32;
                    let got = GetRegisteredRawInputDevices(regs.as_mut_ptr(), &mut n, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
                    let still_ours = got != u32::MAX && regs.iter().take(got as usize).any(|r| r.usUsagePage == 0x01 && r.usUsage == 0x02 && r.hwndTarget == h);
                    if still_ours {
                        let remove = RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: 0x02, dwFlags: RIDEV_REMOVE, hwndTarget: 0 };
                        RegisterRawInputDevices(&remove, 1, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        match rx.recv_timeout(std::time::Duration::from_secs(3)) {
            Ok(Ok(())) => Ok(RawCapture { events, hwnd, thread: Some(thread) }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err("Raw input didn't start in time.".into()),
        }
    }

    /// Linux: the kernel's own mouse events (evdev), exact counts with kernel timestamps.
    /// macOS: IOKit's HID manager, exact counts before macOS pointer acceleration.
    /// When the system refuses (permissions), the window's own movement is used instead and
    /// [`input_note`] says why.
    #[cfg(not(windows))]
    pub fn start() -> Result<RawCapture, String> {
        let events = Arc::new(Mutex::new(Vec::with_capacity(16384)));
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let hwnd = Arc::new(AtomicIsize::new(0));
        match native::start(events.clone(), stop.clone()) {
            Ok(threads) => {
                set_note(native::NAME);
                Ok(RawCapture { events, hwnd, thread: None, stop, threads })
            }
            Err(why) => {
                set_note(&format!("{} ({why})", native::FALLBACK));
                if let Ok(mut s) = WINDOW_SUBSCRIBERS.lock() {
                    s.push(events.clone());
                }
                Ok(RawCapture { events, hwnd, thread: None, stop, threads: Vec::new() })
            }
        }
    }

    /// Take every event captured since the last call, oldest first.
    pub fn drain(&self) -> Vec<RawEvent> {
        self.events.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default()
    }
}

impl Drop for RawCapture {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            let h = self.hwnd.load(Ordering::SeqCst);
            if h != 0 {
                // SAFETY: posting to our own message-only window; harmless if it's already gone.
                unsafe { ffi::PostMessageW(h, ffi::WM_CLOSE, 0, 0) };
            }
        }
        #[cfg(not(windows))]
        {
            self.stop.store(true, Ordering::SeqCst);
            for t in self.threads.drain(..) {
                let _ = t.join();
            }
            if let Ok(mut s) = WINDOW_SUBSCRIBERS.lock() {
                s.retain(|e| !Arc::ptr_eq(e, &self.events));
            }
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

// ------------------------------------------------------------------------------------- Linux

#[cfg(target_os = "linux")]
mod native {
    use super::{now, RawEvent};
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    pub const NAME: &str = "Linux evdev: exact mouse counts with kernel timestamps";
    pub const FALLBACK: &str = "Window movement (X11 raw motion or Wayland unaccelerated motion)";
    const O_NONBLOCK: i32 = 0o4000;
    /// struct input_event on 64-bit Linux: timeval (16 bytes), type u16, code u16, value i32.
    const EV_SIZE: usize = 24;

    /// Event devices that are relative mice (they report REL_X and REL_Y), from the kernel's list.
    pub fn mice() -> Vec<String> {
        let list = std::fs::read_to_string("/proc/bus/input/devices").unwrap_or_default();
        let mut out = Vec::new();
        for block in list.split("\n\n") {
            let mut handler = None;
            let mut rel_xy = false;
            for line in block.lines() {
                if let Some(h) = line.strip_prefix("H: Handlers=") {
                    handler = h.split_whitespace().find(|w| w.starts_with("event")).map(|w| w.to_string());
                }
                if let Some(r) = line.strip_prefix("B: REL=") {
                    let last = r.split_whitespace().last().unwrap_or("0");
                    rel_xy = u64::from_str_radix(last, 16).map(|b| b & 0x3 == 0x3).unwrap_or(false);
                }
            }
            if let (Some(h), true) = (handler, rel_xy) {
                out.push(format!("/dev/input/{h}"));
            }
        }
        out
    }

    fn realtime() -> f64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
    }

    pub fn start(events: Arc<Mutex<Vec<RawEvent>>>, stop: Arc<AtomicBool>) -> Result<Vec<std::thread::JoinHandle<()>>, String> {
        let paths = mice();
        if paths.is_empty() {
            return Err("no mouse listed in /proc/bus/input/devices".into());
        }
        let mut files = Vec::new();
        let mut denied = false;
        for (i, p) in paths.iter().enumerate() {
            match std::fs::OpenOptions::new().read(true).custom_flags(O_NONBLOCK).open(p) {
                Ok(f) => files.push((i, f)),
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => denied = true,
                Err(_) => {}
            }
        }
        if files.is_empty() {
            return Err(if denied {
                "no permission for /dev/input: run `sudo usermod -aG input $USER`, log out and in again".into()
            } else {
                "couldn't open the mouse devices".into()
            });
        }
        // Kernel timestamps are wall-clock; map them onto AimJuster's clock.
        let offset = realtime() - now();
        let mut threads = Vec::new();
        for (i, mut f) in files {
            let ev = events.clone();
            let stop = stop.clone();
            let t = std::thread::Builder::new()
                .name(format!("aimjuster-evdev-{i}"))
                .spawn(move || {
                    let mut buf = [0u8; EV_SIZE * 64];
                    let (mut dx, mut dy, mut buttons) = (0i32, 0i32, 0u16);
                    while !stop.load(Ordering::SeqCst) {
                        let n = match f.read(&mut buf) {
                            Ok(0) => break,
                            Ok(n) => n,
                            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                                std::thread::sleep(std::time::Duration::from_millis(1));
                                continue;
                            }
                            Err(_) => break,
                        };
                        for c in buf[..n - n % EV_SIZE].chunks_exact(EV_SIZE) {
                            let sec = i64::from_le_bytes(c[0..8].try_into().unwrap_or_default());
                            let usec = i64::from_le_bytes(c[8..16].try_into().unwrap_or_default());
                            let kind = u16::from_le_bytes([c[16], c[17]]);
                            let code = u16::from_le_bytes([c[18], c[19]]);
                            let value = i32::from_le_bytes([c[20], c[21], c[22], c[23]]);
                            match kind {
                                // EV_REL: REL_X, REL_Y
                                2 if code == 0 => dx += value,
                                2 if code == 1 => dy += value,
                                // EV_KEY: BTN_LEFT .. BTN_EXTRA as Raw Input button flags
                                1 if (0x110..=0x114).contains(&code) && value != 2 => {
                                    let down: u16 = [0x0001, 0x0004, 0x0010, 0x0040, 0x0100][(code - 0x110) as usize];
                                    buttons |= if value == 1 { down } else { down << 1 };
                                }
                                // EV_SYN / SYN_REPORT: one mouse report is complete.
                                0 if code == 0 => {
                                    if dx != 0 || dy != 0 || buttons != 0 {
                                        let mut t = sec as f64 + usec as f64 * 1e-6 - offset;
                                        let n = now();
                                        if (t - n).abs() > 0.5 {
                                            t = n; // the wall clock jumped
                                        }
                                        if let Ok(mut v) = ev.lock() {
                                            if v.len() < 2_000_000 {
                                                v.push(RawEvent { t, dx, dy, buttons, device: i as isize + 1 });
                                            }
                                        }
                                    }
                                    dx = 0;
                                    dy = 0;
                                    buttons = 0;
                                }
                                _ => {}
                            }
                        }
                    }
                })
                .map_err(|e| e.to_string())?;
            threads.push(t);
        }
        Ok(threads)
    }
}

// ------------------------------------------------------------------------------------- macOS

#[cfg(target_os = "macos")]
mod native {
    #![allow(non_upper_case_globals, non_snake_case)]
    use super::{now, RawEvent};
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    pub const NAME: &str = "macOS IOKit HID: exact mouse counts, before pointer acceleration";
    pub const FALLBACK: &str = "Window movement, which includes macOS pointer acceleration (turn it off in System Settings > Mouse)";

    type Ref = *mut c_void;
    #[link(name = "IOKit", kind = "framework")]
    extern "C" {
        fn IOHIDManagerCreate(alloc: Ref, options: u32) -> Ref;
        fn IOHIDManagerSetDeviceMatching(m: Ref, matching: Ref);
        fn IOHIDManagerRegisterInputValueCallback(m: Ref, cb: extern "C" fn(*mut c_void, i32, Ref, Ref), ctx: *mut c_void);
        fn IOHIDManagerScheduleWithRunLoop(m: Ref, rl: Ref, mode: Ref);
        fn IOHIDManagerUnscheduleFromRunLoop(m: Ref, rl: Ref, mode: Ref);
        fn IOHIDManagerOpen(m: Ref, options: u32) -> i32;
        fn IOHIDManagerClose(m: Ref, options: u32) -> i32;
        fn IOHIDValueGetElement(v: Ref) -> Ref;
        fn IOHIDValueGetIntegerValue(v: Ref) -> isize;
        fn IOHIDValueGetTimeStamp(v: Ref) -> u64;
        fn IOHIDElementGetUsagePage(e: Ref) -> u32;
        fn IOHIDElementGetUsage(e: Ref) -> u32;
        fn IOHIDElementGetDevice(e: Ref) -> Ref;
        fn IOHIDCheckAccess(request: u32) -> u32;
        fn IOHIDRequestAccess(request: u32) -> bool;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFRunLoopDefaultMode: Ref;
        static kCFTypeDictionaryKeyCallBacks: [usize; 6];
        static kCFTypeDictionaryValueCallBacks: [usize; 5];
        fn CFDictionaryCreateMutable(alloc: Ref, capacity: isize, keys: *const c_void, values: *const c_void) -> Ref;
        fn CFDictionarySetValue(d: Ref, key: *const c_void, value: *const c_void);
        fn CFNumberCreate(alloc: Ref, kind: isize, value: *const c_void) -> Ref;
        fn CFStringCreateWithCString(alloc: Ref, s: *const std::ffi::c_char, encoding: u32) -> Ref;
        fn CFRelease(r: *const c_void);
        fn CFRunLoopGetCurrent() -> Ref;
        fn CFRunLoopRunInMode(mode: Ref, seconds: f64, return_after_source: u8) -> i32;
    }
    extern "C" {
        fn mach_absolute_time() -> u64;
        fn mach_timebase_info(info: *mut [u32; 2]) -> i32;
    }

    const kIOHIDRequestTypeListenEvent: u32 = 1;
    const kIOHIDAccessTypeGranted: u32 = 0;
    const kIOReturnNotPermitted: i32 = 0xE000_02E2_u32 as i32;
    const kCFNumberSInt32Type: isize = 3;
    const kCFStringEncodingUTF8: u32 = 0x0800_0100;

    struct Pending {
        stamp: u64,
        dx: i32,
        dy: i32,
        buttons: u16,
        device: isize,
    }

    struct Ctx {
        events: Arc<Mutex<Vec<RawEvent>>>,
        pending: Mutex<Pending>,
        secs_per_tick: f64,
        offset: f64,
    }

    impl Ctx {
        /// One report = every value with the same timestamp.
        fn flush(&self, p: &mut Pending) {
            if p.dx != 0 || p.dy != 0 || p.buttons != 0 {
                let mut t = p.stamp as f64 * self.secs_per_tick - self.offset;
                let n = now();
                if (t - n).abs() > 0.5 {
                    t = n;
                }
                if let Ok(mut v) = self.events.lock() {
                    if v.len() < 2_000_000 {
                        v.push(RawEvent { t, dx: p.dx, dy: p.dy, buttons: p.buttons, device: p.device.max(1) });
                    }
                }
            }
            p.dx = 0;
            p.dy = 0;
            p.buttons = 0;
        }
    }

    extern "C" fn on_value(ctx: *mut c_void, _result: i32, _sender: Ref, value: Ref) {
        // SAFETY: ctx is the Ctx owned by the reader thread, alive while the manager is open;
        // value is a valid IOHIDValue for the duration of the callback.
        unsafe {
            let c = &*(ctx as *const Ctx);
            let el = IOHIDValueGetElement(value);
            if el.is_null() {
                return;
            }
            let (page, usage) = (IOHIDElementGetUsagePage(el), IOHIDElementGetUsage(el));
            let v = IOHIDValueGetIntegerValue(value) as i32;
            let stamp = IOHIDValueGetTimeStamp(value);
            let device = IOHIDElementGetDevice(el) as isize;
            let Ok(mut p) = c.pending.lock() else { return };
            if p.stamp != stamp || p.device != device {
                c.flush(&mut p);
                p.stamp = stamp;
                p.device = device;
            }
            match (page, usage) {
                (0x01, 0x30) => p.dx += v,
                (0x01, 0x31) => p.dy += v,
                (0x09, 1..=5) => {
                    let down: u16 = [0x0001, 0x0004, 0x0010, 0x0040, 0x0100][(usage - 1) as usize];
                    p.buttons |= if v != 0 { down } else { down << 1 };
                }
                _ => {}
            }
        }
    }

    pub fn start(events: Arc<Mutex<Vec<RawEvent>>>, stop: Arc<AtomicBool>) -> Result<Vec<std::thread::JoinHandle<()>>, String> {
        let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
        let stop_outer = stop.clone();
        let t = std::thread::Builder::new()
            .name("aimjuster-iohid".into())
            .spawn(move || {
                // SAFETY: plain IOKit / CoreFoundation calls on this thread's run loop; every
                // object created here is released before the thread ends.
                unsafe {
                    if IOHIDCheckAccess(kIOHIDRequestTypeListenEvent) != kIOHIDAccessTypeGranted {
                        IOHIDRequestAccess(kIOHIDRequestTypeListenEvent);
                    }
                    let mut tb = [0u32; 2];
                    mach_timebase_info(&mut tb);
                    let secs_per_tick = tb[0] as f64 / tb[1].max(1) as f64 * 1e-9;
                    let offset = mach_absolute_time() as f64 * secs_per_tick - now();
                    let ctx = Box::into_raw(Box::new(Ctx {
                        events,
                        pending: Mutex::new(Pending { stamp: 0, dx: 0, dy: 0, buttons: 0, device: 0 }),
                        secs_per_tick,
                        offset,
                    }));
                    let mgr = IOHIDManagerCreate(std::ptr::null_mut(), 0);
                    let dict = CFDictionaryCreateMutable(std::ptr::null_mut(), 0, kCFTypeDictionaryKeyCallBacks.as_ptr() as *const c_void, kCFTypeDictionaryValueCallBacks.as_ptr() as *const c_void);
                    let (page, usage) = (1i32, 2i32);
                    let kp = CFStringCreateWithCString(std::ptr::null_mut(), c"DeviceUsagePage".as_ptr(), kCFStringEncodingUTF8);
                    let ku = CFStringCreateWithCString(std::ptr::null_mut(), c"DeviceUsage".as_ptr(), kCFStringEncodingUTF8);
                    let np = CFNumberCreate(std::ptr::null_mut(), kCFNumberSInt32Type, &page as *const i32 as *const c_void);
                    let nu = CFNumberCreate(std::ptr::null_mut(), kCFNumberSInt32Type, &usage as *const i32 as *const c_void);
                    CFDictionarySetValue(dict, kp, np);
                    CFDictionarySetValue(dict, ku, nu);
                    IOHIDManagerSetDeviceMatching(mgr, dict);
                    for r in [kp, ku, np, nu, dict] {
                        CFRelease(r);
                    }
                    IOHIDManagerRegisterInputValueCallback(mgr, on_value, ctx as *mut c_void);
                    let rl = CFRunLoopGetCurrent();
                    IOHIDManagerScheduleWithRunLoop(mgr, rl, kCFRunLoopDefaultMode);
                    let r = IOHIDManagerOpen(mgr, 0);
                    if r != 0 {
                        IOHIDManagerUnscheduleFromRunLoop(mgr, rl, kCFRunLoopDefaultMode);
                        CFRelease(mgr);
                        drop(Box::from_raw(ctx));
                        let _ = tx.send(Err(if r == kIOReturnNotPermitted {
                            "allow AimJuster under System Settings > Privacy & Security > Input Monitoring, then restart it".into()
                        } else {
                            format!("IOKit refused the mouse (error {r:#x})")
                        }));
                        return;
                    }
                    let _ = tx.send(Ok(()));
                    while !stop.load(Ordering::SeqCst) {
                        CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.005, 0);
                        // A report whose last value came in more than 3 ms ago is complete.
                        let c = &*ctx;
                        if let Ok(mut p) = c.pending.lock() {
                            if p.stamp != 0 && (mach_absolute_time().saturating_sub(p.stamp)) as f64 * c.secs_per_tick > 0.003 {
                                c.flush(&mut p);
                            }
                        }
                    }
                    IOHIDManagerClose(mgr, 0);
                    IOHIDManagerUnscheduleFromRunLoop(mgr, rl, kCFRunLoopDefaultMode);
                    CFRelease(mgr);
                    drop(Box::from_raw(ctx));
                }
            })
            .map_err(|e| e.to_string())?;
        match rx.recv_timeout(std::time::Duration::from_secs(5)) {
            Ok(Ok(())) => Ok(vec![t]),
            Ok(Err(e)) => {
                let _ = t.join();
                Err(e)
            }
            Err(_) => {
                stop_outer.store(true, Ordering::SeqCst);
                Err("IOKit didn't answer in time".into())
            }
        }
    }
}

// Other systems (BSDs): only the window's own movement.
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod native {
    use super::RawEvent;
    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Mutex};
    pub const NAME: &str = "";
    pub const FALLBACK: &str = "Window movement";
    pub fn start(_e: Arc<Mutex<Vec<RawEvent>>>, _s: Arc<AtomicBool>) -> Result<Vec<std::thread::JoinHandle<()>>, String> {
        Err("no direct mouse reader for this system".into())
    }
}

/// Inject one relative mouse movement through Windows (`SendInput`), for the live input self-test.
/// Windows delivers it through the same Raw Input path as a real mouse. No buttons are pressed.
pub fn inject_move(dx: i32, dy: i32) -> bool {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct MouseInput {
            dx: i32,
            dy: i32,
            mouse_data: u32,
            flags: u32,
            time: u32,
            extra: usize,
        }
        #[repr(C)]
        struct Input {
            kind: u32,
            mi: MouseInput,
        }
        #[link(name = "user32")]
        extern "system" {
            fn SendInput(n: u32, inputs: *const core::ffi::c_void, size: i32) -> u32;
        }
        const INPUT_MOUSE: u32 = 0;
        const MOUSEEVENTF_MOVE: u32 = 0x0001;
        let inp = Input { kind: INPUT_MOUSE, mi: MouseInput { dx, dy, mouse_data: 0, flags: MOUSEEVENTF_MOVE, time: 0, extra: 0 } };
        // SAFETY: one valid INPUT struct with its correct size.
        unsafe { SendInput(1, &inp as *const Input as *const core::ffi::c_void, std::mem::size_of::<Input>() as i32) == 1 }
    }
    #[cfg(not(windows))]
    {
        let _ = (dx, dy);
        false
    }
}
