// SPDX-License-Identifier: MIT
//! Background mode: tray icon, single instance, start with Windows.
//!
//! Closing the window can hide AimJuster to the tray, where game mode and in-game learning keep
//! running (they live on their own threads). Left-click the tray icon to open it again; the menu
//! has Open, Correction on/off and Quit. Starting AimJuster a second time (desktop shortcut, Start
//! menu) brings the running one to the front instead of opening another copy.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::OnceLock;

static OPEN: AtomicBool = AtomicBool::new(false);
static QUIT: AtomicBool = AtomicBool::new(false);
static TOGGLE: AtomicBool = AtomicBool::new(false);
static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
static WARMUP_SHOWN: AtomicBool = AtomicBool::new(false);
static WARMUP: AtomicBool = AtomicBool::new(false);
static CTX: OnceLock<egui::Context> = OnceLock::new();

/// The main window's title (used to find it from the tray thread and from a second instance).
pub const WINDOW_TITLE: &str = "AimJuster";

/// The tray asked to open the window (consumed).
pub fn take_open() -> bool {
    OPEN.swap(false, Ordering::SeqCst)
}
/// The tray asked to quit (stays set: the close handler lets the window close).
pub fn quit_requested() -> bool {
    QUIT.load(Ordering::SeqCst)
}
/// The tray asked to turn the correction off/on (consumed by game mode's worker).
pub fn take_toggle() -> bool {
    TOGGLE.swap(false, Ordering::SeqCst)
}
/// A Windows notification from the tray icon (when it's there): "a friend is online" while
/// AimJuster is in the background.
pub fn balloon(title: &str, text: &str) {
    WARMUP_SHOWN.store(false, Ordering::SeqCst);
    #[cfg(windows)]
    {
        use win::*;
        let h = TRAY_HWND.load(Ordering::SeqCst);
        if h == 0 {
            return;
        }
        // SAFETY: modifies our own tray icon with valid, null-terminated text buffers.
        unsafe {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = h;
            nid.uID = 1;
            nid.uFlags = 0x10; // NIF_INFO
            for (i, c) in text.encode_utf16().take(255).enumerate() {
                nid.szInfo[i] = c;
            }
            for (i, c) in title.encode_utf16().take(63).enumerate() {
                nid.szInfoTitle[i] = c;
            }
            nid.dwInfoFlags = 0x1; // NIIF_INFO
            Shell_NotifyIconW(1, &mut nid); // NIM_MODIFY
        }
    }
    #[cfg(not(windows))]
    let _ = (title, text);
}

/// The "warm up first?" notification: a click on it opens AimJuster and starts the warm-up.
pub fn balloon_warmup(title: &str, text: &str) {
    balloon(title, text);
    WARMUP_SHOWN.store(true, Ordering::SeqCst);
}
/// The warm-up notification was clicked.
pub fn take_warmup() -> bool {
    WARMUP.swap(false, Ordering::SeqCst)
}

pub fn running() -> bool {
    TRAY_HWND.load(Ordering::SeqCst) != 0
}
/// A key bound to "correction off / on" (same path as the tray menu).
pub fn request_toggle() {
    TOGGLE.store(true, Ordering::SeqCst);
}
/// A key bound to "open AimJuster": the tray thread opens the window (it may be cloaked).
pub fn request_open() {
    #[cfg(windows)]
    {
        let h = TRAY_HWND.load(Ordering::SeqCst);
        if h != 0 {
            // SAFETY: posting our own message to our own tray window.
            unsafe { win::PostMessageW(h as _, win::WM_OPEN, 0, 0) };
        } else {
            show_main_window();
        }
    }
}

#[cfg(windows)]
mod win {
    #![allow(non_snake_case, clippy::upper_case_acronyms)]
    pub type HWND = isize;
    pub const WM_APP: u32 = 0x8000;
    pub const WM_TRAY: u32 = WM_APP + 1;
    /// Sent by a second start: open the window (only this process may uncloak it).
    pub const WM_OPEN: u32 = WM_APP + 2;
    /// Sent by a newer copy that is about to replace this one: quit cleanly.
    pub const WM_QUIT_APP: u32 = WM_APP + 3;
    pub const HWND_MESSAGE_PARENT: HWND = -3;
    pub const WM_CLOSE: u32 = 0x0010;
    pub const WM_DESTROY: u32 = 0x0002;
    pub const WM_LBUTTONUP: u32 = 0x0202;
    pub const WM_LBUTTONDBLCLK: u32 = 0x0203;
    pub const WM_RBUTTONUP: u32 = 0x0205;
    /// Our notification was clicked.
    pub const NIN_BALLOONUSERCLICK: u32 = 0x0405;
    pub const WM_CONTEXTMENU: u32 = 0x007B;
    pub const NIM_ADD: u32 = 0;
    pub const NIM_DELETE: u32 = 2;
    pub const NIF_MESSAGE: u32 = 1;
    pub const NIF_ICON: u32 = 2;
    pub const NIF_TIP: u32 = 4;
    pub const MF_STRING: u32 = 0;
    pub const MF_SEPARATOR: u32 = 0x800;
    pub const TPM_RETURNCMD: u32 = 0x100;
    pub const TPM_NONOTIFY: u32 = 0x80;
    pub const TPM_RIGHTBUTTON: u32 = 0x2;
    pub const SW_SHOW: i32 = 5;
    pub const SW_RESTORE: i32 = 9;
    pub const HWND_MESSAGE: HWND = -3;
    pub const ERROR_ALREADY_EXISTS: u32 = 183;

    pub use crate::app::rawinput::ffi::{CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, GetModuleHandleW, PostQuitMessage, RegisterClassExW, TranslateMessage, MSG, WNDCLASSEXW};

    #[repr(C)]
    pub struct NOTIFYICONDATAW {
        pub cbSize: u32,
        pub hWnd: HWND,
        pub uID: u32,
        pub uFlags: u32,
        pub uCallbackMessage: u32,
        pub hIcon: isize,
        pub szTip: [u16; 128],
        pub dwState: u32,
        pub dwStateMask: u32,
        pub szInfo: [u16; 256],
        pub uVersion: u32,
        pub szInfoTitle: [u16; 64],
        pub dwInfoFlags: u32,
        pub guidItem: [u8; 16],
        pub hBalloonIcon: isize,
    }
    #[repr(C)]
    pub struct POINT {
        pub x: i32,
        pub y: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn PostMessageW(h: HWND, m: u32, w: usize, l: isize) -> i32;
        pub fn LoadIconW(inst: isize, name: *const u16) -> isize;
        pub fn CreatePopupMenu() -> isize;
        pub fn AppendMenuW(menu: isize, flags: u32, id: usize, text: *const u16) -> i32;
        pub fn TrackPopupMenu(menu: isize, flags: u32, x: i32, y: i32, reserved: i32, h: HWND, rect: *const core::ffi::c_void) -> i32;
        pub fn DestroyMenu(menu: isize) -> i32;
        pub fn GetCursorPos(p: *mut POINT) -> i32;
        pub fn SetForegroundWindow(h: HWND) -> i32;
        pub fn FindWindowW(class: *const u16, name: *const u16) -> HWND;
        pub fn FindWindowExW(parent: HWND, after: HWND, class: *const u16, name: *const u16) -> HWND;
        pub fn ShowWindow(h: HWND, cmd: i32) -> i32;
        pub fn IsIconic(h: HWND) -> i32;
    }
    #[link(name = "shell32")]
    extern "system" {
        pub fn Shell_NotifyIconW(msg: u32, data: *mut NOTIFYICONDATAW) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        pub fn CreateMutexW(attr: *const core::ffi::c_void, owner: i32, name: *const u16) -> isize;
        pub fn GetLastError() -> u32;
    }

    pub fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
}

#[cfg(windows)]
mod dwm {
    #[link(name = "dwmapi")]
    extern "system" {
        pub fn DwmSetWindowAttribute(h: isize, attr: u32, pv: *const core::ffi::c_void, cb: u32) -> i32;
    }
    #[link(name = "user32")]
    extern "system" {
        pub fn GetWindowLongPtrW(h: isize, index: i32) -> isize;
        pub fn SetWindowLongPtrW(h: isize, index: i32, v: isize) -> isize;
        pub fn SetWindowPos(h: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    }
    pub const DWMWA_CLOAK: u32 = 13;
    pub const GWL_EXSTYLE: i32 = -20;
    pub const WS_EX_TOOLWINDOW: isize = 0x80;
    pub const WS_EX_APPWINDOW: isize = 0x40000;
    // SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED
    pub const SWP_STYLE: u32 = 0x2 | 0x1 | 0x4 | 0x10 | 0x20;

    /// Cloak (hide from view, off the taskbar) or uncloak the window.
    pub unsafe fn cloak(h: isize, on: bool) {
        let v: i32 = on as i32;
        DwmSetWindowAttribute(h, DWMWA_CLOAK, &v as *const i32 as *const _, 4);
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let ex = if on { (ex | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW } else { ex & !WS_EX_TOOLWINDOW };
        SetWindowLongPtrW(h, GWL_EXSTYLE, ex);
        SetWindowPos(h, 0, 0, 0, 0, 0, SWP_STYLE);
    }
}

/// Put AimJuster's main window away into the tray: cloaked (invisible, no taskbar button, no
/// mouse input) rather than hidden. A hidden window never gets redraws, and the UI library then
/// busy-waits a full CPU core; a cloaked one still counts as visible, so it sleeps (measured:
/// 0 ms CPU in 5 s cloaked, ~4 s hidden).
#[cfg(windows)]
pub fn hide_main_window() {
    use win::*;
    let title = wide(WINDOW_TITLE);
    // SAFETY: Win32/DWM calls on our own window.
    unsafe {
        let h = FindWindowW(std::ptr::null(), title.as_ptr());
        if h != 0 {
            dwm::cloak(h, true);
        }
    }
}
#[cfg(not(windows))]
pub fn hide_main_window() {}
/// Bring AimJuster's main window to the front (from any thread or process).
#[cfg(windows)]
pub fn show_main_window() -> bool {
    use win::*;
    let title = wide(WINDOW_TITLE);
    // SAFETY: Win32 calls with valid arguments.
    unsafe {
        let h = FindWindowW(std::ptr::null(), title.as_ptr());
        if h == 0 {
            return false;
        }
        dwm::cloak(h, false);
        ShowWindow(h, if IsIconic(h) != 0 { SW_RESTORE } else { SW_SHOW });
        SetForegroundWindow(h);
        true
    }
}

#[cfg(windows)]
unsafe extern "system" fn wndproc(h: win::HWND, m: u32, w: usize, l: isize) -> isize {
    use win::*;
    match m {
        WM_TRAY => {
            let ev = (l as u32) & 0xFFFF;
            if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                open_now();
            } else if ev == NIN_BALLOONUSERCLICK {
                if WARMUP_SHOWN.swap(false, Ordering::SeqCst) {
                    WARMUP.store(true, Ordering::SeqCst);
                }
                open_now();
            } else if ev == WM_RBUTTONUP || ev == WM_CONTEXTMENU {
                let menu = CreatePopupMenu();
                let items = [(1usize, "Open AimJuster"), (2, "Correction off / on   (Ctrl+Alt+F9)"), (0, ""), (3, "Quit")];
                for (id, text) in items {
                    if id == 0 {
                        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                    } else {
                        let t = wide(text);
                        AppendMenuW(menu, MF_STRING, id, t.as_ptr());
                    }
                }
                let mut p = POINT { x: 0, y: 0 };
                GetCursorPos(&mut p);
                SetForegroundWindow(h); // so the menu closes when clicking elsewhere
                let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, 0, h, std::ptr::null());
                DestroyMenu(menu);
                match cmd {
                    1 => open_now(),
                    2 => TOGGLE.store(true, Ordering::SeqCst),
                    3 => quit_now(),
                    _ => {}
                }
            }
            0
        }
        WM_OPEN => {
            open_now();
            0
        }
        WM_QUIT_APP => {
            quit_now(); // a newer copy is replacing this one
            0
        }
        WM_CLOSE => {
            DestroyWindow(h);
            0
        }
        WM_DESTROY => {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = h;
            nid.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &mut nid);
            TRAY_HWND.store(0, Ordering::SeqCst);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

#[cfg(windows)]
fn open_now() {
    OPEN.store(true, Ordering::SeqCst);
    show_main_window();
    if let Some(c) = CTX.get() {
        c.request_repaint();
    }
}

#[cfg(windows)]
fn quit_now() {
    QUIT.store(true, Ordering::SeqCst);
    let title = win::wide(WINDOW_TITLE);
    // SAFETY: posting WM_CLOSE to our own main window.
    unsafe {
        let h = win::FindWindowW(std::ptr::null(), title.as_ptr());
        if h != 0 {
            win::PostMessageW(h, win::WM_CLOSE, 0, 0);
        }
    }
    if let Some(c) = CTX.get() {
        c.request_repaint();
    }
}

/// Show the tray icon (once per process). The context is used to wake the window.
#[cfg(windows)]
pub fn start(ctx: &egui::Context) {
    use win::*;
    let _ = CTX.set(ctx.clone());
    if running() {
        return;
    }
    let _ = std::thread::Builder::new().name("aimjuster-tray".into()).spawn(|| {
        // SAFETY: standard window-class / message-loop setup on this thread.
        unsafe {
            let inst = GetModuleHandleW(std::ptr::null());
            let class = wide("AimJusterTray");
            let wc = WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, style: 0, lpfnWndProc: Some(wndproc), cbClsExtra: 0, cbWndExtra: 0, hInstance: inst, hIcon: 0, hCursor: 0, hbrBackground: 0, lpszMenuName: std::ptr::null(), lpszClassName: class.as_ptr(), hIconSm: 0 };
            RegisterClassExW(&wc);
            let h = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE, 0, inst, std::ptr::null_mut());
            if h == 0 {
                return;
            }
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = h;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAY;
            nid.hIcon = LoadIconW(inst, 1 as *const u16); // the exe's own icon (resource 1)
            for (i, c) in "AimJuster: game mode runs in the background".encode_utf16().take(127).enumerate() {
                nid.szTip[i] = c;
            }
            if Shell_NotifyIconW(NIM_ADD, &mut nid) == 0 {
                DestroyWindow(h);
                return;
            }
            TRAY_HWND.store(h, Ordering::SeqCst);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    });
}

/// Remove the tray icon.
#[cfg(windows)]
pub fn stop() {
    let h = TRAY_HWND.load(Ordering::SeqCst);
    if h != 0 {
        // SAFETY: closing our own tray window; its WM_DESTROY removes the icon.
        unsafe { win::PostMessageW(h, win::WM_CLOSE, 0, 0) };
    }
}

/// Is another AimJuster running (its single-instance mutex exists)?
#[cfg(windows)]
pub fn instance_running() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenMutexW(access: u32, inherit: i32, name: *const u16) -> isize;
        fn CloseHandle(h: isize) -> i32;
    }
    let name = win::wide("Local\\AimJuster.SingleInstance");
    // SAFETY: opening (not creating) a named mutex and closing the handle again.
    unsafe {
        let h = OpenMutexW(0x0010_0000, 0, name.as_ptr()); // SYNCHRONIZE
        if h != 0 {
            CloseHandle(h);
            true
        } else {
            false
        }
    }
}

/// Ask the running copy to quit (through its tray, else its window) and wait up to 10 s for it.
#[cfg(windows)]
pub fn quit_running_instance() -> bool {
    use win::*;
    // SAFETY: posting our own messages to the other copy's tray / main window.
    unsafe {
        let tray = FindWindowExW(HWND_MESSAGE_PARENT, 0, wide("AimJusterTray").as_ptr(), std::ptr::null());
        if tray != 0 {
            PostMessageW(tray, WM_QUIT_APP, 0, 0);
        } else {
            let h = FindWindowW(std::ptr::null(), wide(WINDOW_TITLE).as_ptr());
            if h != 0 {
                PostMessageW(h, WM_CLOSE, 0, 0);
            }
        }
    }
    for _ in 0..100 {
        if !instance_running() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    false
}

#[cfg(not(windows))]
pub fn instance_running() -> bool {
    false
}
#[cfg(not(windows))]
pub fn quit_running_instance() -> bool {
    false
}

/// If AimJuster already runs, bring it to the front and return true (the caller then exits).
#[cfg(windows)]
pub fn activate_existing_instance() -> bool {
    use win::*;
    let name = wide("Local\\AimJuster.SingleInstance");
    // SAFETY: a named mutex; the handle stays open for the process lifetime on purpose.
    let existed = unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        h != 0 && GetLastError() == ERROR_ALREADY_EXISTS
    };
    if existed {
        // The other instance may still be starting: try for a moment.
        for _ in 0..20 {
            // Ask the running copy to open itself (its window may be cloaked in the tray, and only
            // that process can uncloak it); without a tray, just bring its window forward.
            let tray = unsafe { FindWindowExW(HWND_MESSAGE_PARENT, 0, wide("AimJusterTray").as_ptr(), std::ptr::null()) };
            if tray != 0 {
                // SAFETY: posting our own message to the other copy's tray window.
                unsafe { PostMessageW(tray, WM_OPEN, 0, 0) };
                break;
            }
            if show_main_window() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    existed
}

/// Is AimJuster running with administrator rights (needed to talk to AimJuster Driver)?
#[cfg(windows)]
pub fn elevated() -> bool {
    #[link(name = "shell32")]
    extern "system" {
        fn IsUserAnAdmin() -> i32;
    }
    // SAFETY: no arguments.
    unsafe { IsUserAnAdmin() != 0 }
}
#[cfg(not(windows))]
pub fn elevated() -> bool {
    false
}

/// Start AimJuster again with administrator rights (Windows asks first); the new copy waits for
/// this one to exit. Returns false if it couldn't be started.
#[cfg(windows)]
pub fn restart_elevated() -> bool {
    use std::os::windows::process::CommandExt;
    let Ok(exe) = std::env::current_exe() else { return false };
    let q = |s: &str| s.replace('\'', "''");
    let script = format!("Start-Process -FilePath '{}' -ArgumentList '--wait-pid','{}' -Verb RunAs", q(&exe.display().to_string()), std::process::id());
    std::process::Command::new("powershell").args(["-NoProfile", "-Command", &script]).creation_flags(0x0800_0000).status().map(|s| s.success()).unwrap_or(false)
}
#[cfg(not(windows))]
pub fn restart_elevated() -> bool {
    false
}

/// Start with Windows (hidden in the tray) on or off, for the current user only.
#[cfg(windows)]
pub fn set_autostart(on: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let mut cmd = std::process::Command::new("reg");
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        cmd.args(["add", key, "/v", "AimJuster", "/t", "REG_SZ", "/d", &format!("\"{}\" --background", exe.display()), "/f"]);
    } else {
        cmd.args(["delete", key, "/v", "AimJuster", "/f"]);
    }
    let st = cmd.creation_flags(0x0800_0000).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map_err(|e| e.to_string())?;
    if st.success() || !on {
        Ok(())
    } else {
        Err("Windows refused the start-with-Windows entry.".into())
    }
}

#[cfg(not(windows))]
pub fn start(_ctx: &egui::Context) {}
#[cfg(not(windows))]
pub fn stop() {}
#[cfg(not(windows))]
pub fn show_main_window() -> bool {
    false
}
#[cfg(not(windows))]
pub fn activate_existing_instance() -> bool {
    false
}
#[cfg(not(windows))]
pub fn set_autostart(_on: bool) -> Result<(), String> {
    Err("Only on Windows.".into())
}
