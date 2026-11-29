// SPDX-License-Identifier: MIT
//! Blind A/B check: flicks with and without the profile, interleaved in random order, compared
//! with a bootstrap so the verdict says when the difference is just noise.

use crate::core::analysis::{analyze, AnalysisConfig, TrialMetrics, TrialRecord};
use crate::core::profile::Profile;
use crate::core::rng::Rng;
use serde::{Deserialize, Serialize};

/// Order of conditions: blocks of four (two each), shuffled inside each block. `true` = profile.
pub fn conditions(n: usize, seed: u64) -> Vec<bool> {
    let mut rng = Rng::new(seed);
    let mut v = Vec::with_capacity(n);
    while v.len() < n {
        let mut block = [true, true, false, false];
        rng.shuffle(&mut block);
        v.extend_from_slice(&block);
    }
    v.truncate(n);
    v
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Side {
    pub n: usize,
    pub primary_error: f64,
    pub corrections: f64,
    pub time_to_click: f64,
    pub hit_rate: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VerifyReport {
    pub baseline: Side,
    pub profile: Side,
    /// Profile minus baseline median primary error, with a 90% bootstrap interval.
    pub diff: f64,
    pub diff_lo: f64,
    pub diff_hi: f64,
    pub verdict: String,
    pub better: Option<bool>,
}

fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn side(ms: &[&TrialMetrics]) -> Side {
    let n = ms.len();
    let mean = |f: &dyn Fn(&TrialMetrics) -> f64| if n == 0 { 0.0 } else { ms.iter().map(|m| f(m)).sum::<f64>() / n as f64 };
    Side {
        n,
        primary_error: median(ms.iter().map(|m| m.primary_error).collect()),
        corrections: mean(&|m| m.corrections as f64),
        time_to_click: mean(&|m| m.reaction + m.movement_time),
        hit_rate: mean(&|m| if m.hit { 1.0 } else { 0.0 }),
    }
}

pub fn compare(trials: &[TrialRecord], cfg: &AnalysisConfig, seed: u64) -> VerifyReport {
    let metrics: Vec<TrialMetrics> = trials.iter().map(|t| analyze(t, cfg)).collect();
    let is_profile = |t: &TrialRecord| t.applied != Profile::IDENTITY || t.curve.is_some();
    let a: Vec<&TrialMetrics> = trials.iter().zip(&metrics).filter(|(t, m)| m.valid && !is_profile(t)).map(|(_, m)| m).collect();
    let b: Vec<&TrialMetrics> = trials.iter().zip(&metrics).filter(|(t, m)| m.valid && is_profile(t)).map(|(_, m)| m).collect();
    let mut r = VerifyReport { baseline: side(&a), profile: side(&b), ..Default::default() };
    if a.len() < 8 || b.len() < 8 {
        r.verdict = "Not enough clean flicks for a verdict. Run the check again.".into();
        return r;
    }
    r.diff = r.profile.primary_error - r.baseline.primary_error;
    let mut rng = Rng::new(seed);
    let mut diffs = Vec::with_capacity(2000);
    for _ in 0..2000 {
        let ra: Vec<f64> = (0..a.len()).map(|_| a[rng.below(a.len())].primary_error).collect();
        let rb: Vec<f64> = (0..b.len()).map(|_| b[rng.below(b.len())].primary_error).collect();
        diffs.push(median(rb) - median(ra));
    }
    diffs.sort_by(|x, y| x.partial_cmp(y).unwrap());
    r.diff_lo = diffs[(0.05 * diffs.len() as f64) as usize];
    r.diff_hi = diffs[(0.95 * diffs.len() as f64) as usize];
    if r.diff_hi < 0.0 {
        r.better = Some(true);
        r.verdict = format!("The profile helped: your first flick landed {:.1} points closer on average.", -r.diff * 100.0);
    } else if r.diff_lo > 0.0 {
        r.better = Some(false);
        r.verdict = "Without the profile you were more accurate this time. Try a lower strength, or recalibrate when warmed up.".into();
    } else {
        r.better = None;
        r.verdict = "No clear difference yet: the gap is within normal flick-to-flick noise. A longer check or a few days of play gives a clearer answer.".into();
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::profile::V2;
    use crate::core::sim::{run_trial, SimPlayer};

    #[test]
    fn conditions_are_balanced() {
        let c = conditions(40, 9);
        assert_eq!(c.iter().filter(|x| **x).count(), 20);
        for block in c.chunks(4) {
            assert_eq!(block.iter().filter(|x| **x).count(), 2);
        }
    }

    #[test]
    fn detects_a_real_improvement() {
        let bias = Profile { sens: 0.86, yx: 0.92, ..Profile::IDENTITY };
        let mut p = SimPlayer::new(bias, 5);
        p.noise_along = 0.06;
        p.misfire_rate = 0.0;
        let mut rng = Rng::new(11);
        let conds = conditions(64, 3);
        let trials: Vec<TrialRecord> = conds
            .iter()
            .enumerate()
            .map(|(i, use_p)| {
                let applied = if *use_p { bias } else { Profile::IDENTITY };
                // An unadapted player: the motor plan stays the old one (identity), only the screen changes.
                let target = V2::from_angle_deg(i as f64 * 37.0).scale(400.0 + (i % 3) as f64 * 250.0);
                let mut t = run_trial(&p, &mut rng, i as u32, target, 30.0, &Profile::IDENTITY, 600.0);
                t.applied = applied;
                t
            })
            .collect();
        let r = compare(&trials, &AnalysisConfig::default(), 1);
        assert_eq!(r.better, Some(true), "{r:?}");
    }
}
