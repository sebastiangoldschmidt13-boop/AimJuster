// SPDX-License-Identifier: MIT
//! Calibration plan (which targets to show) and the full analysis pipeline.

use crate::core::analysis::{analyze, AnalysisConfig, TrialMetrics, TrialRecord};
use crate::core::fit::{self, DirBin, FitConfig, Observation, TierFit};
use crate::core::profile::{ParamMask, Profile};
use crate::core::rng::Rng;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Quick,
    Standard,
    Precision,
}

impl Mode {
    pub fn reps(self) -> usize {
        match self {
            Mode::Quick => 1,
            Mode::Standard => 2,
            Mode::Precision => 3,
        }
    }
    pub fn trials(self) -> usize {
        DIRECTIONS * DISTANCES.len() * self.reps()
    }
    pub fn label(self) -> &'static str {
        match self {
            Mode::Quick => "Quick",
            Mode::Standard => "Standard",
            Mode::Precision => "Precision",
        }
    }
    pub const ALL: [Mode; 3] = [Mode::Quick, Mode::Standard, Mode::Precision];
}

pub const DIRECTIONS: usize = 16;
/// Target distances as fractions of the largest distance that fits on screen in every direction.
pub const DISTANCES: [f64; 3] = [0.32, 0.58, 0.88];

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PlannedTarget {
    pub angle_deg: f64,
    /// Fraction of the maximum distance (see [`DISTANCES`]).
    pub distance_frac: f64,
}

/// Every direction and distance, shuffled so no direction repeats back to back. Each direction gets
/// a small random angle jitter so the player can't learn a fixed pattern.
pub fn plan(mode: Mode, seed: u64) -> Vec<PlannedTarget> {
    let mut rng = Rng::new(seed);
    let mut v = Vec::with_capacity(mode.trials());
    for _ in 0..mode.reps() {
        for d in 0..DIRECTIONS {
            for &frac in &DISTANCES {
                let jitter = rng.range(-4.0, 4.0);
                v.push(PlannedTarget { angle_deg: (d as f64 * 360.0 / DIRECTIONS as f64 + jitter).rem_euclid(360.0), distance_frac: frac * rng.range(0.94, 1.06) });
            }
        }
    }
    rng.shuffle(&mut v);
    for _ in 0..200 {
        let mut fixed = true;
        for i in 1..v.len() {
            let a = (v[i].angle_deg - v[i - 1].angle_deg).abs();
            if a.min(360.0 - a) < 15.0 {
                let j = rng.below(v.len());
                v.swap(i, j);
                fixed = false;
            }
        }
        if fixed {
            break;
        }
    }
    v
}

/// Minimum data before AimJuster will produce a profile.
pub const MIN_VALID: usize = 28;
pub const MIN_PER_SECTOR: usize = 2;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalibrationResult {
    pub ok: bool,
    pub message: String,
    pub n_trials: usize,
    pub n_valid: usize,
    /// Full driver profile (Raw Accel): overall, vertical, left, up, rotation.
    pub driver: TierFit,
    /// Axis-only profile (mouse X/Y DPI, in-game vertical multipliers).
    pub axes: TierFit,
    pub bins: Vec<DirBin>,
    pub distance_slope: f64,
    pub sigma_along: f64,
    pub sigma_perp: f64,
    pub mean_corrections: f64,
    pub hit_rate: f64,
    pub mean_reaction: f64,
    pub mean_primary_time: f64,
    pub rejects: Vec<(String, usize)>,
    pub warnings: Vec<String>,
    /// Every calculation method's driver profile and held-out error (empty in old sessions).
    #[serde(default)]
    pub methods: Vec<crate::core::methods::MethodResult>,
    /// Automatic distance correction fitted on these flicks.
    #[serde(default)]
    pub curve: Option<crate::core::curve::CurveFit>,
}

fn empty_tier() -> TierFit {
    TierFit {
        profile: Profile::IDENTITY,
        mask: ParamMask::NONE,
        ci_low: [1.0, 1.0, 1.0, 1.0, 0.0],
        ci_high: [1.0, 1.0, 1.0, 1.0, 0.0],
        cv_error_before: 0.0,
        cv_error_after: 0.0,
        cv_improved_share: 0.0,
        candidates: Vec::new(),
    }
}

/// Analyse every trial and fit both export tiers.
pub fn calibrate(trials: &[TrialRecord], acfg: &AnalysisConfig, fcfg: &FitConfig) -> (CalibrationResult, Vec<TrialMetrics>) {
    let metrics: Vec<TrialMetrics> = trials.iter().map(|t| analyze(t, acfg)).collect();
    let obs: Vec<Observation> = fit::observations(trials, &metrics);
    let valid: Vec<&TrialMetrics> = metrics.iter().filter(|m| m.valid).collect();
    let mut rejects: Vec<(String, usize)> = Vec::new();
    for m in metrics.iter().filter(|m| !m.valid) {
        let why = m.reject.clone().unwrap_or_else(|| "unknown".into());
        match rejects.iter_mut().find(|r| r.0 == why) {
            Some(r) => r.1 += 1,
            None => rejects.push((why, 1)),
        }
    }
    let mean = |f: &dyn Fn(&TrialMetrics) -> f64| if valid.is_empty() { 0.0 } else { valid.iter().map(|m| f(m)).sum::<f64>() / valid.len() as f64 };
    let mut res = CalibrationResult {
        ok: false,
        message: String::new(),
        n_trials: trials.len(),
        n_valid: obs.len(),
        driver: empty_tier(),
        axes: empty_tier(),
        bins: fit::direction_bins(&obs),
        distance_slope: 0.0,
        sigma_along: 0.0,
        sigma_perp: 0.0,
        mean_corrections: mean(&|m| m.corrections as f64),
        hit_rate: mean(&|m| if m.hit { 1.0 } else { 0.0 }),
        mean_reaction: mean(&|m| m.reaction),
        mean_primary_time: mean(&|m| m.primary_time),
        rejects,
        warnings: Vec::new(),
        methods: Vec::new(),
        curve: None,
    };
    // Coverage: 8 sectors of 45°, each needs a few valid flicks.
    let mut sectors = [0usize; 8];
    for o in &obs {
        sectors[o.bin / 2] += 1;
    }
    if obs.len() < MIN_VALID || sectors.iter().any(|c| *c < MIN_PER_SECTOR) {
        res.message = format!(
            "Not enough clean flicks to build a profile ({} usable, need {} with every direction covered). Run another round; AimJuster adds it to this one.",
            obs.len(),
            MIN_VALID
        );
        return (res, metrics);
    }
    // (Removing the distance effect before this fit was tried on 2026-11-29: it helped balanced
    // players but hurt strong-range players and 125 Hz mice on held-out seeds, so it isn't used.)
    let full = fit::fit_mask(&obs, ParamMask::FULL, fcfg);
    res.sigma_along = full.sigma_along;
    res.sigma_perp = full.sigma_perp;
    res.distance_slope = fit::distance_slope(&obs);
    res.driver = fit::fit_tier(&obs, ParamMask::FULL, fcfg);
    res.axes = fit::fit_tier(&obs, ParamMask::AXES, fcfg);
    // Guard: never recommend a correction that held-out flicks say doesn't help.
    let unhelpful = |t: &fit::TierFit| t.mask.count() > 0 && t.cv_error_after >= t.cv_error_before * crate::core::methods::HELP_MARGIN;
    if unhelpful(&res.driver) {
        res.warnings.push(format!(
            "On flicks it didn't see, a per-direction change would not have helped ({:.1}% → {:.1}%), so AimJuster leaves every direction as it is.{}",
            res.driver.cv_error_before * 100.0,
            res.driver.cv_error_after * 100.0,
            if res.sigma_along > 0.13 { " Your flicks varied a lot this time; warm up and run a Precision round for a clearer picture." } else { "" }
        ));
    }
    res.methods = crate::core::methods::compare_all(&obs, ParamMask::FULL, &res.driver, fcfg);
    res.curve = Some(crate::core::curve::fit_curve(trials, &metrics, true));
    let curve_helps = res.curve.as_ref().map(|c| c.helps && c.curve.is_some()).unwrap_or(false);
    if unhelpful(&res.driver) {
        res.driver.profile = Profile::IDENTITY;
        res.driver.mask = ParamMask::NONE;
    }
    if unhelpful(&res.axes) {
        res.axes.profile = Profile::IDENTITY;
        res.axes.mask = ParamMask::NONE;
    }
    if res.sigma_along > 0.20 {
        res.warnings.push(format!(
            "Your flicks varied a lot ({:.0}% spread). The profile only corrects the steady part; a Precision round gives tighter numbers.",
            res.sigma_along * 100.0
        ));
    }
    if res.distance_slope.abs() > 0.12 && curve_helps {
        res.warnings.push("Your flicks change with distance (short vs long). The automatic distance correction corrects that on every mouse report.".into());
    } else if res.distance_slope < -0.12 {
        res.warnings.push("Short flicks overshoot noticeably more than long ones. The distance correction didn't beat \"no change\" on unseen flicks this time, so it stays off.".into());
    } else if res.distance_slope > 0.12 {
        res.warnings.push("Long flicks overshoot more than short ones. The distance correction didn't beat \"no change\" on unseen flicks this time, so it stays off.".into());
    }
    let rejected: usize = res.rejects.iter().map(|r| r.1).sum();
    if rejected * 4 > trials.len() {
        res.warnings.push(format!("{rejected} of {} flicks were not usable (see the list). Take a breath before each target; don't move until it appears.", trials.len()));
    }
    res.ok = true;
    let guarded = res.methods.iter().any(|m| m.method == crate::core::methods::Method::Robust && !m.helps);
    res.message = if curve_helps && (guarded || res.driver.mask.count() == 0) {
        format!("Automatic distance correction ready from {} clean flicks (no direction change needed).", obs.len())
    } else if curve_helps {
        format!("Profile and automatic distance correction ready from {} clean flicks.", obs.len())
    } else if guarded {
        "No change recommended: on flicks it didn't see, a correction wouldn't have helped this time.".into()
    } else if res.driver.mask.count() == 0 {
        "Your aim is already balanced: no change is supported by your data.".into()
    } else {
        format!("Profile ready from {} clean flicks.", obs.len())
    };
    (res, metrics)
}
