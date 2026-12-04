// SPDX-License-Identifier: MIT
//! The soundboard's saved settings: boards of sounds, each with a trimmed part, its own volume
//! and an optional key (with Ctrl / Alt / Shift), where sounds play (your virtual microphone,
//! your headphones, or both) and a key that stops everything. The sounds themselves are kept as
//! 48 kHz mono WAV files in <data>/sounds (made when you add a sound, from MP3, WAV, OGG, FLAC or
//! a video's sound track).

use serde::{Deserialize, Serialize};

/// A key with modifiers, as Windows virtual-key code (0 = none).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkey {
    pub vk: u32,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Hotkey {
    pub fn is_set(&self) -> bool {
        self.vk != 0
    }

    /// "Ctrl+Alt+F5".
    pub fn label(&self) -> String {
        if !self.is_set() {
            return String::new();
        }
        let mut s = String::new();
        if self.ctrl {
            s.push_str("Ctrl+");
        }
        if self.alt {
            s.push_str("Alt+");
        }
        if self.shift {
            s.push_str("Shift+");
        }
        s.push_str(&vk_name(self.vk));
        s
    }
}

/// A readable name for a Windows virtual-key code.
pub fn vk_name(vk: u32) -> String {
    match vk {
        0x08 => "Backspace".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x20 => "Space".into(),
        0x21 => "Page Up".into(),
        0x22 => "Page Down".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        0x2D => "Insert".into(),
        0x2E => "Delete".into(),
        0x60..=0x69 => format!("Num {}", vk - 0x60),
        0x6A => "Num *".into(),
        0x6B => "Num +".into(),
        0x6D => "Num -".into(),
        0x6E => "Num .".into(),
        0x6F => "Num /".into(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0xBA => ";".into(),
        0xBB => "=".into(),
        0xBC => ",".into(),
        0xBD => "-".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        0xC0 => "`".into(),
        0xDB => "[".into(),
        0xDC => "\\".into(),
        0xDD => "]".into(),
        0xDE => "'".into(),
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk).map(|c| c.to_string()).unwrap_or_default(),
        _ => format!("key {vk:#x}"),
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sound {
    /// Also the file name: <data>/sounds/<id>.wav
    pub id: u64,
    pub name: String,
    /// Whole length of the kept file, seconds.
    pub length: f32,
    /// The part that plays, seconds (end 0 = to the end).
    pub start: f32,
    pub end: f32,
    /// 0..2 (1 = as recorded).
    pub volume: f32,
    pub key: Hotkey,
}

impl Sound {
    /// The part that plays, clamped to the file: (start, end) in seconds.
    pub fn span(&self) -> (f32, f32) {
        let len = self.length.max(0.0);
        let end = if self.end <= 0.0 { len } else { self.end.min(len) };
        let start = self.start.clamp(0.0, (end - 0.05).max(0.0));
        (start, end.max(start))
    }

    /// The part that plays, in samples at `rate`.
    pub fn sample_span(&self, rate: u32, total: usize) -> (usize, usize) {
        let (a, b) = self.span();
        let s = ((a as f64 * rate as f64) as usize).min(total);
        let e = ((b as f64 * rate as f64) as usize).clamp(s, total);
        (s, e)
    }

    pub fn file_name(&self) -> String {
        format!("{}.wav", self.id)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Board {
    pub name: String,
    pub sounds: Vec<Sound>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundboardPrefs {
    pub enabled: bool,
    pub boards: Vec<Board>,
    pub active: usize,
    /// Play into the virtual microphone (others hear it) and / or your headphones.
    pub to_mic: bool,
    pub to_headphones: bool,
    /// The virtual cable's input; "" = found automatically.
    pub mic_device: String,
    /// "" = Windows default output.
    pub headphones_device: String,
    pub mic_volume: f32,
    pub headphones_volume: f32,
    pub stop_key: Hotkey,
    /// A new sound plays over the others (off = it replaces them).
    pub overlap: bool,
}

impl Default for SoundboardPrefs {
    fn default() -> Self {
        SoundboardPrefs {
            enabled: false,
            boards: vec![Board { name: "My sounds".into(), sounds: vec![] }],
            active: 0,
            to_mic: true,
            to_headphones: true,
            mic_device: String::new(),
            headphones_device: String::new(),
            mic_volume: 0.8,
            headphones_volume: 0.6,
            stop_key: Hotkey::default(),
            overlap: true,
        }
    }
}

pub const MAX_SECONDS: f32 = 600.0;
pub const MAX_SOUNDS: usize = 200;

impl SoundboardPrefs {
    /// Keep the settings sensible after loading (or after a bad import).
    pub fn sanitize(&mut self) {
        if self.boards.is_empty() {
            self.boards.push(Board { name: "My sounds".into(), sounds: vec![] });
        }
        self.active = self.active.min(self.boards.len() - 1);
        self.mic_volume = self.mic_volume.clamp(0.0, 2.0);
        self.headphones_volume = self.headphones_volume.clamp(0.0, 2.0);
        let mut total = 0;
        for b in &mut self.boards {
            b.name = b.name.chars().take(30).collect();
            for s in &mut b.sounds {
                s.name = s.name.chars().take(40).collect();
                s.volume = if s.volume.is_finite() { s.volume.clamp(0.0, 2.0) } else { 1.0 };
                s.length = s.length.clamp(0.0, MAX_SECONDS);
                s.start = s.start.clamp(0.0, s.length);
                s.end = s.end.clamp(0.0, s.length);
            }
            b.sounds.truncate(MAX_SOUNDS.saturating_sub(total));
            total += b.sounds.len();
        }
    }

    /// Every bound key and the sound it plays (the stop key separately).
    pub fn bindings(&self) -> Vec<(Hotkey, u64)> {
        self.boards.iter().flat_map(|b| b.sounds.iter()).filter(|s| s.key.is_set()).map(|s| (s.key, s.id)).collect()
    }

    pub fn find(&self, id: u64) -> Option<&Sound> {
        self.boards.iter().flat_map(|b| b.sounds.iter()).find(|s| s.id == id)
    }

    /// Another sound (or the stop key) already uses this key.
    pub fn key_taken(&self, key: Hotkey, except: u64) -> bool {
        key.is_set() && (self.stop_key == key || self.boards.iter().flat_map(|b| b.sounds.iter()).any(|s| s.id != except && s.key == key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_stay_inside_the_sound() {
        let s = Sound { length: 10.0, start: 2.0, end: 5.0, ..Default::default() };
        assert_eq!(s.span(), (2.0, 5.0));
        assert_eq!(s.sample_span(48_000, 480_000), (96_000, 240_000));
        let full = Sound { length: 4.0, end: 0.0, ..Default::default() };
        assert_eq!(full.span(), (0.0, 4.0));
        let odd = Sound { length: 3.0, start: 9.0, end: 1.0, ..Default::default() };
        let (a, b) = odd.span();
        assert!(a <= b && b <= 3.0);
        assert_eq!(Sound { length: 3.0, ..Default::default() }.sample_span(48_000, 10), (0, 10));
    }

    #[test]
    fn keys_read_well_and_clash_is_caught() {
        let k = Hotkey { vk: 0x74, ctrl: true, alt: true, shift: false };
        assert_eq!(k.label(), "Ctrl+Alt+F5");
        assert_eq!(Hotkey { vk: 0x61, ..Default::default() }.label(), "Num 1");
        assert_eq!(Hotkey::default().label(), "");
        let mut p = SoundboardPrefs::default();
        p.boards[0].sounds.push(Sound { id: 1, key: k, length: 1.0, volume: 1.0, ..Default::default() });
        p.boards[0].sounds.push(Sound { id: 2, length: 1.0, volume: 1.0, ..Default::default() });
        assert!(p.key_taken(k, 2));
        assert!(!p.key_taken(k, 1), "a sound's own key isn't a clash");
        assert!(!p.key_taken(Hotkey::default(), 2));
        assert_eq!(p.bindings(), vec![(k, 1)]);
    }

    #[test]
    fn sanitize_fixes_bad_values() {
        let mut p = SoundboardPrefs { boards: vec![], active: 9, mic_volume: 50.0, ..Default::default() };
        p.sanitize();
        assert_eq!(p.boards.len(), 1);
        assert_eq!(p.active, 0);
        assert_eq!(p.mic_volume, 2.0);
        let mut q = SoundboardPrefs::default();
        q.boards[0].sounds.push(Sound { id: 1, length: 9999.0, start: -3.0, volume: f32::NAN, ..Default::default() });
        q.sanitize();
        let s = &q.boards[0].sounds[0];
        assert!(s.length <= MAX_SECONDS && s.start == 0.0 && s.volume == 1.0);
    }
}
