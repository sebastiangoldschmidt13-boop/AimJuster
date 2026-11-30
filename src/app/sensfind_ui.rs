// SPDX-License-Identifier: MIT
//! "Find my best sensitivity" (Calibrate page): one practice round that mixes five sensitivities
//! trial by trial, scored by `core::sensfind`, capped by the mousepad so the lowest one tried
//! still fits a 180° turn on your pad.

use super::theme::*;
use super::trainer::Kind;
use super::App;
use aimjuster::core::sensfind;
use egui::RichText;

/// Targets per sensitivity (5 sensitivities → 60 targets, about two minutes).
const PER_LEVEL: usize = 12;

impl App {
    /// cm per 360° with the active preset's overall sensitivity times `k`.
    fn cm360_at(&self, k: f64) -> f64 {
        self.cm360() / (self.active.profile.sens.max(0.01) * k)
    }

    pub fn start_sens_finder(&mut self) {
        // The mousepad caps the lowest sensitivity: a 180° turn must still fit in one sweep.
        let min_k = aimjuster::core::mousepad::advice(self.settings.pad_width_cm, self.settings.mouse_width_cm, self.cm360_at(1.0)).map(|a| self.cm360_at(1.0) / a.max_cm360).unwrap_or(0.0);
        let levels = sensfind::levels(5, 1.19, min_k);
        let seed = (self.time * 1000.0) as u64 ^ 0x5E45;
        let plan = sensfind::schedule(levels.len(), PER_LEVEL, seed);
        let profile = self.active.profile;
        self.start_trainer(Kind::Practice, profile);
        if let Some(t) = self.trainer.as_mut() {
            t.sens_levels = levels.clone();
            t.sens_plan = plan;
            t.limit = Some(levels.len() * PER_LEVEL);
            t.tip = Some("Sensitivity finder: each target uses one of five sensitivities. Just aim normally, fast and accurate.".into());
            self.sens_find = Some(levels);
            self.sens_result = None;
        }
    }

    /// Score a finished finder round (called from trainer_done).
    pub fn finish_sens_finder(&mut self, trials: &[aimjuster::core::analysis::TrialRecord]) {
        let Some(levels) = self.sens_find.take() else { return };
        let base = self.active.profile.sens.max(0.01);
        let tagged: Vec<(usize, aimjuster::core::analysis::TrialMetrics)> = trials
            .iter()
            .map(|tr| {
                let k = tr.applied.sens / base;
                let i = levels.iter().enumerate().min_by(|a, b| (a.1.ln() - k.ln()).abs().partial_cmp(&(b.1.ln() - k.ln()).abs()).unwrap()).map(|x| x.0).unwrap_or(0);
                (i, aimjuster::core::analysis::analyze(tr, &aimjuster::core::analysis::AnalysisConfig::default()))
            })
            .collect();
        match sensfind::analyze(&levels, &tagged, (self.time * 1000.0) as u64) {
            Some(r) => self.sens_result = Some(r),
            None => self.toast(crate::app::i18n::s("Not enough clean flicks at every sensitivity: try the finder again."), WARN),
        }
    }

    pub fn sens_finder_card(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        card(ui, "Find my best sensitivity", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("One round of 60 targets (about two minutes) that mixes five sensitivities, from about 30% slower to 40% faster than now, in a shuffled order so warm-up and tiredness hit them all equally. AimJuster compares how accurate your first flick is, how fast you click and how often you hit at each one, and fits the sensitivity you aim best with.")).size(12.5).color(DIM()));
            if self.settings.pad_width_cm > 0.0 {
                ui.label(RichText::new(format!("Your {:.0} cm mousepad is taken into account: only sensitivities where a 180° turn fits on it are tried.", self.settings.pad_width_cm)).size(12.0).color(FAINT()));
            } else {
                ui.label(RichText::new(crate::app::i18n::s("Tip: measure your mousepad (Settings) first, so the finder only tries sensitivities that fit it.")).size(12.0).color(FAINT()));
            }
            if primary(ui, "Find my best sensitivity", acc).clicked() {
                self.start_sens_finder();
            }
            if let Some(r) = self.sens_result.clone() {
                ui.add_space(6.0);
                egui::Grid::new("sens-finder").num_columns(5).spacing([18.0, 4.0]).show(ui, |ui| {
                    for h in ["cm / 360°", "first-flick error", "time to click", "hits", ""] {
                        ui.label(RichText::new(h).size(12.0).color(DIM()));
                    }
                    ui.end_row();
                    let best = r.levels.iter().min_by(|a, b| a.score.partial_cmp(&b.score).unwrap()).map(|l| l.k);
                    for l in &r.levels {
                        let mark = best == Some(l.k);
                        let c = if mark { acc } else { TEXT() };
                        ui.label(RichText::new(format!("{:.1}{}", self.cm360_at(l.k), if (l.k - 1.0).abs() < 1e-6 { " (now)" } else { "" })).color(c));
                        ui.label(RichText::new(format!("{:.1}%", l.error * 100.0)).color(c));
                        ui.label(RichText::new(format!("{:.2} s", l.time)).color(c));
                        ui.label(RichText::new(format!("{:.0}%", l.hit_rate * 100.0)).color(c));
                        ui.label(RichText::new(if mark { "best" } else { "" }).color(acc));
                        ui.end_row();
                    }
                });
                let cm = self.cm360_at(r.best_k);
                ui.label(RichText::new(format!("{} Best fit: {:.1} cm/360 ({:+.0}%). Confidence {:.0}%{}.", r.text, cm, (r.best_k - 1.0) * 100.0, r.confidence * 100.0, if r.confidence < 0.6 { ": run it once more to be sure" } else { "" })).color(if r.confidence >= 0.6 { GOOD } else { WARN }));
                if let Some(a) = aimjuster::core::mousepad::advice(self.settings.pad_width_cm, self.settings.mouse_width_cm, cm) {
                    ui.label(RichText::new(if a.fits { format!("Fits your mousepad: a 180° turn takes {:.0} cm of {:.0} cm travel.", a.half_turn_cm, a.travel_cm) } else { "That sensitivity wouldn't fit your mousepad for a full 180° sweep.".to_string() }).size(12.0).color(if a.fits { FAINT() } else { WARN }));
                }
                if (r.best_k - 1.0).abs() >= 0.04 && primary(ui, &format!("Use {:.1} cm/360 (overall sensitivity {:+.0}% in the driver)", cm, (r.best_k - 1.0) * 100.0), acc).clicked() {
                    let mut p = self.active.clone();
                    p.profile.sens *= r.best_k;
                    if p.source == "built-in" {
                        p.name = "My sensitivity".into();
                        p.source = "manual".into();
                    }
                    p.notes = format!("{} Sensitivity finder {:+.0}%.", p.notes.trim(), (r.best_k - 1.0) * 100.0).trim().to_string();
                    match aimjuster::core::store::save_preset(&self.dir, &p) {
                        Ok(_) => {
                            self.reload_presets();
                            self.set_active(p);
                            match self.push_active_to_rawaccel() {
                                Some(Ok(())) => self.toast(crate::app::i18n::s("New sensitivity saved and sent to Raw Accel: it works in every game now."), GOOD),
                                Some(Err(e)) => self.toast(format!("Saved, but Raw Accel didn't take it: {e}"), BAD),
                                None => self.toast(crate::app::i18n::s("Saved on the preset. It reaches your games through Raw Accel (Extra tools) or Game mode."), acc),
                            }
                            self.sens_result = None;
                        }
                        Err(e) => self.toast(e, BAD),
                    }
                }
                ui.label(RichText::new(crate::app::i18n::s("Prefer to change it in the game instead? Multiply your in-game sensitivity by the same factor and leave the driver alone.")).size(12.0).color(FAINT()));
            }
        });
    }
}
