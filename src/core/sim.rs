// SPDX-License-Identifier: MIT
//! A simulated player for tests and the accuracy benchmark.
//!
//! The player has a hidden directional bias (a profile `bias`: their primary submovement is
//! `bias⁻¹(intended)`), signal-dependent motor noise (larger along the movement than sideways),
//! minimum-jerk submovements, visual corrections after a delay, a range effect, occasional
//! misfires, and a real mouse sensor: a polling rate with jitter and integer counts.
//! The perfect correction for this player is exactly `bias`.

use crate::core::analysis::{Sample, TrialRecord};
use crate::core::profile::{Profile, V2};
use crate::core::rng::Rng;

#[derive(Debug, Clone)]
pub struct SimPlayer {
    pub bias: Profile,
    /// Along-movement noise as a fraction of distance (typical 0.06 - 0.14).
    pub noise_along: f64,
    /// Sideways noise as a fraction of distance.
    pub noise_perp: f64,
    /// Log-ratio change per unit log-distance (negative: short flicks overshoot more).
    pub range_effect: f64,
    /// Share of trials that are misfires (wild primary, late start, early twitch).
    pub misfire_rate: f64,
    pub polling_hz: f64,
    pub reaction_mean: f64,
    pub seed: u64,
}

impl SimPlayer {
    pub fn new(bias: Profile, seed: u64) -> SimPlayer {
        SimPlayer { bias, noise_along: 0.09, noise_perp: 0.04, range_effect: 0.0, misfire_rate: 0.04, polling_hz: 1000.0, reaction_mean: 0.24, seed }
    }
}

fn min_jerk(tau: f64) -> f64 {
    let s = tau.clamp(0.0, 1.0);
    10.0 * s.powi(3) - 15.0 * s.powi(4) + 6.0 * s.powi(5)
}

/// Run one trial: the player sees `target` (screen counts) while the trainer applies `applied`
/// to every raw report. Returns the recorded trial.
pub fn run_trial(p: &SimPlayer, rng: &mut Rng, id: u32, target: V2, radius: f64, applied: &Profile, ref_dist: f64) -> TrialRecord {
    let dist = target.len();
    // The motor plan: the raw movement the player believes reaches the target. A player who has
    // practised with `applied` aims for applied⁻¹(target); the bias then distorts it.
    let intended = applied.invert(target);
    let range = (p.range_effect * (dist / ref_dist).ln()).exp();
    let mut primary = p.bias.invert(intended).scale(range);
    let u = primary.norm();
    let perp = V2::new(-u.y, u.x);
    let plen = primary.len();
    primary = primary.add(u.scale(plen * p.noise_along * rng.normal())).add(perp.scale(plen * p.noise_perp * rng.normal()));
    let mut reaction = (p.reaction_mean + 0.04 * rng.normal()).max(0.13);
    let misfire = rng.f64() < p.misfire_rate;
    if misfire {
        match rng.below(3) {
            0 => primary = primary.scale(rng.range(1.5, 2.4)),
            1 => reaction = rng.range(1.7, 2.2),
            _ => reaction = rng.range(0.0, 0.05),
        }
    }
    // Fitts-like duration for the primary submovement.
    let dur = 0.12 + 0.045 * (2.0 * plen / radius.max(1.0)).log2().max(0.5) + 0.01 * rng.normal();
    let dur = dur.max(0.08);
    // Corrections: the player sees the screen error and moves again (raw = applied⁻¹ of error).
    struct Seg {
        t0: f64,
        dur: f64,
        d: V2,
    }
    let mut segs = vec![Seg { t0: reaction, dur, d: primary }];
    let mut pos_raw = primary;
    let mut t = reaction + dur;
    for _ in 0..4 {
        let screen = applied.apply(pos_raw);
        let err = target.sub(screen);
        if err.len() <= radius * 0.7 {
            break;
        }
        let delay = 0.10 + 0.04 * rng.f64();
        let raw_err = applied.invert(err);
        let corr = raw_err.scale(1.0 + 0.10 * rng.normal()).add(V2::new(rng.normal(), rng.normal()).scale(raw_err.len() * 0.05));
        let cdur = 0.09 + 0.03 * (raw_err.len() / radius.max(1.0)).max(1.0).log2();
        segs.push(Seg { t0: t + delay, dur: cdur, d: corr });
        pos_raw = pos_raw.add(corr);
        t += delay + cdur;
    }
    let click_t = t + 0.06 + 0.03 * rng.f64();
    let position = |time: f64| segs.iter().fold(V2::ZERO, |acc, s| acc.add(s.d.scale(min_jerk((time - s.t0) / s.dur))));
    // Sensor: poll with jitter, integer counts, no zero reports. Plus hand tremor while moving.
    let mut samples = Vec::new();
    let (mut last, mut acc) = (V2::ZERO, V2::ZERO);
    let mut time = 0.0;
    let period = 1.0 / p.polling_hz;
    let mut tremor = V2::ZERO;
    while time < click_t {
        time += period * (1.0 + 0.05 * rng.normal()).clamp(0.5, 1.5);
        let moving = segs.iter().any(|s| time >= s.t0 && time <= s.t0 + s.dur);
        if moving {
            tremor = tremor.scale(0.9).add(V2::new(rng.normal(), rng.normal()).scale(0.15 * (period * 1000.0).sqrt()));
        }
        let pnow = position(time).add(tremor);
        acc = acc.add(pnow.sub(last));
        last = pnow;
        let (qx, qy) = (acc.x.trunc(), acc.y.trunc());
        if qx != 0.0 || qy != 0.0 {
            samples.push(Sample { t: time, dx: qx, dy: qy });
            acc = V2::new(acc.x - qx, acc.y - qy);
        }
    }
    TrialRecord { id, target, radius, distance_deg: 0.0, applied: *applied, samples, click_t: Some(click_t), curve: None, flick: None, angle_snap: 0.0 }
}

/// Outcome of a correction for one simulated player, scored on fresh flicks.
#[derive(Debug, Clone, Copy)]
pub struct Evaluation {
    /// Median distance from the target after the primary submovement, relative to distance.
    pub median_error: f64,
    /// Mean absolute along-target error (over/undershoot), relative.
    pub mean_overshoot: f64,
    /// Share of flicks whose primary lands inside the target (radius 4% of distance).
    pub primary_hit_rate: f64,
}

/// Score `correction` for this player on many fresh flicks in random directions and distances.
/// The player is unadapted (same motor plan as during calibration), like the first session with
/// a new profile. Ground truth comes straight from the motor model, so the parser is not involved.
pub fn evaluate(p: &SimPlayer, correction: &Profile, flicks: usize, seed: u64) -> Evaluation {
    let mut rng = Rng::new(seed);
    let mut errs = Vec::with_capacity(flicks);
    let (mut over, mut hits) = (0.0, 0usize);
    for _ in 0..flicks {
        let target = V2::from_angle_deg(rng.range(0.0, 360.0)).scale(rng.range(250.0, 1100.0));
        let dist = target.len();
        let range = (p.range_effect * (dist / 600.0).ln()).exp();
        let primary = p.bias.invert(target).scale(range);
        let u = primary.norm();
        let perp = V2::new(-u.y, u.x);
        let pl = primary.len();
        let primary = primary.add(u.scale(pl * p.noise_along * rng.normal())).add(perp.scale(pl * p.noise_perp * rng.normal()));
        let screen = correction.apply(primary);
        let e = screen.sub(target);
        errs.push(e.len() / dist);
        over += (e.dot(target.norm()) / dist).abs();
        if e.len() <= 0.04 * dist {
            hits += 1;
        }
    }
    errs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Evaluation { median_error: errs[errs.len() / 2], mean_overshoot: over / flicks as f64, primary_hit_rate: hits as f64 / flicks as f64 }
}
