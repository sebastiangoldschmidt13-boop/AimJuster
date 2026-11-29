// SPDX-License-Identifier: MIT
//! Keyboard features on Windows: a low-level keyboard hook (WH_KEYBOARD_LL) feeding
//! `core::keys`, and SendInput for the keys it sends instead.
//!
//! - Installed only while a keyboard feature is on (no hook, no cost otherwise).
//! - Keys other programs send are left alone; AimJuster's own are marked (dwExtraInfo) so they
//!   are never processed twice.
//! - Sent as hardware scan codes, so games that read scan codes see them too.
//! - Per program in front: nothing at all in kernel anti-cheat games, last-input-wins never in
//!   CS2, macros never in games (see `core::keys::allowed_for`).

use aimjuster::core::keys::{self, AppAction, KeyConfig, KeyEngine};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;

/// Ctrl+Alt+End paused every keyboard feature (until pressed again or resumed in the window).
static PAUSED: AtomicBool = AtomicBool::new(false);
pub fn paused() -> bool {
    PAUSED.load(Ordering::SeqCst)
}
pub fn set_paused(on: bool) {
    PAUSED.store(on, Ordering::SeqCst);
}

/// Marks keys AimJuster sends ("AJKB").
pub const MARK: usize = 0x414A_4B42;

struct State {
    engine: KeyEngine,
    cfg: KeyConfig,
    /// `cfg` for the program in front (its game binds included).
    eff: KeyConfig,
    games: Vec<String>,
    fg: String,
    fg_checked: std::time::Instant,
    /// `--keyboard-check` only: treat injected test keys as physical and log what was sent.
    test: bool,
    log: Vec<(u32, bool)>,
    typed: Vec<String>,
    /// AimJuster functions run (test mode logs them instead).
    actions: Vec<AppAction>,
    /// Keys physically held (before any binding), for the emergency chord.
    physical: HashSet<u32>,
    /// The program in front fills the screen (a game not in the list, or a full-screen video).
    fullscreen: bool,
    /// Test mode: originals swallowed.
    blocked: u32,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static THREAD_ID: AtomicU32 = AtomicU32::new(0);

pub struct Keyboard {
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Keyboard {
    /// Start the hook with this configuration. `games`: .exe names game mode treats as games.
    pub fn start(cfg: KeyConfig, games: Vec<String>) -> Keyboard {
        Keyboard::start_inner(cfg, games, false)
    }

    fn start_inner(cfg: KeyConfig, games: Vec<String>, test: bool) -> Keyboard {
        if let Ok(mut s) = STATE.lock() {
            *s = Some(State { engine: KeyEngine::new(), eff: cfg.for_program(""), cfg, games: games.into_iter().map(|g| g.to_ascii_lowercase()).collect(), fg: String::new(), fg_checked: std::time::Instant::now() - std::time::Duration::from_secs(1), test, log: Vec::new(), typed: Vec::new(), actions: Vec::new(), physical: HashSet::new(), fullscreen: false, blocked: 0 });
        }
        let handle = std::thread::Builder::new().name("aimjuster-keyboard".into()).spawn(win::run).ok();
        Keyboard { handle }
    }

    /// Remove the hook; any key AimJuster was holding down is released.
    pub fn stop(mut self) {
        if let Ok(mut s) = STATE.lock() {
            if let Some(st) = s.as_mut() {
                let ups = st.engine.reset();
                win::send_keys(&ups);
            }
            *s = None;
        }
        win::quit(THREAD_ID.load(Ordering::SeqCst));
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

/// Is a mouse button (middle, back, forward) the source of a remap? Then the mouse hook is needed.
fn wants_mouse_hook() -> bool {
    STATE.lock().ok().and_then(|s| s.as_ref().map(|st| (st.cfg.remap_enabled && st.cfg.remaps.iter().any(|r| keys::is_mouse_button(r.from))) || (st.cfg.bindings_enabled && st.cfg.bindings.iter().any(|b| keys::is_mouse_button(b.key))))).unwrap_or(false)
}

/// Decide one key event (called from the hook). Returns true to swallow the original.
fn decide(vk: u32, down: bool, injected_by_other: bool) -> bool {
    let Ok(mut guard) = STATE.lock() else { return false };
    let Some(st) = guard.as_mut() else { return false };
    if injected_by_other && !st.test {
        return false; // another program's keys: not ours to change
    }
    // The emergency chord, on physical keys before anything else: no binding can take it away.
    if down {
        st.physical.insert(vk);
    } else {
        st.physical.remove(&vk);
    }
    if keys::emergency_chord(&st.physical, vk, down) {
        let now = !PAUSED.load(Ordering::SeqCst);
        PAUSED.store(now, Ordering::SeqCst);
        let ups = st.engine.reset();
        drop(guard);
        win::send_keys(&ups);
        return false;
    }
    if PAUSED.load(Ordering::SeqCst) {
        return false;
    }
    // The program in front, checked at most every 100 ms; a change releases anything held.
    if st.fg_checked.elapsed() > std::time::Duration::from_millis(100) {
        st.fg_checked = std::time::Instant::now();
        let fg = aimjuster::core::switcher::exe_name(&crate::app::live::foreground_exe());
        if fg != st.fg {
            st.eff = st.cfg.for_program(&fg);
            st.fg = fg;
            st.fullscreen = win::foreground_fullscreen();
            let ups = st.engine.reset();
            win::send_keys(&ups);
        }
    }
    // A game: in game mode's list, or anything filling the screen (macros never run there).
    let is_game = st.games.iter().any(|g| *g == st.fg) || (st.fullscreen && !st.test);
    let allowed = keys::allowed_for(&st.fg, is_game, &[]);
    let out = st.engine.on_key(&st.eff, allowed, vk, down);
    if st.test {
        st.log.extend(out.inject.iter().copied());
        if let Some(t) = &out.text {
            st.typed.push(t.clone());
        }
        if let Some(a) = &out.app {
            st.actions.push(a.clone());
        }
        if !out.pass {
            st.blocked += 1;
        }
    }
    let test = st.test;
    let inject = out.inject.clone();
    let text = out.text.clone();
    let app = out.app.clone();
    drop(guard);
    win::send_keys(&inject);
    if let Some(t) = text {
        win::send_text(&t);
    }
    if let (Some(a), false) = (app, test) {
        run_app_action(a);
    }
    !out.pass
}

/// Run an AimJuster function from a key (outside the hook's lock).
fn run_app_action(a: AppAction) {
    match a {
        AppAction::ToggleCorrection => crate::app::tray::request_toggle(),
        AppAction::NextPreset => crate::app::live::request_cycle(),
        AppAction::Preset { name } => crate::app::live::request_preset(name),
        AppAction::OpenWindow => crate::app::tray::request_open(),
    }
}

/// `--keyboard-check`: the real hook and SendInput, using F13-F24 (keys no program reacts to),
/// so nothing gets typed anywhere. Refuses while a kernel anti-cheat game runs.
pub fn keyboard_check() -> Result<String, String> {
    if let Some(g) = crate::app::trainer::running_protected_game() {
        return Err(format!("{g} is running; no keys are sent while an anti-cheat game is open."));
    }
    const F13: u32 = 0x7C;
    const F16: u32 = 0x7F;
    const F17: u32 = 0x80;
    const F18: u32 = 0x81;
    const F19: u32 = 0x82;
    const F20: u32 = 0x83;
    const F21: u32 = 0x84;
    const F22: u32 = 0x85;
    const F23: u32 = 0x86;
    const F24: u32 = 0x87;
    const MOUSE5: u32 = 0x06;
    // Game binds: one for the program in front now (must fire), one for a program that isn't
    // running (must not).
    let fg = aimjuster::core::switcher::exe_name(&crate::app::live::foreground_exe());
    let cfg = KeyConfig {
        remap_enabled: true,
        remaps: vec![
            keys::Remap { from: F24, to: F23, only: vec![] },
            keys::Remap { from: F20, to: F19, only: vec![fg.clone()] },
            keys::Remap { from: F18, to: F17, only: vec!["no-such-game.exe".into()] },
            keys::Remap { from: MOUSE5, to: F16, only: vec![] },
        ],
        socd_enabled: true,
        socd_pairs: vec![(F21, F22)],
        macros_enabled: true,
        macros: vec![keys::Macro { trigger: F13, text: String::new(), combo: vec![] }],
        ..Default::default()
    };
    let kb = Keyboard::start_inner(cfg, vec![], true);
    std::thread::sleep(std::time::Duration::from_millis(300));
    let take = || -> Vec<(u32, bool)> {
        std::thread::sleep(std::time::Duration::from_millis(150));
        STATE.lock().ok().and_then(|mut s| s.as_mut().map(|st| std::mem::take(&mut st.log))).unwrap_or_default()
    };
    let mut lines = Vec::new();
    let mut fail = None;
    // Remap: F24 acts as F23.
    win::send_test(&[(F24, true), (F24, false)]);
    let got = take();
    if got == vec![(F23, true), (F23, false)] {
        lines.push("remap: F24 pressed and released -> F23 sent down and up".to_string());
    } else {
        fail = Some(format!("remap sent {got:?}"));
    }
    // Game binds: F20 is bound only for the program in front, F18 only for one that isn't.
    if fg.is_empty() {
        lines.push("game binds: skipped (no program in front)".to_string());
    } else {
        win::send_test(&[(F20, true), (F20, false)]);
        let here = take();
        win::send_test(&[(F18, true), (F18, false)]);
        let elsewhere = take();
        if here == vec![(F19, true), (F19, false)] && elsewhere.is_empty() {
            lines.push(format!("game binds: the bind for {fg} (in front) fired, the bind for another game stayed off"));
        } else if fail.is_none() {
            fail = Some(format!("game binds sent {here:?} (in front) and {elsewhere:?} (other game)"));
        }
    }
    // Mouse button remap through the low-level mouse hook: Mouse 5 (forward) acts as F16, and the
    // click itself is swallowed.
    win::send_test_mouse_x2(true);
    win::send_test_mouse_x2(false);
    let got = take();
    if got == vec![(F16, true), (F16, false)] {
        lines.push("mouse button: Mouse 5 pressed and released -> F16 sent down and up".to_string());
    } else if fail.is_none() {
        fail = Some(format!("mouse button remap sent {got:?}"));
    }
    // Last-input-wins: hold F21, press F22, release F22, release F21.
    win::send_test(&[(F21, true)]);
    let a = take();
    win::send_test(&[(F22, true)]);
    let b = take();
    win::send_test(&[(F22, false)]);
    let c = take();
    win::send_test(&[(F21, false)]);
    let d = take();
    if a.is_empty() && b == vec![(F21, false), (F22, true)] && c == vec![(F22, false), (F21, true)] && d.is_empty() {
        lines.push("last input wins: holding F21 then pressing F22 released F21; letting go of F22 gave F21 back".to_string());
    } else if fail.is_none() {
        fail = Some(format!("last-input-wins sent {a:?} {b:?} {c:?} {d:?}"));
    }
    // Macro trigger is swallowed and its text queued (empty text: nothing is typed).
    win::send_test(&[(F13, true), (F13, false)]);
    let _ = take();
    let typed = STATE.lock().ok().and_then(|s| s.as_ref().map(|st| st.typed.len())).unwrap_or(0);
    if typed == 1 {
        lines.push("macro: trigger key swallowed and its text sent".to_string());
    } else if fail.is_none() {
        fail = Some(format!("macro fired {typed} times"));
    }
    kb.stop();
    // Layout bindings through the real hook: a disabled key, a shortcut, an AimJuster function.
    const F14: u32 = 0x7D;
    const F15: u32 = 0x7E;
    let bind = |key: u32, action: keys::Action| keys::Binding { key, action, only: vec![] };
    let cfg2 = KeyConfig { bindings: vec![bind(F14, keys::Action::Disable), bind(F15, keys::Action::Shortcut { keys: vec![F22, F23] }), bind(F13, keys::Action::App { action: AppAction::NextPreset })], ..Default::default() };
    let kb2 = Keyboard::start_inner(cfg2, vec![], true);
    std::thread::sleep(std::time::Duration::from_millis(300));
    let blocked = || STATE.lock().ok().and_then(|s| s.as_ref().map(|st| st.blocked)).unwrap_or(0);
    let b0 = blocked();
    win::send_test(&[(F14, true), (F14, false)]);
    let got = take();
    if got.is_empty() && blocked() == b0 + 2 {
        lines.push("disabled key: F14 swallowed, nothing sent".to_string());
    } else if fail.is_none() {
        fail = Some(format!("disabled key sent {got:?}, swallowed {}", blocked() - b0));
    }
    win::send_test(&[(F15, true), (F15, false)]);
    let got = take();
    if got == vec![(F22, true), (F23, true), (F23, false), (F22, false)] {
        lines.push("shortcut: F15 pressed F22 + F23 down in order and up in reverse".to_string());
    } else if fail.is_none() {
        fail = Some(format!("shortcut sent {got:?}"));
    }
    win::send_test(&[(F13, true), (F13, true), (F13, false)]);
    let _ = take();
    let acts = STATE.lock().ok().and_then(|s| s.as_ref().map(|st| st.actions.clone())).unwrap_or_default();
    if acts == vec![AppAction::NextPreset] {
        lines.push("AimJuster function: F13 ran \"next preset\" once (auto-repeat ignored)".to_string());
    } else if fail.is_none() {
        fail = Some(format!("function key ran {acts:?}"));
    }
    kb2.stop();
    lines.push("hook removed, nothing left held down".to_string());
    match fail {
        Some(f) => Err(f),
        None => Ok(lines.join("\n")),
    }
}

#[cfg(windows)]
mod win {
    #![allow(non_snake_case)]
    use super::{decide, MARK, THREAD_ID};
    use std::sync::atomic::Ordering;

    const WH_KEYBOARD_LL: i32 = 13;
    const WH_MOUSE_LL: i32 = 14;
    const WM_MBUTTONDOWN: usize = 0x0207;
    const WM_MBUTTONUP: usize = 0x0208;
    const WM_XBUTTONDOWN: usize = 0x020B;
    const WM_XBUTTONUP: usize = 0x020C;
    const LLMHF_INJECTED: u32 = 0x1;

    #[repr(C)]
    struct MSLLHOOKSTRUCT {
        pt: [i32; 2],
        mouseData: u32,
        flags: u32,
        time: u32,
        dwExtraInfo: usize,
    }
    const HC_ACTION: i32 = 0;
    const WM_KEYDOWN: usize = 0x0100;
    const WM_SYSKEYDOWN: usize = 0x0104;
    const LLKHF_INJECTED: u32 = 0x10;
    const INPUT_KEYBOARD: u32 = 1;
    const KEYEVENTF_EXTENDEDKEY: u32 = 0x1;
    const KEYEVENTF_KEYUP: u32 = 0x2;
    const KEYEVENTF_UNICODE: u32 = 0x4;
    const KEYEVENTF_SCANCODE: u32 = 0x8;
    const WM_QUIT: u32 = 0x0012;

    #[repr(C)]
    struct KBDLLHOOKSTRUCT {
        vkCode: u32,
        scanCode: u32,
        flags: u32,
        time: u32,
        dwExtraInfo: usize,
    }
    #[repr(C)]
    struct KeybdInput {
        vk: u16,
        scan: u16,
        flags: u32,
        time: u32,
        extra: usize,
    }
    #[repr(C)]
    struct Input {
        kind: u32,
        ki: KeybdInput,
        pad: [u8; 8],
    }

    #[link(name = "user32")]
    extern "system" {
        fn SetWindowsHookExW(id: i32, proc_: unsafe extern "system" fn(i32, usize, isize) -> isize, inst: isize, thread: u32) -> isize;
        fn UnhookWindowsHookEx(h: isize) -> i32;
        fn CallNextHookEx(h: isize, code: i32, w: usize, l: isize) -> isize;
        fn SendInput(n: u32, inputs: *const core::ffi::c_void, size: i32) -> u32;
        fn MapVirtualKeyW(code: u32, map: u32) -> u32;
        fn PostThreadMessageW(thread: u32, msg: u32, w: usize, l: isize) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThreadId() -> u32;
    }

    unsafe extern "system" fn hook(code: i32, w: usize, l: isize) -> isize {
        if code == HC_ACTION {
            let k = &*(l as *const KBDLLHOOKSTRUCT);
            if k.dwExtraInfo != MARK {
                let down = w == WM_KEYDOWN || w == WM_SYSKEYDOWN;
                if decide(k.vkCode, down, k.flags & LLKHF_INJECTED != 0) {
                    return 1;
                }
            }
        }
        CallNextHookEx(0, code, w, l)
    }

    unsafe extern "system" fn mouse_hook(code: i32, w: usize, l: isize) -> isize {
        if code == HC_ACTION && matches!(w, WM_MBUTTONDOWN | WM_MBUTTONUP | WM_XBUTTONDOWN | WM_XBUTTONUP) {
            let m = &*(l as *const MSLLHOOKSTRUCT);
            if m.dwExtraInfo != MARK {
                let vk = match w {
                    WM_MBUTTONDOWN | WM_MBUTTONUP => 0x04,
                    _ => if (m.mouseData >> 16) == 2 { 0x06 } else { 0x05 },
                };
                let down = w == WM_MBUTTONDOWN || w == WM_XBUTTONDOWN;
                if decide(vk, down, m.flags & LLMHF_INJECTED != 0) {
                    return 1;
                }
            }
        }
        CallNextHookEx(0, code, w, l)
    }

    pub fn run() {
        // SAFETY: standard low-level hook on this thread with its own message loop.
        unsafe {
            THREAD_ID.store(GetCurrentThreadId(), Ordering::SeqCst);
            let inst = crate::app::rawinput::ffi::GetModuleHandleW(std::ptr::null());
            let h = SetWindowsHookExW(WH_KEYBOARD_LL, hook, inst, 0);
            // The mouse hook only when a mouse button is remapped (mouse movement passes straight on).
            let m = if super::wants_mouse_hook() { SetWindowsHookExW(WH_MOUSE_LL, mouse_hook, inst, 0) } else { 0 };
            let mut msg: crate::app::rawinput::ffi::MSG = std::mem::zeroed();
            while crate::app::rawinput::ffi::GetMessageW(&mut msg, 0, 0, 0) > 0 {}
            if h != 0 {
                UnhookWindowsHookEx(h);
            }
            if m != 0 {
                UnhookWindowsHookEx(m);
            }
            THREAD_ID.store(0, Ordering::SeqCst);
        }
    }

    pub fn quit(thread: u32) {
        if thread != 0 {
            // SAFETY: ends our own hook thread's message loop.
            unsafe { PostThreadMessageW(thread, WM_QUIT, 0, 0) };
        }
    }

    fn key_input(vk: u32, down: bool, extra: usize) -> Input {
        // SAFETY: pure lookup.
        let sc = unsafe { MapVirtualKeyW(vk, 0) } as u16; // MAPVK_VK_TO_VSC
        let extended = matches!(vk, 0x21..=0x28 | 0x2D | 0x2E | 0x5B | 0x5C | 0xA3 | 0xA5 | 0x6F | 0x90);
        let mut flags = if sc != 0 { KEYEVENTF_SCANCODE } else { 0 };
        if extended {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if !down {
            flags |= KEYEVENTF_KEYUP;
        }
        Input { kind: INPUT_KEYBOARD, ki: KeybdInput { vk: if sc != 0 { 0 } else { vk as u16 }, scan: sc, flags, time: 0, extra }, pad: [0; 8] }
    }

    fn send(v: &[Input]) {
        if !v.is_empty() {
            // SAFETY: valid INPUT array of the real struct size.
            unsafe { SendInput(v.len() as u32, v.as_ptr() as *const core::ffi::c_void, std::mem::size_of::<Input>() as i32) };
        }
    }

    pub fn send_keys(keys: &[(u32, bool)]) {
        let v: Vec<Input> = keys.iter().map(|&(vk, d)| key_input(vk, d, MARK)).collect();
        send(&v);
    }

    /// Test keys that look like a physical keyboard to the check (not marked).
    pub fn send_test(keys: &[(u32, bool)]) {
        let v: Vec<Input> = keys.iter().map(|&(vk, d)| Input { kind: INPUT_KEYBOARD, ki: KeybdInput { vk: vk as u16, scan: 0, flags: if d { 0 } else { KEYEVENTF_KEYUP }, time: 0, extra: 0 }, pad: [0; 8] }).collect();
        send(&v);
    }

    #[repr(C)]
    struct MouseInput {
        dx: i32,
        dy: i32,
        data: u32,
        flags: u32,
        time: u32,
        extra: usize,
    }
    #[repr(C)]
    struct InputMouse {
        kind: u32,
        mi: MouseInput,
    }

    /// Does the window in front fill its whole monitor (a game in full screen or borderless, a
    /// full-screen video)? The desktop and taskbar don't count.
    pub fn foreground_fullscreen() -> bool {
        #[repr(C)]
        #[derive(Default)]
        struct Rect {
            l: i32,
            t: i32,
            r: i32,
            b: i32,
        }
        #[repr(C)]
        #[derive(Default)]
        struct MonitorInfo {
            cb: u32,
            monitor: Rect,
            work: Rect,
            flags: u32,
        }
        #[link(name = "user32")]
        extern "system" {
            fn GetForegroundWindow() -> isize;
            fn GetShellWindow() -> isize;
            fn GetWindowRect(h: isize, r: *mut Rect) -> i32;
            fn MonitorFromWindow(h: isize, flags: u32) -> isize;
            fn GetMonitorInfoW(m: isize, info: *mut MonitorInfo) -> i32;
            fn GetClassNameW(h: isize, name: *mut u16, len: i32) -> i32;
        }
        // SAFETY: plain Win32 queries with our own out-buffers and their sizes.
        unsafe {
            let h = GetForegroundWindow();
            if h == 0 || h == GetShellWindow() {
                return false;
            }
            let mut cls = [0u16; 64];
            let n = GetClassNameW(h, cls.as_mut_ptr(), cls.len() as i32).max(0) as usize;
            let class = String::from_utf16_lossy(&cls[..n]);
            if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                return false;
            }
            let mut r = Rect::default();
            if GetWindowRect(h, &mut r) == 0 {
                return false;
            }
            let mut mi = MonitorInfo { cb: std::mem::size_of::<MonitorInfo>() as u32, ..Default::default() };
            if GetMonitorInfoW(MonitorFromWindow(h, 2), &mut mi) == 0 {
                return false;
            }
            r.l <= mi.monitor.l && r.t <= mi.monitor.t && r.r >= mi.monitor.r && r.b >= mi.monitor.b
        }
    }

    /// A Mouse 5 (forward) press or release that looks physical to the check (not marked).
    pub fn send_test_mouse_x2(down: bool) {
        const INPUT_MOUSE: u32 = 0;
        const MOUSEEVENTF_XDOWN: u32 = 0x0080;
        const MOUSEEVENTF_XUP: u32 = 0x0100;
        const XBUTTON2: u32 = 2;
        let i = InputMouse { kind: INPUT_MOUSE, mi: MouseInput { dx: 0, dy: 0, data: XBUTTON2, flags: if down { MOUSEEVENTF_XDOWN } else { MOUSEEVENTF_XUP }, time: 0, extra: 0 } };
        debug_assert_eq!(std::mem::size_of::<InputMouse>(), std::mem::size_of::<Input>());
        // SAFETY: one INPUT of the real struct size.
        unsafe { SendInput(1, &i as *const InputMouse as *const core::ffi::c_void, std::mem::size_of::<InputMouse>() as i32) };
    }

    pub fn send_text(text: &str) {
        let mut v = Vec::new();
        for u in text.encode_utf16() {
            for up in [false, true] {
                v.push(Input { kind: INPUT_KEYBOARD, ki: KeybdInput { vk: 0, scan: u, flags: KEYEVENTF_UNICODE | if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, extra: MARK }, pad: [0; 8] });
            }
        }
        send(&v);
    }
}

#[cfg(not(windows))]
mod win {
    pub fn run() {}
    pub fn send_test_mouse_x2(_down: bool) {}
    pub fn foreground_fullscreen() -> bool {
        false
    }
    pub fn quit(_t: u32) {}
    pub fn send_keys(_k: &[(u32, bool)]) {}
    pub fn send_test(_k: &[(u32, bool)]) {}
    pub fn send_text(_t: &str) {}
}
