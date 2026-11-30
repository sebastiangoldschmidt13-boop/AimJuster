// SPDX-License-Identifier: MIT
//! Mousepad card: sweep the mouse from edge to edge to measure the pad (or your mouse's true DPI
//! when you know the pad's real width), then see whether your sensitivity fits the pad. Raw Accel
//! is held neutral during the sweep, so the counts are your mouse's own.

use super::rawinput::RawCapture;
use super::theme::*;
use super::App;
use aimjuster::core::mousepad;
use egui::RichText;

pub struct Sweep {
    /// 0: width (left to right), 1: depth (top to bottom).
    pub axis: u8,
    cap: RawCapture,
    sum: f64,
    started: std::time::Instant,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SweepResult {
    pub axis: u8,
    pub counts: f64,
}

impl App {
    pub fn mousepad_card(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        // A running sweep: add up real-mouse movement until the left button is pressed.
        let mut finished = None;
        if let Some(s) = self.sweep.as_mut() {
            for e in s.cap.drain() {
                if e.device == 0 {
                    continue;
                }
                s.sum += if s.axis == 0 { e.dx as f64 } else { e.dy as f64 };
                if e.buttons & 0x0001 != 0 && s.started.elapsed().as_secs_f32() > 0.4 {
                    finished = Some(SweepResult { axis: s.axis, counts: s.sum.abs() });
                }
            }
            ui.ctx().request_repaint();
        }
        if let Some(r) = finished {
            self.sweep = None;
            self.release_driver();
            self.sweep_result = Some(r);
        }

        card(ui, "Mousepad", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("Measure your pad with one slow sweep. AimJuster then tells you whether your sensitivity fits it and, if you know the pad's real width, how accurate your mouse's DPI really is (mice are often a few percent off).")).size(12.5).color(DIM()));
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::app::i18n::s("Your mouse is about")).color(DIM()));
                if ui.add(egui::DragValue::new(&mut self.settings.mouse_width_cm).range(3.0..=12.0).speed(0.1).suffix(" cm wide")).changed() {
                    self.save_settings();
                }
            });
            if let Some(s) = &self.sweep {
                let counts = s.sum.abs();
                let cm = mousepad::travel_cm(counts, self.settings.dpi);
                ui.label(RichText::new(if s.axis == 0 {
                    "Put the mouse's LEFT side on the pad's LEFT edge, then slide it slowly straight to the right until its RIGHT side touches the RIGHT edge. Then click (left button). Don't lift it."
                } else {
                    "Put the mouse's TOP against the pad's TOP edge, slide it slowly straight down until its bottom touches the BOTTOM edge, then click. Don't lift it."
                }).font(strong_font(15.0)).color(acc));
                ui.label(RichText::new(format!("{:.0} counts so far ({:.1} cm at {:.0} DPI). Your mouse driver is neutral while you measure.", counts, cm, self.settings.dpi)).color(DIM()));
            } else {
                ui.horizontal(|ui| {
                    for (axis, label) in [(0u8, "Measure width"), (1u8, "Measure depth")] {
                        if secondary(ui, label).clicked() {
                            match RawCapture::start() {
                                Ok(cap) => {
                                    self.hold_driver_neutral();
                                    self.sweep = Some(Sweep { axis, cap, sum: 0.0, started: std::time::Instant::now() });
                                    self.sweep_result = None;
                                }
                                Err(e) => self.toast(format!("Raw mouse input failed: {e}"), BAD),
                            }
                        }
                    }
                });
            }
            if let Some(r) = self.sweep_result {
                let measured = mousepad::pad_size_cm(r.counts, self.settings.dpi, self.settings.mouse_width_cm);
                let what = if r.axis == 0 { "wide" } else { "deep" };
                ui.add_space(4.0);
                ui.label(RichText::new(format!("{:.0} counts → your pad is about {:.1} cm {what} (at the {:.0} DPI you set).", r.counts, measured, self.settings.dpi)).color(TEXT()));
                ui.horizontal(|ui| {
                    if primary(ui, "Save this size", acc).clicked() {
                        if r.axis == 0 {
                            self.settings.pad_width_cm = (measured * 10.0).round() / 10.0;
                        } else {
                            self.settings.pad_height_cm = (measured * 10.0).round() / 10.0;
                        }
                        self.save_settings();
                        self.toast(crate::app::i18n::s("Mousepad size saved."), GOOD);
                    }
                });
                if r.axis == 0 {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(crate::app::i18n::s("Know the real width (product page)? ")).color(DIM()));
                        ui.add(egui::DragValue::new(&mut self.pad_known_w).range(0.0..=200.0).speed(0.5).suffix(" cm"));
                    });
                    if let Some(dpi) = mousepad::true_dpi(r.counts, self.pad_known_w, self.settings.mouse_width_cm) {
                        let off = (dpi / self.settings.dpi - 1.0) * 100.0;
                        ui.label(RichText::new(format!("Your mouse really reports about {dpi:.0} DPI ({off:+.1}% compared to the {:.0} you set).", self.settings.dpi)).color(if off.abs() > 3.0 { WARN } else { GOOD }));
                        if off.abs() > 1.0 && primary(ui, &format!("Use {dpi:.0} DPI and {:.0} cm pad", self.pad_known_w), acc).clicked() {
                            self.settings.dpi = dpi.round();
                            self.settings.pad_width_cm = self.pad_known_w;
                            self.save_settings();
                            self.toast(crate::app::i18n::s("DPI and mousepad updated: cm/360 and every speed now use your real DPI."), GOOD);
                        }
                        ui.label(RichText::new(crate::app::i18n::s("Sweep slowly and straight; a second sweep should agree within about 1%.")).size(12.0).color(FAINT()));
                    }
                }
            }
            // What it means for your sensitivity.
            if self.settings.pad_width_cm > 0.0 {
                let cm360 = self.cm360();
                if let Some(a) = mousepad::advice(self.settings.pad_width_cm, self.settings.mouse_width_cm, cm360) {
                    ui.add_space(6.0);
                    let size = if self.settings.pad_height_cm > 0.0 { format!("{:.0} × {:.0} cm", self.settings.pad_width_cm, self.settings.pad_height_cm) } else { format!("{:.0} cm wide", self.settings.pad_width_cm) };
                    ui.label(RichText::new(format!("Your pad: {size}, {:.0} cm of travel. At {:.1} cm/360 a 180° turn takes {:.1} cm of hand movement.", a.travel_cm, cm360, a.half_turn_cm)).color(TEXT()));
                    ui.label(RichText::new(if a.fits {
                        format!("✔ Fits: you can turn around in one sweep with room to spare. Your pad allows down to about {:.0} cm/360 (lower sensitivity) without lifting.", a.max_cm360)
                    } else {
                        format!("● Doesn't fit: a 180° turn needs more than the pad gives, so you'll lift mid-turn. Stay at or below about {:.0} cm/360, or use a bigger pad.", a.max_cm360)
                    }).color(if a.fits { GOOD } else { WARN }));
                }
            }
        });
    }
}
