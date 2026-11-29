// SPDX-License-Identifier: MIT
//! Keyboard features: remapping, last-input-wins (SOCD) and text macros. Pure logic; the Windows
//! hook that feeds it lives in `app::keyboard`.
//!
//! What is allowed where (from the research in docs/KEYBOARD.md):
//! - Remapping one key to one other key is tolerated by games in practice. It is still kept out
//!   of games with kernel anti-cheat (how those treat software-sent keys is unknown).
//! - Last-input-wins (Razer "Snap Tap", Wooting "Snappy Tappy") is banned on Valve's CS2 servers
//!   (kick) and restricted by ESL; it is off by default and always off in CS2.
//! - Macros (one key -> several actions) are banned or risky in almost every game: desktop only.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Remap {
    /// Windows virtual-key codes.
    pub from: u32,
    pub to: u32,
    /// Only while one of these programs (a game's .exe names) is in front: a game bind.
    /// Empty: everywhere.
    #[serde(default)]
    pub only: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Macro {
    /// Key that types the text (it does nothing else while macros are on).
    pub trigger: u32,
    pub text: String,
    /// A shortcut instead of text: these keys go down in order and up in reverse (Ctrl+Shift+S).
    #[serde(default)]
    pub combo: Vec<u32>,
}

/// An AimJuster function a key can run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum AppAction {
    /// Correction off / on (like Ctrl+Alt+F9 and the tray menu; needs game mode).
    ToggleCorrection,
    /// Next preset in the game-mode list (like Ctrl+Alt+F10).
    NextPreset,
    /// This preset now (until another program comes to the front).
    Preset { name: String },
    /// Open AimJuster's window.
    OpenWindow,
}

/// What a key or mouse button does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// Acts as another key.
    Key { to: u32 },
    /// Does nothing (e.g. the Windows key while gaming).
    Disable,
    /// Types a text (desktop only).
    Text { text: String },
    /// Presses a shortcut, e.g. Ctrl+Shift+S (desktop only).
    Shortcut { keys: Vec<u32> },
    /// Runs an AimJuster function.
    App { action: AppAction },
}

/// One key or mouse button with its action, everywhere or only in some programs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    pub key: u32,
    pub action: Action,
    /// Only while one of these programs (a game's .exe names) is in front. Empty: everywhere.
    #[serde(default)]
    pub only: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyConfig {
    pub remap_enabled: bool,
    pub remaps: Vec<Remap>,
    /// Last-input-wins for these pairs (e.g. A/D, W/S).
    pub socd_enabled: bool,
    pub socd_pairs: Vec<(u32, u32)>,
    pub macros_enabled: bool,
    pub macros: Vec<Macro>,
    /// The layout page: an action on any key or mouse button.
    pub bindings_enabled: bool,
    pub bindings: Vec<Binding>,
    /// Built by `for_program` from the bindings (never saved).
    #[serde(skip)]
    pub disabled: Vec<u32>,
    #[serde(skip)]
    pub app_keys: Vec<(u32, AppAction)>,
}

impl Default for KeyConfig {
    fn default() -> Self {
        KeyConfig {
            remap_enabled: true,
            remaps: Vec::new(),
            socd_enabled: false,
            socd_pairs: vec![(0x41, 0x44), (0x57, 0x53)],
            macros_enabled: false,
            macros: Vec::new(),
            bindings_enabled: true,
            bindings: Vec::new(),
            disabled: Vec::new(),
            app_keys: Vec::new(),
        }
    }
}

impl KeyConfig {
    pub fn anything_on(&self) -> bool {
        (self.remap_enabled && !self.remaps.is_empty()) || (self.socd_enabled && !self.socd_pairs.is_empty()) || (self.macros_enabled && !self.macros.is_empty()) || (self.bindings_enabled && !self.bindings.is_empty())
    }

    /// Every key that has something on it (for the layout picture).
    pub fn bound_keys(&self) -> HashSet<u32> {
        let mut s: HashSet<u32> = self.bindings.iter().map(|b| b.key).collect();
        s.extend(self.remaps.iter().map(|r| r.from));
        s.extend(self.macros.iter().map(|m| m.trigger));
        s
    }

    /// The configuration while `exe` is in front: that game's binds, plus the everywhere-ones
    /// whose key the game does not bind itself. Layout bindings win over the older remap and
    /// macro lists for the same key, and are turned into the engine's remaps, macros, disabled
    /// keys and AimJuster function keys.
    pub fn for_program(&self, exe: &str) -> KeyConfig {
        let here = |only: &[String]| only.iter().any(|o| !o.is_empty() && o.eq_ignore_ascii_case(exe));
        let mine: Vec<Remap> = self.remaps.iter().filter(|r| here(&r.only)).cloned().collect();
        let mut c = self.clone();
        c.remaps = mine.clone();
        c.remaps.extend(self.remaps.iter().filter(|r| r.only.is_empty() && !mine.iter().any(|m| m.from == r.from)).cloned());
        c.disabled.clear();
        c.app_keys.clear();
        if !self.bindings_enabled || self.bindings.is_empty() {
            return c;
        }
        // The old lists keep their own switches; the bindings have theirs.
        if !self.remap_enabled {
            c.remaps.clear();
        }
        if !self.macros_enabled {
            c.macros.clear();
        }
        c.remap_enabled = true;
        c.macros_enabled = true;
        let game: Vec<&Binding> = self.bindings.iter().filter(|b| here(&b.only)).collect();
        let active: Vec<&Binding> = game.iter().copied().chain(self.bindings.iter().filter(|b| b.only.is_empty() && !game.iter().any(|g| g.key == b.key))).collect();
        for b in active {
            c.remaps.retain(|r| r.from != b.key);
            c.macros.retain(|m| m.trigger != b.key);
            match &b.action {
                Action::Key { to } => c.remaps.push(Remap { from: b.key, to: *to, only: vec![] }),
                Action::Disable => c.disabled.push(b.key),
                Action::Text { text } => c.macros.push(Macro { trigger: b.key, text: text.clone(), combo: vec![] }),
                Action::Shortcut { keys } => c.macros.push(Macro { trigger: b.key, text: String::new(), combo: keys.clone() }),
                Action::App { action } => c.app_keys.push((b.key, action.clone())),
            }
        }
        c
    }
}

/// The emergency chord: Ctrl+Alt+End pauses (and resumes) every keyboard feature. Checked on the
/// physical keys before any binding, so no binding can take it away.
pub const EMERGENCY_KEY: u32 = 0x23; // End
pub fn emergency_chord(physical_down: &HashSet<u32>, vk: u32, down: bool) -> bool {
    let ctrl = [0x11, 0xA2, 0xA3].iter().any(|k| physical_down.contains(k));
    let alt = [0x12, 0xA4, 0xA5].iter().any(|k| physical_down.contains(k));
    down && vk == EMERGENCY_KEY && ctrl && alt
}

/// What the program in front allows (decided per key event by the hook).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Allowed {
    pub remap: bool,
    pub socd: bool,
    pub macros: bool,
}

/// What to do with one physical key event.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Output {
    /// Let the original event through unchanged.
    pub pass: bool,
    /// Key events to send instead / in addition (vk, down).
    pub inject: Vec<(u32, bool)>,
    /// Text to type (a macro).
    pub text: Option<String>,
    /// An AimJuster function to run.
    pub app: Option<AppAction>,
}

impl Output {
    fn pass() -> Output {
        Output { pass: true, ..Default::default() }
    }
    fn block() -> Output {
        Output::default()
    }
}

#[derive(Debug, Default)]
pub struct KeyEngine {
    /// Logical keys (after remapping) the player is physically holding.
    held: HashSet<u32>,
    /// Logical keys the system currently believes are down (what we passed or sent).
    sent: HashSet<u32>,
    /// Function / macro keys held down: they fire once per press, not on auto-repeat.
    fired: HashSet<u32>,
}

impl KeyEngine {
    pub fn new() -> KeyEngine {
        KeyEngine::default()
    }

    /// Forget everything (e.g. when the program in front changes); returns key-ups to send so no
    /// key stays stuck down.
    pub fn reset(&mut self) -> Vec<(u32, bool)> {
        let ups: Vec<(u32, bool)> = self.sent.drain().map(|k| (k, false)).collect();
        self.held.clear();
        self.fired.clear();
        ups
    }

    /// True on the first key-down of a press (not on auto-repeat); forgets it on key-up.
    fn first_press(&mut self, vk: u32, down: bool) -> bool {
        if down {
            self.fired.insert(vk)
        } else {
            self.fired.remove(&vk);
            false
        }
    }

    pub fn on_key(&mut self, cfg: &KeyConfig, allowed: Allowed, vk: u32, down: bool) -> Output {
        // 0. Layout bindings that aren't remaps (never in kernel anti-cheat games).
        if allowed.remap {
            if let Some((_, a)) = cfg.app_keys.iter().find(|(k, _)| *k == vk) {
                let a = a.clone();
                let first = self.first_press(vk, down);
                return Output { app: first.then_some(a), ..Output::block() };
            }
            if cfg.disabled.contains(&vk) {
                return Output::block();
            }
        }
        // 1. Macros (desktop only): the trigger key types its text or presses its shortcut, once
        //    per press, and is swallowed.
        if allowed.macros && cfg.macros_enabled {
            if let Some(m) = cfg.macros.iter().find(|m| m.trigger == vk) {
                let m = m.clone();
                let mut out = Output::block();
                if self.first_press(vk, down) {
                    if m.combo.is_empty() {
                        out.text = Some(m.text);
                    } else {
                        out.inject = m.combo.iter().map(|&k| (k, true)).chain(m.combo.iter().rev().map(|&k| (k, false))).collect();
                    }
                }
                return out;
            }
        }
        // 2. Remap: the key acts as another key.
        let logical = if allowed.remap && cfg.remap_enabled { cfg.remaps.iter().find(|r| r.from == vk).map(|r| r.to).unwrap_or(vk) } else { vk };
        let remapped = logical != vk;
        // 3. Last-input-wins on the logical key.
        let partner = if allowed.socd && cfg.socd_enabled {
            cfg.socd_pairs.iter().find_map(|&(a, b)| if a == logical { Some(b) } else if b == logical { Some(a) } else { None })
        } else {
            None
        };
        let mut out = Output::block();
        if down {
            let repeat = self.held.contains(&logical);
            self.held.insert(logical);
            if let Some(p) = partner {
                if repeat && !self.sent.contains(&logical) {
                    return out; // auto-repeat of a key the partner has overridden: stay quiet
                }
                if self.sent.contains(&p) {
                    out.inject.push((p, false)); // the newer key wins: release the older one
                    self.sent.remove(&p);
                }
            }
            self.sent.insert(logical);
            if remapped || !out.inject.is_empty() {
                out.inject.push((logical, true));
            } else {
                out.pass = true;
            }
        } else {
            self.held.remove(&logical);
            let was_sent = self.sent.remove(&logical);
            if was_sent {
                if remapped {
                    out.inject.push((logical, false));
                } else {
                    out.pass = true;
                }
            }
            if let Some(p) = partner {
                if self.held.contains(&p) && !self.sent.contains(&p) {
                    out.inject.push((p, true)); // still holding the older key: it takes over again
                    self.sent.insert(p);
                    if out.pass {
                        out.pass = false;
                        out.inject.insert(0, (logical, false));
                    }
                }
            }
        }
        if !remapped && partner.is_none() && out.inject.is_empty() && !out.pass && !down {
            // A key-up for a key we never saw go down (e.g. pressed before AimJuster started).
            return Output::pass();
        }
        out
    }
}

/// Middle, back (mouse 4) and forward (mouse 5) buttons, as virtual keys.
pub fn is_mouse_button(vk: u32) -> bool {
    matches!(vk, 0x04..=0x06)
}

/// Names for the virtual keys the UI offers.
pub fn key_name(vk: u32) -> String {
    match vk {
        0x04 => "Middle mouse button".into(),
        0x05 => "Mouse 4 (back)".into(),
        0x06 => "Mouse 5 (forward)".into(),
        0x08 => "Backspace".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x10 => "Shift".into(),
        0x11 => "Ctrl".into(),
        0x12 => "Alt".into(),
        0x14 => "Caps Lock".into(),
        0x1B => "Esc".into(),
        0x20 => "Space".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        0x2D => "Insert".into(),
        0x2E => "Delete".into(),
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk).map(|c| c.to_string()).unwrap_or_default(),
        0x60..=0x69 => format!("Num {}", vk - 0x60),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0xA0 => "Left Shift".into(),
        0xA1 => "Right Shift".into(),
        0xA2 => "Left Ctrl".into(),
        0xA3 => "Right Ctrl".into(),
        0xA4 => "Left Alt".into(),
        0xA5 => "Right Alt".into(),
        0xC0 => "`".into(),
        0x13 => "Pause".into(),
        0x2C => "Print Screen".into(),
        0x91 => "Scroll Lock".into(),
        0x90 => "Num Lock".into(),
        0x5B => "Left Windows".into(),
        0x5C => "Right Windows".into(),
        0x5D => "Menu".into(),
        0x21 => "Page Up".into(),
        0x22 => "Page Down".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0xBA => ";".into(),
        0xBB => "=".into(),
        0xBC => ",".into(),
        0xBD => "-".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        0xDB => "[".into(),
        0xDC => "\\".into(),
        0xDD => "]".into(),
        0xDE => "'".into(),
        0x6A => "Num *".into(),
        0x6B => "Num +".into(),
        0x6D => "Num -".into(),
        0x6E => "Num .".into(),
        0x6F => "Num /".into(),
        0xAD => "Mute".into(),
        0xAE => "Volume down".into(),
        0xAF => "Volume up".into(),
        0xB0 => "Next track".into(),
        0xB1 => "Previous track".into(),
        0xB3 => "Play / Pause".into(),
        _ => format!("Key 0x{vk:02X}"),
    }
}

/// A full-size ANSI keyboard, row by row: (virtual key, label, width in key units). A key of 0 is
/// a gap. Mouse buttons are drawn separately.
pub fn layout() -> Vec<Vec<(u32, &'static str, f32)>> {
    let k = |vk: u32, l: &'static str| (vk, l, 1.0f32);
    let w = |vk: u32, l: &'static str, wd: f32| (vk, l, wd);
    let gap = |wd: f32| (0u32, "", wd);
    vec![
        vec![k(0x1B, "Esc"), gap(1.0), k(0x70, "F1"), k(0x71, "F2"), k(0x72, "F3"), k(0x73, "F4"), gap(0.5), k(0x74, "F5"), k(0x75, "F6"), k(0x76, "F7"), k(0x77, "F8"), gap(0.5), k(0x78, "F9"), k(0x79, "F10"), k(0x7A, "F11"), k(0x7B, "F12"), gap(0.25), k(0x2C, "PrtSc"), k(0x91, "ScrLk"), k(0x13, "Pause"), gap(0.25), k(0xAD, "Mute"), k(0xAE, "Vol-"), k(0xAF, "Vol+"), k(0xB3, "Play")],
        vec![k(0xC0, "`"), k(0x31, "1"), k(0x32, "2"), k(0x33, "3"), k(0x34, "4"), k(0x35, "5"), k(0x36, "6"), k(0x37, "7"), k(0x38, "8"), k(0x39, "9"), k(0x30, "0"), k(0xBD, "-"), k(0xBB, "="), w(0x08, "Backspace", 2.0), gap(0.25), k(0x2D, "Ins"), k(0x24, "Home"), k(0x21, "PgUp"), gap(0.25), k(0x90, "Num"), k(0x6F, "/"), k(0x6A, "*"), k(0x6D, "-")],
        vec![w(0x09, "Tab", 1.5), k(0x51, "Q"), k(0x57, "W"), k(0x45, "E"), k(0x52, "R"), k(0x54, "T"), k(0x59, "Y"), k(0x55, "U"), k(0x49, "I"), k(0x4F, "O"), k(0x50, "P"), k(0xDB, "["), k(0xDD, "]"), w(0xDC, "\\", 1.5), gap(0.25), k(0x2E, "Del"), k(0x23, "End"), k(0x22, "PgDn"), gap(0.25), k(0x67, "7"), k(0x68, "8"), k(0x69, "9"), k(0x6B, "+")],
        vec![w(0x14, "Caps", 1.75), k(0x41, "A"), k(0x53, "S"), k(0x44, "D"), k(0x46, "F"), k(0x47, "G"), k(0x48, "H"), k(0x4A, "J"), k(0x4B, "K"), k(0x4C, "L"), k(0xBA, ";"), k(0xDE, "'"), w(0x0D, "Enter", 2.25), gap(3.5), k(0x64, "4"), k(0x65, "5"), k(0x66, "6"), gap(1.0)],
        vec![w(0xA0, "Shift", 2.25), k(0x5A, "Z"), k(0x58, "X"), k(0x43, "C"), k(0x56, "V"), k(0x42, "B"), k(0x4E, "N"), k(0x4D, "M"), k(0xBC, ","), k(0xBE, "."), k(0xBF, "/"), w(0xA1, "Shift", 2.75), gap(1.25), k(0x26, "↑"), gap(1.25), k(0x61, "1"), k(0x62, "2"), k(0x63, "3"), gap(1.0)],
        vec![w(0xA2, "Ctrl", 1.25), w(0x5B, "Win", 1.25), w(0xA4, "Alt", 1.25), w(0x20, "Space", 6.25), w(0xA5, "Alt", 1.25), w(0x5C, "Win", 1.25), w(0x5D, "Menu", 1.25), w(0xA3, "Ctrl", 1.25), gap(0.25), k(0x25, "←"), k(0x28, "↓"), k(0x27, "→"), gap(0.25), w(0x60, "0", 2.0), k(0x6E, ".")],
    ]
}

/// Keys offered in the "acts as" pickers: every key on the layout.
pub fn pickable_keys() -> Vec<u32> {
    let mut v: Vec<u32> = layout().into_iter().flatten().map(|(vk, _, _)| vk).filter(|&vk| vk != 0).collect();
    v.extend(0x7C..=0x87); // F13-F24 (free keys for game binds)
    v.sort();
    v.dedup();
    v
}

/// What an action does, in words (for the layout page and lists).
pub fn describe(a: &Action) -> String {
    match a {
        Action::Key { to } => format!("acts as {}", key_name(*to)),
        Action::Disable => "does nothing".into(),
        Action::Text { text } => format!("types \"{}\"", text.chars().take(30).collect::<String>()),
        Action::Shortcut { keys } => format!("presses {}", keys.iter().map(|k| key_name(*k)).collect::<Vec<_>>().join(" + ")),
        Action::App { action } => match action {
            AppAction::ToggleCorrection => "AimJuster: correction off / on".into(),
            AppAction::NextPreset => "AimJuster: next preset".into(),
            AppAction::Preset { name } => format!("AimJuster: preset \"{name}\""),
            AppAction::OpenWindow => "AimJuster: open window".into(),
        },
    }
}

/// Programs where keyboard changes are never applied: kernel anti-cheat games, whose treatment of
/// software-sent keys is unknown (lower-case .exe names).
pub const PROTECTED: &[&str] = &["valorant-win64-shipping.exe", "valorant.exe", "faceitclient.exe", "faceit.exe"];
/// Programs where last-input-wins is always off (Valve kicks for it on official CS2 servers).
pub const NO_SOCD: &[&str] = &["cs2.exe", "csgo.exe"];

/// What is allowed for the program in front. `is_game`: it is in game mode's game list.
pub fn allowed_for(exe_name: &str, is_game: bool, protected_extra: &[String]) -> Allowed {
    let e = exe_name.to_ascii_lowercase();
    if PROTECTED.contains(&e.as_str()) || protected_extra.iter().any(|p| p.eq_ignore_ascii_case(&e)) {
        return Allowed::default();
    }
    Allowed { remap: true, socd: !NO_SOCD.contains(&e.as_str()), macros: !is_game }
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: u32 = 0x41;
    const D: u32 = 0x44;
    const ALL: Allowed = Allowed { remap: true, socd: true, macros: true };

    fn socd() -> KeyConfig {
        KeyConfig { socd_enabled: true, ..Default::default() }
    }

    #[test]
    fn last_input_wins_like_snap_tap() {
        let c = socd();
        let mut e = KeyEngine::new();
        assert_eq!(e.on_key(&c, ALL, A, true), Output::pass()); // hold A: walk left
        // Press D while holding A: A is released, D goes down (walk right at once).
        let o = e.on_key(&c, ALL, D, true);
        assert_eq!(o.inject, vec![(A, false), (D, true)]);
        assert!(!o.pass);
        // A auto-repeats while held: swallowed (D is in charge).
        assert_eq!(e.on_key(&c, ALL, A, true).inject, vec![]);
        assert!(!e.on_key(&c, ALL, A, true).pass);
        // Let go of D while still holding A: D up, A takes over again.
        let o = e.on_key(&c, ALL, D, false);
        assert_eq!(o.inject, vec![(D, false), (A, true)]);
        // Let go of A: just A up.
        assert_eq!(e.on_key(&c, ALL, A, false), Output::pass());
    }

    #[test]
    fn socd_off_where_not_allowed_and_by_default() {
        let mut e = KeyEngine::new();
        let def = KeyConfig::default();
        assert_eq!(e.on_key(&def, ALL, A, true), Output::pass());
        assert_eq!(e.on_key(&def, ALL, D, true), Output::pass()); // both down, game decides
        let mut e = KeyEngine::new();
        let cs2 = allowed_for("cs2.exe", true, &[]);
        assert!(!cs2.socd && cs2.remap && !cs2.macros);
        e.on_key(&socd(), cs2, A, true);
        assert_eq!(e.on_key(&socd(), cs2, D, true), Output::pass());
        assert_eq!(allowed_for("VALORANT-Win64-Shipping.exe", true, &[]), Allowed::default());
    }

    #[test]
    fn remap_sends_the_other_key_both_ways() {
        let c = KeyConfig { remaps: vec![Remap { from: 0x14, to: 0xA2, only: vec![] }], ..Default::default() }; // Caps -> Ctrl
        let mut e = KeyEngine::new();
        let o = e.on_key(&c, ALL, 0x14, true);
        assert!(!o.pass);
        assert_eq!(o.inject, vec![(0xA2, true)]);
        assert_eq!(e.on_key(&c, ALL, 0x14, false).inject, vec![(0xA2, false)]);
        // Not allowed (protected game): original key passes.
        assert_eq!(e.on_key(&c, Allowed::default(), 0x14, true), Output::pass());
    }

    #[test]
    fn game_binds_only_in_their_game() {
        let r = |from: u32, to: u32, only: &[&str]| Remap { from, to, only: only.iter().map(|s| s.to_string()).collect() };
        // Mouse 4 is F everywhere, but G in Apex (either of its .exe names); Mouse 5 is H only in CS2.
        let c = KeyConfig { remaps: vec![r(0x05, 0x46, &[]), r(0x05, 0x47, &["r5apex.exe", "r5apex_dx12.exe"]), r(0x06, 0x48, &["cs2.exe"])], ..Default::default() };
        let pairs = |k: &KeyConfig| k.remaps.iter().map(|r| (r.from, r.to)).collect::<Vec<_>>();
        let apex = c.for_program("R5Apex.exe");
        assert_eq!(pairs(&apex), vec![(0x05, 0x47)]);
        assert_eq!(pairs(&c.for_program("r5apex_dx12.exe")), vec![(0x05, 0x47)]);
        assert_eq!(pairs(&c.for_program("notepad.exe")), vec![(0x05, 0x46)]);
        assert_eq!(pairs(&c.for_program("cs2.exe")), vec![(0x06, 0x48), (0x05, 0x46)]);
        let mut e = KeyEngine::new();
        assert_eq!(e.on_key(&apex, ALL, 0x05, true).inject, vec![(0x47, true)]);
        assert_eq!(e.on_key(&apex, ALL, 0x06, true), Output::pass()); // the CS2 bind is not active here
        // Old settings files (no "only") load as everywhere-remaps.
        let old: Remap = serde_json::from_str(r#"{"from":20,"to":162}"#).unwrap();
        assert!(old.only.is_empty());
    }

    #[test]
    fn macros_only_on_the_desktop() {
        let c = KeyConfig { macros_enabled: true, macros: vec![Macro { trigger: 0x77, text: "gg wp".into(), combo: vec![] }], ..Default::default() };
        let mut e = KeyEngine::new();
        let o = e.on_key(&c, allowed_for("notepad.exe", false, &[]), 0x77, true);
        assert_eq!(o.text.as_deref(), Some("gg wp"));
        assert!(!o.pass);
        let o = e.on_key(&c, allowed_for("r5apex.exe", true, &[]), 0x77, true);
        assert!(o.text.is_none() && o.pass);
    }

    #[test]
    fn any_action_on_any_key() {
        const WIN: u32 = 0x5B;
        let b = |key: u32, action: Action, only: &[&str]| Binding { key, action, only: only.iter().map(|s| s.to_string()).collect() };
        let c = KeyConfig {
            bindings: vec![
                b(WIN, Action::Disable, &["cs2.exe"]),
                b(0x77, Action::App { action: AppAction::NextPreset }, &[]),
                b(0x78, Action::Shortcut { keys: vec![0xA2, 0xA0, 0x53] }, &[]),
                b(0x79, Action::Text { text: "gg".into() }, &[]),
                b(0x05, Action::Key { to: 0x46 }, &[]),
            ],
            ..Default::default()
        };
        let cs2 = c.for_program("cs2.exe");
        let desk = c.for_program("explorer.exe");
        let mut e = KeyEngine::new();
        // Windows key off only in CS2.
        assert!(!e.on_key(&cs2, allowed_for("cs2.exe", true, &[]), WIN, true).pass);
        assert!(e.on_key(&desk, ALL, WIN, true).pass);
        // AimJuster function: once per press, never on auto-repeat, key swallowed.
        let mut e = KeyEngine::new();
        let o = e.on_key(&desk, ALL, 0x77, true);
        assert_eq!(o.app, Some(AppAction::NextPreset));
        assert!(!o.pass);
        assert_eq!(e.on_key(&desk, ALL, 0x77, true).app, None); // held: auto-repeat
        assert_eq!(e.on_key(&desk, ALL, 0x77, false).app, None);
        assert_eq!(e.on_key(&desk, ALL, 0x77, true).app, Some(AppAction::NextPreset)); // pressed again
        // Shortcut: Ctrl+Shift+S down in order, up in reverse, once.
        let o = e.on_key(&desk, ALL, 0x78, true);
        assert_eq!(o.inject, vec![(0xA2, true), (0xA0, true), (0x53, true), (0x53, false), (0xA0, false), (0xA2, false)]);
        assert!(e.on_key(&desk, ALL, 0x78, true).inject.is_empty());
        // Text macro and shortcut never in a game.
        let game = allowed_for("r5apex.exe", true, &[]);
        assert!(e.on_key(&desk, game, 0x79, true).pass);
        // Mouse 4 acts as F.
        assert_eq!(e.on_key(&desk, ALL, 0x05, true).inject, vec![(0x46, true)]);
        // Nothing at all in kernel anti-cheat games, functions included.
        let val = allowed_for("VALORANT-Win64-Shipping.exe", true, &[]);
        let mut e = KeyEngine::new();
        let o = e.on_key(&c.for_program("valorant-win64-shipping.exe"), val, 0x77, true);
        assert!(o.pass && o.app.is_none());
        // Bindings off: nothing applies; old settings files (no bindings) load.
        let off = KeyConfig { bindings_enabled: false, ..c.clone() }.for_program("explorer.exe");
        assert!(off.app_keys.is_empty() && off.disabled.is_empty());
        let old: KeyConfig = serde_json::from_str(r#"{"remap_enabled":true,"remaps":[]}"#).unwrap();
        assert!(old.bindings_enabled && old.bindings.is_empty());
    }

    #[test]
    fn emergency_chord_is_ctrl_alt_end() {
        let held: HashSet<u32> = [0xA2, 0xA4].into_iter().collect();
        assert!(emergency_chord(&held, EMERGENCY_KEY, true));
        assert!(!emergency_chord(&held, EMERGENCY_KEY, false));
        assert!(!emergency_chord(&[0xA2].into_iter().collect(), EMERGENCY_KEY, true));
        assert!(!emergency_chord(&held, 0x24, true));
    }

    #[test]
    fn layout_has_every_key_once() {
        let keys: Vec<u32> = layout().into_iter().flatten().map(|k| k.0).filter(|&k| k != 0).collect();
        let set: HashSet<u32> = keys.iter().copied().collect();
        assert_eq!(keys.len(), set.len(), "a key is on the layout twice");
        assert!(keys.len() >= 100, "{} keys", keys.len());
        for k in &keys {
            assert!(!key_name(*k).starts_with("Key 0x"), "no name for 0x{k:02X}");
        }
    }

    #[test]
    fn reset_releases_everything_sent() {
        let c = socd();
        let mut e = KeyEngine::new();
        e.on_key(&c, ALL, A, true);
        e.on_key(&c, ALL, D, true);
        let ups = e.reset();
        assert_eq!(ups, vec![(D, false)]);
    }
}
