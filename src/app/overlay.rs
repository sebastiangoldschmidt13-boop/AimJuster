// SPDX-License-Identifier: MIT
//! Live input for the Key layout page and the input overlay, and the overlay itself: a small
//! always-on-top, click-through, transparent window in a screen corner that shows your keys,
//! mouse buttons and mouse movement as you play (for streams, videos or just to see your inputs).
//! It only shows your own input; it never reads a game.
//!
//! Windows gives raw mouse input to one window per program, so the shared mouse reader steps
//! aside while something else needs it (a training round, the Flick page, a pad sweep, the
//! driver test) and comes back afterwards.

use super::inputmon::{KeyEvent, KeyMonitor};
use super::rawinput::RawCapture;
use super::theme::*;
use super::{App, Page};
use egui::{Color32, RichText};

impl App {
    fn live_input_wanted(&self) -> bool {
        self.page == Page::Layout || self.settings.overlay_on || self.settings.stats_on
    }

    /// Something else needs the raw mouse right now.
    fn mouse_busy(&self) -> bool {
        self.trainer.is_some() || self.page == Page::Flick || self.sweep.is_some() || self.driver_test.is_some() || self.curve_test.is_some() || self.arena.is_some() || self.sens_ui.is_recording() || self.mc.is_some() || self.duel.is_some()
    }

    /// Start / stop the readers as needed and feed this frame's input into `live_keys`. Returns
    /// this frame's key events (the layout page uses them for "press a key").
    pub fn pump_live_input(&mut self) -> Vec<KeyEvent> {
        if !self.live_input_wanted() {
            self.key_mon = None;
            self.mouse_mon = None;
            return Vec::new();
        }
        if self.key_mon.is_none() {
            self.key_mon = Some(KeyMonitor::start());
        }
        if self.mouse_busy() {
            self.mouse_mon = None;
        } else if self.mouse_mon.is_none() {
            self.mouse_mon = RawCapture::start().ok();
        }
        let now = super::rawinput::now();
        let key_events = self.key_mon.as_ref().map(|m| m.drain()).unwrap_or_default();
        for ev in &key_events {
            if ev.down && ev.physical && !self.live_keys.held.contains_key(&ev.vk) {
                self.press_times.push_back(ev.t);
            }
            self.live_keys.feed(ev.vk, ev.down, ev.t, ev.physical);
        }
        if let Some(m) = &self.mouse_mon {
            for e in m.drain() {
                let physical = e.device != 0;
                // Raw Input button flags: down / up pairs for left, right, middle, back, forward.
                for (down_bit, vk) in [(0x0001u16, 0x01u32), (0x0004, 0x02), (0x0010, 0x04), (0x0040, 0x05), (0x0100, 0x06)] {
                    if e.buttons & down_bit != 0 {
                        if physical {
                            self.press_times.push_back(e.t);
                            if vk == 0x01 {
                                self.click_times.push_back(e.t);
                                while self.click_times.len() > 64 {
                                    self.click_times.pop_front();
                                }
                            }
                        }
                        self.live_keys.feed(vk, true, e.t, physical);
                        if vk == 0x01 {
                            if let Some(start) = self.cps_test {
                                if e.t - start <= 5.0 {
                                    self.cps_clicks.push(e.t);
                                }
                            }
                        }
                    }
                    if e.buttons & (down_bit << 1) != 0 {
                        self.live_keys.feed(vk, false, e.t, physical);
                    }
                }
                if e.dx != 0 || e.dy != 0 {
                    // Report spacing of a real mouse while it moves: the polling rate.
                    if physical {
                        let dt = (e.t - self.last_mouse_event_t) * 1000.0;
                        if dt > 0.0 && dt < 20.0 {
                            self.mouse_dts.push_back(dt);
                            while self.mouse_dts.len() > 300 {
                                self.mouse_dts.pop_front();
                            }
                        }
                        self.last_mouse_event_t = e.t;
                        self.last_move_t = e.t;
                    }
                    let (x, y) = self.mouse_pos;
                    self.mouse_pos = ((x + e.dx as f32 * 0.02).clamp(-1.0, 1.0), (y + e.dy as f32 * 0.02).clamp(-1.0, 1.0));
                    self.mouse_trail.push_back((self.mouse_pos.0, self.mouse_pos.1, e.t));
                }
            }
        }
        // The dot drifts back to the middle when the mouse rests; the trail fades after 0.6 s.
        self.mouse_pos = (self.mouse_pos.0 * 0.94, self.mouse_pos.1 * 0.94);
        while self.mouse_trail.front().map(|p| now - p.2 > 0.6).unwrap_or(false) || self.mouse_trail.len() > 240 {
            self.mouse_trail.pop_front();
        }
        key_events
    }

    /// Settings card for the overlay (on the Key layout page).
    pub fn overlay_card(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        let mut changed = false;
        card(ui, "Input overlay", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("Your keys, mouse, movement and controller on screen while you play: for streams, videos, or to watch your own inputs. It only shows your input and never reads a game. Games in exclusive full screen draw over it; borderless / windowed full screen shows it.")).size(12.5).color(DIM()));
            ui.horizontal(|ui| {
                changed |= ui.checkbox(&mut self.settings.overlay_on, RichText::new(crate::app::i18n::s("Show the overlay")).size(15.0)).changed();
                ui.add_space(12.0);
                ui.label(RichText::new(crate::app::i18n::s("For")).color(DIM()));
                changed |= ui.selectable_value(&mut self.settings.overlay_obs, false, crate::app::i18n::s("My screen (see-through, click-through)")).changed();
                changed |= ui.selectable_value(&mut self.settings.overlay_obs, true, crate::app::i18n::s("OBS (a window to capture)")).changed();
            });
            ui.add_space(6.0);
            // One click for the common setups: keyboard and mouse, only one of them, or only where
            // the mouse / cursor goes (the movement trail).
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(crate::app::i18n::s("Show")).font(strong_font(15.0)).color(TEXT()));
                ui.add_space(6.0);
                let s = &self.settings;
                let now = (s.overlay_keys, s.overlay_mouse, s.overlay_trail);
                for (label, keys, mouse, trail) in [
                    ("Keyboard and mouse", true, true, true),
                    ("Keyboard only", true, false, false),
                    ("Mouse only (buttons + movement)", false, true, true),
                    ("Cursor movement only", false, false, true),
                ] {
                    let on = now == (keys, mouse, trail);
                    let b = egui::Button::new(RichText::new(label).size(14.0).color(if on { egui::Color32::from_rgb(10, 14, 20) } else { TEXT() })).fill(if on { acc } else { CARD_HI() }).rounding(8.0).min_size(egui::vec2(0.0, 32.0));
                    if ui.add(b).clicked() {
                        self.settings.overlay_keys = keys;
                        self.settings.overlay_mouse = mouse;
                        self.settings.overlay_trail = trail;
                        self.settings.overlay_on = true;
                        changed = true;
                    }
                }
            });
            ui.add_space(8.0);
            egui::Grid::new("overlay-settings").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                ui.label(RichText::new(crate::app::i18n::s("Keys")).color(DIM()));
                ui.horizontal_wrapped(|ui| {
                    let mut keys = if !self.settings.overlay_keys { 3 } else { match self.settings.overlay_style { 2 => 0, 1 => 2, _ => 1 } };
                    let before = keys;
                    for (i, s) in ["WASD only", "Movement + numbers", "Full keyboard", "None"].iter().enumerate() {
                        ui.selectable_value(&mut keys, i, *s);
                    }
                    if keys != before {
                        self.settings.overlay_keys = keys != 3;
                        self.settings.overlay_style = match keys { 0 => 2, 2 => 1, _ => 0 };
                        changed = true;
                    }
                });
                ui.end_row();
                ui.label(RichText::new(crate::app::i18n::s("Also show")).color(DIM()));
                ui.horizontal_wrapped(|ui| {
                    changed |= ui.checkbox(&mut self.settings.overlay_mouse, crate::app::i18n::s("Mouse buttons")).changed();
                    changed |= ui.checkbox(&mut self.settings.overlay_trail, crate::app::i18n::s("Movement trail")).changed();
                    changed |= ui.checkbox(&mut self.settings.overlay_stats, crate::app::i18n::s("Live stats (actions/min, clicks/s)")).changed();
                    changed |= ui.checkbox(&mut self.settings.overlay_pad, crate::app::i18n::s("Controller (when connected)")).changed();
                });
                ui.end_row();
                ui.label(RichText::new(crate::app::i18n::s("Position")).color(DIM()));
                ui.horizontal_wrapped(|ui| {
                    for (i, s) in ["Top left", "Top right", "Bottom left", "Bottom right"].iter().enumerate() {
                        if ui.selectable_label(!self.settings.overlay_custom_pos && self.settings.overlay_corner == i as u8, crate::app::i18n::s(*s)).clicked() {
                            self.settings.overlay_corner = i as u8;
                            self.settings.overlay_custom_pos = false;
                            self.overlay_move = false;
                            changed = true;
                        }
                    }
                    if ui.selectable_label(self.settings.overlay_custom_pos, crate::app::i18n::s("Where I put it")).clicked() {
                        self.settings.overlay_custom_pos = true;
                        changed = true;
                    }
                });
                ui.end_row();
                ui.label("");
                ui.horizontal(|ui| {
                    if self.overlay_move {
                        if primary(ui, "Done moving", acc).clicked() {
                            self.overlay_move = false;
                            changed = true;
                        }
                        ui.label(RichText::new(crate::app::i18n::s("Drag the overlay anywhere (any screen) with the mouse, then press Done.")).color(acc));
                    } else if secondary(ui, "Move it with the mouse").clicked() {
                        self.settings.overlay_on = true;
                        self.settings.overlay_custom_pos = true;
                        self.overlay_move = true;
                        changed = true;
                    }
                });
                ui.end_row();
                ui.label(RichText::new(crate::app::i18n::s("Size")).color(DIM()));
                changed |= ui.add(egui::Slider::new(&mut self.settings.overlay_scale, 0.5..=2.0).fixed_decimals(2).suffix("x")).changed();
                ui.end_row();
                ui.label(RichText::new(crate::app::i18n::s("Opacity")).color(DIM()));
                changed |= ui.add(egui::Slider::new(&mut self.settings.overlay_opacity, 0.3..=1.0).fixed_decimals(2)).changed();
                ui.end_row();
                ui.label(RichText::new(crate::app::i18n::s("Background")).color(DIM()));
                ui.horizontal_wrapped(|ui| {
                    for (v, s) in [(0u8, "Transparent (only keys)"), (3, "Soft panel"), (1, "Green (OBS Chroma Key)"), (2, "Dark")] {
                        changed |= ui.selectable_value(&mut self.settings.overlay_bg, v, s).changed();
                    }
                });
                ui.end_row();
                ui.label(RichText::new(crate::app::i18n::s("Colour")).color(DIM()));
                ui.horizontal_wrapped(|ui| {
                    changed |= ui.selectable_value(&mut self.settings.overlay_color, 0, crate::app::i18n::s("App colour")).changed();
                    for (i, (rgb, name)) in ACCENTS.iter().enumerate() {
                        let c = accent(*rgb);
                        changed |= ui.selectable_value(&mut self.settings.overlay_color, i as u8 + 1, RichText::new(format!("● {name}")).color(c)).changed();
                    }
                });
                ui.end_row();
            });
            if self.settings.overlay_obs {
                ui.label(RichText::new(crate::app::i18n::s("In OBS: Sources → + → Window Capture → window \"[AimJuster.exe]: AimJuster overlay\", Capture Method \"Windows 10 (1903 and up)\" (works even when other windows cover it). With the green background add Filters → Chroma Key (Green). Put the window anywhere, also on a second screen.")).size(12.0).color(DIM()));
                if self.settings.overlay_bg == 0 {
                    ui.label(RichText::new(crate::app::i18n::s("OBS can't see transparency in a window capture: pick Green (with Chroma Key) or Dark.")).size(12.0).color(WARN));
                }
            } else {
                ui.label(RichText::new(crate::app::i18n::s("It keeps running while AimJuster sits in the tray.")).size(12.0).color(FAINT()));
            }
        });
        if changed {
            self.save_settings();
        }
    }

    /// Draw the overlay window (every frame while it's on, also when the main window is in the
    /// tray).
    pub fn show_overlay(&mut self, ctx: &egui::Context) {
        if !self.settings.overlay_on || self.tour.is_some() {
            self.overlay_move = false;
            return;
        }
        // The controller part needs the controller readers.
        if self.settings.overlay_pad && self.pad_reader.is_none() {
            self.pad_reader = Some(super::pad::PadReader::start());
        }
        let pad = if self.settings.overlay_pad { self.pad_reader.as_ref().and_then(|r| r.pads().into_iter().next()).map(|p| p.state) } else { None };
        let s = self.settings.overlay_scale.clamp(0.5, 2.0);
        let style = self.settings.overlay_style;
        let show_keys = self.settings.overlay_keys;
        let show_buttons = self.settings.overlay_mouse;
        let show_trail = self.settings.overlay_trail;
        let show_mouse = show_buttons || show_trail;
        let show_stats = self.settings.overlay_stats;
        let obs = self.settings.overlay_obs;
        let bg = self.settings.overlay_bg;
        let moving = self.overlay_move;
        let keys_w: f32 = if !show_keys { 0.0 } else { match style { 1 => 640.0, 2 => 132.0, _ => 200.0 } };
        let mouse_w: f32 = if show_mouse { 124.0 } else { 0.0 };
        let pad_w: f32 = if pad.is_some() { 190.0 } else { 0.0 };
        let w = ((keys_w + mouse_w + pad_w).max(150.0) + 12.0) * s;
        let h = (if style == 1 && show_keys { 210.0 } else { 170.0 } + if show_stats { 26.0 } else { 0.0 }) * s;
        // Live stats: actions (key presses and clicks) in the last minute, clicks in the last second.
        let now_s = super::rawinput::now();
        while self.press_times.front().map(|t| now_s - t > 60.0).unwrap_or(false) {
            self.press_times.pop_front();
        }
        let apm = self.press_times.len();
        let cps = self.click_times.iter().filter(|t| now_s - **t <= 1.0).count();
        let screen = ctx.input(|i| i.viewport().monitor_size).unwrap_or(egui::vec2(1920.0, 1080.0));
        let pos = if self.settings.overlay_custom_pos {
            egui::pos2(self.settings.overlay_x, self.settings.overlay_y)
        } else {
            let (mx, my_top, my_bottom) = (24.0, 24.0, 72.0);
            match self.settings.overlay_corner {
                0 => egui::pos2(mx, my_top),
                1 => egui::pos2(screen.x - w - mx, my_top),
                2 => egui::pos2(mx, screen.y - h - my_bottom),
                _ => egui::pos2(screen.x - w - mx, screen.y - h - my_bottom),
            }
        };
        let acc = if self.settings.overlay_color == 0 { self.acc() } else { accent(ACCENTS[(self.settings.overlay_color as usize - 1).min(ACCENTS.len() - 1)].0) };
        let opacity = self.settings.overlay_opacity.clamp(0.3, 1.0);
        let live = self.live_keys.clone();
        let trail: Vec<(f32, f32, f64)> = self.mouse_trail.iter().copied().collect();
        let mpos = self.mouse_pos;
        let now = super::rawinput::now();
        // On screen: see-through, on top, clicks pass through (not while you move it). For OBS: a
        // normal window that OBS's Window Capture can grab even when covered (its own viewport, so
        // switching recreates the window).
        let (builder, id) = if obs {
            (egui::ViewportBuilder::default().with_title("AimJuster overlay").with_resizable(false).with_inner_size([w, h]).with_position(pos), "aimjuster-overlay-obs")
        } else {
            (
                egui::ViewportBuilder::default()
                    .with_title("AimJuster overlay")
                    .with_decorations(false)
                    .with_transparent(true)
                    .with_always_on_top()
                    .with_mouse_passthrough(!moving)
                    .with_resizable(false)
                    .with_taskbar(false)
                    .with_active(false)
                    .with_inner_size([w, h])
                    .with_position(pos),
                "aimjuster-overlay",
            )
        };
        let moved_to = ctx.show_viewport_immediate(egui::ViewportId::from_hash_of(id), builder, move |ctx, _class| {
            let mut where_now = None;
            egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
                let rect = ui.max_rect();
                // Moving: drag anywhere on it to move the window.
                if moving {
                    let resp = ui.interact(rect, egui::Id::new("overlay-drag"), egui::Sense::drag());
                    if resp.drag_started() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    ctx.set_cursor_icon(egui::CursorIcon::Move);
                    where_now = ctx.input(|i| i.viewport().outer_rect.map(|r| r.min));
                }
                let p = ui.painter();
                // 0: fully transparent (only the keys and mouse show), 1: green for OBS Chroma Key,
                // 2: dark, 3: a soft see-through panel behind everything.
                match bg {
                    1 => {
                        p.rect_filled(rect, 0.0, Color32::from_rgb(0, 255, 0));
                    }
                    2 => {
                        p.rect_filled(rect, if obs { 0.0 } else { 14.0 * s }, Color32::from_rgb(10, 13, 19));
                    }
                    3 => {
                        p.rect_filled(rect.shrink(1.0), 14.0 * s, Color32::from_rgba_unmultiplied(10, 13, 19, (200.0 * opacity) as u8));
                    }
                    _ => {}
                }
                if moving {
                    p.rect_stroke(rect.shrink(2.0), 14.0 * s, egui::Stroke::new(2.0, acc));
                    p.text(rect.center_bottom() - egui::vec2(0.0, 12.0 * s), egui::Align2::CENTER_CENTER, "drag me", egui::FontId::proportional(12.0 * s), acc);
                }
                if show_stats {
                    p.text(egui::pos2(rect.left() + 14.0 * s, rect.bottom() - 14.0 * s), egui::Align2::LEFT_CENTER, format!("{apm} actions/min   ·   {cps} clicks/s"), egui::FontId::proportional(13.0 * s), Color32::from_rgb(230, 236, 243));
                }
                let alpha = |c: Color32, a: f32| Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (255.0 * a * opacity) as u8);
                let key_fill = |g: f32| if g > 0.0 { alpha(acc, 0.35 + 0.65 * g) } else { alpha(Color32::from_rgb(30, 36, 48), 0.9) };
                // Keys.
                if show_keys {
                    let u = 34.0 * s;
                    let rows: Vec<Vec<(u32, &str, f32)>> = match style {
                        1 => aimjuster::core::keys::layout(),
                        2 => vec![vec![(0, "", 1.0), (0x57, "W", 1.0)], vec![(0x41, "A", 1.0), (0x53, "S", 1.0), (0x44, "D", 1.0)], vec![(0xA0, "Shift", 1.5), (0x20, "Space", 1.5)]],
                        _ => vec![
                            vec![(0x1B, "Esc", 1.0), (0x31, "1", 1.0), (0x32, "2", 1.0), (0x33, "3", 1.0), (0x34, "4", 1.0)],
                            vec![(0x09, "Tab", 1.0), (0x51, "Q", 1.0), (0x57, "W", 1.0), (0x45, "E", 1.0), (0x52, "R", 1.0)],
                            vec![(0xA0, "Shift", 1.0), (0x41, "A", 1.0), (0x53, "S", 1.0), (0x44, "D", 1.0), (0x46, "F", 1.0)],
                            vec![(0xA2, "Ctrl", 1.0), (0x20, "Space", 3.0), (0x43, "C", 1.0)],
                        ],
                    };
                    let units = rows.iter().map(|r| r.iter().map(|k| k.2).sum::<f32>()).fold(0.0f32, f32::max);
                    let ku = if style == 1 { (keys_w * s / units).min(u) } else { u };
                    let (top, left) = (rect.top() + 12.0 * s, rect.left() + 12.0 * s);
                    for (ri, row) in rows.iter().enumerate() {
                        let mut x = left;
                        let y = top + ri as f32 * ku;
                        for &(vk, label, wd) in row {
                            let wpx = wd * ku;
                            if vk != 0 {
                                let g = live.glow(vk, now);
                                let r = egui::Rect::from_min_size(egui::pos2(x + 2.0, y + 2.0), egui::vec2(wpx - 4.0, ku - 4.0)).expand(g * 1.5);
                                p.rect_filled(r, 5.0 * s, key_fill(g));
                                p.rect_stroke(r, 5.0 * s, egui::Stroke::new(1.0, alpha(Color32::from_rgb(70, 80, 100), 0.9)));
                                let size = if label.chars().count() > 3 { 10.0 * s.max(0.8) } else { 13.0 * s.max(0.8) };
                                p.text(r.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(size.min(ku * 0.4)), if g > 0.5 { Color32::from_rgb(10, 14, 20) } else { alpha(TEXT(), 1.0) });
                            }
                            x += wpx;
                        }
                    }
                }
                let stats_h = if show_stats { 26.0 * s } else { 0.0 };
                // Controller: two sticks, triggers, face buttons.
                if let Some(ps) = pad {
                    let x0 = rect.left() + (12.0 + keys_w) * s + 6.0 * s;
                    let area = egui::Rect::from_min_size(egui::pos2(x0, rect.top() + 12.0 * s), egui::vec2(pad_w * s - 12.0 * s, rect.height() - 24.0 * s - stats_h));
                    let sr = (area.height() * 0.22).min(area.width() * 0.16);
                    for (cx, x, y) in [(area.left() + sr + 4.0, ps.lx, ps.ly), (area.left() + 3.0 * sr + 16.0, ps.rx, ps.ry)] {
                        let c = egui::pos2(cx, area.top() + sr + 4.0);
                        p.circle_stroke(c, sr, egui::Stroke::new(1.0, alpha(Color32::from_rgb(70, 80, 100), 0.9)));
                        p.circle_filled(c + egui::vec2(x * sr, -y * sr), 4.0 * s, alpha(acc, 1.0));
                    }
                    for (i, v) in [ps.lt, ps.rt].iter().enumerate() {
                        let bar = egui::Rect::from_min_size(egui::pos2(area.left() + 4.0 + i as f32 * (2.0 * sr + 12.0), area.top() + 2.0 * sr + 16.0), egui::vec2(2.0 * sr, 8.0 * s));
                        p.rect_filled(bar, 3.0, alpha(Color32::from_rgb(36, 43, 57), 0.95));
                        p.rect_filled(egui::Rect::from_min_size(bar.min, egui::vec2(bar.width() * v, bar.height())), 3.0, alpha(acc, 1.0));
                    }
                    use aimjuster::core::pad::btn;
                    let fc = egui::pos2(area.right() - 30.0 * s, area.top() + area.height() * 0.62);
                    for (b, off) in [(btn::NORTH, egui::vec2(0.0, -14.0)), (btn::SOUTH, egui::vec2(0.0, 14.0)), (btn::WEST, egui::vec2(-14.0, 0.0)), (btn::EAST, egui::vec2(14.0, 0.0))] {
                        p.circle_filled(fc + off * s, 6.5 * s, if ps.pressed(b) { alpha(acc, 1.0) } else { alpha(Color32::from_rgb(36, 43, 57), 0.95) });
                    }
                }
                // Mouse: buttons and a movement pad with a fading trail.
                if show_mouse {
                    let mw = 96.0 * s;
                    let mrect = egui::Rect::from_min_size(egui::pos2(rect.right() - mw - 14.0 * s, rect.top() + 12.0 * s), egui::vec2(mw, rect.height() - 24.0 * s - stats_h));
                    p.rect_filled(mrect, 40.0 * s, alpha(Color32::from_rgb(24, 29, 39), 0.95));
                    let bh = mrect.height() * 0.36;
                    let half = mrect.width() / 2.0;
                    if show_buttons {
                        let btn = |r: egui::Rect, vk: u32| {
                            let g = live.glow(vk, now);
                            p.rect_filled(r, 8.0 * s, if g > 0.0 { alpha(acc, 0.35 + 0.65 * g) } else { alpha(Color32::from_rgb(36, 43, 57), 0.95) });
                        };
                        btn(egui::Rect::from_min_size(mrect.min + egui::vec2(6.0 * s, 6.0 * s), egui::vec2(half - 9.0 * s, bh)), 0x01);
                        btn(egui::Rect::from_min_size(mrect.min + egui::vec2(half + 3.0 * s, 6.0 * s), egui::vec2(half - 9.0 * s, bh)), 0x02);
                        btn(egui::Rect::from_center_size(egui::pos2(mrect.center().x, mrect.top() + 6.0 * s + bh * 0.5), egui::vec2(10.0 * s, bh * 0.55)), 0x04);
                        btn(egui::Rect::from_min_size(egui::pos2(mrect.left() - 3.0 * s, mrect.top() + bh + 14.0 * s), egui::vec2(12.0 * s, 18.0 * s)), 0x06);
                        btn(egui::Rect::from_min_size(egui::pos2(mrect.left() - 3.0 * s, mrect.top() + bh + 36.0 * s), egui::vec2(12.0 * s, 18.0 * s)), 0x05);
                    }
                    if show_trail {
                        let pc = egui::pos2(mrect.center().x + 4.0 * s, mrect.bottom() - mrect.height() * 0.28);
                        let pr = (mrect.width() * 0.32).min(mrect.height() * 0.22);
                        p.circle_stroke(pc, pr, egui::Stroke::new(1.0, alpha(Color32::from_rgb(70, 80, 100), 0.9)));
                        let to = |x: f32, y: f32| pc + egui::vec2(x * pr, y * pr);
                        for w2 in trail.windows(2) {
                            let age = ((now - w2[1].2) / 0.6).clamp(0.0, 1.0) as f32;
                            p.line_segment([to(w2[0].0, w2[0].1), to(w2[1].0, w2[1].1)], egui::Stroke::new(2.0 * s, alpha(acc, 1.0 - age)));
                        }
                        p.circle_filled(to(mpos.0, mpos.1), 3.5 * s, alpha(acc, 1.0));
                    }
                }
            });
            where_now
        });
        // Remember where it was dragged to.
        if let Some(p) = moved_to {
            if (p.x - self.settings.overlay_x).abs() > 0.5 || (p.y - self.settings.overlay_y).abs() > 0.5 {
                self.settings.overlay_x = p.x;
                self.settings.overlay_y = p.y;
                self.save_settings();
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
}
