// SPDX-License-Identifier: MIT
//! Key layout page: a full keyboard and a mouse; click any key or mouse button and give it an
//! action (another key, nothing, a text, a shortcut, an AimJuster function), everywhere or only in
//! one game. The rules from `core::keys` apply: nothing in kernel anti-cheat games, texts and
//! shortcuts only on the desktop, and Ctrl+Alt+End always pauses everything.

use super::theme::*;
use super::App;
use aimjuster::core::keys::{self, Action, AppAction, Binding};
use egui::{Color32, RichText};

/// The action choices in the editor, in order.
const KINDS: [&str; 6] = ["Normal (unchanged)", "Acts as another key", "Does nothing", "Types a text (desktop only)", "Presses a shortcut (desktop only)", "AimJuster function"];
const APP_ACTIONS: [&str; 4] = ["Correction off / on", "Next preset", "Switch to a preset", "Open AimJuster"];

/// Editor state for the selected key.
#[derive(Debug, Clone, Default)]
pub struct LayoutEdit {
    pub key: Option<u32>,
    pub kind: usize,
    pub to: u32,
    pub text: String,
    pub combo: Vec<u32>,
    pub combo_pick: u32,
    pub app: usize,
    pub preset: String,
    pub only: Vec<String>,
}

impl LayoutEdit {
    /// Load what `key` does now (its everywhere-binding, or the first one).
    fn load(&mut self, key: u32, bindings: &[Binding]) {
        *self = LayoutEdit { key: Some(key), to: 0x41, combo_pick: 0xA2, ..Default::default() };
        if let Some(b) = bindings.iter().find(|b| b.key == key && b.only.is_empty()).or_else(|| bindings.iter().find(|b| b.key == key)) {
            self.only = b.only.clone();
            match &b.action {
                Action::Key { to } => {
                    self.kind = 1;
                    self.to = *to;
                }
                Action::Disable => self.kind = 2,
                Action::Text { text } => {
                    self.kind = 3;
                    self.text = text.clone();
                }
                Action::Shortcut { keys } => {
                    self.kind = 4;
                    self.combo = keys.clone();
                }
                Action::App { action } => {
                    self.kind = 5;
                    self.app = match action {
                        AppAction::ToggleCorrection => 0,
                        AppAction::NextPreset => 1,
                        AppAction::Preset { name } => {
                            self.preset = name.clone();
                            2
                        }
                        AppAction::OpenWindow => 3,
                    };
                }
            }
        }
    }

    fn action(&self) -> Option<Action> {
        Some(match self.kind {
            1 => Action::Key { to: self.to },
            2 => Action::Disable,
            3 if !self.text.is_empty() => Action::Text { text: self.text.clone() },
            4 if !self.combo.is_empty() => Action::Shortcut { keys: self.combo.clone() },
            5 => Action::App {
                action: match self.app {
                    0 => AppAction::ToggleCorrection,
                    1 => AppAction::NextPreset,
                    2 if !self.preset.is_empty() => AppAction::Preset { name: self.preset.clone() },
                    3 => AppAction::OpenWindow,
                    _ => return None,
                },
            },
            _ => return None,
        })
    }
}

impl App {
    pub fn page_layout(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Key layout", "Click any key or mouse button and choose what it does: another key, nothing, a text, a shortcut or an AimJuster function, everywhere or only in one game.");
        let mut changed = false;

        if super::keyboard::paused() {
            card(ui, "Paused", |ui| {
                ui.label(RichText::new(crate::app::i18n::s("Ctrl+Alt+End paused every keyboard and mouse-button feature. Your keys work normally until you resume.")).color(WARN));
                if primary(ui, "Resume", acc).clicked() {
                    super::keyboard::set_paused(false);
                }
            });
            ui.add_space(12.0);
        }

        // ------------------------------------------------------------ live input
        // Read by `pump_live_input` every frame (shared with the overlay); here only "press a
        // key": the next real key press picks the key, its target or a shortcut key.
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
        let now = super::rawinput::now();
        for ev in self.live_events.clone() {
            if ev.down && ev.physical && self.layout_capture != 0 {
                match self.layout_capture {
                    1 => {
                        let bindings = self.settings.keys.bindings.clone();
                        self.layout.load(ev.vk, &bindings);
                    }
                    2 => self.layout.to = ev.vk,
                    _ => {
                        if self.layout.combo.len() < 5 && !self.layout.combo.contains(&ev.vk) {
                            self.layout.combo.push(ev.vk);
                        }
                    }
                }
                if self.layout_capture != 3 {
                    self.layout_capture = 0;
                }
            }
        }
        if let Some(start) = self.cps_test {
            if now - start > 5.0 {
                self.cps_test = None;
                let n = self.cps_clicks.len();
                self.cps_result = Some(n as f32 / 5.0);
            }
        }

        self.overlay_card(ui);
        ui.add_space(12.0);
        self.stats_card(ui);
        ui.add_space(12.0);

        // ------------------------------------------------------------ the picture
        let bound = self.settings.keys.bound_keys();
        let sel = self.layout.key;
        let live = self.live_keys.clone();
        let heatmap = self.layout_heatmap;
        let trail: Vec<(f32, f32, f64)> = self.mouse_trail.iter().copied().collect();
        let mpos = self.mouse_pos;
        let mut clicked: Option<u32> = None;
        card(ui, "Keyboard and mouse (live)", |ui| {
            ui.horizontal(|ui| {
                if ui.checkbox(&mut self.settings.keys.bindings_enabled, crate::app::i18n::s("Layout on")).changed() {
                    changed = true;
                }
                ui.checkbox(&mut self.layout_heatmap, crate::app::i18n::s("Heatmap (which keys you press most)"));
                if primary(ui, if self.layout_capture == 1 { "Press any key…" } else { "Pick by pressing a key" }, acc).clicked() {
                    self.layout_capture = if self.layout_capture == 1 { 0 } else { 1 };
                }
            });
            ui.label(RichText::new(crate::app::i18n::s("Keys light up as you press them, here and in any other window. Outlined keys have something set. Ctrl+Alt+End always pauses everything (it can't be rebound).")).size(12.0).color(FAINT()));
            ui.add_space(6.0);
            let rows = keys::layout();
            let units = rows.iter().map(|r| r.iter().map(|k| k.2).sum::<f32>()).fold(0.0f32, f32::max);
            let mouse_w = 150.0;
            let avail = ui.available_width() - mouse_w - 24.0;
            let u = (avail / units).clamp(22.0, 46.0);
            let gap = (u * 0.08).max(2.0);
            let h = u * rows.len() as f32 + u * 0.35;
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h.max(230.0)), egui::Sense::click());
            let p = ui.painter_at(rect);
            let hover = resp.hover_pos();
            let click = if resp.clicked() { resp.interact_pointer_pos() } else { None };
            let lerp = |a: Color32, b: Color32, t: f32| {
                let t = t.clamp(0.0, 1.0);
                let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
                Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
            };
            let mut draw_key = |r: egui::Rect, vk: u32, label: &str, enabled: bool| {
                let is_sel = sel == Some(vk);
                let is_bound = bound.contains(&vk);
                let hot = enabled && hover.map(|h| r.contains(h)).unwrap_or(false);
                let glow = live.glow(vk, now);
                // Pressed keys pop a little and light up; hovered keys rise slightly.
                let r = r.expand(if glow > 0.0 { glow * 1.5 } else if hot { 1.0 } else { 0.0 });
                let base = if !enabled {
                    cl(18, 22, 30, WELL())
                } else if heatmap {
                    let h = live.heat(vk);
                    if h > 0.0 { lerp(Color32::from_rgb(30, 60, 110), Color32::from_rgb(230, 90, 60), h) } else { cl(26, 32, 43, CARD_HI()) }
                } else if hot {
                    cl(40, 48, 62, LINE())
                } else {
                    cl(26, 32, 43, CARD_HI())
                };
                let fill = if is_sel { acc } else { lerp(base, lerp(acc, Color32::WHITE, 0.25), glow) };
                p.rect_filled(r, 5.0, fill);
                if glow > 0.0 {
                    p.rect_stroke(r.expand(2.0 * glow), 7.0, egui::Stroke::new(2.0, acc.linear_multiply(0.6 * glow)));
                }
                p.rect_stroke(r, 5.0, egui::Stroke::new(if is_bound { 1.8 } else { 1.0 }, if is_bound { acc } else { cl(48, 56, 72, LINE()) }));
                let tc = if is_sel || glow > 0.6 { cl(10, 14, 20, on_color(acc)) } else if enabled { TEXT() } else { FAINT() };
                let size = if label.chars().count() > 4 { (u * 0.26).max(9.0) } else { (u * 0.34).max(10.0) };
                p.text(r.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(size), tc);
                if enabled {
                    if let Some(c) = click {
                        if r.contains(c) {
                            clicked = Some(vk);
                        }
                    }
                }
            };
            for (ri, row) in rows.iter().enumerate() {
                let mut x = rect.left();
                let y = rect.top() + ri as f32 * u + if ri > 0 { u * 0.35 } else { 0.0 };
                for &(vk, label, w) in row {
                    let wpx = w * u;
                    if vk != 0 {
                        let r = egui::Rect::from_min_size(egui::pos2(x + gap / 2.0, y + gap / 2.0), egui::vec2(wpx - gap, u - gap));
                        draw_key(r, vk, label, true);
                    }
                    x += wpx;
                }
            }
            // The mouse: left and right click stay as they are (a mistake there could lock you out).
            let mx = rect.right() - mouse_w;
            let my = rect.top() + 6.0;
            let body = egui::Rect::from_min_size(egui::pos2(mx, my), egui::vec2(mouse_w - 10.0, h.max(230.0) - 12.0));
            p.rect_filled(body, 60.0, cl(20, 25, 34, PANEL()));
            p.rect_stroke(body, 60.0, egui::Stroke::new(1.0, cl(48, 56, 72, LINE())));
            let half = body.width() / 2.0;
            let top_h = body.height() * 0.38;
            draw_key(egui::Rect::from_min_size(body.min + egui::vec2(10.0, 10.0), egui::vec2(half - 16.0, top_h - 10.0)), 0x01, "Left", false);
            draw_key(egui::Rect::from_min_size(body.min + egui::vec2(half + 6.0, 10.0), egui::vec2(half - 16.0, top_h - 10.0)), 0x02, "Right", false);
            draw_key(egui::Rect::from_center_size(egui::pos2(body.center().x, body.top() + top_h * 0.55), egui::vec2(22.0, top_h * 0.5)), 0x04, "M", true);
            draw_key(egui::Rect::from_min_size(egui::pos2(body.left() - 4.0, body.top() + top_h + 16.0), egui::vec2(34.0, 30.0)), 0x06, "Fwd", true);
            draw_key(egui::Rect::from_min_size(egui::pos2(body.left() - 4.0, body.top() + top_h + 52.0), egui::vec2(34.0, 30.0)), 0x05, "Back", true);
            // Live movement: a dot that follows your mouse and a fading trail.
            let pc = egui::pos2(body.center().x + 8.0, body.bottom() - 46.0);
            let pr = 32.0;
            p.circle_filled(pc, pr, cl(14, 18, 26, WELL()));
            p.circle_stroke(pc, pr, egui::Stroke::new(1.0, cl(48, 56, 72, LINE())));
            let to = |x: f32, y: f32| pc + egui::vec2(x * pr, y * pr);
            for w in trail.windows(2) {
                let age = ((now - w[1].2) / 0.6).clamp(0.0, 1.0) as f32;
                p.line_segment([to(w[0].0, w[0].1), to(w[1].0, w[1].1)], egui::Stroke::new(2.0, acc.linear_multiply(1.0 - age)));
            }
            p.circle_filled(to(mpos.0, mpos.1), 4.5, acc);
            ui.label(RichText::new(crate::app::i18n::s("Mouse: middle button and the two side buttons (back, forward) can do anything. Left and right click stay as they are, so a mistake can never lock you out.")).size(12.0).color(FAINT()));
        });
        if let Some(vk) = clicked {
            let bindings = self.settings.keys.bindings.clone();
            self.layout.load(vk, &bindings);
        }
        ui.add_space(12.0);

        // ------------------------------------------------------------ the editor
        if let Some(key) = self.layout.key {
            let names: Vec<String> = self.all_presets().iter().map(|p| p.name.clone()).collect();
            let games: Vec<(Vec<String>, String)> = self
                .games()
                .into_iter()
                .filter(|g| !g.exes.is_empty() && !g.exes.iter().any(|e| keys::PROTECTED.contains(&e.to_ascii_lowercase().as_str())))
                .map(|g| (g.exes.iter().map(|e| e.to_ascii_lowercase()).collect(), g.name.clone()))
                .collect();
            let all_keys = keys::pickable_keys();
            let mut save = false;
            let mut remove = false;
            card(ui, &format!("{}", keys::key_name(key)), |ui| {
                let e = &mut self.layout;
                egui::Grid::new("layout-edit").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                    ui.label(RichText::new(crate::app::i18n::s("Does")).color(DIM()));
                    egui::ComboBox::from_id_salt("layout-kind").width(260.0).selected_text(KINDS[e.kind]).show_ui(ui, |ui| {
                        for (i, k) in KINDS.iter().enumerate() {
                            ui.selectable_value(&mut e.kind, i, *k);
                        }
                    });
                    ui.end_row();
                    match e.kind {
                        1 => {
                            ui.label(RichText::new(crate::app::i18n::s("Acts as")).color(DIM()));
                            ui.horizontal(|ui| {
                                egui::ComboBox::from_id_salt("layout-to").width(200.0).selected_text(keys::key_name(e.to)).show_ui(ui, |ui| {
                                    for &k in &all_keys {
                                        ui.selectable_value(&mut e.to, k, keys::key_name(k));
                                    }
                                });
                                if ui.small_button(if self.layout_capture == 2 { "press it now…" } else { "or press it" }).clicked() {
                                    self.layout_capture = if self.layout_capture == 2 { 0 } else { 2 };
                                }
                            });
                            ui.end_row();
                        }
                        3 => {
                            ui.label(RichText::new(crate::app::i18n::s("Text")).color(DIM()));
                            ui.add(egui::TextEdit::singleline(&mut e.text).desired_width(320.0).hint_text("what the key types"));
                            ui.end_row();
                        }
                        4 => {
                            ui.label(RichText::new(crate::app::i18n::s("Shortcut")).color(DIM()));
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(if e.combo.is_empty() { "(add keys)".to_string() } else { e.combo.iter().map(|k| keys::key_name(*k)).collect::<Vec<_>>().join(" + ") }).color(TEXT()));
                                egui::ComboBox::from_id_salt("layout-combo").width(140.0).selected_text(keys::key_name(e.combo_pick)).show_ui(ui, |ui| {
                                    for &k in &all_keys {
                                        ui.selectable_value(&mut e.combo_pick, k, keys::key_name(k));
                                    }
                                });
                                if ui.small_button(crate::app::i18n::s("Add")).clicked() && e.combo.len() < 5 && !e.combo.contains(&e.combo_pick) {
                                    e.combo.push(e.combo_pick);
                                }
                                if !e.combo.is_empty() && ui.small_button(crate::app::i18n::s("Clear")).clicked() {
                                    e.combo.clear();
                                }
                                if ui.small_button(if self.layout_capture == 3 { "done typing" } else { "type it" }).clicked() {
                                    self.layout_capture = if self.layout_capture == 3 { 0 } else { 3 };
                                    if self.layout_capture == 3 {
                                        e.combo.clear();
                                    }
                                }
                            });
                            ui.end_row();
                        }
                        5 => {
                            ui.label(RichText::new(crate::app::i18n::s("Function")).color(DIM()));
                            egui::ComboBox::from_id_salt("layout-app").width(220.0).selected_text(APP_ACTIONS[e.app]).show_ui(ui, |ui| {
                                for (i, a) in APP_ACTIONS.iter().enumerate() {
                                    ui.selectable_value(&mut e.app, i, *a);
                                }
                            });
                            ui.end_row();
                            if e.app == 2 {
                                ui.label(RichText::new(crate::app::i18n::s("Preset")).color(DIM()));
                                egui::ComboBox::from_id_salt("layout-preset").width(220.0).selected_text(if e.preset.is_empty() { "pick one" } else { e.preset.as_str() }).show_ui(ui, |ui| {
                                    for n in &names {
                                        ui.selectable_value(&mut e.preset, n.clone(), n);
                                    }
                                });
                                ui.end_row();
                            }
                        }
                        _ => {}
                    }
                    if e.kind != 0 {
                        ui.label(RichText::new(crate::app::i18n::s("Where")).color(DIM()));
                        let place = match e.only.first() {
                            None => "everywhere".to_string(),
                            Some(o) => format!("only in {}", games.iter().find(|(es, _)| es.contains(o)).map(|(_, n)| n.clone()).unwrap_or_else(|| o.clone())),
                        };
                        egui::ComboBox::from_id_salt("layout-only").width(220.0).selected_text(place).show_ui(ui, |ui| {
                            ui.selectable_value(&mut e.only, Vec::new(), crate::app::i18n::s("everywhere"));
                            for (es, n) in &games {
                                ui.selectable_value(&mut e.only, es.clone(), format!("only in {n}"));
                            }
                        });
                        ui.end_row();
                    }
                });
                let note = match e.kind {
                    3 | 4 => "Texts and shortcuts never run in games (your game list, or anything filling the screen): game macros are banned almost everywhere.",
                    5 => "AimJuster functions work while game mode runs (correction, presets) and from the tray (open). Not in kernel anti-cheat games; there, use Ctrl+Alt+F9 / F10.",
                    1 | 2 => "Not applied in kernel anti-cheat games (VALORANT, FACEIT).",
                    _ => "Choose what the key does, then Save.",
                };
                ui.label(RichText::new(note).size(12.0).color(FAINT()));
                ui.horizontal(|ui| {
                    let ok = e.kind == 0 || e.action().is_some();
                    if primary(ui, if e.kind == 0 { "Set back to normal" } else { "Save" }, acc).clicked() && ok {
                        save = true;
                    }
                    if ui.small_button(crate::app::i18n::s("Close")).clicked() {
                        e.key = None;
                    }
                });
                let _ = &mut remove;
            });
            if save {
                let e = self.layout.clone();
                self.settings.keys.bindings.retain(|b| !(b.key == key && b.only == e.only));
                if let Some(a) = e.action() {
                    self.settings.keys.bindings.push(Binding { key, action: a, only: e.only.clone() });
                    self.toast(format!("{}: {}.", keys::key_name(key), keys::describe(&self.settings.keys.bindings.last().unwrap().action)), GOOD);
                } else {
                    self.toast(format!("{} is back to normal.", keys::key_name(key)), acc);
                }
                changed = true;
            }
            ui.add_space(12.0);
        }

        // ------------------------------------------------------------ live tests
        card(ui, "Live tests: switches and clicks", |ui| {
            let chatter: Vec<(u32, u32)> = {
                let mut v: Vec<(u32, u32)> = self.live_keys.chatter.iter().map(|(k, n)| (*k, *n)).collect();
                v.sort_by(|a, b| b.1.cmp(&a.1));
                v
            };
            let presses: u32 = self.live_keys.presses.values().sum();
            ui.label(RichText::new(format!("Watching every key and mouse button for chatter: a second press within {:.0} ms of letting go, which no finger can do. A worn switch does it and causes double clicks or doubled letters. {} presses checked so far.", super::inputmon::CHATTER_MS, presses)).size(12.5).color(DIM()));
            if chatter.is_empty() {
                ui.label(RichText::new(if presses < 50 { "No chatter yet. Type and click normally for a minute to check every switch you use." } else { "✔ No chatter: your switches are clean." }).color(if presses < 50 { DIM() } else { GOOD }));
            } else {
                for (k, n) in chatter.iter().take(6) {
                    let name = match k {
                        0x01 => "Left click".to_string(),
                        0x02 => "Right click".to_string(),
                        k => keys::key_name(*k),
                    };
                    ui.label(RichText::new(format!("● {name}: {n} bounce{} ({} presses). If it keeps happening, the switch may be wearing out; many mouse apps have a debounce setting.", if *n == 1 { "" } else { "s" }, self.live_keys.presses.get(k).unwrap_or(&0))).color(WARN));
                }
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let running = self.cps_test.is_some();
                if primary(ui, if running { "Click as fast as you can!" } else { "Clicks-per-second test (5 s)" }, acc).clicked() && !running {
                    self.cps_clicks.clear();
                    self.cps_test = Some(now);
                    self.cps_result = None;
                }
                if let Some(start) = self.cps_test {
                    ui.label(RichText::new(format!("{} clicks · {:.1} s left", self.cps_clicks.len(), (5.0 - (now - start)).max(0.0))).font(strong_font(16.0)).color(acc));
                } else if let Some(c) = self.cps_result {
                    ui.label(RichText::new(format!("{c:.1} clicks per second")).font(strong_font(16.0)).color(acc));
                }
                if ui.small_button(crate::app::i18n::s("Reset counts")).clicked() {
                    self.live_keys = Default::default();
                }
            });
            ui.label(RichText::new(crate::app::i18n::s("Only real keyboards and mice count; keys sent by software light up but aren't counted.")).size(12.0).color(FAINT()));
        });
        ui.add_space(12.0);

        // ------------------------------------------------------------ everything set
        card(ui, "Everything set", |ui| {
            if self.settings.keys.bindings.is_empty() {
                ui.label(RichText::new(crate::app::i18n::s("Nothing yet. Click a key above.")).color(DIM()));
            }
            let mut drop = None;
            for (i, b) in self.settings.keys.bindings.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(keys::key_name(b.key)).strong().color(TEXT()));
                    ui.label(RichText::new(keys::describe(&b.action)).color(DIM()));
                    if let Some(o) = b.only.first() {
                        ui.label(RichText::new(format!("only in {o}")).size(12.0).color(acc));
                    }
                    if ui.small_button(crate::app::i18n::s("Remove")).clicked() {
                        drop = Some(i);
                    }
                });
            }
            if let Some(i) = drop {
                self.settings.keys.bindings.remove(i);
                changed = true;
            }
            let older = self.settings.keys.remaps.len() + self.settings.keys.macros.len();
            if older > 0 {
                ui.label(RichText::new(format!("Plus {older} remap / macro entries on the Keyboard & mouse page (a layout setting on the same key wins).")).size(12.0).color(FAINT()));
            }
        });

        if changed {
            self.save_settings();
            self.sync_keyboard();
        }
    }
}
