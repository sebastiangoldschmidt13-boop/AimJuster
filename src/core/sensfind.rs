// SPDX-License-Identifier: MIT
//! Sensitivity finder: one round mixes several sensitivities, trial by trial in a balanced
//! shuffled order (so warm-up and tiredness hit them all equally), then compares accuracy, speed
//! and hits per sensitivity and fits the best one. The mousepad can cap the lowest sensitivity
//! tested (a 180° turn has to fit the pad).

use crate::core::analysis::TrialMetrics;
use crate::core::rng::Rng;

/// Multipliers around your current sensitivity (1.0), log-spaced by `step` (e.g. 1.19), and
/// never below `min_k` (from the mousepad: lower sensitivity than that wouldn't fit it).
pub fn levels(n: usize, step: f64, min_k: f64) -> Vec<f64> {
    let n = n.clamp(3, 7);
    let half = (n as f64 - 1.0) / 2.0;
    let mut v: Vec<f64> = (0..n).map(|i| step.powf(i as f64 - half)).collect();
    if let Some(&lowest) = v.first() {
        if lowest < min_k {
            let shift = min_k / lowest;
            v.iter_mut().for_each(|k| *k *= shift);
        }
    }
    v.iter().map(|k| (k * 1000.0).round() / 1000.0).collect()
}

/// Which level each trial uses: blocks that contain every level once, each block shuffled.
pub fn schedule(levels: usize, per_level: usize, seed: u64) -> Vec<usize> {
    let mut rng = Rng::new(seed);
    let mut out = Vec::with_capacity(levels * per_level);
    for _ in 0..per_level {
        let mut block: Vec<usize> = (0..levels).collect();
        for i in (1..block.len()).rev() {
            let j = (rng.range(0.0, (i + 1) as f64) as usize).min(i);
            block.swap(i, j);
        }
        out.extend(block);
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct LevelStats {
    pub k: f64,
    pub n: usize,
    /// Median distance from target after the first flick, relative to the distance.
    pub error: f64,
    /// Mean seconds from target to click.
    pub time: f64,
    pub hit_rate: f64,
    /// Lower is better (error, time and misses combined, relative to the other levels).
    pub score: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SensResult {
    pub levels: Vec<LevelStats>,
    /// Best multiplier (from a curve fitted through the scores, inside the tested range).
    pub best_k: f64,
    /// Share of resampled rounds that pick the same level as best (0..1).
    pub confidence: f64,
    pub text: String,
}

fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn stats_for(groups: &[Vec<&TrialMetrics>], ks: &[f64]) -> Vec<LevelStats> {
    let raw: Vec<(f64, f64, f64, usize)> = groups
        .iter()
        .map(|g| {
            let n = g.len().max(1) as f64;
            (median(g.iter().map(|m| m.primary_error).collect()), g.iter().map(|m| m.reaction + m.movement_time).sum::<f64>() / n, g.iter().filter(|m| m.hit).count() as f64 / n, g.len())
        })
        .collect();
    // Each part relative to the average level, then combined: accuracy counts most.
    let avg = |f: &dyn Fn(&(f64, f64, f64, usize)) -> f64| raw.iter().map(f).sum::<f64>() / raw.len().max(1) as f64;
    let (e0, t0) = (avg(&|r| r.0).max(1e-9), avg(&|r| r.1).max(1e-9));
    raw.iter()
        .zip(ks)
        .map(|(r, k)| LevelStats { k: *k, n: r.3, error: r.0, time: r.1, hit_rate: r.2, score: r.0 / e0 + 0.5 * r.1 / t0 + 0.5 * (1.0 - r.2) })
        .collect()
}

/// Least-squares parabola through (log k, score); its minimum if it opens upward and lies inside
/// the tested range, else the best tested level.
fn best_of(levels: &[LevelStats]) -> f64 {
    let pts: Vec<(f64, f64)> = levels.iter().filter(|l| l.n >= 3 && l.score.is_finite()).map(|l| (l.k.ln(), l.score)).collect();
    let fallback = levels.iter().filter(|l| l.score.is_finite()).min_by(|a, b| a.score.partial_cmp(&b.score).unwrap()).map(|l| l.k).unwrap_or(1.0);
    if pts.len() < 3 {
        return fallback;
    }
    let n = pts.len() as f64;
    let (mut sx, mut sx2, mut sx3, mut sx4, mut sy, mut sxy, mut sx2y) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for (x, y) in &pts {
        sx += x;
        sx2 += x * x;
        sx3 += x * x * x;
        sx4 += x * x * x * x;
        sy += y;
        sxy += x * y;
        sx2y += x * x * y;
    }
    // Normal equations for y = a + b x + c x².
    let m = [[n, sx, sx2], [sx, sx2, sx3], [sx2, sx3, sx4]];
    let r = [sy, sxy, sx2y];
    let det = |m: [[f64; 3]; 3]| m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    let d = det(m);
    if d.abs() < 1e-12 {
        return fallback;
    }
    let col = |i: usize| {
        let mut mm = m;
        for row in 0..3 {
            mm[row][i] = r[row];
        }
        det(mm) / d
    };
    let (b, c) = (col(1), col(2));
    if c <= 1e-9 {
        return fallback;
    }
    let x = -b / (2.0 * c);
    let (lo, hi) = (pts.first().unwrap().0, pts.last().unwrap().0);
    if x < lo || x > hi {
        return fallback;
    }
    (x.exp() * 1000.0).round() / 1000.0
}

/// Score a finished round. `trials`: (level index, metrics) for each trial.
pub fn analyze(ks: &[f64], trials: &[(usize, TrialMetrics)], seed: u64) -> Option<SensResult> {
    let valid: Vec<&(usize, TrialMetrics)> = trials.iter().filter(|(i, m)| m.valid && *i < ks.len()).collect();
    let mut groups: Vec<Vec<&TrialMetrics>> = vec![Vec::new(); ks.len()];
    for (i, m) in &valid {
        groups[*i].push(m);
    }
    if groups.iter().any(|g| g.len() < 3) {
        return None;
    }
    let levels = stats_for(&groups, ks);
    let best_k = best_of(&levels);
    // Confidence: resample each level's trials and see how often the same level wins.
    let nearest = |k: f64| ks.iter().enumerate().min_by(|a, b| (a.1.ln() - k.ln()).abs().partial_cmp(&(b.1.ln() - k.ln()).abs()).unwrap()).map(|x| x.0).unwrap_or(0);
    let target = nearest(best_k);
    let mut rng = Rng::new(seed);
    let mut agree = 0;
    const ROUNDS: usize = 150;
    for _ in 0..ROUNDS {
        let re: Vec<Vec<&TrialMetrics>> = groups.iter().map(|g| (0..g.len()).map(|_| g[(rng.range(0.0, g.len() as f64) as usize).min(g.len() - 1)]).collect()).collect();
        let l = stats_for(&re, ks);
        let win = l.iter().enumerate().min_by(|a, b| a.1.score.partial_cmp(&b.1.score).unwrap()).map(|x| x.0).unwrap_or(0);
        if win == target || (win as i64 - target as i64).abs() == 1 && (ks[win] / ks[target]).ln().abs() < 0.2 {
            agree += 1;
        }
    }
    let confidence = agree as f64 / ROUNDS as f64;
    let change = (best_k - 1.0) * 100.0;
    let text = if change.abs() < 4.0 {
        "Your current sensitivity is already about the best of what you tried.".to_string()
    } else {
        format!("You aimed best about {:.0}% {} than now.", change.abs(), if change > 0.0 { "faster" } else { "slower" })
    };
    Some(SensResult { levels, best_k, confidence, text })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::profile::V2;

    fn metrics(err: f64, time: f64, hit: bool) -> TrialMetrics {
        TrialMetrics { valid: true, reject: None, reaction: 0.2, movement_time: time - 0.2, primary_time: 0.2, primary_raw: V2::ZERO, primary_screen: V2::ZERO, primary_ratio: 1.0, angle_error: 0.0, primary_error: err, corrections: 1, peak_speed: 1000.0, hit, click_error: 0.0, path_ratio: 1.0 }
    }

    #[test]
    fn levels_schedule_and_pad_cap() {
        let l = levels(5, 1.19, 0.0);
        assert_eq!(l.len(), 5);
        assert!((l[2] - 1.0).abs() < 1e-9 && l[0] < 0.75 && l[4] > 1.4);
        // The pad can't take sensitivities below 0.9x: the range moves up.
        let capped = levels(5, 1.19, 0.9);
        assert!((capped[0] - 0.9).abs() < 1e-3);
        let s = schedule(5, 12, 3);
        assert_eq!(s.len(), 60);
        for lv in 0..5 {
            assert_eq!(s.iter().filter(|&&x| x == lv).count(), 12);
        }
        // Every block of 5 has each level once.
        for b in s.chunks(5) {
            let mut c = b.to_vec();
            c.sort();
            assert_eq!(c, vec![0, 1, 2, 3, 4]);
        }
    }

    #[test]
    fn finds_the_sensitivity_a_player_aims_best_with() {
        let ks = levels(5, 1.19, 0.0);
        let mut rng = Rng::new(11);
        // This player is most accurate around 1.19x (error grows with distance from it in log
        // space) and a bit faster with higher sensitivity.
        let mut trials = Vec::new();
        for (i, k) in schedule(5, 14, 5).into_iter().map(|i| (i, ks[i])) {
            let d = (k / 1.19f64).ln();
            let err = 0.10 + 0.9 * d * d + rng.range(-0.02, 0.02);
            let time = 0.75 - 0.05 * k.ln() + rng.range(-0.05, 0.05);
            trials.push((i, metrics(err, time, err < 0.16)));
        }
        let r = analyze(&ks, &trials, 9).unwrap();
        assert!(r.best_k > 1.05 && r.best_k < 1.35, "best {}", r.best_k);
        assert!(r.confidence > 0.6, "confidence {}", r.confidence);
        assert!(analyze(&ks, &trials[..6], 1).is_none());
    }
}
