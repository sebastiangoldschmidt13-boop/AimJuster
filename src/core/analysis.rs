// SPDX-License-Identifier: MIT
//! Turns one recorded flick (raw mouse reports with timestamps) into measurements.
//!
//! The key measurement is the end of the *primary submovement*: the first, ballistic part of a
//! flick that the brain plans before any visual correction. Where it lands, relative to the target,
//! shows the player's systematic over- or undershoot in that direction. Corrective submovements
//! after it are counted separately; the goal of a profile is to make them unnecessary.

use crate::core::profile::{Profile, V2};
use serde::{Deserialize, Serialize};

/// One raw mouse report. `t` is seconds since the target appeared; `dx`/`dy` are counts.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    pub t: f64,
    pub dx: f64,
    pub dy: f64,
}

/// Everything recorded for one target.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrialRecord {
    pub id: u32,
    /// Where the target is, in *screen counts* (what the crosshair had to travel).
    pub target: V2,
    /// Target radius in screen counts.
    pub radius: f64,
    /// Angular distance in degrees, for reports only.
    pub distance_deg: f64,
    /// The profile the trainer applied to each raw report during this trial.
    pub applied: Profile,
    pub samples: Vec<Sample>,
    /// Seconds after target onset when the player clicked.
    pub click_t: Option<f64>,
    /// Distance-correction curve the trainer applied per report (None = off).
    #[serde(default)]
    pub curve: Option<crate::core::curve::SpeedCurve>,
    /// Flick curve the trainer applied per report (None = off).
    #[serde(default)]
    pub flick: Option<crate::core::flick::FlickCurve>,
    /// Angle snapping the trainer applied (degrees, 0 = off).
    #[serde(default)]
    pub angle_snap: f64,
}

/// Measurements for one trial.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct TrialMetrics {
    pub valid: bool,
    pub reject: Option<String>,
    /// Seconds from target onset to movement onset.
    pub reaction: f64,
    /// Seconds from movement onset to click.
    pub movement_time: f64,
    /// Seconds from movement onset to the end of the primary submovement.
    pub primary_time: f64,
    /// Raw counts moved during the primary submovement.
    pub primary_raw: V2,
    /// Screen counts moved during the primary submovement (raw counts through `applied`).
    pub primary_screen: V2,
    /// Screen primary distance along the target direction divided by target distance (1 = perfect).
    pub primary_ratio: f64,
    /// Angle between target direction and primary movement, degrees (positive = clockwise).
    pub angle_error: f64,
    /// Distance from target after the primary submovement, relative to target distance.
    pub primary_error: f64,
    /// Number of corrective submovements after the primary one.
    pub corrections: u32,
    /// Peak speed of the primary submovement in counts per second.
    pub peak_speed: f64,
    pub hit: bool,
    /// Distance from target centre at the click, in screen counts.
    pub click_error: f64,
    /// Total screen path length divided by the straight-line distance.
    pub path_ratio: f64,
}

/// Tunable thresholds for the submovement parser.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AnalysisConfig {
    /// Smoothing (seconds, Gaussian sigma) never below this.
    pub min_sigma: f64,
    /// Primary ends when speed falls below this fraction of its peak.
    pub stop_frac: f64,
    /// A dip below this fraction of the peak that is followed by a clear rise starts a new submovement.
    pub dip_frac: f64,
    /// The rise after a dip that counts as a new submovement (fraction of the peak).
    pub rise_frac: f64,
    /// A corrective submovement needs at least this peak (fraction of the primary peak).
    pub correction_frac: f64,
    pub min_reaction: f64,
    pub max_reaction: f64,
    pub min_ratio: f64,
    pub max_ratio: f64,
    pub max_angle: f64,
}

impl Default for AnalysisConfig {
    fn default() -> Self {
        AnalysisConfig {
            min_sigma: 0.004,
            stop_frac: 0.08,
            dip_frac: 0.40,
            rise_frac: 0.10,
            correction_frac: 0.10,
            min_reaction: 0.09,
            max_reaction: 1.6,
            min_ratio: 0.35,
            max_ratio: 2.2,
            max_angle: 35.0,
        }
    }
}

const DT: f64 = 0.001;

/// Spread each report over the time it covers and return per-millisecond displacement bins.
/// Reports cover `[t - w, t]` where `w` is the gap since the previous report, capped at 1.5x the
/// typical polling interval (a long gap means the mouse was resting, not moving slowly).
fn bins(samples: &[Sample], deltas: &[V2], t_end: f64, typical: f64) -> Vec<V2> {
    let n = ((t_end / DT).ceil() as usize).max(1) + 1;
    let mut out = vec![V2::ZERO; n];
    let mut prev_t = 0.0f64;
    for (s, d) in samples.iter().zip(deltas) {
        let w = (s.t - prev_t).min(typical * 1.5).max(1e-5);
        let (a, b) = ((s.t - w).max(0.0), s.t.max(0.0));
        prev_t = s.t;
        if b <= 0.0 {
            out[0] = out[0].add(*d);
            continue;
        }
        let (ia, ib) = ((a / DT).floor() as usize, ((b / DT).ceil() as usize).max(1));
        let span = (b - a).max(1e-9);
        for i in ia..ib.min(n) {
            let lo = (i as f64 * DT).max(a);
            let hi = ((i + 1) as f64 * DT).min(b);
            if hi > lo {
                out[i] = out[i].add(d.scale((hi - lo) / span));
            }
        }
        if ib > n {
            out[n - 1] = out[n - 1].add(d.scale(((b - (n as f64 * DT)).max(0.0)) / span));
        }
    }
    out
}

fn gaussian_smooth(v: &[V2], sigma_bins: f64) -> Vec<V2> {
    let r = (sigma_bins * 3.0).ceil() as isize;
    let kernel: Vec<f64> = (-r..=r).map(|k| (-(k as f64).powi(2) / (2.0 * sigma_bins * sigma_bins)).exp()).collect();
    let n = v.len() as isize;
    (0..n)
        .map(|i| {
            let (mut acc, mut wsum) = (V2::ZERO, 0.0);
            for (j, w) in kernel.iter().enumerate() {
                let k = i + j as isize - r;
                if k >= 0 && k < n {
                    acc = acc.add(v[k as usize].scale(*w));
                    wsum += w;
                }
            }
            acc.scale(1.0 / wsum.max(1e-12))
        })
        .collect()
}

/// Median gap between consecutive reports, ignoring rests. Falls back to 1 ms.
pub fn typical_interval(samples: &[Sample]) -> f64 {
    let mut gaps: Vec<f64> = samples.windows(2).map(|w| w[1].t - w[0].t).filter(|g| *g > 0.0 && *g < 0.05).collect();
    if gaps.is_empty() {
        return 0.001;
    }
    gaps.sort_by(|a, b| a.partial_cmp(b).unwrap());
    gaps[gaps.len() / 2].clamp(0.000_1, 0.02)
}

/// Analyse one trial.
pub fn analyze(trial: &TrialRecord, cfg: &AnalysisConfig) -> TrialMetrics {
    let mut m = TrialMetrics::default();
    let reject = |mut m: TrialMetrics, why: &str| {
        m.valid = false;
        m.reject = Some(why.to_string());
        m
    };
    let tlen = trial.target.len();
    if tlen <= 0.0 || trial.samples.is_empty() {
        return reject(m, "no movement");
    }
    let Some(click_t) = trial.click_t else { return reject(m, "no click") };
    let samples: Vec<Sample> = trial.samples.iter().copied().filter(|s| s.t <= click_t + 1e-9).collect();
    if samples.is_empty() {
        return reject(m, "no movement");
    }
    let raw: Vec<V2> = samples.iter().map(|s| V2::new(s.dx, s.dy)).collect();
    let gain = crate::core::flick::Gain::new(trial.curve, trial.flick).with_snap(trial.angle_snap);
    let scr: Vec<V2> = if !gain.is_some() && gain.angle_snap == 0.0 {
        raw.iter().map(|d| trial.applied.apply(*d)).collect()
    } else {
        let mut prev = 0.0f64;
        samples
            .iter()
            .zip(&raw)
            .map(|(s, d)| {
                let dt = ((s.t - prev) * 1000.0).max(0.0);
                prev = s.t;
                gain.apply(&trial.applied, *d, if dt > 0.0 { dt } else { crate::core::curve::TIME_MAX_MS })
            })
            .collect()
    };
    let typical = typical_interval(&samples);
    let t_end = click_t.max(samples.last().map(|s| s.t).unwrap_or(0.0)) + 0.002;
    let raw_bins = bins(&samples, &raw, t_end, typical);
    let scr_bins = bins(&samples, &scr, t_end, typical);
    let n = scr_bins.len();

    // Velocity in screen counts per second, smoothed. Smoothing scales with polling: a 125 Hz
    // mouse needs more than an 8 kHz one to get a clean speed curve.
    let sigma = cfg.min_sigma.max(typical * 1.1) / DT;
    let vel: Vec<V2> = gaussian_smooth(&scr_bins, sigma).iter().map(|d| d.scale(1.0 / DT)).collect();
    let speed: Vec<f64> = vel.iter().map(|v| v.len()).collect();
    let global_peak = speed.iter().cloned().fold(0.0, f64::max);
    if global_peak <= 0.0 {
        return reject(m, "no movement");
    }
    // Primary peak: the first local maximum reaching half of the trial's top speed.
    let mut peak_i = 0;
    for i in 0..n {
        if speed[i] >= 0.5 * global_peak {
            let mut j = i;
            while j + 1 < n && speed[j + 1] >= speed[j] {
                j += 1;
            }
            peak_i = j;
            break;
        }
    }
    let peak = speed[peak_i];
    // Onset: walk back from the peak until speed is tiny.
    let mut onset_i = peak_i;
    while onset_i > 0 && speed[onset_i] > 0.05 * peak {
        onset_i -= 1;
    }
    // Primary end.
    let dir = trial.target.norm();
    let mut end_i = n - 1;
    let mut i = peak_i + 1;
    while i < n {
        if speed[i] < cfg.stop_frac * peak {
            end_i = i;
            break;
        }
        if vel[i].dot(dir) < 0.0 {
            end_i = i;
            break;
        }
        let local_min = speed[i] <= speed[i - 1] && (i + 1 >= n || speed[i] <= speed[i + 1]);
        if local_min && speed[i] < cfg.dip_frac * peak {
            // Look ahead for a clear rise before the next fall.
            let mut j = i + 1;
            let mut hi = speed[i];
            while j < n && speed[j] >= speed[j - 1] {
                hi = speed[j];
                j += 1;
            }
            if hi - speed[i] >= cfg.rise_frac * peak {
                end_i = i;
                break;
            }
        }
        i += 1;
    }
    let cum = |b: &[V2], upto: usize| b.iter().take(upto + 1).fold(V2::ZERO, |a, d| a.add(*d));
    m.primary_raw = cum(&raw_bins, end_i);
    m.primary_screen = cum(&scr_bins, end_i);
    m.reaction = onset_i as f64 * DT;
    m.primary_time = (end_i - onset_i) as f64 * DT;
    m.movement_time = (click_t - m.reaction).max(0.0);
    m.peak_speed = peak;
    m.primary_ratio = m.primary_screen.dot(dir) / tlen;
    m.angle_error = dir.cross(m.primary_screen).atan2(dir.dot(m.primary_screen)).to_degrees();
    m.primary_error = m.primary_screen.sub(trial.target).len() / tlen;

    // Corrective submovements: later speed peaks with real prominence.
    let mut corrections = 0;
    let mut k = end_i + 1;
    let mut trough = speed.get(end_i).copied().unwrap_or(0.0);
    while k + 1 < n {
        if speed[k] < trough {
            trough = speed[k];
        }
        let is_peak = speed[k] >= speed[k - 1] && speed[k] > speed[k + 1];
        if is_peak && speed[k] >= cfg.correction_frac * peak && speed[k] - trough >= 0.6 * cfg.correction_frac * peak {
            corrections += 1;
            trough = speed[k];
        }
        k += 1;
    }
    m.corrections = corrections;
    let fin = scr.iter().fold(V2::ZERO, |a, d| a.add(*d));
    m.click_error = fin.sub(trial.target).len();
    m.hit = m.click_error <= trial.radius;
    let path: f64 = scr.iter().map(|d| d.len()).sum();
    m.path_ratio = path / tlen;

    if m.reaction < cfg.min_reaction {
        return reject(m, "moved before the target appeared");
    }
    if m.reaction > cfg.max_reaction {
        return reject(m, "started too late");
    }
    if !(cfg.min_ratio..=cfg.max_ratio).contains(&m.primary_ratio) {
        return reject(m, "flick far off distance");
    }
    if m.angle_error.abs() > cfg.max_angle {
        return reject(m, "flick in the wrong direction");
    }
    m.valid = true;
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A clean minimum-jerk flick from 0 to `d` taking `dur` seconds, starting at `t0`, at `hz`.
    fn flick(d: V2, t0: f64, dur: f64, hz: f64, overshoot: f64, correction: bool) -> Vec<Sample> {
        let pos = |t: f64| -> V2 {
            let first = d.scale(overshoot);
            let mj = |tau: f64| {
                let s = tau.clamp(0.0, 1.0);
                10.0 * s.powi(3) - 15.0 * s.powi(4) + 6.0 * s.powi(5)
            };
            let mut p = first.scale(mj((t - t0) / dur));
            if correction {
                let c0 = t0 + dur + 0.12;
                p = p.add(d.sub(first).scale(mj((t - c0) / 0.18)));
            }
            p
        };
        let mut out = Vec::new();
        let (mut last, mut acc) = (V2::ZERO, V2::ZERO);
        let mut t = 0.0;
        while t < t0 + dur + 0.6 {
            t += 1.0 / hz;
            let p = pos(t);
            acc = acc.add(p.sub(last));
            last = p;
            let (qx, qy) = (acc.x.trunc(), acc.y.trunc());
            if qx != 0.0 || qy != 0.0 {
                out.push(Sample { t, dx: qx, dy: qy });
                acc = V2::new(acc.x - qx, acc.y - qy);
            }
        }
        out
    }

    fn trial(d: V2, samples: Vec<Sample>, click: f64) -> TrialRecord {
        TrialRecord { id: 0, target: d, radius: 20.0, distance_deg: 10.0, applied: Profile::IDENTITY, samples, click_t: Some(click), curve: None, flick: None, angle_snap: 0.0 }
    }

    #[test]
    fn measures_overshoot_and_correction_at_any_polling_rate() {
        for hz in [125.0, 500.0, 1000.0, 4000.0, 8000.0] {
            let d = V2::new(600.0, -150.0);
            let tr = trial(d, flick(d, 0.22, 0.25, hz, 1.10, true), 0.95);
            let m = analyze(&tr, &AnalysisConfig::default());
            assert!(m.valid, "{hz} Hz: {:?}", m.reject);
            assert!((m.primary_ratio - 1.10).abs() < 0.03, "{hz} Hz ratio {}", m.primary_ratio);
            assert_eq!(m.corrections, 1, "{hz} Hz corrections");
            assert!((m.reaction - 0.22).abs() < 0.02, "{hz} Hz reaction {}", m.reaction);
            assert!(m.hit, "{hz} Hz final error {}", m.click_error);
        }
    }

    #[test]
    fn clean_flick_has_no_corrections() {
        let d = V2::new(-300.0, 400.0);
        let m = analyze(&trial(d, flick(d, 0.2, 0.3, 1000.0, 1.0, false), 0.8), &AnalysisConfig::default());
        assert!(m.valid);
        assert_eq!(m.corrections, 0);
        assert!((m.primary_ratio - 1.0).abs() < 0.02);
        assert!(m.angle_error.abs() < 1.0);
    }

    #[test]
    fn rejects_anticipation_and_no_click() {
        let d = V2::new(500.0, 0.0);
        let m = analyze(&trial(d, flick(d, 0.0, 0.25, 1000.0, 1.0, false), 0.6), &AnalysisConfig::default());
        assert!(!m.valid);
        let mut t = trial(d, flick(d, 0.2, 0.25, 1000.0, 1.0, false), 0.6);
        t.click_t = None;
        assert!(!analyze(&t, &AnalysisConfig::default()).valid);
    }

    #[test]
    fn applied_profile_changes_screen_path() {
        let d = V2::new(400.0, 0.0);
        let mut t = trial(d, flick(d, 0.2, 0.25, 1000.0, 1.0, false), 0.8);
        t.applied = Profile { sens: 1.1, ..Profile::IDENTITY };
        let m = analyze(&t, &AnalysisConfig::default());
        assert!((m.primary_ratio - 1.1).abs() < 0.02, "{}", m.primary_ratio);
        assert!((m.primary_raw.x - 400.0).abs() < 8.0);
    }
}
