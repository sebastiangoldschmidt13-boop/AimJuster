// SPDX-License-Identifier: MIT
//! Learning from real games, from the mouse alone.
//!
//! In a shooter, a typical aim action is: hand at rest, a fast flick, maybe a small correction,
//! a moment of stillness, a click. Where the crosshair was when you clicked is where you meant to
//! go; the first, ballistic part of the movement (the primary submovement) is what your hand did
//! on its own. Their ratio, per direction and distance, is exactly what a calibration measures,
//! without AimJuster ever seeing the game: the only input is your own mouse reports (raw input,
//! like any mouse software reads) and your left clicks.
//!
//! Not every click is an aim action, so the detector is strict: rest before the move, a real
//! flick, still before the click, all within a second and a half, button not already held
//! (sprays and tracking are skipped). The flicks then go through the same parser, robust fit,
//! gate and "wouldn't help on unseen flicks" guard as everything else (see `tune`).
//!
//! The reports are read after the mouse driver, so they already include the preset game mode put
//! in the driver; the fit measures what is still off on top of it.

use crate::core::analysis::{Sample, TrialRecord};
use crate::core::profile::{Profile, V2};

/// Rest needed before a movement counts as the start of a flick (seconds).
pub const REST: f64 = 0.15;
/// Longest flick-to-click time (seconds); longer is tracking or wandering.
pub const MAX_DURATION: f64 = 1.5;
/// Smallest flick worth learning from (counts).
pub const MIN_DISTANCE: f64 = 60.0;
/// The last part before the click must be nearly still: at most this share of the movement in the
/// final `SETTLE` seconds.
pub const SETTLE: f64 = 0.03;
pub const SETTLE_SHARE: f64 = 0.06;
/// Synthetic "target appeared" moment before the hand starts (the parser measures reaction time).
pub const LEAD: f64 = 0.25;

#[derive(Debug, Default)]
pub struct FlickDetector {
    collecting: bool,
    start_t: f64,
    last_move_t: f64,
    button_down: bool,
    sum: V2,
    samples: Vec<(f64, f64, f64)>,
    next_id: u32,
    /// Counters for the status line.
    pub seen: u32,
    pub kept: u32,
}

impl FlickDetector {
    pub fn new() -> FlickDetector {
        FlickDetector { last_move_t: -1.0, ..Default::default() }
    }

    /// Feed one raw report. `left_down` / `left_up`: the left button went down / up in it.
    /// Returns a finished flick when this report's click completes one.
    pub fn feed(&mut self, t: f64, dx: i32, dy: i32, left_down: bool, left_up: bool) -> Option<TrialRecord> {
        let mut out = None;
        let moved = dx != 0 || dy != 0;
        if moved {
            if !self.collecting && !self.button_down && t - self.last_move_t >= REST {
                self.collecting = true;
                self.start_t = t;
                self.sum = V2::new(0.0, 0.0);
                self.samples.clear();
            }
            if self.collecting {
                if t - self.start_t > MAX_DURATION {
                    self.collecting = false; // too long: tracking, not a flick
                } else {
                    self.samples.push((t, dx as f64, dy as f64));
                    self.sum = V2::new(self.sum.x + dx as f64, self.sum.y + dy as f64);
                }
            }
            self.last_move_t = t;
        }
        if left_down {
            if self.collecting && !self.button_down {
                self.seen += 1;
                out = self.finish(t);
            }
            self.collecting = false;
            self.button_down = true;
        }
        if left_up {
            self.button_down = false;
        }
        out
    }

    fn finish(&mut self, click_t: f64) -> Option<TrialRecord> {
        let dist = self.sum.len();
        if dist < MIN_DISTANCE || click_t - self.start_t > MAX_DURATION || self.samples.len() < 3 {
            return None;
        }
        let late: f64 = self.samples.iter().filter(|s| s.0 > click_t - SETTLE).map(|s| s.1.hypot(s.2)).sum();
        let total: f64 = self.samples.iter().map(|s| s.1.hypot(s.2)).sum();
        if late > total * SETTLE_SHARE {
            return None; // still moving at the click: a spray or a snap shot, not a settled aim
        }
        let onset = self.start_t - LEAD;
        let samples: Vec<Sample> = self.samples.iter().map(|s| Sample { t: s.0 - onset, dx: s.1, dy: s.2 }).collect();
        self.next_id += 1;
        self.kept += 1;
        Some(TrialRecord {
            id: self.next_id,
            target: self.sum,
            radius: (0.05 * dist).max(4.0),
            distance_deg: 0.0,
            applied: Profile::IDENTITY,
            samples,
            click_t: Some(click_t - onset),
            curve: None,
            flick: None,
            angle_snap: 0.0,
        })
    }
}

/// Turn a simulated trial into the raw report stream a game would produce: the hand rests,
/// flicks, settles, clicks. (time, dx, dy, left down, left up). Used by tests and `--learn-check`.
pub fn report_stream(tr: &TrialRecord, t0: f64) -> Vec<(f64, i32, i32, bool, bool)> {
    let first = tr.samples.first().map(|s| s.t).unwrap_or(0.0);
    let mut v: Vec<(f64, i32, i32, bool, bool)> = tr.samples.iter().map(|s| (t0 + s.t - first, s.dx as i32, s.dy as i32, false, false)).collect();
    let click = t0 + tr.click_t.unwrap_or(tr.samples.last().map(|s| s.t).unwrap_or(0.0)) - first;
    v.retain(|e| e.0 <= click);
    v.push((click, 0, 0, true, false));
    v.push((click + 0.08, 0, 0, false, true));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::analysis::{analyze, AnalysisConfig};
    use crate::core::rng::Rng;
    use crate::core::sim::{self, SimPlayer};

    fn stream(tr: &TrialRecord, t0: f64) -> Vec<(f64, i32, i32, bool, bool)> {
        report_stream(tr, t0)
    }

    #[test]
    fn rebuilds_the_flick_from_reports_and_clicks() {
        let truth = Profile { yx: 0.9, left: 1.06, ..Profile::IDENTITY };
        let mut p = SimPlayer::new(truth, 5);
        p.misfire_rate = 0.0;
        let mut rng = Rng::new(9);
        let mut det = FlickDetector::new();
        let mut got = Vec::new();
        let mut t = 10.0;
        for i in 0..60 {
            let target = V2::from_angle_deg(rng.range(0.0, 360.0)).scale(rng.range(300.0, 900.0));
            let tr = sim::run_trial(&p, &mut rng, i, target, 30.0, &Profile::IDENTITY, 600.0);
            for (et, dx, dy, d, u) in stream(&tr, t) {
                if let Some(f) = det.feed(et, dx, dy, d, u) {
                    got.push((f, tr.clone()));
                }
            }
            t += 3.0;
        }
        assert!(got.len() >= 45, "kept {} of 60 clean flicks", got.len());
        // The rebuilt flick gives the same primary ratio as the original trial (same hand movement;
        // the target is where the hand settled, which is the target plus what's left of the error).
        let cfg = AnalysisConfig::default();
        let mut close = 0;
        for (f, orig) in &got {
            let a = analyze(f, &cfg);
            let b = analyze(orig, &cfg);
            if a.valid && b.valid && (a.primary_raw.sub(b.primary_raw)).len() < 2.0 {
                close += 1;
            }
        }
        assert!(close as f64 >= got.len() as f64 * 0.8, "{close} of {} matched", got.len());
    }

    /// The whole idea, end to end: a player with a hidden directional bias plays (flick, settle,
    /// click), the detector rebuilds the flicks from reports and clicks only, auto-tune fits them,
    /// and the result is close to the hidden bias. No targets, no game, just the mouse.
    #[test]
    fn learns_a_hidden_bias_from_game_flicks_alone() {
        use crate::core::fit::FitConfig;
        use crate::core::tune::tune;
        let truth = Profile { yx: 0.90, left: 1.07, ..Profile::IDENTITY };
        let mut ok = 0;
        for seed in 0..4u64 {
            let mut p = SimPlayer::new(truth, 40 + seed);
            p.noise_along = 0.08;
            p.misfire_rate = 0.02;
            let mut rng = Rng::new(100 + seed);
            let mut det = FlickDetector::new();
            let mut flicks = Vec::new();
            let mut t = 5.0;
            for i in 0..150 {
                let target = V2::from_angle_deg(rng.range(0.0, 360.0)).scale(rng.range(250.0, 1000.0));
                let tr = sim::run_trial(&p, &mut rng, i, target, 25.0, &Profile::IDENTITY, 600.0);
                for (et, dx, dy, d, u) in stream(&tr, t) {
                    if let Some(f) = det.feed(et, dx, dy, d, u) {
                        flicks.push(f);
                    }
                }
                t += 2.0 + rng.range(0.0, 2.0);
            }
            let m: Vec<_> = flicks.iter().map(|f| analyze(f, &AnalysisConfig::default())).collect();
            let r = tune(&flicks, &m, &Profile::IDENTITY, &FitConfig::default(), false);
            let b = truth.balanced();
            let n = r.next.balanced();
            let err = (n.yx / b.yx - 1.0).abs().max((n.left / b.left - 1.0).abs());
            if r.changes && err < 0.035 {
                ok += 1;
            }
            eprintln!("seed {seed}: {} flicks kept, next {:?}, err {:.3}", flicks.len(), r.next, err);
        }
        assert!(ok >= 3, "learned the bias within 3.5% in {ok} of 4 sessions");
    }

    #[test]
    fn skips_sprays_tracking_and_tiny_moves() {
        let mut det = FlickDetector::new();
        // Spray: button held while moving.
        det.feed(1.0, 0, 0, true, false);
        for i in 0..20 {
            assert!(det.feed(1.01 + i as f64 * 0.01, 5, -3, false, false).is_none());
        }
        det.feed(1.3, 0, 0, false, true);
        // Tracking: moving for 3 s, then a click.
        let mut t = 2.0;
        while t < 5.0 {
            det.feed(t, 3, 1, false, false);
            t += 0.008;
        }
        assert!(det.feed(t, 0, 0, true, false).is_none());
        det.feed(t + 0.05, 0, 0, false, true);
        // Tiny move.
        let t = t + 1.0;
        for i in 0..5 {
            det.feed(t + i as f64 * 0.001, 2, 0, false, false);
        }
        assert!(det.feed(t + 0.2, 0, 0, true, false).is_none());
        // Still moving at the click (snap shot).
        let t = t + 1.0;
        for i in 0..40 {
            det.feed(t + i as f64 * 0.001, 10, 0, false, false);
        }
        assert!(det.feed(t + 0.04, 0, 0, true, false).is_none());
    }
}
