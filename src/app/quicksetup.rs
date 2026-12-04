// SPDX-License-Identifier: MIT
//! Quick setup: one short guided flow after the welcome screen that sets up everything that
//! matters, one step at a time: language, look, your game and sensitivity, your devices, how it
//! should feel (sounds), then done (with the tour offered). Each step slides in from the side
//! you're heading, its parts glide up one after another, a labelled track shows where you are,
//! Enter / → goes on and ← goes back, with a soft tick. Every step can be skipped; run it again
//! from Settings.

use super::onboard;
use super::theme::*;
use super::App;
use aimjuster::core::design::Design;
use aimjuster::core::store::{HitSound, SoundLevels};
use egui::{vec2, RichText};

const STEPS: [(&str, &str, &str); 6] = [
    ("Language", "Your language", "Pick the language for AimJuster. You can change it any time in Settings."),
    ("Look", "Your look", "Pick a design. Each has its own colours and motion; change it any time on the Design page."),
    ("Game", "Your game", "Pick your game, mouse DPI and in-game sensitivity, so every round turns exactly like your game."),
    ("Devices", "Your devices", "AimJuster looks for your mouse, keyboard and controller. Nothing to do here unless one is missing."),
    ("Feel", "How it should feel", "Sounds for hits, stars and new bests. Pick a style and a volume; you'll hear each one."),
    ("Done", "All set", "That's everything. Take the one-minute tour, or jump straight in."),
];

#[derive(Clone, Copy, Default)]
struct Anim {
    step: usize,
    since: f64,
    dir: f32,
}

impl App {
    /// The quick setup, full window. Returns true while it shows.
    pub fn quick_setup(&mut self, ctx: &egui::Context) -> bool {
        let Some(step) = self.setup_step else { return false };
        let acc = self.acc();
        let now = ctx.input(|i| i.time);
        let still = self.settings.reduce_motion || self.tour.is_some();
        let id = egui::Id::new("qs-anim");
        let mut an: Anim = ctx.data(|d| d.get_temp(id)).unwrap_or(Anim { step, since: now, dir: 1.0 });
        if an.step != step {
            an = Anim { step, since: now, dir: if step > an.step { 1.0 } else { -1.0 } };
        }
        ctx.data_mut(|d| d.insert_temp(id, an));
        let k = onboard::entrance(now, an.since, 0.0, still);
        if k < 1.0 || step == STEPS.len() - 1 && now - an.since < 1.6 {
            ctx.request_repaint();
        }
        onboard::ambient(ctx, acc, now, still);
        let mut go: Option<Option<usize>> = None;
        let mut tour = false;
        // Keys: Enter or → next, ← back (not while typing in a box).
        if !ctx.wants_keyboard_input() && ctx.memory(|m| m.focused().is_none()) {
            let (next, back) = ctx.input(|i| (i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::ArrowRight), i.key_pressed(egui::Key::ArrowLeft)));
            if next && step + 1 < STEPS.len() {
                go = Some(Some(step + 1));
            } else if back && step > 0 {
                go = Some(Some(step - 1));
            }
        }
        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            ui.add_space((ui.available_height() * 0.05).max(12.0));
            let labels: Vec<String> = STEPS.iter().map(|s| super::i18n::s(s.0)).collect();
            onboard::track(ui, &labels, step, k, acc);
            ui.add_space(10.0);
            let w = 640.0f32.min(ui.available_width() - 40.0);
            ui.horizontal(|ui| {
                // The step slides in from the side you're heading and fades in.
                ui.add_space(((ui.available_width() - w) / 2.0).max(0.0) + (1.0 - k) * 36.0 * an.dir);
                ui.set_opacity(0.1 + 0.9 * k);
                egui::Frame::none().fill(card_fill()).stroke(egui::Stroke::new(1.0, LINE())).rounding(16.0).inner_margin(28.0).show(ui, |ui| {
                    ui.set_width(w - 56.0);
                    ui.vertical(|ui| {
                        let (_, title, body) = STEPS[step];
                        let e1 = onboard::entrance(now, an.since, 0.05, still);
                        let e2 = onboard::entrance(now, an.since, 0.12, still);
                        let e3 = onboard::entrance(now, an.since, 0.2, still);
                        onboard::rise(ui, e1, |ui| ui.label(RichText::new(super::i18n::t(title)).font(strong_font(26.0))));
                        onboard::rise(ui, e2, |ui| ui.label(RichText::new(super::i18n::t(body)).color(DIM())));
                        ui.add_space(14.0);
                        onboard::rise(ui, e3, |ui| self.setup_step_body(ui, step, now - an.since, acc, &mut go, &mut tour));
                        ui.add_space(18.0);
                        ui.horizontal(|ui| {
                            if step > 0 && secondary(ui, "← Back").clicked() {
                                go = Some(Some(step - 1));
                            }
                            if step + 1 < STEPS.len() && primary(ui, "Next →", acc).clicked() {
                                go = Some(Some(step + 1));
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if step + 1 < STEPS.len() && ui.link(super::i18n::t("Skip setup")).clicked() {
                                    go = Some(None);
                                }
                                ui.label(RichText::new(format!("{} / {}", step + 1, STEPS.len())).size(12.0).color(FAINT()));
                            });
                        });
                    });
                });
            });
            ui.add_space(10.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(super::i18n::t("Enter or → for the next step, ← to go back.")).size(11.5).color(FAINT()));
            });
        });
        match go {
            Some(Some(n)) => {
                self.setup_step = Some(n);
                let mut f = self.settings.feedback.clone();
                f.ui_sounds = true;
                super::feedback::play(&f, super::feedback::Sfx::Tick);
                if n == STEPS.len() - 1 {
                    super::feedback::play(&self.settings.feedback, super::feedback::Sfx::Stars(3));
                }
            }
            Some(None) => {
                self.setup_step = None;
                self.settings.quick_setup_done = true;
                self.save_settings();
                if tour {
                    super::tutorial::start(self);
                } else {
                    self.settings.tutorial_done = true;
                    self.page = super::Page::Training;
                }
            }
            None => {}
        }
        true
    }

    fn setup_step_body(&mut self, ui: &mut egui::Ui, step: usize, shown_for: f64, acc: egui::Color32, go: &mut Option<Option<usize>>, tour: &mut bool) {
        match step {
            0 => {
                let cur = self.settings.layout.lang.clone();
                let mut pick = None;
                egui::Grid::new("qs-langs").num_columns(3).spacing([10.0, 6.0]).show(ui, |ui| {
                    for (n, (code, _)) in super::i18n::LANGS.iter().enumerate() {
                        if ui.selectable_label(cur == *code, super::i18n::picker_name(code)).clicked() {
                            pick = Some(code.to_string());
                        }
                        if n % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
                if let Some(code) = pick {
                    self.settings.layout.lang = code.clone();
                    super::i18n::set(&code);
                    super::theme::install_fonts(ui.ctx(), &self.settings.layout.font, &self.dir);
                    self.save_settings();
                }
                ui.label(RichText::new(super::i18n::t("Translations are made by machine and not yet checked by native speakers. Spotted a mistake? Report it on GitHub.")).size(11.5).color(FAINT()));
            }
            1 => {
                let mut pick = None;
                egui::Grid::new("qs-designs").num_columns(3).spacing([10.0, 8.0]).show(ui, |ui| {
                    for (n, d) in Design::ALL.iter().enumerate() {
                        let on = self.settings.design.design == *d;
                        let r = ui.selectable_label(on, RichText::new(d.name()).size(14.0)).on_hover_text(super::i18n::t(d.blurb()));
                        if r.clicked() {
                            pick = Some(*d);
                        }
                        if n % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
                ui.label(RichText::new(super::i18n::t(self.settings.design.design.blurb())).size(12.5).color(DIM()));
                if let Some(d) = pick {
                    self.settings.design.design = d;
                    self.restyle(ui.ctx());
                    self.save_settings();
                    super::feedback::play(&self.settings.feedback, super::feedback::Sfx::Hit { combo: 0 });
                }
            }
            2 => {
                self.setup_fields(ui);
            }
            3 => {
                if self.devices.detected.is_none() {
                    self.devices.detected = Some(super::devices::detect());
                }
                let found = self.devices.detected.clone().unwrap_or_default();
                if found.is_empty() {
                    ui.label(RichText::new(super::i18n::t("No devices found automatically; you can pick yours later in Settings.")).color(DIM()));
                }
                for (i, d) in found.iter().enumerate() {
                    // Each found device glides in a moment after the one before.
                    let e = onboard::entrance(ui.ctx().input(|x| x.time), ui.ctx().input(|x| x.time) - shown_for, 0.25 + i as f64 * 0.12, self.settings.reduce_motion);
                    onboard::rise(ui, e, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("✔").color(GOOD));
                            let matched = super::devices_db::match_device(d).map(|e| format!(" · {}", e.name())).unwrap_or_default();
                            ui.label(RichText::new(format!("{}{matched}", d.name())).size(14.0));
                        });
                    });
                }
            }
            4 => {
                let f = &mut self.settings.feedback;
                let mut changed = false;
                changed |= ui.checkbox(&mut f.sounds, super::i18n::s("Sounds in training")).changed();
                ui.horizontal(|ui| {
                    for (name, style, lv) in [
                        ("Arcade", HitSound::Pop, SoundLevels::default()),
                        ("Soft", HitSound::Tick, SoundLevels { hit: 0.6, miss: 0.3, done: 0.7, stars: 0.7, best: 0.8, ui: 0.4 }),
                        ("Focus (no misses)", HitSound::Click, SoundLevels { hit: 0.8, miss: 0.0, done: 0.8, stars: 0.8, best: 1.0, ui: 0.0 }),
                    ] {
                        let on = f.hit_sound == style && f.levels == lv;
                        if ui.selectable_label(on, RichText::new(super::i18n::s(name)).size(14.0)).clicked() {
                            f.hit_sound = style;
                            f.levels = lv;
                            f.sounds = true;
                            changed = true;
                            super::feedback::play(f, super::feedback::Sfx::Hit { combo: 2 });
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(super::i18n::s("Volume")).color(DIM()));
                    let mut pct = (f.volume * 100.0).round();
                    let r = ui.add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix("%"));
                    if r.changed() {
                        f.volume = pct / 100.0;
                        changed = true;
                    }
                    if r.drag_stopped() {
                        super::feedback::play(f, super::feedback::Sfx::Hit { combo: 0 });
                    }
                    if ui.small_button(super::i18n::s("Play")).clicked() {
                        super::feedback::play(f, super::feedback::Sfx::Best);
                    }
                });
                changed |= ui.checkbox(&mut f.ui_sounds, super::i18n::s("Soft tick when you change page")).changed();
                if changed {
                    self.save_settings();
                }
            }
            _ => {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 96.0), egui::Sense::hover());
                onboard::check_mark(ui.painter(), rect.center(), 38.0, if self.settings.reduce_motion { 2.0 } else { shown_for as f32 }, acc);
                ui.add_space(6.0);
                // What you picked, so you can see it's all set.
                let lang = super::i18n::picker_name(&self.settings.layout.lang);
                let game = self.game().name.clone();
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(format!("{lang}  ·  {}  ·  {game} · {:.0} DPI  ·  {}", self.settings.design.design.name(), self.settings.dpi, if self.settings.feedback.sounds { super::i18n::s("sounds on") } else { super::i18n::s("sounds off") })).size(12.5).color(DIM()));
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if primary(ui, "Take the tour", acc).clicked() {
                        *tour = true;
                        *go = Some(None);
                    }
                    if secondary(ui, "Start training").clicked() {
                        *go = Some(None);
                    }
                    if secondary(ui, &super::video_tour::button_label()).clicked() {
                        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("open-video-tour"), true));
                    }
                });
            }
        }
    }
}
