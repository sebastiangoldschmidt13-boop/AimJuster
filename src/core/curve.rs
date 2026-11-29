// SPDX-License-Identifier: MIT
//! Automatic distance correction: a speed-dependent gain fitted to your own flicks.
//!
//! Many players overshoot short flicks and fall short on long ones (or the reverse): the hand
//! plans every flick at a similar size. A direction profile can't fix that, but a gain that depends
//! on movement speed can, because long flicks are fast and short flicks are slow. Each mouse report
//! is multiplied by `f(speed)`, where speed = report length / time since the previous report, in
//! counts per millisecond. Nothing about the game is used: it is the same kind of curve Raw Accel's
//! driver applies, fitted to your measured errors instead of picked by feel.
//!
//! The curve is Raw Accel's "power" mode in velocity (legacy) form, so the export behaves the same:
//!   f(v) = floor                                  for v <= v0
//!   f(v) = (scale * v)^exponent + C / v           above it        (C keeps f continuous at v0)
//!   f(v) = min(f(v), cap)
//! with v0 = (floor / (exponent + 1))^(1/exponent) / scale and C = v0 * floor * exponent / (exponent + 1).
//!
//! Fitting avoids a trap: a flick that randomly overshoots is also faster, so fitting the error
//! against speed would invent a "fast flicks overshoot" pattern for everyone. Instead the error is
//! fitted against the *target distance* (known exactly) and converted to speed through the player's
//! own speed–distance relation, then the scale is set by replaying the recorded reports.

use crate::core::analysis::{TrialMetrics, TrialRecord};
use crate::core::fit;
use crate::core::profile::{Profile, V2};
use serde::{Deserialize, Serialize};

/// Raw Accel's time clamps between reports (milliseconds).
pub const TIME_MIN_MS: f64 = 1000.0 / 8000.0 / 2.0;
pub const TIME_MAX_MS: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpeedCurve {
    pub exponent: f64,
    pub scale: f64,
    pub floor: f64,
    pub cap: f64,
}

impl SpeedCurve {
    pub fn valid(&self) -> bool {
        self.exponent > 0.0 && self.exponent < 2.0 && self.scale > 0.0 && self.floor > 0.0 && self.cap >= self.floor && [self.exponent, self.scale, self.floor, self.cap].iter().all(|v| v.is_finite())
    }

    fn v0(&self) -> f64 {
        (self.floor / (self.exponent + 1.0)).powf(1.0 / self.exponent) / self.scale
    }

    /// Gain multiplier at a speed in counts per millisecond.
    pub fn gain(&self, speed: f64) -> f64 {
        let v0 = self.v0();
        let f = if speed <= v0 {
            self.floor
        } else {
            let c = v0 * self.floor * self.exponent / (self.exponent + 1.0);
            (self.scale * speed).powf(self.exponent) + c / speed
        };
        f.min(self.cap)
    }
}

/// Per-report speed (counts/ms) the way Raw Accel measures it.
pub fn report_speed(dx: f64, dy: f64, dt_ms: f64) -> f64 {
    dx.hypot(dy) / dt_ms.clamp(TIME_MIN_MS, TIME_MAX_MS)
}

/// The screen movement of one report: profile and curve together (curve first; it is a scalar
/// multiplier, so the order only matters for the speed, which uses the raw report as Raw Accel does).
pub fn apply_report(profile: &Profile, curve: Option<&SpeedCurve>, d: V2, dt_ms: f64) -> V2 {
    let k = curve.map(|c| c.gain(report_speed(d.x, d.y, dt_ms))).unwrap_or(1.0);
    profile.apply(d.scale(k))
}

/// Primary-submovement length along the target after replaying the recorded reports through the
/// curve, divided by the length without it (the flick's effective gain).
fn effective_gain(trial: &TrialRecord, m: &TrialMetrics, curve: &SpeedCurve) -> Option<f64> {
    let dir = trial.target.norm();
    let t_end = m.reaction + m.primary_time + 0.004;
    let (mut plain, mut corrected, mut prev_t) = (0.0, 0.0, 0.0f64);
    for s in trial.samples.iter().take_while(|s| s.t <= t_end) {
        let d = V2::new(s.dx, s.dy);
        let dt = (s.t - prev_t) * 1000.0;
        prev_t = s.t;
        let along = d.dot(dir);
        plain += along;
        corrected += along * curve.gain(report_speed(d.x, d.y, dt));
    }
    if plain > 1.0 {
        Some(corrected / plain)
    } else {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurveFit {
    /// None when there is no distance effect worth correcting (or it wouldn't help).
    pub curve: Option<SpeedCurve>,
    /// Log-slope of the overshoot ratio against target distance (−0.2 = short long, long short).
    pub distance_slope: f64,
    /// Log-slope of peak speed against target distance.
    pub speed_slope: f64,
    /// Median distance error of the primary flick (relative, |ratio − 1|) before / after, on
    /// held-out flicks.
    pub cv_before: f64,
    pub cv_after: f64,
    /// Same error with the best constant gain instead of the curve (a plain sensitivity change).
    /// The curve only counts as helping when it beats this too: otherwise all it does is change
    /// overall sensitivity, and its speed dependence only adds noise.
    #[serde(default)]
    pub cv_constant: f64,
    pub helps: bool,
}

struct Point {
    log_d: f64,
    log_ratio: f64,
    log_speed: f64,
    idx: usize,
}

fn theil_sen(pts: &[(f64, f64)]) -> f64 {
    let mut slopes = Vec::new();
    for i in 0..pts.len() {
        for j in i + 1..pts.len() {
            let dx = pts[j].0 - pts[i].0;
            if dx.abs() > 0.15 {
                slopes.push((pts[j].1 - pts[i].1) / dx);
            }
        }
    }
    fit::median(slopes)
}

/// Build the curve from a set of flicks (indices into `trials`). With `include_overall`, the
/// scale also corrects the player's overall over/undershoot (typical flick lands on target);
/// otherwise the typical flick keeps its current gain and only the distance slope is corrected.
fn build(trials: &[TrialRecord], metrics: &[TrialMetrics], pts: &[&Point], include_overall: bool) -> Option<(SpeedCurve, f64, f64)> {
    if pts.len() < 20 {
        return None;
    }
    let b = theil_sen(&pts.iter().map(|p| (p.log_d, p.log_ratio)).collect::<Vec<_>>());
    let a = theil_sen(&pts.iter().map(|p| (p.log_d, p.log_speed)).collect::<Vec<_>>());
    if !(a > 0.2) {
        return None;
    }
    // Required gain falls/rises with distance as d^-b, and speed grows as d^a, so the gain needed
    // at speed v goes as v^(-b/a).
    let exponent = -b / a;
    if exponent <= 0.02 {
        return None; // long flicks overshoot: would need a decelerating curve, not supported here
    }
    let exponent = exponent.min(0.8);
    let mut curve = SpeedCurve { exponent, scale: 1.0, floor: 0.75, cap: 1.5 };
    // Set the scale by bisection: the typical flick either keeps gain 1, or lands on target.
    let (mut lo, mut hi) = (1e-4f64, 10.0f64);
    for _ in 0..60 {
        let mid = (lo * hi).sqrt();
        curve.scale = mid;
        let g: Vec<f64> = pts
            .iter()
            .filter_map(|p| effective_gain(&trials[p.idx], &metrics[p.idx], &curve).map(|g| if include_overall { g * metrics[p.idx].primary_ratio } else { g }))
            .collect();
        if fit::median(g) > 1.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    curve.scale = (lo * hi).sqrt();
    Some((curve, b, a))
}

/// Fit the distance-correction curve and check it on held-out flicks (5 folds).
pub fn fit_curve(trials: &[TrialRecord], metrics: &[TrialMetrics], include_overall: bool) -> CurveFit {
    let pts: Vec<Point> = trials
        .iter()
        .zip(metrics)
        .enumerate()
        .filter(|(_, (_, m))| m.valid && m.primary_ratio > 0.2 && m.peak_speed > 0.0)
        .map(|(i, (t, m))| Point { log_d: t.target.len().ln(), log_ratio: m.primary_ratio.ln(), log_speed: (m.peak_speed / 1000.0).ln(), idx: i })
        .collect();
    let mut out = CurveFit { curve: None, distance_slope: 0.0, speed_slope: 0.0, cv_before: 0.0, cv_after: 0.0, cv_constant: 0.0, helps: false };
    let all: Vec<&Point> = pts.iter().collect();
    let Some((curve, b, a)) = build(trials, metrics, &all, include_overall) else {
        if all.len() >= 2 {
            out.distance_slope = theil_sen(&all.iter().map(|p| (p.log_d, p.log_ratio)).collect::<Vec<_>>());
        }
        return out;
    };
    out.distance_slope = b;
    out.speed_slope = a;
    // Held-out check: fit on 4/5, replay the held-out flicks' own reports through that curve.
    let k = 5;
    let (mut before, mut after, mut constant) = (Vec::new(), Vec::new(), Vec::new());
    for fold in 0..k {
        let train: Vec<&Point> = pts.iter().enumerate().filter(|(i, _)| i % k != fold).map(|(_, p)| p).collect();
        let test: Vec<&Point> = pts.iter().enumerate().filter(|(i, _)| i % k == fold).map(|(_, p)| p).collect();
        let c = build(trials, metrics, &train, include_overall).map(|x| x.0);
        // The constant-gain rival, fitted on the same training flicks.
        let s = if include_overall { 1.0 / fit::median(train.iter().map(|p| metrics[p.idx].primary_ratio).collect()).max(1e-6) } else { 1.0 };
        for p in test {
            let r = metrics[p.idx].primary_ratio;
            before.push((r - 1.0).abs());
            constant.push((r * s - 1.0).abs());
            let g = c.as_ref().and_then(|c| effective_gain(&trials[p.idx], &metrics[p.idx], c)).unwrap_or(1.0);
            after.push((r * g - 1.0).abs());
        }
    }
    out.cv_before = fit::median(before);
    out.cv_after = fit::median(after);
    out.cv_constant = fit::median(constant);
    out.helps = out.cv_after < out.cv_before.min(out.cv_constant) * crate::core::methods::HELP_MARGIN;
    out.curve = Some(curve);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::analysis::{analyze, AnalysisConfig};
    use crate::core::calibrate::{self, Mode};
    use crate::core::rng::Rng;
    use crate::core::sim::{self, SimPlayer};

    #[test]
    fn curve_is_continuous_and_clamped() {
        let c = SpeedCurve { exponent: 0.3, scale: 0.4, floor: 0.75, cap: 1.5 };
        let v0 = c.v0();
        assert!((c.gain(v0 * 0.999) - c.gain(v0 * 1.001)).abs() < 1e-3);
        assert_eq!(c.gain(0.0001), 0.75);
        assert!(c.gain(1e6) <= 1.5);
        let mut prev = 0.0;
        for i in 1..200 {
            let g = c.gain(i as f64 * 0.5);
            assert!(g >= prev - 1e-12, "monotonic");
            prev = g;
        }
    }

    fn session(p: &SimPlayer) -> (Vec<TrialRecord>, Vec<TrialMetrics>) {
        let mut rng = Rng::new(p.seed ^ 0xCA11);
        let plan = calibrate::plan(Mode::Standard, p.seed);
        let trials: Vec<TrialRecord> = plan
            .iter()
            .enumerate()
            .map(|(i, t)| sim::run_trial(p, &mut rng, i as u32, V2::from_angle_deg(t.angle_deg).scale(t.distance_frac * 1150.0), 40.0, &Profile::IDENTITY, 0.58 * 1150.0))
            .collect();
        let metrics = trials.iter().map(|t| analyze(t, &AnalysisConfig::default())).collect();
        (trials, metrics)
    }

    #[test]
    fn corrects_a_range_effect_on_held_out_flicks() {
        let mut p = SimPlayer::new(Profile::IDENTITY, 41);
        p.range_effect = -0.25;
        p.noise_along = 0.07;
        let (t, m) = session(&p);
        let f = fit_curve(&t, &m, false);
        assert!(f.distance_slope < -0.15, "{f:?}");
        assert!(f.helps, "{f:?}");
        assert!(f.cv_after < f.cv_before * 0.85, "{f:?}");
    }

    #[test]
    fn no_curve_without_a_distance_effect() {
        let mut p = SimPlayer::new(Profile::IDENTITY, 42);
        p.range_effect = 0.0;
        p.noise_along = 0.09;
        let (t, m) = session(&p);
        let f = fit_curve(&t, &m, false);
        assert!(f.curve.is_none() || !f.helps || f.curve.unwrap().exponent < 0.12, "{f:?}");
    }

    #[test]
    fn a_plain_speed_error_is_not_sold_as_a_curve() {
        // 8% too slow everywhere, a faint range effect: a constant sensitivity change fixes this, so
        // the curve must not be offered just because it beats doing nothing.
        let mut helped = 0;
        for seed in 50..56 {
            let mut p = SimPlayer::new(Profile { sens: 1.08, ..Profile::IDENTITY }, seed);
            p.range_effect = -0.02;
            p.noise_along = 0.09;
            let (t, m) = session(&p);
            let f = fit_curve(&t, &m, true);
            if f.curve.is_some() {
                assert!(f.cv_constant < f.cv_before, "constant gain should fix the speed error: {f:?}");
            }
            if f.helps {
                helped += 1;
            }
        }
        assert!(helped <= 1, "curve offered for a plain speed error in {helped} of 6 sessions");
    }
}
