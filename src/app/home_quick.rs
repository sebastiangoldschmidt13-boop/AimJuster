// SPDX-License-Identifier: MIT
//! Home: what is on right now (driver, curve, game mode, overlay, start with Windows) and one-click
//! tiles for the tools people use most.

use super::theme::*;
use super::{App, Page};
use aimjuster::core::rawaccel::DriverStatus;
use egui::{Color32, RichText};

/// A tile: title, one line under it; grows a little and lights its border on hover.
fn tile(ui: &mut egui::Ui, title: &str, sub: &str, acc: Color32, width: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 62.0), egui::Sense::click());
    let hover = ui.ctx().animate_bool(egui::Id::new(("tile", title)), resp.hovered());
    let r = rect.expand(1.5 * hover);
    let p = ui.painter();
    p.rect_filled(r, 10.0, CARD_HI());
    p.rect_stroke(r, 10.0, egui::Stroke::new(1.0 + hover, if hover > 0.0 { acc.linear_multiply(0.4 + 0.6 * hover) } else { LINE() }));
    p.text(r.left_top() + egui::vec2(14.0, 18.0), egui::Align2::LEFT_CENTER, title, strong_font(14.5), TEXT());
    p.text(r.left_top() + egui::vec2(14.0, 41.0), egui::Align2::LEFT_CENTER, sub, egui::FontId::proportional(11.5), DIM());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

impl App {
    pub fn home_quick(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        card(ui, "Right now", |ui| {
            // Status chips.
            ui.horizontal_wrapped(|ui| {
                if !cfg!(windows) {
                    let note = super::rawinput::input_note();
                    pill(ui, if note.is_empty() { "Mouse is read when a round starts" } else if note.starts_with("Window") { "Mouse: window fallback" } else { "Mouse: exact counts" }, DIM());
                    return;
                }
                let (t, c) = match self.ra.status {
                    DriverStatus::Running => ("Raw Accel running", GOOD),
                    DriverStatus::Installed => ("Raw Accel: restart needed", WARN),
                    _ => ("No mouse driver yet", WARN),
                };
                pill(ui, t, c);
                let g = self.active.gain();
                pill(ui, &match self.active.flick {
                    Some(f) if f.points.is_some() => "AimJuster Curve on".to_string(),
                    Some(f) => format!("Flick curve x{:.2}–x{:.2}", f.slow, f.fast),
                    None if g.curve.is_some() => "Distance correction on".to_string(),
                    None => "No speed curve".to_string(),
                }, if g.is_some() { acc } else { DIM() });
                if self.active.angle_snap > 0.0 {
                    pill(ui, &format!("Straight lines {:.0}°", self.active.angle_snap), acc);
                }
                pill(ui, if self.live.is_some() { "Game mode on" } else { "Game mode off" }, if self.live.is_some() { GOOD } else { DIM() });
                pill(ui, if self.settings.overlay_on { "Overlay on" } else { "Overlay off" }, if self.settings.overlay_on { acc } else { DIM() });
                pill(ui, if self.settings.start_with_windows { "Starts with Windows" } else { "Doesn't start with Windows" }, if self.settings.start_with_windows { GOOD } else { DIM() });
                if super::keyboard::paused() {
                    pill(ui, "Keys paused (Ctrl+Alt+End)", WARN);
                }
            });
            ui.add_space(10.0);
            // Tiles, four per row.
            let cols = 4.0;
            let w = ((ui.available_width() - 10.0 * (cols - 1.0)) / cols).max(150.0);
            let overlay_label = if self.settings.overlay_on { "Input overlay (on)" } else { "Input overlay" };
            let all: [(&str, &str, u8); 8] = [
                ("Find my sensitivity", "60 targets, 5 sensitivities mixed", 0),
                ("Calibrate", "measure your aim by direction", 1),
                ("Test my curve", "proof the driver applies it", 2),
                ("Measure mousepad", "pad size and true DPI", 3),
                ("Key layout", "any action on any key", 4),
                (overlay_label, "keyboard, mouse or cursor · screen / OBS", 5),
                ("Controller", "live view, drift, deadzone", 6),
                ("Check everything", "every end-to-end check", 7),
            ];
            // Linux and macOS: only the tiles whose tools work there.
            let tiles: Vec<(&str, &str, u8)> = all.into_iter().filter(|t| cfg!(windows) || [0, 1, 3, 7].contains(&t.2)).collect();
            let mut action = None;
            for row in tiles.chunks(4) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    for (title, sub, id) in row {
                        if tile(ui, title, sub, acc, w).clicked() {
                            action = Some(*id);
                        }
                    }
                });
                ui.add_space(8.0);
            }
            match action {
                Some(0) => self.start_sens_finder(),
                Some(1) => self.page = Page::Calibrate,
                Some(2) => self.page = Page::Tools,
                Some(3) => self.page = Page::Settings,
                Some(4) => self.page = Page::Layout,
                // Opens the overlay card: keyboard and mouse, keyboard, mouse or cursor only.
                Some(5) => self.page = Page::Layout,
                Some(6) => self.page = Page::Controller,
                Some(7) => self.page = Page::Settings,
                _ => {}
            }
            if !cfg!(windows) {
                ui.label(RichText::new(crate::app::i18n::s("On this system AimJuster measures your aim and gives you the numbers to set: your game's sensitivity and vertical setting, or your mouse's X/Y DPI. The Raw Accel driver, key layout, overlays and controller tools are Windows-only.")).size(12.0).color(DIM()));
            } else if !self.ra.status.eq(&DriverStatus::Running) {
                ui.label(RichText::new(crate::app::i18n::s("Your settings only reach games through a mouse driver: install Raw Accel on the Extra tools page (free, about a minute).")).size(12.0).color(WARN));
            }
        });
    }
}
