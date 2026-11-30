// SPDX-License-Identifier: MIT
//! App shortcuts you can rebind: press the button next to an action, then the keys you want.
//! Esc cancels, Backspace removes the shortcut. A combination used elsewhere moves to the new
//! action (the old one is left without, and says so). Shortcuts only work while AimJuster is the
//! active window, never while you type in a box or play a round.

use super::theme::*;
use super::{App, Page};
use aimjuster::core::store::Shortcut;
use egui::{Key, Modifiers, RichText};

/// (id, what it does, default keys).
pub const ACTIONS: &[(&str, &str, Option<(&str, bool, bool, bool)>)] = &[
    ("sidebar", "Slide the sidebar shut or open", Some(("B", true, false, false))),
    ("home", "Go to Home", Some(("1", true, false, false))),
    ("training", "Go to Training path", Some(("2", true, false, false))),
    ("skills", "Go to Skills training", Some(("3", true, false, false))),
    ("stats", "Go to Stats & progress", Some(("4", true, false, false))),
    ("settings", "Open Settings", Some((",", true, false, false))),
    ("help", "Open Help & support", Some(("F1", false, false, false))),
    ("replay", "Play the last exercise again", Some(("R", true, false, false))),
    ("mute", "Sounds on or off", Some(("M", true, false, false))),
    ("zoom_in", "Make everything bigger", Some(("=", true, false, false))),
    ("zoom_out", "Make everything smaller", Some(("-", true, false, false))),
    ("zoom_reset", "Normal size", Some(("0", true, false, false))),
    ("swap_audio", "Switch the audio output (A ↔ B)", Some(("A", true, true, false))),
];

fn default_of(id: &str) -> Option<Shortcut> {
    ACTIONS.iter().find(|a| a.0 == id).and_then(|a| a.2).map(|(k, c, s, al)| Shortcut { key: k.into(), ctrl: c, shift: s, alt: al })
}

/// The keys for an action: your own if you changed it (or removed it), else the default.
pub fn binding(app: &App, id: &str) -> Option<Shortcut> {
    match app.settings.shortcuts.get(id) {
        Some(own) => own.clone(),
        None => default_of(id),
    }
}

fn to_key(name: &str) -> Option<Key> {
    match name {
        "," => Some(Key::Comma),
        "=" => Some(Key::Equals),
        "-" => Some(Key::Minus),
        "." => Some(Key::Period),
        _ => Key::from_name(name),
    }
}

fn key_label(k: Key) -> String {
    match k {
        Key::Comma => ",".into(),
        Key::Equals | Key::Plus => "=".into(),
        Key::Minus => "-".into(),
        Key::Period => ".".into(),
        _ => k.name().to_string(),
    }
}

pub fn label(s: &Shortcut) -> String {
    let mut out = String::new();
    if s.ctrl {
        out.push_str("Ctrl+");
    }
    if s.alt {
        out.push_str("Alt+");
    }
    if s.shift {
        out.push_str("Shift+");
    }
    out.push_str(&s.key);
    out
}

fn mods(s: &Shortcut) -> Modifiers {
    let mut m = Modifiers::NONE;
    if s.ctrl {
        m = m | Modifiers::COMMAND;
    }
    if s.alt {
        m = m | Modifiers::ALT;
    }
    if s.shift {
        m = m | Modifiers::SHIFT;
    }
    m
}

impl App {
    /// Run the shortcuts pressed this frame.
    pub fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.shortcut_capture.is_some() || ctx.wants_keyboard_input() || self.arena.is_some() || self.trainer.is_some() || self.duel.is_some() || self.mc.is_some() || self.tour.is_some() {
            return;
        }
        let mut fired: Option<&str> = None;
        for (id, _, _) in ACTIONS {
            let Some(b) = binding(self, id) else { continue };
            let Some(key) = to_key(&b.key) else { continue };
            let sc = egui::KeyboardShortcut::new(mods(&b), key);
            if ctx.input_mut(|i| i.consume_shortcut(&sc)) {
                fired = Some(id);
                break;
            }
        }
        let Some(id) = fired else { return };
        match id {
            "sidebar" => self.toggle_tucked(),
            "home" => self.page = Page::Home,
            "training" => self.page = Page::Training,
            "skills" => self.page = Page::Skills,
            "stats" => self.page = Page::Stats,
            "settings" => self.page = Page::Settings,
            "help" => self.page = Page::Support,
            "swap_audio" => {
                #[cfg(windows)]
                self.audio_swap();
            }
            "replay" => {
                if let Some(s) = self.training.last.as_ref().map(|l| l.scenario.clone()) {
                    self.start_scenario(s);
                } else {
                    self.toast("No exercise played yet.", WARN);
                }
            }
            "mute" => {
                self.settings.feedback.sounds = !self.settings.feedback.sounds;
                self.settings.feedback.ui_sounds = self.settings.feedback.sounds;
                self.toast(if self.settings.feedback.sounds { "Sounds on" } else { "Sounds off" }, GOOD);
                self.save_settings();
            }
            "zoom_in" | "zoom_out" | "zoom_reset" => {
                let z = match id {
                    "zoom_in" => self.settings.ui_zoom + 0.1,
                    "zoom_out" => self.settings.ui_zoom - 0.1,
                    _ => 1.0,
                };
                self.settings.ui_zoom = (z * 10.0).round() / 10.0;
                self.settings.ui_zoom = self.settings.ui_zoom.clamp(0.8, 1.5);
                self.save_settings();
            }
            _ => {}
        }
        super::feedback::play(&self.settings.feedback, super::feedback::Sfx::Tick);
    }

    pub fn shortcuts_card(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        card(ui, "Shortcuts", |ui| {
            ui.label(RichText::new(super::i18n::t("Click a shortcut, then press the keys you want. Esc cancels, Backspace removes it. They work while AimJuster is the active window, never in a game.")).color(DIM()));
            ui.add_space(6.0);
            // Listening for the new keys.
            if let Some(id) = self.shortcut_capture.clone() {
                let got = ui.ctx().input(|i| {
                    i.events.iter().find_map(|e| match e {
                        egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                        _ => None,
                    })
                });
                if let Some((key, m)) = got {
                    match key {
                        Key::Escape => self.shortcut_capture = None,
                        Key::Backspace | Key::Delete => {
                            self.settings.shortcuts.insert(id.clone(), None);
                            self.shortcut_capture = None;
                            self.save_settings();
                        }
                        _ => {
                            let s = Shortcut { key: key_label(key), ctrl: m.command || m.ctrl, shift: m.shift, alt: m.alt };
                            // Plain letters and numbers need Ctrl or Alt (they're for typing).
                            let plain = !s.ctrl && !s.alt && !key_label(key).starts_with('F');
                            if plain {
                                self.toast("Add Ctrl or Alt (plain keys are for typing), or use an F key.", WARN);
                            } else {
                                for (other, name, _) in ACTIONS {
                                    if *other != id && binding(self, other).as_ref() == Some(&s) {
                                        self.settings.shortcuts.insert(other.to_string(), None);
                                        self.toast(format!("{} {}", super::i18n::t("Moved from:"), super::i18n::t(name)), WARN);
                                    }
                                }
                                self.settings.shortcuts.insert(id.clone(), Some(s));
                                self.shortcut_capture = None;
                                self.save_settings();
                                super::feedback::play(&self.settings.feedback, super::feedback::Sfx::Tick);
                            }
                        }
                    }
                }
                ui.ctx().request_repaint();
            }
            egui::Grid::new("shortcuts").num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| {
                for (id, name, _) in ACTIONS {
                    ui.label(super::i18n::s(name));
                    let listening = self.shortcut_capture.as_deref() == Some(*id);
                    let text = if listening {
                        super::i18n::s("Press the keys…")
                    } else {
                        binding(self, id).map(|b| label(&b)).unwrap_or_else(|| super::i18n::s("none"))
                    };
                    let b = egui::Button::new(RichText::new(text).size(14.0).strong().color(if listening { acc } else { TEXT() })).min_size(egui::vec2(130.0, 30.0));
                    if ui.add(b).clicked() {
                        self.shortcut_capture = if listening { None } else { Some(id.to_string()) };
                    }
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
            if ui.small_button(super::i18n::s("Reset all shortcuts")).clicked() {
                self.settings.shortcuts.clear();
                self.shortcut_capture = None;
                self.save_settings();
            }
            ui.label(RichText::new(super::i18n::t("Game mode's own keys (Ctrl+Alt+F9 / F10) work everywhere and are set on the Game mode page.")).size(11.5).color(FAINT()));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_default_key_exists_and_none_repeat() {
        let mut seen = std::collections::HashSet::new();
        for (id, _, d) in ACTIONS {
            let (k, c, s, a) = d.unwrap();
            assert!(to_key(k).is_some(), "{id}: key {k}");
            assert!(seen.insert((k, c, s, a)), "{id} repeats a default");
        }
        assert_eq!(label(&default_of("sidebar").unwrap()), "Ctrl+B");
    }
}
