// SPDX-License-Identifier: MIT
//! Controller page: live view of every connected Xbox / PlayStation controller, stick drift and
//! range checks with deadzone advice, battery and rumble. Readers run only while this page is
//! open.

use super::pad::{Pad, PadReader};
use super::theme::*;
use super::App;
use aimjuster::core::pad::{self, btn, PadState};
use egui::{Color32, RichText};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MeasureKind {
    Drift,
    Range,
}

pub struct PadMeasure {
    pub kind: MeasureKind,
    pub started: std::time::Instant,
    pub left: Vec<(f32, f32)>,
    pub right: Vec<(f32, f32)>,
}

#[derive(Debug, Clone, Default)]
pub struct PadResults {
    pub drift: Option<(Option<pad::Drift>, Option<pad::Drift>)>,
    pub range: Option<(Option<pad::Range>, Option<pad::Range>)>,
}

const DRIFT_SECS: f32 = 3.0;
const RANGE_SECS: f32 = 6.0;

impl App {
    pub fn page_controller(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Controller", "Xbox and PlayStation controllers: live view, stick drift and range checks, the deadzone to set in your game, battery and rumble.");
        if self.pad_reader.is_none() {
            self.pad_reader = Some(PadReader::start());
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
        let pads: Vec<Pad> = self.pad_reader.as_ref().map(|r| r.pads()).unwrap_or_default();

        if pads.is_empty() {
            card(ui, "No controller found", |ui| {
                ui.label(RichText::new(crate::app::i18n::s("Plug a controller in with a USB cable or pair it over Bluetooth, then press a button. Xbox controllers (and anything that acts as one) are read through XInput; PlayStation DualShock 4 and DualSense from their own reports.")).color(DIM()));
                if !PadReader::xinput_available() {
                    ui.label(RichText::new(crate::app::i18n::s("XInput isn't available on this Windows, so Xbox controllers can't be read.")).color(WARN));
                }
            });
            ui.add_space(12.0);
            self.controller_notes(ui);
            return;
        }
        if self.pad_sel >= pads.len() {
            self.pad_sel = 0;
        }
        ui.horizontal(|ui| {
            for (i, p) in pads.iter().enumerate() {
                if ui.selectable_label(self.pad_sel == i, RichText::new(&p.id).size(14.0)).clicked() {
                    self.pad_sel = i;
                    self.pad_results = PadResults::default();
                }
            }
        });
        ui.add_space(8.0);
        let p = pads[self.pad_sel].clone();
        let s = p.state;
        // Stick trails and the button checklist.
        self.pad_trails.0.push_back((s.lx, s.ly));
        self.pad_trails.1.push_back((s.rx, s.ry));
        while self.pad_trails.0.len() > 45 {
            self.pad_trails.0.pop_front();
        }
        while self.pad_trails.1.len() > 45 {
            self.pad_trails.1.pop_front();
        }
        self.pad_seen |= s.buttons;
        let trails: (Vec<(f32, f32)>, Vec<(f32, f32)>) = (self.pad_trails.0.iter().copied().collect(), self.pad_trails.1.iter().copied().collect());

        // Measurements collect samples every frame.
        if let Some(m) = self.pad_measure.as_mut() {
            m.left.push((s.lx, s.ly));
            m.right.push((s.rx, s.ry));
            let secs = m.started.elapsed().as_secs_f32();
            let want = if m.kind == MeasureKind::Drift { DRIFT_SECS } else { RANGE_SECS };
            if secs >= want {
                let m = self.pad_measure.take().unwrap();
                match m.kind {
                    MeasureKind::Drift => self.pad_results.drift = Some((pad::drift(&m.left), pad::drift(&m.right))),
                    MeasureKind::Range => self.pad_results.range = Some((pad::range(&m.left), pad::range(&m.right))),
                }
            }
        }
        let dz = self.pad_results.drift.map(|(l, r)| (l.map(|d| d.deadzone).unwrap_or(0.0), r.map(|d| d.deadzone).unwrap_or(0.0)));

        card(ui, &format!("Live: {}", s.kind.name()), |ui| {
            let w = ui.available_width();
            let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 230.0), egui::Sense::hover());
            let painter = ui.painter_at(rect);
            let stick = |c: egui::Pos2, x: f32, y: f32, dead: f32, label: &str, pressed: bool, trail: &[(f32, f32)]| {
                let r = 70.0;
                painter.circle_filled(c, r, cl(18, 22, 30, WELL()));
                painter.circle_stroke(c, r, egui::Stroke::new(1.0, cl(56, 64, 80, LINE())));
                if dead > 0.0 {
                    painter.circle_stroke(c, r * dead, egui::Stroke::new(1.0, WARN));
                }
                painter.line_segment([c - egui::vec2(r, 0.0), c + egui::vec2(r, 0.0)], egui::Stroke::new(0.5, Color32::from_gray(45)));
                painter.line_segment([c - egui::vec2(0.0, r), c + egui::vec2(0.0, r)], egui::Stroke::new(0.5, Color32::from_gray(45)));
                // Where the stick was over the last moment, fading.
                let n = trail.len().max(1) as f32;
                for (i, w) in trail.windows(2).enumerate() {
                    let a = c + egui::vec2(w[0].0 * r, -w[0].1 * r);
                    let b = c + egui::vec2(w[1].0 * r, -w[1].1 * r);
                    painter.line_segment([a, b], egui::Stroke::new(2.0, acc.linear_multiply(i as f32 / n * 0.8)));
                }
                let dot = c + egui::vec2(x * r, -y * r);
                painter.circle_filled(dot, if pressed { 11.0 } else { 8.0 }, acc);
                painter.text(c + egui::vec2(0.0, r + 14.0), egui::Align2::CENTER_CENTER, format!("{label}  ({:+.2}, {:+.2})", x, y), egui::FontId::proportional(12.0), DIM());
            };
            let cy = rect.top() + 90.0;
            stick(egui::pos2(rect.left() + 90.0, cy), s.lx, s.ly, dz.map(|d| d.0).unwrap_or(0.0), "Left stick", s.pressed(btn::LS), &trails.0);
            stick(egui::pos2(rect.left() + 270.0, cy), s.rx, s.ry, dz.map(|d| d.1).unwrap_or(0.0), "Right stick", s.pressed(btn::RS), &trails.1);
            // Triggers.
            let trig = |x: f32, v: f32, label: &str| {
                let bar = egui::Rect::from_min_size(egui::pos2(x, rect.top() + 20.0), egui::vec2(26.0, 150.0));
                painter.rect_filled(bar, 5.0, cl(18, 22, 30, WELL()));
                let fill = egui::Rect::from_min_max(egui::pos2(bar.left(), bar.bottom() - bar.height() * v), bar.max);
                painter.rect_filled(fill, 5.0, acc);
                painter.text(egui::pos2(bar.center().x, bar.bottom() + 14.0), egui::Align2::CENTER_CENTER, format!("{label} {:.0}%", v * 100.0), egui::FontId::proportional(12.0), DIM());
            };
            trig(rect.left() + 380.0, s.lt, if s.kind == pad::PadKind::Xbox { "LT" } else { "L2" });
            trig(rect.left() + 440.0, s.rt, if s.kind == pad::PadKind::Xbox { "RT" } else { "R2" });
            // Buttons, in this controller's own names.
            let labels = s.kind.labels();
            let bx = rect.left() + 500.0;
            for (i, label) in labels.iter().enumerate() {
                if *label == "-" {
                    continue;
                }
                let on = s.buttons & (1 << i) != 0;
                let col = i % 4;
                let row = i / 4;
                let r = egui::Rect::from_min_size(egui::pos2(bx + col as f32 * 82.0, rect.top() + 20.0 + row as f32 * 40.0), egui::vec2(76.0, 32.0));
                painter.rect_filled(r, 6.0, if on { acc } else { cl(26, 32, 43, CARD_HI()) });
                painter.text(r.center(), egui::Align2::CENTER_CENTER, *label, egui::FontId::proportional(12.5), if on { cl(10, 14, 20, on_color(acc)) } else { TEXT() });
            }
            let battery = match (s.battery, s.wired) {
                (_, true) if s.battery.is_none() => "wired".to_string(),
                (Some(b), wired) => format!("battery about {b}%{}", if wired { " (charging)" } else { "" }),
                (None, _) => "battery not reported".into(),
            };
            ui.label(RichText::new(format!("{}  ·  {battery}", p.id)).size(12.5).color(DIM()));
            if matches!(s.kind, pad::PadKind::DualShock4 | pad::PadKind::DualSense) {
                ui.label(RichText::new(crate::app::i18n::s("PlayStation reading follows the controllers' published report layout and hasn't been tried with a real pad on the test PC yet. If a button or stick looks wrong, tell us.")).size(12.0).color(WARN));
            }
            if let Some(slot) = p.xinput_slot {
                ui.horizontal(|ui| {
                    if secondary(ui, "Rumble test").clicked() {
                        PadReader::rumble(slot, 0.6, 0.6);
                        self.pad_rumble_until = Some(std::time::Instant::now() + std::time::Duration::from_millis(500));
                    }
                });
            }
        });
        if let Some(t) = self.pad_rumble_until {
            if std::time::Instant::now() >= t {
                if let Some(slot) = p.xinput_slot {
                    PadReader::rumble(slot, 0.0, 0.0);
                }
                self.pad_rumble_until = None;
            }
        }
        ui.add_space(12.0);

        card(ui, "Button check: press every button once", |ui| {
            let labels = s.kind.labels();
            let mut missing = Vec::new();
            ui.horizontal_wrapped(|ui| {
                for (i, l) in labels.iter().enumerate() {
                    if *l == "-" {
                        continue;
                    }
                    let ok = self.pad_seen & (1 << i) != 0;
                    if !ok {
                        missing.push(*l);
                    }
                    pill(ui, &format!("{} {l}", if ok { "✔" } else { "○" }), if ok { GOOD } else { DIM() });
                }
            });
            ui.label(RichText::new(if missing.is_empty() { "Every button answered: none are dead or stuck.".to_string() } else { format!("{} left to press. A button that never lights up may be broken or remapped by other software.", missing.len()) }).size(12.5).color(if missing.is_empty() { GOOD } else { DIM() }));
            if ui.small_button(crate::app::i18n::s("Start over")).clicked() {
                self.pad_seen = 0;
            }
        });
        ui.add_space(12.0);

        card(ui, "Stick checks", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("Drift: let go of both sticks and press Measure (3 s). Range: then push both sticks all the way round, slowly, for 6 s.")).size(12.5).color(DIM()));
            ui.horizontal(|ui| {
                let busy = self.pad_measure.is_some();
                if primary(ui, if busy && self.pad_measure.as_ref().map(|m| m.kind) == Some(MeasureKind::Drift) { "Hands off…" } else { "Measure drift" }, acc).clicked() && !busy {
                    self.pad_measure = Some(PadMeasure { kind: MeasureKind::Drift, started: std::time::Instant::now(), left: vec![], right: vec![] });
                }
                if secondary(ui, if busy && self.pad_measure.as_ref().map(|m| m.kind) == Some(MeasureKind::Range) { "Turn both sticks round…" } else { "Measure range" }).clicked() && !busy {
                    self.pad_measure = Some(PadMeasure { kind: MeasureKind::Range, started: std::time::Instant::now(), left: vec![], right: vec![] });
                }
            });
            if let Some((l, r)) = self.pad_results.drift {
                for (name, d) in [("Left", l), ("Right", r)] {
                    ui.label(match d {
                        Some(d) => RichText::new(format!("{name} stick rests up to {:.1}% off centre → set your game's {} deadzone to about {:.0}%.", d.max * 100.0, name.to_lowercase(), d.deadzone * 100.0)).color(if d.max > 0.08 { WARN } else { GOOD }),
                        None => RichText::new(format!("{name} stick: not enough samples.")).color(DIM()),
                    });
                }
                ui.label(RichText::new(crate::app::i18n::s("The yellow ring on the live view shows that deadzone. Smaller is more responsive; too small and the crosshair creeps on its own.")).size(12.0).color(FAINT()));
            }
            if let Some((l, r)) = self.pad_results.range {
                for (name, g) in [("Left", l), ("Right", r)] {
                    ui.label(match g {
                        Some(g) => RichText::new(format!("{name} stick reaches {:.0}% in its weakest direction ({:.0}% on average){}.", g.weakest * 100.0, g.average * 100.0, if g.weakest < 0.92 { ": raise the game's outer deadzone / max input threshold a little, or the stick may be worn" } else { "" })).color(if g.weakest < 0.92 { WARN } else { GOOD }),
                        None => RichText::new(format!("{name} stick: push it all the way round to measure every direction.")).color(DIM()),
                    });
                }
            }
        });
        ui.add_space(12.0);
        self.controller_notes(ui);
    }

    fn controller_notes(&mut self, ui: &mut egui::Ui) {
        card(ui, "What AimJuster does and doesn't do with controllers", |ui| {
            for t in [
                "Reads every Xbox and PlayStation controller and measures it, so you can set the right deadzone and response in each game.",
                "Doesn't change what games receive from a controller: that needs a virtual-controller driver, which anti-cheats often flag. Use your game's own controller settings (or Steam Input) with the numbers above.",
                "Controller aim assist is a setting inside each game (for example its strength or type). AimJuster adds no aim assist that looks at targets: that would be a cheat.",
                "Controllers are read only while this page is open, or while the overlay shows your controller.",
            ] {
                ui.label(RichText::new(format!("•  {t}")).color(DIM()));
            }
        });
    }
}

/// Unused-state helper for tests of the page logic.
#[allow(dead_code)]
fn deadzone_label(s: &PadState) -> f32 {
    (s.lx * s.lx + s.ly * s.ly).sqrt()
}
