// SPDX-License-Identifier: MIT
//! Sensitivity page: convert hip-fire sensitivity between games, match zoom / ADS by monitor
//! distance, and match a new mouse to the old one with hand swipes. All maths is in
//! `core::sensconv`; this file is the interface only.

use super::theme::*;
use super::trainer::{InputSource, LiveSource};
use super::App;
use aimjuster::core::games::Game;
use aimjuster::core::sensconv::{self, ZOOM_MATCHES};
use egui::RichText;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Swipes kept per mouse (the result uses their average).
const MAX_SWIPES: usize = 3;
/// Swipes shorter than this many counts are thrown away as accidental.
const MIN_COUNTS: f64 = 50.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Which {
    #[default]
    Old,
    New,
}

impl Which {
    fn label(self) -> &'static str {
        match self {
            Which::Old => "old mouse",
            Which::New => "new mouse",
        }
    }
}

/// Shared with the end-of-frame hook, so the mouse reader is dropped as soon as a frame passes
/// without this page being drawn (the user went to another page).
#[derive(Default)]
struct Shared {
    source: Mutex<Option<LiveSource>>,
    /// Set every time the page is drawn; the hook clears it at the end of each frame.
    drawn: AtomicBool,
    /// Set by the hook when it stopped a recording because the page was left.
    left: AtomicBool,
}

/// A swipe being recorded: net movement per physical device, so a second mouse lying on the
/// desk can't add to it.
struct Recording {
    which: Which,
    per_device: HashMap<isize, (i64, i64)>,
}

impl Recording {
    /// Straight-line counts of the device that moved the most (net displacement, so sensor
    /// jitter and small wobbles cancel out instead of adding up).
    fn counts(&self) -> f64 {
        self.per_device.values().map(|(x, y)| (*x as f64).hypot(*y as f64)).fold(0.0, f64::max)
    }
}

#[derive(Default)]
pub struct SensUi {
    seeded: bool,
    // Converter
    a_id: String,
    a_sens: f64,
    a_cm360: f64,
    b_id: String,
    dpi: f64,
    // Zoom
    hip_fov: f64,
    zoom_fov: f64,
    hip_vertical: bool,
    zoom_vertical: bool,
    aspect_w: f64,
    aspect_h: f64,
    // New mouse
    old_swipes: Vec<f64>,
    new_swipes: Vec<f64>,
    new_dpi_now: f64,
    swipe_cm: f64,
    target: Which,
    rec: Option<Recording>,
    note: String,
    shared: Arc<Shared>,
    hooked: bool,
}

impl SensUi {
    /// True while a swipe is being recorded (the mouse reader is open). For other parts of the
    /// app that read the mouse too (e.g. the overlay); not wired up yet.
    #[allow(dead_code)]
    pub fn is_recording(&self) -> bool {
        self.rec.is_some()
    }

    /// Stop recording and close the mouse reader (the swipe is discarded).
    #[allow(dead_code)]
    pub fn stop_recording(&mut self) {
        self.rec = None;
        if let Ok(mut s) = self.shared.source.lock() {
            *s = None;
        }
    }

    fn seed(&mut self, app: &App) {
        if self.seeded {
            return;
        }
        self.seeded = true;
        let st = &app.settings;
        let games = app.games();
        self.a_id = app.game().id;
        self.a_sens = if st.game_sens > 0.0 { st.game_sens } else { 1.0 };
        self.a_cm360 = if app.cm360() > 0.0 { app.cm360() } else { 30.0 };
        self.b_id = games.iter().find(|g| g.id != self.a_id && g.yaw.is_some()).map(|g| g.id.clone()).unwrap_or_else(|| self.a_id.clone());
        self.dpi = if st.dpi > 0.0 { st.dpi } else { 800.0 };
        self.hip_fov = if st.fov_h > 0.0 { st.fov_h } else { 103.0 };
        self.zoom_fov = (self.hip_fov * 0.5).round().max(5.0);
        self.aspect_w = 16.0;
        self.aspect_h = 9.0;
        self.new_dpi_now = self.dpi;
    }

    /// Register the end-of-frame hook once. It only looks at the main window's frames.
    fn hook(&mut self, ctx: &egui::Context) {
        if self.hooked {
            return;
        }
        self.hooked = true;
        let shared = self.shared.clone();
        ctx.on_end_pass(
            "aj_sens_recording",
            Arc::new(move |ctx: &egui::Context| {
                if ctx.viewport_id() != egui::ViewportId::ROOT {
                    return;
                }
                if !shared.drawn.swap(false, Ordering::SeqCst) {
                    if let Ok(mut s) = shared.source.lock() {
                        if s.take().is_some() {
                            shared.left.store(true, Ordering::SeqCst);
                        }
                    }
                }
            }),
        );
    }

    fn start(&mut self, which: Which) {
        self.target = which;
        match LiveSource::start() {
            Ok(src) => {
                if let Ok(mut s) = self.shared.source.lock() {
                    *s = Some(src);
                }
                self.rec = Some(Recording { which, per_device: HashMap::new() });
                self.note.clear();
            }
            Err(e) => {
                self.rec = None;
                self.note = format!("Could not read the mouse: {e}");
            }
        }
    }

    /// Read this frame's counts into the recording.
    fn pump(&mut self) {
        let Some(rec) = &mut self.rec else { return };
        let events = match self.shared.source.lock() {
            Ok(mut s) => match s.as_mut() {
                Some(src) => src.drain(),
                None => Vec::new(),
            },
            Err(_) => Vec::new(),
        };
        for e in events {
            if e.dx == 0 && e.dy == 0 {
                continue;
            }
            let d = rec.per_device.entry(e.device).or_insert((0, 0));
            d.0 += e.dx as i64;
            d.1 += e.dy as i64;
        }
    }

    fn stop(&mut self) {
        self.pump();
        let rec = self.rec.take();
        if let Ok(mut s) = self.shared.source.lock() {
            *s = None;
        }
        let Some(rec) = rec else { return };
        let c = rec.counts();
        if c < MIN_COUNTS {
            self.note = format!("That swipe was only {c:.0} counts, so it was not kept. Move the whole distance and try again.");
            return;
        }
        let list = match rec.which {
            Which::Old => &mut self.old_swipes,
            Which::New => &mut self.new_swipes,
        };
        list.push(c);
        while list.len() > MAX_SWIPES {
            list.remove(0);
        }
        self.note.clear();
    }
}

fn fmt_num(v: f64, decimals: usize) -> String {
    let s = format!("{v:.decimals$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

fn find<'a>(games: &'a [Game], id: &str) -> &'a Game {
    games.iter().find(|g| g.id == id).unwrap_or(&games[0])
}

fn game_combo(ui: &mut egui::Ui, salt: &str, games: &[Game], id: &mut String) -> bool {
    let mut changed = false;
    let name = find(games, id).name.clone();
    egui::ComboBox::from_id_salt(salt).selected_text(name).width(260.0).show_ui(ui, |ui| {
        for g in games {
            if ui.selectable_label(*id == g.id, &g.name).clicked() {
                *id = g.id.clone();
                changed = true;
            }
        }
    });
    changed
}

impl App {
    pub fn page_sensitivity(&mut self, ui: &mut egui::Ui) {
        let mut s = std::mem::take(&mut self.sens_ui);
        s.seed(self);
        s.hook(ui.ctx());
        s.shared.drawn.store(true, Ordering::SeqCst);
        // Space starts / stops a swipe, so you don't drag the mouse to a button (that would add
        // counts). Taken before any button is drawn so a focused button can't fire too, and
        // held-key repeats are swallowed without toggling again.
        let space = !ui.ctx().wants_keyboard_input()
            && ui.input_mut(|i| {
                let mut fresh = false;
                i.events.retain(|e| match e {
                    egui::Event::Key { key: egui::Key::Space, pressed: true, repeat, modifiers, .. } if modifiers.is_none() => {
                        fresh |= !*repeat;
                        false
                    }
                    _ => true,
                });
                fresh
            });
        if s.shared.left.swap(false, Ordering::SeqCst) || (s.rec.is_some() && s.shared.source.lock().map(|g| g.is_none()).unwrap_or(true)) {
            if s.rec.take().is_some() {
                s.note = "The swipe was stopped because you left the page. Record it again.".into();
            }
        }

        heading(ui, "Sensitivity", "Convert between games, match zoom, and match a new mouse.");
        ui.label(RichText::new(crate::app::i18n::s("Everything here is worked out on this computer. No account, nothing is sent anywhere, and AimJuster never moves anything in a game.")).color(DIM()));
        ui.add_space(12.0);

        self.converter_card(ui, &mut s);
        ui.add_space(12.0);
        self.zoom_card(ui, &mut s);
        ui.add_space(12.0);
        self.mouse_card(ui, &mut s, space);

        self.sens_ui = s;
    }

    fn converter_card(&mut self, ui: &mut egui::Ui, s: &mut SensUi) {
        let acc = self.acc();
        let games = self.games();
        card(ui, "Convert between games (hip-fire)", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("Gives the sensitivity in game B that turns the same distance per cm of mouse movement as game A.")).size(12.5).color(DIM()));
            ui.add_space(6.0);
            egui::Grid::new("sens_conv").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                ui.label(RichText::new(crate::app::i18n::s("Game A (from)")).color(DIM()));
                game_combo(ui, "sens_a", &games, &mut s.a_id);
                ui.end_row();
                let a = find(&games, &s.a_id).clone();
                if a.yaw.is_some() {
                    ui.label(RichText::new(format!("A: {}", a.sens_label)).color(DIM()));
                    ui.add(egui::DragValue::new(&mut s.a_sens).range(0.001..=100.0).speed(0.005).max_decimals(4));
                } else {
                    ui.label(RichText::new(crate::app::i18n::s("A: cm per 360° turn")).color(DIM()));
                    ui.add(egui::DragValue::new(&mut s.a_cm360).range(1.0..=300.0).speed(0.1).max_decimals(2));
                }
                ui.end_row();
                ui.label(RichText::new(crate::app::i18n::s("Game B (to)")).color(DIM()));
                game_combo(ui, "sens_b", &games, &mut s.b_id);
                ui.end_row();
                ui.label(RichText::new(crate::app::i18n::s("Mouse DPI")).color(DIM()));
                ui.add(egui::DragValue::new(&mut s.dpi).range(50.0..=32000.0).speed(10.0));
                ui.end_row();
            });
            if ui.small_button(crate::app::i18n::s("Swap A and B")).clicked() {
                let a = find(&games, &s.a_id).clone();
                let b = find(&games, &s.b_id).clone();
                let c = sensconv::convert(a.yaw, s.a_sens, s.a_cm360, b.yaw, s.dpi);
                std::mem::swap(&mut s.a_id, &mut s.b_id);
                if let Some(sb) = c.sens_b {
                    s.a_sens = sb;
                }
                if c.cm360 > 0.0 {
                    s.a_cm360 = c.cm360;
                }
            }
            ui.add_space(8.0);

            let a = find(&games, &s.a_id).clone();
            let b = find(&games, &s.b_id).clone();
            let c = sensconv::convert(a.yaw, s.a_sens, s.a_cm360, b.yaw, s.dpi);
            if c.cm360 <= 0.0 {
                ui.label(RichText::new(crate::app::i18n::s("Enter a sensitivity and DPI above 0.")).color(WARN));
                return;
            }
            ui.horizontal_wrapped(|ui| {
                match c.sens_b {
                    Some(sb) => stat(ui, &format!("{} in {}", b.sens_label, b.name), &fmt_num(sb, 4), "set this in game B", acc),
                    None => stat(ui, &format!("{}: cm/360", b.name), &format!("{:.2} cm", c.cm360), "scale unknown: match this in game", acc),
                }
                stat(ui, "cm per 360° turn", &format!("{:.2}", c.cm360), "same in both games", TEXT());
                stat(ui, "Degrees per count", &format!("{:.5}", c.deg_per_count), "turn per mouse count", TEXT());
                let ea = if a.yaw.is_some() { sensconv::edpi(s.dpi, s.a_sens) } else { 0.0 };
                let eb = c.sens_b.map(|sb| sensconv::edpi(s.dpi, sb)).unwrap_or(0.0);
                let show = |v: f64| if v > 0.0 { format!("{v:.0}") } else { "-".into() };
                stat(ui, "eDPI  A / B", &format!("{} / {}", show(ea), show(eb)), "DPI x sens, only comparable in one game", TEXT());
            });
            if c.sens_b.is_none() {
                ui.label(RichText::new(format!("{} has no known sensitivity scale. Change its setting until a full turn takes {:.2} cm of mouse movement.", b.name, c.cm360)).size(12.5).color(DIM()));
            }
            ui.label(RichText::new(b.note.clone()).size(12.0).color(FAINT()));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if primary(ui, "Use as my game", acc).clicked() {
                    self.settings.game_id = b.id.clone();
                    self.settings.dpi = s.dpi;
                    self.settings.cm360 = c.cm360;
                    if let Some(sb) = c.sens_b {
                        self.settings.game_sens = sb;
                    }
                    self.save_settings();
                }
                ui.label(RichText::new(format!("Sets your setup to {} at {} DPI ({:.2} cm/360).", b.name, fmt_num(s.dpi, 0), c.cm360)).size(12.0).color(FAINT()));
            });
        });
    }

    fn zoom_card(&mut self, ui: &mut egui::Ui, s: &mut SensUi) {
        let acc = self.acc();
        card(ui, "Zoom / ADS matching", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("Enter the field of view without zoom and while aiming down sights or scoped. You can find both in the game's settings or its wiki.")).size(12.5).color(DIM()));
            ui.add_space(6.0);
            let axis = |ui: &mut egui::Ui, salt: &str, vertical: &mut bool| {
                egui::ComboBox::from_id_salt(salt).selected_text(if *vertical { "vertical" } else { "horizontal" }).width(110.0).show_ui(ui, |ui| {
                    ui.selectable_value(vertical, false, crate::app::i18n::s("horizontal"));
                    ui.selectable_value(vertical, true, crate::app::i18n::s("vertical"));
                });
            };
            egui::Grid::new("sens_zoom").num_columns(3).spacing([16.0, 10.0]).show(ui, |ui| {
                ui.label(RichText::new(crate::app::i18n::s("Hip-fire FOV")).color(DIM()));
                ui.add(egui::DragValue::new(&mut s.hip_fov).range(1.0..=179.0).speed(0.5).max_decimals(2).suffix("°"));
                axis(ui, "sens_hip_axis", &mut s.hip_vertical);
                ui.end_row();
                ui.label(RichText::new(crate::app::i18n::s("Zoomed FOV")).color(DIM()));
                ui.add(egui::DragValue::new(&mut s.zoom_fov).range(1.0..=179.0).speed(0.5).max_decimals(2).suffix("°"));
                axis(ui, "sens_zoom_axis", &mut s.zoom_vertical);
                ui.end_row();
                if s.hip_vertical || s.zoom_vertical {
                    ui.label(RichText::new(crate::app::i18n::s("Screen aspect")).color(DIM()));
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut s.aspect_w).range(1.0..=64.0).speed(0.1).max_decimals(2));
                        ui.label(":");
                        ui.add(egui::DragValue::new(&mut s.aspect_h).range(1.0..=64.0).speed(0.1).max_decimals(2));
                    });
                    ui.end_row();
                }
            });
            let aspect = if s.aspect_h > 0.0 { s.aspect_w / s.aspect_h } else { 16.0 / 9.0 };
            let to_h = |fov: f64, vertical: bool| if vertical { sensconv::hfov_from_vfov(fov, aspect) } else { fov };
            let hip = to_h(s.hip_fov, s.hip_vertical);
            let zoom = to_h(s.zoom_fov, s.zoom_vertical);
            if s.hip_vertical || s.zoom_vertical {
                ui.label(RichText::new(format!("Horizontal: hip-fire {hip:.2}°, zoomed {zoom:.2}°.")).size(12.0).color(FAINT()));
            }
            if !(hip > 0.0 && hip < 180.0 && zoom > 0.0 && zoom < 180.0) {
                ui.label(RichText::new(crate::app::i18n::s("Both FOVs must be between 0° and 180° horizontally.")).color(WARN));
                return;
            }
            ui.add_space(8.0);
            let hip_cm = self.cm360();
            egui::Grid::new("sens_zoom_table").num_columns(4).spacing([18.0, 8.0]).striped(true).show(ui, |ui| {
                ui.label(RichText::new(crate::app::i18n::s("Match")).color(DIM()));
                ui.label(RichText::new(crate::app::i18n::s("Multiplier")).color(DIM()));
                ui.label(RichText::new(crate::app::i18n::s("Zoomed cm/360")).color(DIM()));
                ui.label(RichText::new(crate::app::i18n::s("What it means")).color(DIM()));
                ui.end_row();
                for m in &ZOOM_MATCHES {
                    let k = sensconv::zoom_multiplier(m, hip, zoom);
                    ui.label(RichText::new(m.name).color(TEXT()));
                    ui.label(RichText::new(format!("{k:.4}")).strong().color(acc));
                    ui.label(RichText::new(if hip_cm > 0.0 && k > 0.0 { format!("{:.1}", hip_cm / k) } else { "-".into() }).color(DIM()));
                    ui.add(egui::Label::new(RichText::new(m.explain).size(12.0).color(DIM())).wrap());
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new(crate::app::i18n::s("Multiplier = zoomed turn per count divided by hip-fire turn per count. Zoomed cm/360 uses your setup's hip-fire cm/360.")).size(12.0).color(FAINT()));
            ui.add_space(4.0);
            egui::Frame::none().fill(WARN.linear_multiply(0.12)).rounding(8.0).inner_margin(egui::Margin::symmetric(12.0, 8.0)).show(ui, |ui| {
                ui.label(RichText::new(crate::app::i18n::s("Set your game's own ADS or scope sensitivity setting to the number you pick. AimJuster has no per-game ADS data, and games use different formulas: some already scale ADS by the FOV, so the same number can feel different. Check it in game.")).size(12.5).color(WARN));
            });
        });
    }

    fn mouse_card(&mut self, ui: &mut egui::Ui, s: &mut SensUi, space: bool) {
        let acc = self.acc();
        if space {
            if s.rec.is_some() {
                s.stop();
            } else {
                s.start(s.target);
            }
        }
        s.pump();
        if s.rec.is_some() {
            ui.ctx().request_repaint();
        }
        card(ui, "Match a new mouse", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("Measure by hand how many counts each mouse sends for the same movement, then set the new one to feel the same. Only raw counts are read, and only while recording.")).size(12.5).color(DIM()));
            ui.label(RichText::new(crate::app::i18n::s("Pick a fixed distance: from one edge of the mousepad to the other, or along a ruler. Press Space, move the mouse that distance in a straight line, press Space again. Up to 3 swipes per mouse are averaged.")).size(12.5).color(DIM()));
            if !cfg!(windows) && super::rawinput::input_note().starts_with("Window") {
                ui.label(RichText::new(crate::app::i18n::s("The mouse is read through the window here, which can include pointer acceleration. Turn acceleration off or the result will be wrong.")).size(12.0).color(WARN));
            }
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                for (i, which) in [Which::Old, Which::New].into_iter().enumerate() {
                    let ui = &mut cols[i];
                    let title = match which {
                        Which::Old => "Step 1: old mouse",
                        Which::New => "Step 2: new mouse",
                    };
                    ui.label(RichText::new(title).font(strong_font(15.0)).color(TEXT()));
                    if which == Which::Old {
                        ui.label(RichText::new(format!("At its usual DPI ({} in your setup).", fmt_num(self.settings.dpi, 0))).size(12.0).color(FAINT()));
                    } else {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(crate::app::i18n::s("DPI it is set to now")).size(12.5).color(DIM()));
                            ui.add(egui::DragValue::new(&mut s.new_dpi_now).range(50.0..=32000.0).speed(10.0));
                        });
                    }
                    let recording_this = s.rec.as_ref().map(|r| r.which == which).unwrap_or(false);
                    let recording_other = s.rec.is_some() && !recording_this;
                    ui.horizontal(|ui| {
                        if recording_this {
                            if primary(ui, "Stop (Space)", BAD).clicked() {
                                s.stop();
                            }
                        } else {
                            let label = format!("Start {} swipe", which.label());
                            let r = ui.add_enabled_ui(!recording_other, |ui| secondary(ui, &label)).inner;
                            if r.clicked() {
                                s.start(which);
                            }
                            if s.target == which && s.rec.is_none() {
                                pill(ui, "Space starts this", acc);
                            }
                        }
                    });
                    if let Some(rec) = s.rec.as_ref().filter(|_| recording_this) {
                        ui.label(RichText::new(format!("{:.0} counts", rec.counts())).font(strong_font(22.0)).color(acc));
                        ui.label(RichText::new(crate::app::i18n::s("Recording. Move the whole distance, then press Space.")).size(12.0).color(DIM()));
                    }
                    let list = match which {
                        Which::Old => &s.old_swipes,
                        Which::New => &s.new_swipes,
                    };
                    if list.is_empty() {
                        ui.label(RichText::new(crate::app::i18n::s("No swipes yet.")).size(12.0).color(FAINT()));
                    } else {
                        let shown: Vec<String> = list.iter().map(|c| format!("{c:.0}")).collect();
                        ui.label(RichText::new(format!("Swipes: {}", shown.join("  ·  "))).color(DIM()));
                        let sp = sensconv::spread(list);
                        let avg = sensconv::mean_counts(list);
                        ui.label(RichText::new(format!("Average {avg:.0} counts")).color(TEXT()));
                        if sp > 0.08 {
                            ui.label(RichText::new(format!("The swipes differ by {:.0}%. Use a firm start and end point and record again.", sp * 100.0)).size(12.0).color(WARN));
                        }
                    }
                    let mut clear = false;
                    if !list.is_empty() && !recording_this && ui.small_button(crate::app::i18n::s("Clear")).clicked() {
                        clear = true;
                    }
                    if clear {
                        match which {
                            Which::Old => s.old_swipes.clear(),
                            Which::New => s.new_swipes.clear(),
                        }
                    }
                }
            });
            if !s.note.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(s.note.clone()).size(12.5).color(WARN));
            }
            // Space moves on to the new mouse once the old one has a swipe.
            if s.rec.is_none() && s.target == Which::Old && s.old_swipes.len() >= MAX_SWIPES && s.new_swipes.is_empty() {
                s.target = Which::New;
            }
            ui.add_space(10.0);
            let old = sensconv::mean_counts(&s.old_swipes);
            let new = sensconv::mean_counts(&s.new_swipes);
            match sensconv::match_mouse(old, new, s.new_dpi_now, self.settings.dpi_step) {
                None => {
                    ui.label(RichText::new(crate::app::i18n::s("Record at least one swipe with each mouse to see the result.")).color(DIM()));
                }
                Some(m) => {
                    let faster = (m.ratio - 1.0) * 100.0;
                    let how = if faster.abs() < 0.5 { "about the same as".to_string() } else if faster > 0.0 { format!("{faster:.1}% more counts than") } else { format!("{:.1}% fewer counts than", -faster) };
                    ui.label(RichText::new(format!("The new mouse sends {how} the old one for the same hand movement.")).color(TEXT()));
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        stat(ui, "Count ratio (new / old)", &format!("{:.3}", m.ratio), "real DPI difference", TEXT());
                        let step = self.settings.dpi_step;
                        let hint = if step > 0.0 { format!("exact {:.0}, step {}", m.exact_dpi, fmt_num(step, 0)) } else { format!("exact {:.0}", m.exact_dpi) };
                        stat(ui, "Set the new mouse to", &format!("{} DPI", fmt_num(m.rounded_dpi, 0)), &hint, acc);
                        let sens_hint = if self.game().yaw.is_some() && self.settings.game_sens > 0.0 {
                            format!("{} → {}", fmt_num(self.settings.game_sens, 4), fmt_num(self.settings.game_sens * m.sens_factor, 4))
                        } else {
                            "multiply your in-game sens".to_string()
                        };
                        stat(ui, "Or keep its DPI: sens x", &format!("{:.4}", m.sens_factor), &sens_hint, TEXT());
                    });
                    if (m.sens_after_rounding - 1.0).abs() > 0.002 {
                        ui.label(RichText::new(format!("At {} DPI the feel is {:.1}% off because of rounding. Multiply your in-game sensitivity by {:.4} to remove it.", fmt_num(m.rounded_dpi, 0), (1.0 / m.sens_after_rounding - 1.0) * 100.0, m.sens_after_rounding)).size(12.0).color(DIM()));
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(crate::app::i18n::s("Swipe length (optional, cm)")).size(12.5).color(DIM()));
                        ui.add(egui::DragValue::new(&mut s.swipe_cm).range(0.0..=200.0).speed(0.1).max_decimals(1));
                        let co = sensconv::measured_cpi(old, s.swipe_cm);
                        let cn = sensconv::measured_cpi(new, s.swipe_cm);
                        if co > 0.0 && cn > 0.0 {
                            ui.label(RichText::new(format!("Measured: old {co:.0} DPI, new {cn:.0} DPI")).size(12.5).color(TEXT()));
                        }
                    });
                }
            }
        });
    }
}
