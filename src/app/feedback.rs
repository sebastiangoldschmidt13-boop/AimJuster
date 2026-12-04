// SPDX-License-Identifier: MIT
//! Feel: short synthesised sounds (no sound files, nothing downloaded), controller rumble, and
//! using the whole app with a controller. Everything here can be switched off in Settings.
//!
//! Sounds are made once in memory as tiny WAVs and played by Windows' own `PlaySound` (async, so
//! nothing waits). Linux and macOS stay silent for now. A newer sound cuts the one before; the
//! sounds are short enough that this reads as crisp, not choppy.
//!
//! The reward design is plain and honest: instant feedback on every hit, a pitch that climbs while
//! your streak of first-click hits grows, a chime for stars and new bests, and a clear "how far to
//! the next star". No fake scarcity, no guilt for missed days, nothing that pushes spending.

use aimjuster::core::store::{FeedbackPrefs, HitSound};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sfx {
    /// A target hit; `combo` raises the pitch a semitone per step (capped).
    Hit { combo: u8 },
    Miss,
    /// A round finished.
    Done,
    /// Stars earned (1-3): an arpeggio, longer for more stars.
    Stars(u8),
    /// A new personal best or a level unlocked.
    Best,
    /// A soft tick for page changes and toggles.
    Tick,
    /// A new level: a rising chord with a shimmer on top.
    LevelUp,
    /// Up a ranked division: a bold fanfare.
    Promote,
    /// Down a ranked division: two soft falling notes (never harsh).
    Demote,
    /// A badge or a finished quest: a bright two-note chime.
    Unlock,
}

const RATE: u32 = 44_100;

fn wav(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut v = Vec::with_capacity(44 + data_len as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes()); // PCM
    v.extend_from_slice(&1u16.to_le_bytes()); // mono
    v.extend_from_slice(&RATE.to_le_bytes());
    v.extend_from_slice(&(RATE * 2).to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        v.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32000.0) as i16).to_le_bytes());
    }
    v
}

/// A plucked tone: sine plus a little second harmonic, quick attack, exponential decay, and a
/// small downward pitch bend at the start (reads as a "pop").
fn tone(out: &mut Vec<f32>, start: f32, freq: f32, len: f32, decay: f32, gain: f32, bend: f32) {
    let n0 = (start * RATE as f32) as usize;
    let n = (len * RATE as f32) as usize;
    if out.len() < n0 + n {
        out.resize(n0 + n, 0.0);
    }
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let f = freq * (1.0 + bend * (-t * 60.0).exp());
        phase += f / RATE as f32 * std::f32::consts::TAU;
        let attack = (t / 0.002).min(1.0);
        let env = attack * (-t / decay).exp();
        out[n0 + i] += gain * env * (phase.sin() + 0.25 * (2.0 * phase).sin());
    }
}

/// A short burst of filtered noise (a click).
fn click(out: &mut Vec<f32>, len: f32, gain: f32, seed: u32) {
    let n = (len * RATE as f32) as usize;
    if out.len() < n {
        out.resize(n, 0.0);
    }
    let mut x = seed.max(1);
    let mut lp = 0.0f32;
    for (i, o) in out.iter_mut().take(n).enumerate() {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        let white = (x as f32 / u32::MAX as f32) * 2.0 - 1.0;
        lp += (white - lp) * 0.35;
        let t = i as f32 / RATE as f32;
        *o += gain * lp * (-t / (len * 0.3)).exp();
    }
}

fn synth(sfx: Sfx, style: HitSound) -> Vec<f32> {
    let mut v = Vec::new();
    let semi = |k: f32| 2f32.powf(k / 12.0);
    match sfx {
        Sfx::Hit { combo } => {
            let k = semi(combo.min(12) as f32);
            match style {
                HitSound::Pop => {
                    tone(&mut v, 0.0, 740.0 * k, 0.12, 0.035, 0.55, 0.35);
                    click(&mut v, 0.006, 0.25, 7);
                }
                HitSound::Click => {
                    click(&mut v, 0.03, 0.7, 11);
                    tone(&mut v, 0.0, 1800.0 * k, 0.04, 0.008, 0.25, 0.0);
                }
                HitSound::Chime => {
                    tone(&mut v, 0.0, 1046.5 * k, 0.25, 0.08, 0.4, 0.0);
                    tone(&mut v, 0.0, 1568.0 * k, 0.25, 0.06, 0.2, 0.0);
                }
                HitSound::Tick => {
                    tone(&mut v, 0.0, 3200.0 * k, 0.018, 0.004, 0.35, 0.0);
                    click(&mut v, 0.004, 0.2, 3);
                }
                HitSound::Thud => {
                    tone(&mut v, 0.0, 140.0 * k, 0.14, 0.05, 0.7, -0.45);
                    click(&mut v, 0.012, 0.45, 5);
                }
                HitSound::Ding => {
                    tone(&mut v, 0.0, 1318.5 * k, 0.45, 0.16, 0.38, 0.0);
                    tone(&mut v, 0.0, 2637.0 * k, 0.3, 0.07, 0.12, 0.0);
                }
                HitSound::Laser => {
                    tone(&mut v, 0.0, 1500.0 * k, 0.11, 0.05, 0.45, -0.7);
                }
            }
        }
        Sfx::Miss => tone(&mut v, 0.0, 180.0, 0.12, 0.04, 0.35, -0.2),
        Sfx::Done => {
            tone(&mut v, 0.0, 659.3, 0.2, 0.07, 0.4, 0.0);
            tone(&mut v, 0.09, 987.8, 0.3, 0.1, 0.4, 0.0);
        }
        Sfx::Stars(n) => {
            let notes = [1046.5, 1318.5, 1568.0, 2093.0];
            for (i, f) in notes.iter().take(n.clamp(1, 3) as usize + 1).enumerate() {
                tone(&mut v, i as f32 * 0.085, *f, 0.35, 0.12, 0.35, 0.0);
            }
        }
        Sfx::Best => {
            for (i, f) in [784.0, 987.8, 1174.7, 1568.0, 1975.5].iter().enumerate() {
                tone(&mut v, i as f32 * 0.06, *f, 0.4, 0.14, 0.3, 0.0);
            }
        }
        Sfx::Tick => tone(&mut v, 0.0, 2200.0, 0.02, 0.004, 0.18, 0.0),
        Sfx::LevelUp => {
            for (i, f) in [523.3, 659.3, 784.0, 1046.5].iter().enumerate() {
                tone(&mut v, i as f32 * 0.07, *f, 0.6, 0.22, 0.3, 0.0);
            }
            for (i, f) in [2093.0, 2637.0, 3136.0].iter().enumerate() {
                tone(&mut v, 0.3 + i as f32 * 0.05, *f, 0.35, 0.09, 0.12, 0.0);
            }
        }
        Sfx::Promote => {
            tone(&mut v, 0.0, 392.0, 0.25, 0.1, 0.35, 0.0);
            tone(&mut v, 0.12, 523.3, 0.25, 0.1, 0.35, 0.0);
            for f in [659.3, 784.0, 1046.5] {
                tone(&mut v, 0.26, f, 0.9, 0.35, 0.28, 0.0);
            }
            click(&mut v, 0.01, 0.2, 9);
        }
        Sfx::Demote => {
            tone(&mut v, 0.0, 493.9, 0.3, 0.12, 0.3, 0.0);
            tone(&mut v, 0.16, 392.0, 0.45, 0.18, 0.28, 0.0);
        }
        Sfx::Unlock => {
            tone(&mut v, 0.0, 1318.5, 0.3, 0.1, 0.32, 0.0);
            tone(&mut v, 0.07, 1975.5, 0.4, 0.14, 0.28, 0.0);
        }
    }
    // Normalise peaks so nothing clips at full volume.
    let peak = v.iter().fold(0.0f32, |a, s| a.max(s.abs()));
    if peak > 0.95 {
        for s in &mut v {
            *s *= 0.95 / peak;
        }
    }
    v
}

#[cfg(windows)]
#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(sound: *const u8, module: isize, flags: u32) -> i32;
}

/// Play a sound if sounds are on (volume in 10 steps; each made once and kept).
pub fn play(prefs: &FeedbackPrefs, sfx: Sfx) {
    let ui = matches!(sfx, Sfx::Tick);
    if (ui && !prefs.ui_sounds) || (!ui && !prefs.sounds) || prefs.volume <= 0.0 {
        return;
    }
    let sfx = match sfx {
        Sfx::Hit { .. } if !prefs.combo_pitch => Sfx::Hit { combo: 0 },
        s => s,
    };
    let level = match sfx {
        Sfx::Hit { .. } => prefs.levels.hit,
        Sfx::Miss => prefs.levels.miss,
        Sfx::Done => prefs.levels.done,
        Sfx::Stars(_) => prefs.levels.stars,
        Sfx::Best | Sfx::LevelUp | Sfx::Promote | Sfx::Demote | Sfx::Unlock => prefs.levels.best,
        Sfx::Tick => prefs.levels.ui,
    };
    let vol = (prefs.volume.clamp(0.0, 1.0) * level.clamp(0.0, 1.0) * 10.0).round() as u8;
    if vol == 0 {
        return;
    }
    static CACHE: OnceLock<Mutex<HashMap<(Sfx, HitSound, u8), &'static [u8]>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let Ok(mut c) = cache.lock() else { return };
    let bytes: &'static [u8] = *c.entry((sfx, prefs.hit_sound, vol)).or_insert_with(|| {
        let g = vol as f32 / 10.0;
        let s: Vec<f32> = synth(sfx, prefs.hit_sound).into_iter().map(|x| x * g * g).collect();
        // Kept for the life of the app: Windows reads it while the sound plays.
        Box::leak(wav(&s).into_boxed_slice())
    });
    drop(c);
    #[cfg(windows)]
    {
        const SND_ASYNC: u32 = 0x0001;
        const SND_NODEFAULT: u32 = 0x0002;
        const SND_MEMORY: u32 = 0x0004;
        // SAFETY: `bytes` is a complete WAV image that lives for the rest of the program.
        unsafe {
            PlaySoundW(bytes.as_ptr(), 0, SND_ASYNC | SND_NODEFAULT | SND_MEMORY);
        }
    }
    #[cfg(not(windows))]
    let _ = bytes;
}

// ------------------------------------------------------------------ controller

/// Rumble every connected XInput controller for `ms` milliseconds (strength 0-1, scaled by the
/// setting). Stopped from a short-lived thread, so nothing waits.
pub fn rumble(prefs: &FeedbackPrefs, strength: f32, ms: u64) {
    if !prefs.rumble {
        return;
    }
    #[cfg(windows)]
    {
        let Some(api) = super::pad::xinput::api() else { return };
        let k = (strength * prefs.rumble_strength).clamp(0.0, 1.0);
        let level = (k * 65535.0) as u16;
        let set = api.set;
        let get = api.get;
        std::thread::spawn(move || {
            let mut on = vec![];
            for i in 0..4u32 {
                let mut st = super::pad::xinput::State::default();
                // SAFETY: documented XInput calls with valid pointers.
                if unsafe { get(i, &mut st) } == 0 {
                    let mut v = super::pad::xinput::Vibration { left: level, right: level / 2 };
                    unsafe { set(i, &mut v) };
                    on.push(i);
                }
            }
            if on.is_empty() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(ms.min(1000)));
            for i in on {
                let mut v = super::pad::xinput::Vibration { left: 0, right: 0 };
                // SAFETY: as above.
                unsafe { set(i, &mut v) };
            }
        });
    }
    #[cfg(not(windows))]
    let _ = (strength, ms);
}

/// What the controller did this frame, for the app to act on.
#[derive(Default)]
pub struct PadActions {
    pub prev_page: bool,
    pub next_page: bool,
    pub toggle_sidebar: bool,
    pub open_settings: bool,
}

/// Using the app with a controller: the left stick moves a pointer, A clicks, the right stick
/// scrolls, the D-pad moves keyboard focus (A then presses the focused button), B is Esc, LB / RB
/// change page, Y slides the sidebar, Start opens Settings. Reads XInput once a frame, and only every 2 s while no
/// controller is connected.
#[derive(Default)]
pub struct PadNav {
    slot: Option<u32>,
    last_scan: f64,
    last_buttons: u16,
    pub pointer: Option<egui::Pos2>,
    /// Last time the stick moved the pointer (the ring shows for a while after).
    pub pointer_used: f64,
    /// The last thing used was the D-pad (A presses the focused widget, not the pointer).
    focus_mode: bool,
    a_down: bool,
}

impl PadNav {
    pub fn active(&self) -> bool {
        self.slot.is_some()
    }

    /// Add this frame's controller input to egui's input. Returns app-level actions.
    pub fn feed(&mut self, raw: &mut egui::RawInput, now: f64, speed: f32) -> PadActions {
        let mut out = PadActions::default();
        #[cfg(windows)]
        {
            let Some(api) = super::pad::xinput::api() else { return out };
            let mut st = super::pad::xinput::State::default();
            let found = match self.slot {
                // SAFETY: documented XInput call with a valid pointer.
                Some(i) if unsafe { (api.get)(i, &mut st) } == 0 => true,
                _ => {
                    self.slot = None;
                    if now - self.last_scan < 2.0 {
                        return out;
                    }
                    self.last_scan = now;
                    // SAFETY: as above.
                    let hit = (0..4u32).find(|i| unsafe { (api.get)(*i, &mut st) } == 0);
                    self.slot = hit;
                    hit.is_some()
                }
            };
            if !found {
                return out;
            }
            let g = st.Gamepad;
            let b = g.wButtons;
            let pressed = |mask: u16| b & mask != 0 && self.last_buttons & mask == 0;
            let released = |mask: u16| b & mask == 0 && self.last_buttons & mask != 0;
            const UP: u16 = 0x0001;
            const DOWN: u16 = 0x0002;
            const LEFT: u16 = 0x0004;
            const RIGHT: u16 = 0x0008;
            const START: u16 = 0x0010;
            const LB: u16 = 0x0100;
            const RB: u16 = 0x0200;
            const A: u16 = 0x1000;
            const B: u16 = 0x2000;
            const Y: u16 = 0x8000;
            let screen = raw.screen_rect.unwrap_or(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0)));
            let key = |raw: &mut egui::RawInput, k: egui::Key, shift: bool| {
                let modifiers = egui::Modifiers { shift, ..Default::default() };
                raw.events.push(egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers });
                raw.events.push(egui::Event::Key { key: k, physical_key: None, pressed: false, repeat: false, modifiers });
            };
            if pressed(DOWN) || pressed(RIGHT) {
                key(raw, egui::Key::Tab, false);
                self.focus_mode = true;
            }
            if pressed(UP) || pressed(LEFT) {
                key(raw, egui::Key::Tab, true);
                self.focus_mode = true;
            }
            if pressed(B) {
                key(raw, egui::Key::Escape, false);
            }
            out.prev_page = pressed(LB);
            out.next_page = pressed(RB);
            out.toggle_sidebar = pressed(Y);
            out.open_settings = pressed(START);
            // Left stick: pointer, with a dead zone and a curve (fine near the centre).
            let dz = |v: i16| {
                let f = v as f32 / 32767.0;
                let a = ((f.abs() - 0.18) / 0.82).max(0.0);
                a * a * f.signum()
            };
            let (lx, ly) = (dz(g.sThumbLX), dz(g.sThumbLY));
            let mut pos = self.pointer.unwrap_or(screen.center());
            if lx != 0.0 || ly != 0.0 {
                pos += egui::vec2(lx, -ly) * 16.0 * speed;
                pos = pos.clamp(screen.min, screen.max - egui::vec2(1.0, 1.0));
                self.pointer = Some(pos);
                self.pointer_used = now;
                self.focus_mode = false;
                raw.events.push(egui::Event::PointerMoved(pos));
            }
            // Right stick: scroll.
            let ry = dz(g.sThumbRY);
            if ry != 0.0 {
                raw.events.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, ry * 22.0), modifiers: Default::default() });
            }
            // A: press the focused widget (after D-pad use) or click at the pointer.
            if pressed(A) {
                if self.focus_mode {
                    key(raw, egui::Key::Enter, false);
                } else {
                    self.a_down = true;
                    raw.events.push(egui::Event::PointerMoved(pos));
                    raw.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
                }
            }
            if released(A) && self.a_down {
                self.a_down = false;
                raw.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
            }
            self.last_buttons = b;
        }
        #[cfg(not(windows))]
        let _ = (raw, now, speed);
        out
    }

    /// The controller pointer ring (only while the stick was used in the last few seconds).
    pub fn draw(&self, ctx: &egui::Context, now: f64, acc: egui::Color32) {
        let Some(p) = self.pointer else { return };
        let age = now - self.pointer_used;
        if age > 4.0 || !self.active() {
            return;
        }
        let a = (1.0 - ((age - 3.0).max(0.0)) as f32).clamp(0.0, 1.0);
        let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("pad-pointer"));
        let painter = ctx.layer_painter(layer);
        painter.circle_stroke(p, 9.0, egui::Stroke::new(2.0, super::theme::see_through(acc, a)));
        painter.circle_filled(p, 2.5, super::theme::see_through(egui::Color32::WHITE, a));
        if age < 3.5 {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_are_valid_short_wavs() {
        for s in [Sfx::Hit { combo: 0 }, Sfx::Hit { combo: 12 }, Sfx::Miss, Sfx::Done, Sfx::Stars(3), Sfx::Best, Sfx::Tick] {
            for style in [HitSound::Pop, HitSound::Click, HitSound::Chime] {
                let v = synth(s, style);
                assert!(!v.is_empty() && v.len() < RATE as usize, "{s:?} is under a second");
                assert!(v.iter().all(|x| x.abs() <= 0.951), "{s:?} never clips");
                let w = wav(&v);
                assert_eq!(&w[..4], b"RIFF");
                assert_eq!(w.len(), 44 + v.len() * 2);
            }
        }
    }

    /// Windows accepts our WAV: a silent copy (same format and length) played to the end.
    #[cfg(windows)]
    #[test]
    fn windows_plays_the_wav_format() {
        // A PC without any sound output (build servers) can't play anything: nothing to check.
        #[link(name = "winmm")]
        extern "system" {
            fn waveOutGetNumDevs() -> u32;
        }
        // SAFETY: a plain query with no arguments.
        if unsafe { waveOutGetNumDevs() } == 0 {
            eprintln!("no sound device: skipped");
            return;
        }
        let silent = vec![0.0f32; synth(Sfx::Hit { combo: 0 }, HitSound::Pop).len()];
        let w = wav(&silent);
        const SND_SYNC: u32 = 0x0000;
        const SND_NODEFAULT: u32 = 0x0002;
        const SND_MEMORY: u32 = 0x0004;
        // SAFETY: a complete WAV image that outlives the (synchronous) call.
        let ok = unsafe { PlaySoundW(w.as_ptr(), 0, SND_SYNC | SND_NODEFAULT | SND_MEMORY) };
        assert_ne!(ok, 0, "PlaySound refused the WAV (or this PC has no sound device)");
    }
}
