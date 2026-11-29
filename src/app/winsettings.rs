// SPDX-License-Identifier: MIT
//! Windows settings that quietly hurt aim or movement, checked and fixed on request:
//! - "Enhance pointer precision" (Windows' own mouse acceleration; stacks with any curve).
//! - The Sticky Keys / Filter Keys / Toggle Keys shortcuts (pressing Shift five times or holding
//!   right Shift mid-game opens a dialog and steals focus).

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Checks {
    pub pointer_precision: bool,
    pub sticky_shortcut: bool,
    pub filter_shortcut: bool,
    pub toggle_shortcut: bool,
    pub sticky_on: bool,
    pub filter_on: bool,
    /// The Windows sound scheme plays effects (notification dings over game audio). None: the
    /// setting could not be read.
    pub system_sounds: Option<bool>,
}

/// Is the Windows sound scheme set to anything but "No Sounds"? Read straight from the registry
/// (HKCU\AppEvents\Schemes, default value; ".None" is "No Sounds").
#[cfg(windows)]
fn system_sounds_on() -> Option<bool> {
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(key: isize, sub: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut core::ffi::c_void, len: *mut u32) -> i32;
    }
    const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
    const RRF_RT_REG_SZ: u32 = 0x2;
    let sub: Vec<u16> = r"AppEvents\Schemes".encode_utf16().chain([0]).collect();
    let mut buf = [0u16; 64];
    let mut len = (buf.len() * 2) as u32;
    // SAFETY: valid null-terminated key name, null value name (the default value), sized buffer.
    let rc = unsafe { RegGetValueW(HKEY_CURRENT_USER, sub.as_ptr(), std::ptr::null(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as *mut _, &mut len) };
    if rc != 0 {
        return None;
    }
    let n = (len as usize / 2).min(buf.len());
    let s = String::from_utf16_lossy(&buf[..n]);
    Some(!s.trim_end_matches('\0').eq_ignore_ascii_case(".None"))
}

/// Open a Windows settings page so the player picks there (each brand's lighting and the sound
/// scheme belong to Windows, not to AimJuster).
pub fn open(page: SettingsPage) {
    use std::process::Command;
    let _ = match page {
        SettingsPage::SoundEffects => Command::new("rundll32.exe").args(["shell32.dll,Control_RunDLL", "mmsys.cpl,,2"]).spawn(),
        SettingsPage::DoNotDisturb => Command::new("explorer.exe").arg("ms-settings:notifications").spawn(),
        SettingsPage::Lighting => Command::new("explorer.exe").arg("ms-settings:personalization-lighting").spawn(),
    };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SettingsPage {
    SoundEffects,
    DoNotDisturb,
    Lighting,
}

#[cfg(windows)]
mod ffi {
    #![allow(non_snake_case)]
    #[repr(C)]
    pub struct Flags2 {
        pub cbSize: u32,
        pub dwFlags: u32,
    }
    #[repr(C)]
    pub struct FilterKeys {
        pub cbSize: u32,
        pub dwFlags: u32,
        pub iWaitMSec: u32,
        pub iDelayMSec: u32,
        pub iRepeatMSec: u32,
        pub iBounceMSec: u32,
    }
    #[link(name = "user32")]
    extern "system" {
        pub fn SystemParametersInfoW(action: u32, param: u32, pv: *mut core::ffi::c_void, win_ini: u32) -> i32;
    }
    pub const SPI_GETMOUSE: u32 = 0x0003;
    pub const SPI_SETMOUSE: u32 = 0x0004;
    pub const SPI_GETFILTERKEYS: u32 = 0x0032;
    pub const SPI_SETFILTERKEYS: u32 = 0x0033;
    pub const SPI_GETTOGGLEKEYS: u32 = 0x0034;
    pub const SPI_SETTOGGLEKEYS: u32 = 0x0035;
    pub const SPI_GETSTICKYKEYS: u32 = 0x003A;
    pub const SPI_SETSTICKYKEYS: u32 = 0x003B;
    pub const ON: u32 = 0x1;
    pub const HOTKEY: u32 = 0x4;
    pub const SAVE: u32 = 0x1 | 0x2; // SPIF_UPDATEINIFILE | SPIF_SENDCHANGE
}

#[cfg(windows)]
pub fn check() -> Checks {
    use ffi::*;
    let mut c = Checks::default();
    // SAFETY: SystemParametersInfoW with correctly sized out-structs.
    unsafe {
        let mut m = [0i32; 3];
        if SystemParametersInfoW(SPI_GETMOUSE, 0, m.as_mut_ptr() as *mut _, 0) != 0 {
            c.pointer_precision = m[2] != 0;
        }
        let mut s = Flags2 { cbSize: 8, dwFlags: 0 };
        if SystemParametersInfoW(SPI_GETSTICKYKEYS, 8, &mut s as *mut _ as *mut _, 0) != 0 {
            c.sticky_shortcut = s.dwFlags & HOTKEY != 0;
            c.sticky_on = s.dwFlags & ON != 0;
        }
        let mut t = Flags2 { cbSize: 8, dwFlags: 0 };
        if SystemParametersInfoW(SPI_GETTOGGLEKEYS, 8, &mut t as *mut _ as *mut _, 0) != 0 {
            c.toggle_shortcut = t.dwFlags & HOTKEY != 0;
        }
        let mut f = FilterKeys { cbSize: 24, dwFlags: 0, iWaitMSec: 0, iDelayMSec: 0, iRepeatMSec: 0, iBounceMSec: 0 };
        if SystemParametersInfoW(SPI_GETFILTERKEYS, 24, &mut f as *mut _ as *mut _, 0) != 0 {
            c.filter_shortcut = f.dwFlags & HOTKEY != 0;
            c.filter_on = f.dwFlags & ON != 0;
        }
    }
    c.system_sounds = system_sounds_on();
    c
}

/// Turn off "Enhance pointer precision" (Windows' acceleration). Returns false if Windows refused.
#[cfg(windows)]
pub fn fix_pointer_precision() -> bool {
    use ffi::*;
    // SAFETY: as above; [threshold1, threshold2, acceleration] = 0 turns acceleration off.
    unsafe {
        let mut m = [0i32; 3];
        SystemParametersInfoW(SPI_SETMOUSE, 0, m.as_mut_ptr() as *mut _, SAVE) != 0
    }
}

/// Turn off the Sticky / Filter / Toggle Keys shortcuts (and the features themselves if they are
/// on by accident). Returns false if Windows refused any of them.
#[cfg(windows)]
pub fn fix_accessibility_shortcuts() -> bool {
    use ffi::*;
    let mut ok = true;
    // SAFETY: read-modify-write of each structure with its real size.
    unsafe {
        let mut s = Flags2 { cbSize: 8, dwFlags: 0 };
        if SystemParametersInfoW(SPI_GETSTICKYKEYS, 8, &mut s as *mut _ as *mut _, 0) != 0 {
            s.dwFlags &= !(HOTKEY | ON);
            ok &= SystemParametersInfoW(SPI_SETSTICKYKEYS, 8, &mut s as *mut _ as *mut _, SAVE) != 0;
        }
        let mut t = Flags2 { cbSize: 8, dwFlags: 0 };
        if SystemParametersInfoW(SPI_GETTOGGLEKEYS, 8, &mut t as *mut _ as *mut _, 0) != 0 {
            t.dwFlags &= !HOTKEY;
            ok &= SystemParametersInfoW(SPI_SETTOGGLEKEYS, 8, &mut t as *mut _ as *mut _, SAVE) != 0;
        }
        let mut f = FilterKeys { cbSize: 24, dwFlags: 0, iWaitMSec: 0, iDelayMSec: 0, iRepeatMSec: 0, iBounceMSec: 0 };
        if SystemParametersInfoW(SPI_GETFILTERKEYS, 24, &mut f as *mut _ as *mut _, 0) != 0 {
            f.dwFlags &= !(HOTKEY | ON);
            ok &= SystemParametersInfoW(SPI_SETFILTERKEYS, 24, &mut f as *mut _ as *mut _, SAVE) != 0;
        }
    }
    ok
}

#[cfg(not(windows))]
pub fn check() -> Checks {
    Checks::default()
}
#[cfg(not(windows))]
pub fn fix_pointer_precision() -> bool {
    false
}
#[cfg(not(windows))]
pub fn fix_accessibility_shortcuts() -> bool {
    false
}
