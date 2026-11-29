// SPDX-License-Identifier: MIT
//! Live keyboard reading for the Key layout page: Raw Input for keyboards (usage page 1, usage 6)
//! on a message-only window in its own thread, only while the page is open. It sees every key,
//! even while another window has focus, without changing anything (no hook, no swallowing).
//! Left / right Shift, Ctrl and Alt are told apart like the layout draws them.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyEvent {
    pub vk: u32,
    pub down: bool,
    /// Seconds on the performance-counter clock.
    pub t: f64,
    /// From a real keyboard (software-sent keys have no device).
    pub physical: bool,
}

/// Generic Shift / Ctrl / Alt to the left / right key the layout shows.
pub fn side_vk(vk: u32, make: u16, e0: bool) -> u32 {
    match vk {
        0x10 => {
            if make == 0x36 {
                0xA1
            } else {
                0xA0
            }
        }
        0x11 => {
            if e0 {
                0xA3
            } else {
                0xA2
            }
        }
        0x12 => {
            if e0 {
                0xA5
            } else {
                0xA4
            }
        }
        v => v,
    }
}

type Shared = Arc<Mutex<Vec<KeyEvent>>>;

#[cfg(windows)]
mod win {
    use super::{side_vk, KeyEvent, Shared};
    use crate::app::rawinput::ffi::*;

    thread_local! {
        static SINK: std::cell::RefCell<Option<Shared>> = const { std::cell::RefCell::new(None) };
    }
    /// Where this thread's window procedure puts events (set on the reader's own thread).
    pub fn set_sink(q: Shared) {
        SINK.with(|s| *s.borrow_mut() = Some(q));
    }
    const RIM_TYPEKEYBOARD: u32 = 1;
    const RI_KEY_BREAK: u16 = 1;
    const RI_KEY_E0: u16 = 2;

    pub unsafe extern "system" fn proc_(h: HWND, m: u32, w: usize, l: isize) -> isize {
        if m == WM_INPUT {
            let mut buf = [0u8; 64];
            let mut size = buf.len() as u32;
            if GetRawInputData(l, RID_INPUT, buf.as_mut_ptr() as *mut _, &mut size, HEADER_SIZE) != u32::MAX && size >= 40 {
                let kind = u32::from_ne_bytes(buf[0..4].try_into().unwrap());
                let dev = isize::from_ne_bytes(buf[8..16].try_into().unwrap());
                if kind == RIM_TYPEKEYBOARD {
                    let make = u16::from_ne_bytes(buf[24..26].try_into().unwrap());
                    let flags = u16::from_ne_bytes(buf[26..28].try_into().unwrap());
                    let vkey = u16::from_ne_bytes(buf[30..32].try_into().unwrap()) as u32;
                    if vkey != 0 && vkey != 0xFF {
                        let ev = KeyEvent { vk: side_vk(vkey, make, flags & RI_KEY_E0 != 0), down: flags & RI_KEY_BREAK == 0, t: crate::app::rawinput::now(), physical: dev != 0 };
                        SINK.with(|s| {
                            if let Some(q) = s.borrow().as_ref() {
                                if let Ok(mut v) = q.lock() {
                                    if v.len() < 4096 {
                                        v.push(ev);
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
}

/// Reads keyboards while it lives.
pub struct KeyMonitor {
    events: Shared,
    hwnd: Arc<AtomicIsize>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl KeyMonitor {
    pub fn start() -> KeyMonitor {
        let events: Shared = Arc::new(Mutex::new(Vec::new()));
        let hwnd = Arc::new(AtomicIsize::new(0));
        #[cfg(windows)]
        let thread = {
            let (e2, h2) = (events.clone(), hwnd.clone());
            std::thread::Builder::new()
                .name("aimjuster-keys-live".into())
                .spawn(move || {
                    use crate::app::rawinput::ffi::*;
                    // SAFETY: a message-only window owned by this thread, receiving keyboard raw
                    // input in the background; unregistered before the thread ends.
                    unsafe {
                        let class: Vec<u16> = "AimJusterKeysLive".encode_utf16().chain([0]).collect();
                        let inst = GetModuleHandleW(std::ptr::null());
                        let wc = WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, style: 0, lpfnWndProc: Some(win::proc_), cbClsExtra: 0, cbWndExtra: 0, hInstance: inst, hIcon: 0, hCursor: 0, hbrBackground: 0, lpszMenuName: std::ptr::null(), lpszClassName: class.as_ptr(), hIconSm: 0 };
                        RegisterClassExW(&wc);
                        let h = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE, 0, inst, std::ptr::null_mut());
                        if h == 0 {
                            return;
                        }
                        win::set_sink(e2);
                        let dev = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_INPUTSINK, hwndTarget: h };
                        RegisterRawInputDevices(&dev, 1, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
                        h2.store(h, Ordering::SeqCst);
                        let mut msg: MSG = std::mem::zeroed();
                        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                            TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }
                        let off = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_REMOVE, hwndTarget: 0 };
                        RegisterRawInputDevices(&off, 1, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
                    }
                })
                .ok()
        };
        #[cfg(not(windows))]
        let thread = None;
        KeyMonitor { events, hwnd, thread }
    }

    /// Key events since the last call.
    pub fn drain(&self) -> Vec<KeyEvent> {
        self.events.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default()
    }
}

#[cfg(windows)]
impl Drop for KeyMonitor {
    fn drop(&mut self) {
        let h = self.hwnd.load(Ordering::SeqCst);
        if h != 0 {
            // SAFETY: closing our own message-only window ends its thread's loop.
            unsafe { crate::app::rawinput::ffi::PostMessageW(h, crate::app::rawinput::ffi::WM_CLOSE, 0, 0) };
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(not(windows))]
impl Drop for KeyMonitor {
    fn drop(&mut self) {
        let _ = &self.hwnd;
        let _ = self.thread.take();
    }
}

/// Live state for the layout page built from key and mouse-button events: what is held, when it
/// last changed (for the glow), how often each key was pressed (heatmap) and switch chatter (a
/// press that follows a release within a few milliseconds: a worn switch).
#[derive(Debug, Default, Clone)]
pub struct LiveKeys {
    pub held: std::collections::HashMap<u32, f64>,
    pub released: std::collections::HashMap<u32, f64>,
    pub presses: std::collections::HashMap<u32, u32>,
    pub chatter: std::collections::HashMap<u32, u32>,
    pub last_down: Option<(u32, f64)>,
}

/// A press this soon after the same key's release is a bounce, not a finger.
pub const CHATTER_MS: f64 = 25.0;

impl LiveKeys {
    pub fn feed(&mut self, vk: u32, down: bool, t: f64, physical: bool) {
        if down {
            if self.held.contains_key(&vk) {
                return; // auto-repeat
            }
            if physical {
                if let Some(&up) = self.released.get(&vk) {
                    if (t - up) * 1000.0 < CHATTER_MS {
                        *self.chatter.entry(vk).or_insert(0) += 1;
                    }
                }
                *self.presses.entry(vk).or_insert(0) += 1;
            }
            self.held.insert(vk, t);
            self.last_down = Some((vk, t));
        } else {
            self.held.remove(&vk);
            self.released.insert(vk, t);
        }
    }

    /// 1 while held, fading to 0 over 0.45 s after release.
    pub fn glow(&self, vk: u32, now: f64) -> f32 {
        if self.held.contains_key(&vk) {
            return 1.0;
        }
        match self.released.get(&vk) {
            Some(&t) => (1.0 - (now - t) / 0.45).clamp(0.0, 1.0) as f32,
            None => 0.0,
        }
    }

    /// Share of the most-pressed key (0..1) for the heatmap.
    pub fn heat(&self, vk: u32) -> f32 {
        let max = self.presses.values().copied().max().unwrap_or(0);
        if max == 0 {
            0.0
        } else {
            *self.presses.get(&vk).unwrap_or(&0) as f32 / max as f32
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_keys_glow_heat_and_chatter() {
        let mut k = LiveKeys::default();
        k.feed(0x57, true, 1.000, true);
        k.feed(0x57, true, 1.030, true); // auto-repeat: not a new press
        assert_eq!(k.glow(0x57, 1.1), 1.0);
        k.feed(0x57, false, 1.200, true);
        assert!(k.glow(0x57, 1.2) > 0.99 && k.glow(0x57, 1.5) < 0.4 && k.glow(0x57, 2.0) == 0.0);
        // A press 10 ms after release: the switch bounced.
        k.feed(0x57, true, 1.210, true);
        k.feed(0x57, false, 1.300, true);
        // A normal second press of another key.
        k.feed(0x41, true, 2.0, true);
        k.feed(0x41, false, 2.1, true);
        k.feed(0x41, true, 2.4, true);
        assert_eq!(k.presses[&0x57], 2);
        assert_eq!(k.chatter.get(&0x57), Some(&1));
        assert_eq!(k.chatter.get(&0x41), None);
        assert_eq!(k.heat(0x57), 1.0);
        // Software-sent keys light up but don't count.
        k.feed(0x44, true, 3.0, false);
        assert!(k.presses.get(&0x44).is_none() && k.glow(0x44, 3.0) == 1.0);
        assert_eq!(side_vk(0x10, 0x36, false), 0xA1);
        assert_eq!(side_vk(0x11, 0x1D, true), 0xA3);
    }
}
