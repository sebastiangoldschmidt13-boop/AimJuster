// SPDX-License-Identifier: MIT
//! Auto-tune: keep refining the active profile from ordinary practice and drill rounds.
//!
//! Those rounds run with the active profile (and its distance correction) applied, so what the
//! player produces on screen already includes the correction. Fitting a profile on the *screen*
//! movement measures what is still off; stacking that fix on top of the active profile gives the
//! next profile. The same statistical gate and "wouldn't help on unseen flicks" guard as a full
//! calibration decide whether anything changes, so steady aim leaves the profile alone.

use crate::core::analysis::{TrialMetrics, TrialRecord};
use crate::core::fit::{self, FitConfig, Observation};
use crate::core::methods::HELP_MARGIN;
use crate::core::profile::{compose, Limits, ParamMask, Profile};

/// Flicks needed before auto-tune looks at a pool (about two practice rounds).
pub const MIN_FLICKS: usize = 48;
/// Auto-tune checks after every round, so it asks for more than a one-off calibration: the fix
/// must cut the unseen-flick error by at least 3%...
pub const TUNE_MARGIN: f64 = 0.97;
/// ...and change some value by at least 1.5% (rotation: 1.5Â°), or it isn't worth changing a
/// profile the player is used to.
pub const MIN_STEP: f64 = 0.015;

#[derive(Debug, Clone, PartialEq)]
pub struct TuneResult {
    /// The remaining error, as a profile applied after the active one (identity = nothing left).
    pub residual: Profile,
    /// Which residual values passed the gate.
    pub mask: ParamMask,
    /// Median first-flick error on unseen flicks: as they are, and with the residual fix.
    pub cv_before: f64,
    pub cv_after: f64,
    /// The profile to use next (`residual âˆ˜ active`), clamped to the safe limits.
    pub next: Profile,
    pub n_valid: usize,
    /// True when the fix passed the gate and helps on unseen flicks.
    pub changes: bool,
    pub message: String,
}

/// Observations in screen space: where the flick landed with the active profile applied.
pub fn screen_observations(trials: &[TrialRecord], metrics: &[TrialMetrics]) -> Vec<Observation> {
    trials
        .iter()
        .zip(metrics)
        .filter(|(_, m)| m.valid && m.primary_screen.len() > 0.0)
        .map(|(t, m)| Observation { target: t.target, primary: m.primary_screen, bin: fit::bin_of(t.target) })
        .collect()
}

/// `allow_overall`: may auto-tune change overall sensitivity (the same switch as calibration's
/// "Also change overall sensitivity")? Otherwise only the balance between directions changes.
pub fn tune(trials: &[TrialRecord], metrics: &[TrialMetrics], active: &Profile, fcfg: &FitConfig, allow_overall: bool) -> TuneResult {
    let obs = screen_observations(trials, metrics);
    let mut out = TuneResult { residual: Profile::IDENTITY, mask: ParamMask::NONE, cv_before: 0.0, cv_after: 0.0, next: *active, n_valid: obs.len(), changes: false, message: String::new() };
    let mut sectors = [0usize; 8];
    for o in &obs {
        sectors[o.bin / 2] += 1;
    }
    if obs.len() < MIN_FLICKS || sectors.iter().any(|c| *c < 2) {
        out.message = format!("Auto-tune is collecting flicks ({} of {} with every direction covered).", obs.len(), MIN_FLICKS);
        return out;
    }
    let t = fit::fit_tier(&obs, ParamMask::FULL, fcfg);
    out.cv_before = t.cv_error_before;
    out.cv_after = t.cv_error_after;
    if t.mask.count() == 0 {
        out.message = format!("Auto-tune checked {} flicks: your profile still fits, nothing to change.", obs.len());
        return out;
    }
    if t.cv_error_after >= t.cv_error_before * HELP_MARGIN.min(TUNE_MARGIN) {
        out.message = format!("Auto-tune checked {} flicks: a change wouldn't help enough on unseen flicks ({:.1}% â†’ {:.1}%), so the profile stays.", obs.len(), t.cv_error_before * 100.0, t.cv_error_after * 100.0);
        return out;
    }
    let mut residual = t.profile;
    if !allow_overall {
        residual = residual.balanced();
    }
    let step = (residual.yx - 1.0).abs().max((residual.left - 1.0).abs()).max((residual.up - 1.0).abs()).max(residual.rotation.abs() / 100.0).max(if allow_overall { (residual.sens - 1.0).abs() } else { 0.0 });
    if step < MIN_STEP {
        out.message = format!("Auto-tune checked {} flicks: what's left is under {:.1}%, so the profile stays.", obs.len(), MIN_STEP * 100.0);
        return out;
    }
    out.residual = residual;
    out.mask = t.mask;
    out.next = compose(&residual, active).0.clamped(&Limits::default());
    out.changes = out.next != *active;
    out.message = format!(
        "Auto-tune from {} flicks: first-flick error on unseen flicks {:.1}% â†’ {:.1}%. Change on top of your profile: {}.",
        obs.len(),
        t.cv_error_before * 100.0,
        t.cv_error_after * 100.0,
        residual.summary()
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::analysis::{analyze, AnalysisConfig};
    use crate::core::rng::Rng;
    use crate::core::sim::{self, SimPlayer};
    use crate::core::profile::V2;

    /// Practice flicks for a day-one player with `active` applied by the driver.
    fn practice(p: &SimPlayer, active: &Profile, n: usize, seed: u64) -> (Vec<TrialRecord>, Vec<TrialMetrics>) {
        let mut rng = Rng::new(seed);
        let mut trials = Vec::new();
        for i in 0..n {
            let target = V2::from_angle_deg(rng.range(0.0, 360.0)).scale(rng.range(350.0, 1000.0));
            // Same model as calibration and the benchmark: the hand does what it always did, the
            // driver applies the active profile to the raw reports.
            let mut tr = sim::run_trial(p, &mut rng, i as u32, target, 40.0, &Profile::IDENTITY, 650.0);
            tr.applied = *active;
            trials.push(tr);
        }
        let m = trials.iter().map(|t| analyze(t, &AnalysisConfig::default())).collect();
        (trials, m)
    }

    #[test]
    fn finds_what_the_active_profile_still_misses() {
        // True bias: vertical 0.90, left 1.07. The active profile only fixed the vertical half-way.
        let truth = Profile { yx: 0.90, left: 1.07, ..Profile::IDENTITY };
        let mut p = SimPlayer::new(truth, 7);
        p.noise_along = 0.07;
        let active = Profile { yx: 0.95, ..Profile::IDENTITY };
        let (t, m) = practice(&p, &active, 120, 11);
        let r = tune(&t, &m, &active, &FitConfig::default(), false);
        assert!(r.changes, "{}", r.message);
        // The next profile should be much closer to the truth than the active one.
        let err = |q: &Profile| (q.yx / truth.yx - 1.0).abs() + (q.left / truth.left - 1.0).abs();
        assert!(err(&r.next) < err(&active) * 0.6, "active {:?} next {:?}", active, r.next);
        assert!(r.cv_after < r.cv_before);
    }

    #[test]
    fn leaves_a_correct_profile_alone() {
        let truth = Profile { yx: 0.92, up: 1.05, ..Profile::IDENTITY };
        let mut changed = 0;
        for seed in 0..10 {
            let mut p = SimPlayer::new(truth, 30 + seed);
            p.noise_along = 0.08;
            let (t, m) = practice(&p, &truth, 100, 40 + seed);
            let r = tune(&t, &m, &truth, &FitConfig::default(), false);
            if r.changes {
                eprintln!("seed {seed}: {} ({:?})", r.message, r.mask);
                changed += 1;
            }
        }
        assert!(changed <= 1, "auto-tune changed a correct profile in {changed} of 10 pools");
    }

    #[test]
    fn waits_for_enough_flicks() {
        let p = SimPlayer::new(Profile { yx: 0.9, ..Profile::IDENTITY }, 3);
        let (t, m) = practice(&p, &Profile::IDENTITY, 20, 4);
        let r = tune(&t, &m, &Profile::IDENTITY, &FitConfig::default(), false);
        assert!(!r.changes);
        assert!(r.message.contains("collecting"));
    }

    /// The app's loop: 60-target practice rounds, pool cleared after each change. Starting from
    /// no profile it should get close to the truth, then stop moving.
    #[test]
    fn converges_over_rounds_then_stops() {
        let truth = Profile { yx: 0.90, left: 1.06, up: 0.96, ..Profile::IDENTITY };
        let mut p = SimPlayer::new(truth, 77);
        p.noise_along = 0.08;
        let mut active = Profile::IDENTITY;
        let mut pool_t: Vec<TrialRecord> = Vec::new();
        let mut changes = Vec::new();
        let mut steps: Vec<(f64, f64)> = Vec::new();
        let err = |q: &Profile| {
            let b = truth.balanced();
            let q = q.balanced();
            (q.yx / b.yx - 1.0).abs().max((q.left / b.left - 1.0).abs()).max((q.up / b.up - 1.0).abs())
        };
        for round in 0..14u64 {
            let (t, _) = practice(&p, &active, 60, 900 + round);
            pool_t.extend(t);
            let m: Vec<_> = pool_t.iter().map(|t| analyze(t, &AnalysisConfig::default())).collect();
            let r = tune(&pool_t, &m, &active, &FitConfig::default(), false);
            if r.changes {
                changes.push(round);
                steps.push((err(&active), err(&r.next)));
                active = r.next;
                pool_t.clear();
            }
        }
        assert!(err(&active) < 0.035, "final {:?} vs truth {:?} (changes in rounds {:?})", active, truth, changes);
        assert!(!changes.is_empty() && changes.len() <= 4, "changes in rounds {changes:?}");
        // Never drifts: every change moves the profile closer to the truth (1% tolerance).
        for (before, after) in &steps {
            assert!(after <= &(before + 0.01), "a change moved away from the truth: {steps:?}");
        }
    }
}
