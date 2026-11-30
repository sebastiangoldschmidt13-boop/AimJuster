// SPDX-License-Identifier: MIT
//! Which mouse, keyboard and controller are plugged in: Windows' Raw Input device list gives each
//! device's path (with its USB vendor and product ID); the HID driver gives the product and maker
//! names. Read once when asked (nothing runs in the background). The spec database
//! (`devices_db`) then matches the IDs to a model.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Mouse,
    Keyboard,
    Controller,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detected {
    pub kind: Kind,
    pub vid: u16,
    pub pid: u16,
    /// From the device itself (may be empty for some receivers).
    pub product: String,
    pub maker: String,
}

impl Detected {
    pub fn usb_id(&self) -> String {
        format!("{:04X}:{:04X}", self.vid, self.pid)
    }

    /// The best name we have: the device's own, or the maker's name from its vendor ID.
    pub fn name(&self) -> String {
        let p = self.product.trim();
        if !p.is_empty() {
            return p.to_string();
        }
        match vendor_name(self.vid) {
            Some(v) => format!("{v} device ({})", self.usb_id()),
            None => format!("Unknown device ({})", self.usb_id()),
        }
    }
}

/// `VID_046D&PID_C539` in a device path, as numbers.
pub fn parse_ids(path: &str) -> Option<(u16, u16)> {
    let up = path.to_ascii_uppercase();
    let vid = up.find("VID_").and_then(|i| u16::from_str_radix(up.get(i + 4..i + 8)?, 16).ok())?;
    let pid = up.find("PID_").and_then(|i| u16::from_str_radix(up.get(i + 4..i + 8)?, 16).ok())?;
    Some((vid, pid))
}

/// Gaming brands by USB vendor ID (for devices that don't name themselves).
pub fn vendor_name(vid: u16) -> Option<&'static str> {
    Some(match vid {
        0x046D => "Logitech",
        0x1532 => "Razer",
        0x1038 => "SteelSeries",
        0x1B1C => "Corsair",
        0x0951 | 0x03F0 => "HyperX",
        0x258A | 0x320F => "Glorious",
        0x3367 => "Endgame Gear",
        0x093A => "PixArt (sensor maker)",
        0x31E3 => "Wooting",
        0x045E => "Microsoft",
        0x054C => "Sony",
        0x057E => "Nintendo",
        0x2DC8 => "8BitDo",
        0x0B05 => "ASUS ROG",
        0x1EA7 => "SHARKOON",
        0x3554 => "Compx (VXE, VGN, ATK and others)",
        0x373B => "Lamzu",
        0x361D => "Finalmouse",
        0x24AE => "Rapoo / VT",
        0x04D9 => "Holtek (many brands)",
        0x25A7 => "Areson (many brands)",
        _ => return None,
    })
}

/// One device often shows up as both a mouse and a keyboard (wireless receivers and keyboards
/// with media keys add the other kind). Keep the kind its name points to; keep both when unclear.
pub fn settle_kinds(v: Vec<Detected>) -> Vec<Detected> {
    const KEYBOARD_WORDS: [&str; 12] = ["keyboard", "tkl", "apex", "huntsman", "wooting", "blackwidow", "alloy", "k70", "k65", "k100", "60%", "75%"];
    let hint = |d: &Detected| -> Option<Kind> {
        let n = d.name().to_lowercase();
        if n.contains("mouse") || n.contains("mice") {
            Some(Kind::Mouse)
        } else if KEYBOARD_WORDS.iter().any(|w| n.contains(w)) {
            Some(Kind::Keyboard)
        } else if n.contains("controller") || n.contains("gamepad") {
            Some(Kind::Controller)
        } else {
            None
        }
    };
    let both = |d: &Detected| v.iter().filter(|o| o.vid == d.vid && o.pid == d.pid).count() > 1;
    v.iter().filter(|d| !both(d) || hint(d).map(|k| k == d.kind).unwrap_or(true)).cloned().collect()
}

/// Every mouse, keyboard and controller Windows sees right now (one entry per device; virtual
/// ones such as Remote Desktop's are skipped).
pub fn detect() -> Vec<Detected> {
    #[cfg(windows)]
    {
        let mut v = win::list();
        v.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.name().cmp(&b.name())));
        v.dedup_by(|a, b| a.kind == b.kind && a.vid == b.vid && a.pid == b.pid);
        settle_kinds(v)
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(windows)]
mod win {
    use super::{parse_ids, Detected, Kind};

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct DeviceListItem {
        device: isize,
        kind: u32,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct HidInfo {
        vendor: u32,
        product: u32,
        version: u32,
        usage_page: u16,
        usage: u16,
    }
    #[repr(C)]
    struct DeviceInfo {
        size: u32,
        kind: u32,
        // The biggest of the union members (mouse 24, keyboard 24, hid 16 bytes).
        data: [u32; 6],
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetRawInputDeviceList(list: *mut DeviceListItem, n: *mut u32, size: u32) -> u32;
        fn GetRawInputDeviceInfoW(dev: isize, cmd: u32, data: *mut core::ffi::c_void, size: *mut u32) -> u32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileW(name: *const u16, access: u32, share: u32, sec: *mut core::ffi::c_void, disp: u32, flags: u32, tmpl: isize) -> isize;
        fn CloseHandle(h: isize) -> i32;
    }
    #[link(name = "hid")]
    extern "system" {
        fn HidD_GetProductString(h: isize, buf: *mut u16, len: u32) -> u8;
        fn HidD_GetManufacturerString(h: isize, buf: *mut u16, len: u32) -> u8;
    }
    const RIDI_DEVICENAME: u32 = 0x2000_0007;
    const RIDI_DEVICEINFO: u32 = 0x2000_000b;

    fn path_of(dev: isize) -> Option<String> {
        let mut n = 0u32;
        // SAFETY: documented size query, then a buffer of that size.
        unsafe {
            GetRawInputDeviceInfoW(dev, RIDI_DEVICENAME, std::ptr::null_mut(), &mut n);
            if n == 0 || n > 4096 {
                return None;
            }
            let mut buf = vec![0u16; n as usize];
            let r = GetRawInputDeviceInfoW(dev, RIDI_DEVICENAME, buf.as_mut_ptr() as *mut _, &mut n);
            if r == u32::MAX {
                return None;
            }
            Some(String::from_utf16_lossy(&buf).trim_end_matches('\0').to_string())
        }
    }

    fn hid_usage(dev: isize) -> Option<(u16, u16)> {
        let mut info = DeviceInfo { size: std::mem::size_of::<DeviceInfo>() as u32, kind: 0, data: [0; 6] };
        let mut n = info.size;
        // SAFETY: a correctly sized RID_DEVICE_INFO with cbSize set.
        let r = unsafe { GetRawInputDeviceInfoW(dev, RIDI_DEVICEINFO, &mut info as *mut _ as *mut _, &mut n) };
        if r == u32::MAX || info.kind != 2 {
            return None;
        }
        // RID_DEVICE_INFO_HID: vendor, product, version (u32 each), then usage page and usage (u16).
        let page = (info.data[3] & 0xFFFF) as u16;
        let usage = (info.data[3] >> 16) as u16;
        Some((page, usage))
    }

    fn strings(path: &str) -> (String, String) {
        let w: Vec<u16> = path.encode_utf16().chain([0]).collect();
        const SHARE_RW: u32 = 0x1 | 0x2;
        const OPEN_EXISTING: u32 = 3;
        // SAFETY: opening a HID device with no access rights (enough for its strings), then closing.
        unsafe {
            let h = CreateFileW(w.as_ptr(), 0, SHARE_RW, std::ptr::null_mut(), OPEN_EXISTING, 0, 0);
            if h == -1 || h == 0 {
                return (String::new(), String::new());
            }
            let mut p = [0u16; 128];
            let mut m = [0u16; 128];
            let pn = if HidD_GetProductString(h, p.as_mut_ptr(), 256) != 0 { String::from_utf16_lossy(&p).trim_end_matches('\0').trim().to_string() } else { String::new() };
            let mn = if HidD_GetManufacturerString(h, m.as_mut_ptr(), 256) != 0 { String::from_utf16_lossy(&m).trim_end_matches('\0').trim().to_string() } else { String::new() };
            CloseHandle(h);
            (pn, mn)
        }
    }

    pub fn list() -> Vec<Detected> {
        let mut n = 0u32;
        let item = std::mem::size_of::<DeviceListItem>() as u32;
        // SAFETY: count query, then a list of that size.
        unsafe {
            GetRawInputDeviceList(std::ptr::null_mut(), &mut n, item);
        }
        if n == 0 || n > 512 {
            return Vec::new();
        }
        let mut items = vec![DeviceListItem { device: 0, kind: 0 }; n as usize];
        // SAFETY: as above.
        let got = unsafe { GetRawInputDeviceList(items.as_mut_ptr(), &mut n, item) };
        if got == u32::MAX {
            return Vec::new();
        }
        let mut out = Vec::new();
        for it in items.iter().take(got as usize) {
            let Some(path) = path_of(it.device) else { continue };
            // Remote Desktop and other virtual devices have no USB IDs.
            let Some((vid, pid)) = parse_ids(&path) else { continue };
            let kind = match it.kind {
                0 => Kind::Mouse,
                1 => Kind::Keyboard,
                // Game controllers report HID usage page 1, usage 4 (joystick) or 5 (gamepad).
                _ => match hid_usage(it.device) {
                    Some((1, 4)) | Some((1, 5)) => Kind::Controller,
                    _ => continue,
                },
            };
            let (product, maker) = strings(&path);
            out.push(Detected { kind, vid, pid, product, maker });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_usb_ids_from_device_paths() {
        assert_eq!(parse_ids(r"\\?\HID#VID_046D&PID_C539&MI_01&Col01#8&1a2b#{378de44c}"), Some((0x046D, 0xC539)));
        assert_eq!(parse_ids(r"\\?\hid#vid_1532&pid_00b6#7&abc"), Some((0x1532, 0x00B6)));
        assert_eq!(parse_ids(r"\\?\Root#RDP_MOU#0000#{378de44c}"), None);
        let d = Detected { kind: Kind::Mouse, vid: 0x1532, pid: 0x00B6, product: String::new(), maker: String::new() };
        assert_eq!(d.usb_id(), "1532:00B6");
        assert!(d.name().starts_with("Razer"));
        let dev = |kind, vid, product: &str| Detected { kind, vid, pid: 1, product: product.into(), maker: String::new() };
        let v = settle_kinds(vec![dev(Kind::Mouse, 1, "2.4G Dual Mode Mouse"), dev(Kind::Keyboard, 1, "2.4G Dual Mode Mouse"), dev(Kind::Mouse, 2, "Apex Pro TKL Wireless"), dev(Kind::Keyboard, 2, "Apex Pro TKL Wireless")]);
        assert_eq!(v.iter().map(|d| (d.kind, d.vid)).collect::<Vec<_>>(), vec![(Kind::Mouse, 1), (Kind::Keyboard, 2)]);
    }

    /// Lists this PC's devices (run by hand: `cargo test -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn print_this_pcs_devices() {
        for d in detect() {
            println!("{:?} {} [{}] maker '{}'", d.kind, d.name(), d.usb_id(), d.maker);
        }
    }
}
