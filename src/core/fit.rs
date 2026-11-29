// SPDX-License-Identifier: MIT
//! Fits a directional profile to measured flicks.
//!
//! Model: for each flick the target `T` (counts the player had to move) is known exactly and the
//! primary submovement `M` is noisy. We look for the profile `f` that makes `f(M) ≈ T` on average,
//! i.e. undoes the player's systematic error. Regressing the noisy `M` on the exact `T` through
//! `f⁻¹` (instead of the other way round) avoids the errors-in-variables bias that would otherwise
//! shrink every correction.
//!
//! Robustness and honesty:
//! * residuals are split into along-target and sideways parts with their own noise scales;
//! * iteratively re-weighted least squares (Huber, then Tukey biweight) ignores misfires;
//! * a weak prior keeps parameters near neutral when data is thin;
//! * k-fold cross-validation with the one-standard-error rule picks the simplest model that
//!   predicts held-out flicks as well as the best one;
//! * a stratified bootstrap gives confidence intervals, and parameters whose interval contains
//!   "no change" are dropped.

use crate::core::analysis::{TrialMetrics, TrialRecord};
use crate::core::linalg;
use crate::core::profile::{ParamMask, Profile, V2};
use crate::core::rng::Rng;
use serde::{Deserialize, Serialize};

/// One usable flick, in the measured raw-count space.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Observation {
    /// The raw movement that would have landed exactly on the target.
    pub target: V2,
    /// The raw movement of the primary submovement.
    pub primary: V2,
    /// Direction bin (0..16) for stratification and reports.
    pub bin: usize,
}

pub const BINS: usize = 16;

pub fn bin_of(v: V2) -> usize {
    ((v.angle_deg() + 360.0 / BINS as f64 / 2.0) / (360.0 / BINS as f64)) as usize % BINS
}

/// Build observations from analysed trials. Trials run with a test profile are mapped back to raw
/// space through that profile, so verification rounds can refine a calibration too.
pub fn observations(trials: &[TrialRecord], metrics: &[TrialMetrics]) -> Vec<Observation> {
    trials
        .iter()
        .zip(metrics)
        .filter(|(_, m)| m.valid)
        .map(|(t, m)| {
            let target = t.applied.invert(t.target);
            Observation { target, primary: m.primary_raw, bin: bin_of(target) }
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FitConfig {
    pub huber_k: f64,
    pub biweight_c: f64,
    /// Prior standard deviations: log sens, log yx, log left, log up, rotation degrees.
    pub prior_tau: [f64; 5],
    pub irls_iters: usize,
    pub folds: usize,
    pub bootstrap: usize,
    /// Two-sided level of the ranges shown to the user (e.g. 0.90).
    pub ci_level: f64,
    /// Family-wise confidence for keeping parameters (Bonferroni over the free parameters).
    pub gate_level: f64,
    /// Cross-validation keeps a simpler combination unless the best one beats it by more than
    /// this many standard errors of the paired held-out difference.
    pub select_se: f64,
    /// Run the cross-validation stage before the bootstrap gate. Off by default: on the tuning
    /// benchmark the gate alone gave the lowest overall error (docs/tuning/round5).
    pub cv_stage: bool,
    /// Effects smaller than this (log units / degrees for rotation) are not worth applying.
    pub min_effect: [f64; 5],
    pub seed: u64,
}

impl Default for FitConfig {
    fn default() -> Self {
        FitConfig {
            huber_k: 1.5,
            biweight_c: 4.685,
            // Tuned in round 3 (docs/tuning): 0.08 lowered parameter error on every seed
            // without losing captured improvement.
            prior_tau: [0.5, 0.08, 0.08, 0.08, 6.0],
            irls_iters: 12,
            folds: 5,
            bootstrap: 200,
            ci_level: 0.90,
            // Tuned in round 5 (docs/tuning): 90% and 95% family-wise gave the same total error;
            // 90% keeps real 5% asymmetries that 95% sometimes dropped in a Standard round.
            gate_level: 0.90,
            select_se: 1.5,
            cv_stage: false,
            min_effect: [0.0, 0.01, 0.01, 0.01, 0.5],
            seed: 0xA1_57_E5,
        }
    }
}

/// Result of fitting one parameter mask.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaskFit {
    pub profile: Profile,
    pub mask: ParamMask,
    pub sigma_along: f64,
    pub sigma_perp: f64,
    pub weights: Vec<f64>,
    pub converged: bool,
}

fn residual(p: &Profile, o: &Observation) -> (f64, f64) {
    let tl = o.target.len().max(1e-9);
    let e = p.invert(o.target).sub(o.primary).scale(1.0 / tl);
    let u = o.target.scale(1.0 / tl);
    (e.dot(u), u.cross(e))
}

pub fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn huber_w(z: f64, k: f64) -> f64 {
    if z <= k {
        1.0
    } else {
        k / z
    }
}

fn biweight_w(z: f64, c: f64) -> f64 {
    if z >= c {
        0.0
    } else {
        let q = 1.0 - (z / c).powi(2);
        q * q
    }
}

fn huber_rho(z: f64, k: f64) -> f64 {
    if z <= k {
        0.5 * z * z
    } else {
        k * z - 0.5 * k * k
    }
}

/// Weighted Levenberg-Marquardt over the free parameters, with fixed weights and noise scales.
fn lm(obs: &[Observation], w: &[f64], sa: f64, sp: f64, mask: ParamMask, start: [f64; 5], cfg: &FitConfig) -> [f64; 5] {
    let free: Vec<usize> = mask.as_array().iter().enumerate().filter(|(_, b)| **b).map(|(i, _)| i).collect();
    if free.is_empty() {
        return [0.0; 5];
    }
    let resid = |p: &[f64; 5]| -> Vec<f64> {
        let prof = Profile::from_params(p);
        let mut r = Vec::with_capacity(obs.len() * 2 + free.len());
        for (o, wi) in obs.iter().zip(w) {
            if *wi <= 0.0 {
                continue;
            }
            let (ea, ep) = residual(&prof, o);
            let s = wi.sqrt();
            r.push(s * ea / sa);
            r.push(s * ep / sp);
        }
        for &k in &free {
            r.push(p[k] / cfg.prior_tau[k]);
        }
        r
    };
    let mut p = start;
    for (k, f) in mask.as_array().iter().enumerate() {
        if !f {
            p[k] = 0.0;
        }
    }
    let cost = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>();
    let mut c0 = cost(&resid(&p));
    let mut lambda = 1e-3;
    for _ in 0..40 {
        let r0 = resid(&p);
        let nf = free.len();
        let mut jac = vec![vec![0.0; r0.len()]; nf];
        for (a, &k) in free.iter().enumerate() {
            let h = if k == 4 { 1e-4 } else { 1e-6 };
            let (mut pp, mut pm) = (p, p);
            pp[k] += h;
            pm[k] -= h;
            let (rp, rm) = (resid(&pp), resid(&pm));
            for i in 0..r0.len() {
                jac[a][i] = (rp[i] - rm[i]) / (2.0 * h);
            }
        }
        let jtj: Vec<Vec<f64>> = (0..nf).map(|i| (0..nf).map(|j| jac[i].iter().zip(&jac[j]).map(|(x, y)| x * y).sum()).collect()).collect();
        let g: Vec<f64> = (0..nf).map(|i| -jac[i].iter().zip(&r0).map(|(x, y)| x * y).sum::<f64>()).collect();
        let mut stepped = false;
        for _ in 0..10 {
            let mut a = jtj.clone();
            for i in 0..nf {
                a[i][i] = a[i][i] * (1.0 + lambda) + 1e-12;
            }
            if let Some(d) = linalg::solve(&a, &g) {
                let mut np = p;
                for (a_i, &k) in free.iter().enumerate() {
                    np[k] += d[a_i];
                }
                np[4] = np[4].clamp(-45.0, 45.0);
                for k in 0..4 {
                    np[k] = np[k].clamp(-1.5, 1.5);
                }
                let nc = cost(&resid(&np));
                if nc.is_finite() && nc <= c0 {
                    let rel = (c0 - nc) / c0.max(1e-300);
                    p = np;
                    c0 = nc;
                    lambda = (lambda * 0.3).max(1e-10);
                    stepped = true;
                    if rel < 1e-12 {
                        return p;
                    }
                    break;
                }
            }
            lambda *= 10.0;
        }
        if !stepped {
            break;
        }
    }
    p
}

/// Robust fit of one mask.
pub fn fit_mask(obs: &[Observation], mask: ParamMask, cfg: &FitConfig) -> MaskFit {
    let mut p = [0.0; 5];
    let mut w = vec![1.0; obs.len()];
    let (mut sa, mut sp) = (0.1, 0.05);
    let mut converged = false;
    for iter in 0..cfg.irls_iters {
        let prof = Profile::from_params(&p);
        let res: Vec<(f64, f64)> = obs.iter().map(|o| residual(&prof, o)).collect();
        sa = (1.4826 * median(res.iter().map(|r| r.0.abs()).collect())).max(0.004);
        sp = (1.4826 * median(res.iter().map(|r| r.1.abs()).collect())).max(0.003);
        let new_w: Vec<f64> = res
            .iter()
            .map(|(a, b)| {
                let z = (a / sa).hypot(b / sp);
                if iter < 4 {
                    huber_w(z, cfg.huber_k)
                } else {
                    biweight_w(z, cfg.biweight_c)
                }
            })
            .collect();
        w = new_w;
        if w.iter().filter(|x| **x > 0.0).count() < 6 {
            w = vec![1.0; obs.len()];
        }
        let np = lm(obs, &w, sa, sp, mask, p, cfg);
        let change = np.iter().zip(&p).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        p = np;
        if iter >= 5 && change < 1e-7 {
            converged = true;
            break;
        }
    }
    MaskFit { profile: Profile::from_params(&p).masked(mask), mask, sigma_along: sa, sigma_perp: sp, weights: w, converged }
}

/// Fold index per observation, balanced within each direction bin.
pub fn folds(obs: &[Observation], k: usize) -> Vec<usize> {
    let mut out = vec![0; obs.len()];
    let mut counters = [0usize; BINS];
    for (i, o) in obs.iter().enumerate() {
        out[i] = counters[o.bin] % k;
        counters[o.bin] += 1;
    }
    out
}

/// Cross-validated score of a mask, scored with a common noise scale.
pub struct CvScore {
    pub mean: f64,
    pub se: f64,
    /// Held-out loss per observation (for paired comparisons between masks).
    pub losses: Vec<f64>,
    /// Held-out corrected primary error per observation (relative).
    pub rel_err: Vec<f64>,
}

pub fn cv_loss(obs: &[Observation], mask: ParamMask, cfg: &FitConfig, sa: f64, sp: f64) -> CvScore {
    let f = folds(obs, cfg.folds);
    let mut losses = vec![0.0; obs.len()];
    let mut rel_err = vec![0.0; obs.len()];
    for fold in 0..cfg.folds {
        let train: Vec<Observation> = obs.iter().zip(&f).filter(|(_, g)| **g != fold).map(|(o, _)| *o).collect();
        if train.len() < 8 {
            continue;
        }
        let fit = fit_mask(&train, mask, cfg);
        for (i, o) in obs.iter().enumerate() {
            if f[i] == fold {
                let (a, b) = residual(&fit.profile, o);
                losses[i] = huber_rho((a / sa).hypot(b / sp), cfg.huber_k * 1.5);
                // Corrected primary error for this held-out flick.
                rel_err[i] = fit.profile.apply(o.primary).sub(o.target).len() / o.target.len().max(1e-9);
            }
        }
    }
    let (mean, se) = mean_se(&losses);
    CvScore { mean, se, losses, rel_err }
}

fn mean_se(v: &[f64]) -> (f64, f64) {
    let n = v.len().max(1) as f64;
    let mean = v.iter().sum::<f64>() / n;
    let var = v.iter().map(|l| (l - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    (mean, (var / n).sqrt())
}

/// Standard normal quantile (Acklam's rational approximation, |error| < 1.2e-9).
pub fn normal_quantile(p: f64) -> f64 {
    let p = p.clamp(1e-12, 1.0 - 1e-12);
    let a = [-3.969683028665376e1, 2.209460984245205e2, -2.759285104469687e2, 1.383577518672690e2, -3.066479806614716e1, 2.506628277459239];
    let b = [-5.447609879822406e1, 1.615858368580409e2, -1.556989798598866e2, 6.680131188771972e1, -1.328068155288572e1];
    let c = [-7.784894002430293e-3, -3.223964580411365e-1, -2.400758277161838, -2.549732539343734, 4.374664141464968, 2.938163982698783];
    let d = [7.784695709041462e-3, 3.224671290700398e-1, 2.445134137142996, 3.754408661907416];
    let pl = 0.02425;
    if p < pl {
        let q = (-2.0 * p.ln()).sqrt();
        (((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5]) / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1.0)
    } else if p <= 1.0 - pl {
        let q = p - 0.5;
        let r = q * q;
        (((((a[0] * r + a[1]) * r + a[2]) * r + a[3]) * r + a[4]) * r + a[5]) * q / (((((b[0] * r + b[1]) * r + b[2]) * r + b[3]) * r + b[4]) * r + 1.0)
    } else {
        -normal_quantile(1.0 - p)
    }
}

/// Two-sided interval at `level` from an estimate and its bootstrap standard error, in natural
/// units (multipliers, or degrees for rotation).
pub fn interval(center: &[f64; 5], sd: &[f64; 5], level: f64) -> ([f64; 5], [f64; 5]) {
    let z = normal_quantile(0.5 + level / 2.0);
    let mut lo = [0.0; 5];
    let mut hi = [0.0; 5];
    for k in 0..5 {
        lo[k] = center[k] - z * sd[k];
        hi[k] = center[k] + z * sd[k];
    }
    let nat = |p: [f64; 5]| [p[0].exp(), p[1].exp(), p[2].exp(), p[3].exp(), p[4]];
    (nat(lo), nat(hi))
}

/// Bootstrap standard errors (in fitting coordinates), stratified by direction bin.
pub fn bootstrap_sd(obs: &[Observation], mask: ParamMask, cfg: &FitConfig) -> [f64; 5] {
    let mut rng = Rng::new(cfg.seed ^ 0xB007);
    let mut by_bin: Vec<Vec<usize>> = vec![Vec::new(); BINS];
    for (i, o) in obs.iter().enumerate() {
        by_bin[o.bin].push(i);
    }
    let mut quick = *cfg;
    quick.irls_iters = cfg.irls_iters.min(8);
    let mut draws: Vec<[f64; 5]> = Vec::with_capacity(cfg.bootstrap);
    for _ in 0..cfg.bootstrap {
        let mut sample = Vec::with_capacity(obs.len());
        for idx in &by_bin {
            for _ in 0..idx.len() {
                sample.push(obs[idx[rng.below(idx.len())]]);
            }
        }
        draws.push(fit_mask(&sample, mask, &quick).profile.to_params());
    }
    let n = draws.len().max(2) as f64;
    let mut sd = [0.0; 5];
    for k in 0..5 {
        let mean = draws.iter().map(|d| d[k]).sum::<f64>() / n;
        sd[k] = (draws.iter().map(|d| (d[k] - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
    }
    sd
}

/// Bootstrap percentile intervals, stratified by direction bin. Returns (low, high) in natural units.
pub fn bootstrap(obs: &[Observation], mask: ParamMask, cfg: &FitConfig) -> ([f64; 5], [f64; 5]) {
    let mut rng = Rng::new(cfg.seed ^ 0xB007);
    let mut by_bin: Vec<Vec<usize>> = vec![Vec::new(); BINS];
    for (i, o) in obs.iter().enumerate() {
        by_bin[o.bin].push(i);
    }
    let mut draws: Vec<[f64; 5]> = Vec::with_capacity(cfg.bootstrap);
    let mut quick = *cfg;
    quick.irls_iters = cfg.irls_iters.min(8);
    for _ in 0..cfg.bootstrap {
        let mut sample = Vec::with_capacity(obs.len());
        for idx in &by_bin {
            for _ in 0..idx.len() {
                sample.push(obs[idx[rng.below(idx.len())]]);
            }
        }
        draws.push(fit_mask(&sample, mask, &quick).profile.to_params());
    }
    let alpha = (1.0 - cfg.ci_level) / 2.0;
    let mut lo = [0.0; 5];
    let mut hi = [0.0; 5];
    for k in 0..5 {
        let mut v: Vec<f64> = draws.iter().map(|d| d[k]).collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        if v.is_empty() {
            continue;
        }
        let at = |q: f64| v[((q * (v.len() - 1) as f64).round() as usize).min(v.len() - 1)];
        lo[k] = at(alpha);
        hi[k] = at(1.0 - alpha);
    }
    let nat = |p: [f64; 5]| [p[0].exp(), p[1].exp(), p[2].exp(), p[3].exp(), p[4]];
    (nat(lo), nat(hi))
}

/// A fitted export tier (driver profile, or the axis-only profile for mouse DPI / games).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TierFit {
    pub profile: Profile,
    pub mask: ParamMask,
    pub ci_low: [f64; 5],
    pub ci_high: [f64; 5],
    /// Median primary error (relative) before and after, cross-validated (held-out flicks).
    pub cv_error_before: f64,
    pub cv_error_after: f64,
    /// Share of held-out flicks that got closer to the target with the correction.
    pub cv_improved_share: f64,
    /// Candidate masks with their cross-validated loss (for the report).
    pub candidates: Vec<(String, f64, f64)>,
}

pub fn mask_name(m: ParamMask) -> String {
    let mut parts = Vec::new();
    if m.sens {
        parts.push("overall");
    }
    if m.yx {
        parts.push("vertical");
    }
    if m.left {
        parts.push("left");
    }
    if m.up {
        parts.push("up");
    }
    if m.rotation {
        parts.push("rotation");
    }
    if parts.is_empty() {
        "no change".into()
    } else {
        parts.join(" + ")
    }
}

/// Backward elimination: start with every parameter `allowed` permits, and repeatedly drop the
/// single weakest one whose bootstrap interval contains "no change" (or whose effect is too small
/// to matter), refitting each time. What survives is supported by the data on its own merits.
/// Held-out (cross-validated) errors are reported for the final model, so the promise shown to
/// the user is measured on flicks the fit never saw.
pub fn fit_tier(obs: &[Observation], allowed: ParamMask, cfg: &FitConfig) -> TierFit {
    let full = fit_mask(obs, ParamMask::FULL, cfg);
    let (sa, sp) = (full.sigma_along, full.sigma_perp);
    let neutral_ci = ([1.0, 1.0, 1.0, 1.0, 0.0], [1.0, 1.0, 1.0, 1.0, 0.0]);
    // Stage 1: cross-validate every combination of directional parameters (overall speed always
    // in). Keep the simplest one that held-out flicks can't clearly tell apart from the best,
    // using the paired difference on the same flicks.
    let allowed_arr = allowed.as_array();
    let mut subsets: Vec<ParamMask> = Vec::new();
    for bits in 0..16u32 {
        let m = [allowed.sens, bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0];
        if (1..5).all(|k| !m[k] || allowed_arr[k]) {
            let mask = ParamMask { sens: m[0], yx: m[1], left: m[2], up: m[3], rotation: m[4] };
            if !subsets.contains(&mask) {
                subsets.push(mask);
            }
        }
    }
    let scored: Vec<(ParamMask, CvScore)> = subsets.iter().map(|&m| (m, cv_loss(obs, m, cfg, sa, sp))).collect();
    let best = scored.iter().min_by(|a, b| a.1.mean.partial_cmp(&b.1.mean).unwrap_or(std::cmp::Ordering::Equal)).map(|s| s.0).unwrap_or(allowed);
    let best_losses = scored.iter().find(|s| s.0 == best).map(|s| s.1.losses.clone()).unwrap_or_default();
    let mut eligible: Vec<&(ParamMask, CvScore)> = scored
        .iter()
        .filter(|(_, sc)| {
            let diff: Vec<f64> = sc.losses.iter().zip(&best_losses).map(|(a, b)| a - b).collect();
            let (m, se) = mean_se(&diff);
            m <= cfg.select_se * se
        })
        .collect();
    eligible.sort_by(|a, b| a.0.count().cmp(&b.0.count()).then(a.1.mean.partial_cmp(&b.1.mean).unwrap_or(std::cmp::Ordering::Equal)));
    // Stage 2: the bootstrap gate below, starting from the cross-validated choice.
    let mut chosen = if cfg.cv_stage { eligible.first().map(|s| s.0).unwrap_or(best) } else { allowed };
    let mut ci = neutral_ci;
    for _round in 0..6 {
        if chosen.count() == 0 {
            ci = neutral_ci;
            break;
        }
        let fit = fit_mask(obs, chosen, cfg);
        let p = fit.profile.to_params();
        let sd = bootstrap_sd(obs, chosen, cfg);
        ci = interval(&p, &sd, cfg.ci_level);
        // Family-wise gate: the free parameters are tested together, so each one has to clear a
        // Bonferroni-corrected bar, otherwise a third of perfectly balanced players would get a
        // "correction" from noise alone (measured in docs/tuning).
        // The bar stays fixed at the number of parameters originally tested: relaxing it as
        // parameters drop out turns the last survivor into a max-of-N test (~18% false rate).
        // Overall speed is never tested or dropped: it's a nuisance parameter. Dropping it when it
        // looks small forces a single directional parameter to soak up the leftover overall offset
        // and invent a fake asymmetry (measured: most false corrections came from exactly that).
        let directional = allowed.as_array()[1..].iter().filter(|b| **b).count();
        let tests = directional.max(1) as f64;
        let z_gate = normal_quantile(1.0 - (1.0 - cfg.gate_level) / (2.0 * tests));
        let mut m = chosen.as_array();
        let mut weakest: Option<(usize, f64)> = None;
        for k in 1..5 {
            if !m[k] {
                continue;
            }
            let z = p[k].abs() / sd[k].max(1e-12);
            let tiny = p[k].abs() < cfg.min_effect[k];
            if (z < z_gate || tiny) && weakest.map(|w| z < w.1).unwrap_or(true) {
                weakest = Some((k, z));
            }
        }
        match weakest {
            Some((k, _)) => {
                m[k] = false;
                chosen = ParamMask { sens: m[0], yx: m[1], left: m[2], up: m[3], rotation: m[4] };
            }
            None => break,
        }
    }
    if chosen.count() == 0 {
        ci = neutral_ci;
    }
    let fit = fit_mask(obs, chosen, cfg);
    let after_cv = cv_loss(obs, chosen, cfg, sa, sp);
    let none_cv = cv_loss(obs, ParamMask::NONE, cfg, sa, sp);
    let full_cv = cv_loss(obs, allowed, cfg, sa, sp);
    let before: Vec<f64> = obs.iter().map(|o| o.primary.sub(o.target).len() / o.target.len().max(1e-9)).collect();
    let after = after_cv.rel_err.clone();
    let improved = before.iter().zip(&after).filter(|(b, a)| a < b).count() as f64 / obs.len().max(1) as f64;
    TierFit {
        profile: fit.profile,
        mask: chosen,
        ci_low: ci.0,
        ci_high: ci.1,
        cv_error_before: median(before),
        cv_error_after: median(after),
        cv_improved_share: improved,
        candidates: vec![
            (mask_name(ParamMask::NONE), none_cv.mean, none_cv.se),
            (format!("{} (chosen)", mask_name(chosen)), after_cv.mean, after_cv.se),
            (format!("{} (all allowed)", mask_name(allowed)), full_cv.mean, full_cv.se),
        ],
    }
}

/// Per-direction summary for the polar chart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DirBin {
    pub angle: f64,
    pub count: usize,
    /// Median primary length / target length in raw space (>1 = overshoot).
    pub ratio: f64,
    pub ratio_lo: f64,
    pub ratio_hi: f64,
    /// Median sideways error, degrees.
    pub angle_error: f64,
}

pub fn direction_bins(obs: &[Observation]) -> Vec<DirBin> {
    (0..BINS)
        .map(|b| {
            let mut r: Vec<f64> = Vec::new();
            let mut a: Vec<f64> = Vec::new();
            for o in obs.iter().filter(|o| o.bin == b) {
                let u = o.target.norm();
                r.push(o.primary.dot(u) / o.target.len().max(1e-9));
                a.push(u.cross(o.primary).atan2(u.dot(o.primary)).to_degrees());
            }
            let mut sorted = r.clone();
            sorted.sort_by(|x, y| x.partial_cmp(y).unwrap());
            let q = |f: f64| if sorted.is_empty() { 1.0 } else { sorted[((f * (sorted.len() - 1) as f64).round() as usize).min(sorted.len() - 1)] };
            DirBin {
                angle: b as f64 * 360.0 / BINS as f64,
                count: r.len(),
                ratio: if r.is_empty() { 1.0 } else { median(r) },
                ratio_lo: q(0.25),
                ratio_hi: q(0.75),
                angle_error: median(a),
            }
        })
        .collect()
}

/// Theil-Sen slope of log(overshoot ratio) against log(distance): negative means short flicks
/// overshoot more than long ones (the classic range effect).
pub fn distance_slope(obs: &[Observation]) -> f64 {
    let pts: Vec<(f64, f64)> = obs
        .iter()
        .filter_map(|o| {
            let r = o.primary.dot(o.target.norm()) / o.target.len();
            if r > 0.0 {
                Some((o.target.len().ln(), r.ln()))
            } else {
                None
            }
        })
        .collect();
    let mut slopes = Vec::new();
    for i in 0..pts.len() {
        for j in i + 1..pts.len() {
            let dx = pts[j].0 - pts[i].0;
            if dx.abs() > 0.2 {
                slopes.push((pts[j].1 - pts[i].1) / dx);
            }
        }
    }
    median(slopes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic(truth: &Profile, n_per_bin: usize, noise: f64, seed: u64) -> Vec<Observation> {
        let mut rng = Rng::new(seed);
        let mut out = Vec::new();
        for b in 0..BINS {
            for k in 0..n_per_bin {
                let dist = [300.0, 600.0, 1000.0][k % 3];
                let t = V2::from_angle_deg(b as f64 * 22.5).scale(dist);
                // The player's primary movement is truth⁻¹(T) plus noise (along 1x, sideways 0.5x).
                let m = truth.invert(t);
                let u = t.norm();
                let perp = V2::new(-u.y, u.x);
                let m = m.add(u.scale(dist * noise * rng.normal())).add(perp.scale(dist * noise * 0.5 * rng.normal()));
                out.push(Observation { target: t, primary: m, bin: bin_of(t) });
            }
        }
        out
    }

    #[test]
    fn recovers_known_profile_without_noise() {
        let truth = Profile { sens: 0.92, yx: 0.95, left: 1.06, up: 0.96, rotation: 2.5 };
        let obs = synthetic(&truth, 6, 0.0, 1);
        let fit = fit_mask(&obs, ParamMask::FULL, &FitConfig::default());
        let (a, b) = (fit.profile.to_params(), truth.to_params());
        for k in 0..5 {
            assert!((a[k] - b[k]).abs() < if k == 4 { 0.05 } else { 0.003 }, "param {k}: {} vs {}", a[k], b[k]);
        }
    }

    #[test]
    fn noisy_fit_is_unbiased_enough() {
        let truth = Profile { sens: 0.90, yx: 0.94, left: 1.07, up: 1.0, rotation: 0.0 };
        let obs = synthetic(&truth, 9, 0.08, 2);
        let fit = fit_mask(&obs, ParamMask::DIRECTIONAL, &FitConfig::default());
        assert!((fit.profile.sens / truth.sens - 1.0).abs() < 0.03, "{:?}", fit.profile);
        assert!((fit.profile.yx / truth.yx - 1.0).abs() < 0.04, "{:?}", fit.profile);
        assert!((fit.profile.left / truth.left - 1.0).abs() < 0.04, "{:?}", fit.profile);
    }

    #[test]
    fn outliers_do_not_drag_the_fit() {
        let truth = Profile { sens: 0.95, ..Profile::IDENTITY };
        let mut obs = synthetic(&truth, 6, 0.06, 3);
        for o in obs.iter_mut().step_by(10) {
            o.primary = o.primary.scale(1.9); // gross misfires
        }
        let fit = fit_mask(&obs, ParamMask::SENS, &FitConfig::default());
        assert!((fit.profile.sens - 0.95).abs() < 0.025, "{:?}", fit.profile);
    }

    #[test]
    fn unbiased_player_gets_no_directional_change() {
        let obs = synthetic(&Profile::IDENTITY, 6, 0.09, 4);
        let tier = fit_tier(&obs, ParamMask::FULL, &FitConfig { bootstrap: 60, ..FitConfig::default() });
        let p = tier.profile;
        assert!((p.yx - 1.0).abs() < 0.03 && (p.left - 1.0).abs() < 0.03 && (p.up - 1.0).abs() < 0.03 && p.rotation.abs() < 1.5, "{:?} mask {:?}", p, tier.mask);
    }

    #[test]
    fn bins_are_centered() {
        assert_eq!(bin_of(V2::new(1.0, 0.0)), 0);
        assert_eq!(bin_of(V2::new(0.0, 1.0)), 4);
        assert_eq!(bin_of(V2::new(-1.0, 0.0)), 8);
        assert_eq!(bin_of(V2::new(0.0, -1.0)), 12);
        assert_eq!(bin_of(V2::from_angle_deg(355.0)), 0);
    }
}

#[cfg(test)]
mod coverage {
    use super::*;

    /// How often does the bootstrap interval contain the truth? (run with --ignored --nocapture)
    #[test]
    #[ignore]
    fn ci_coverage() {
        for &level in &[0.90, 0.975] {
            let mut hit = [0usize; 5];
            let runs = 60;
            for s in 0..runs {
                let truth = Profile::IDENTITY;
                let mut rng = Rng::new(1000 + s);
                let mut obs = Vec::new();
                for b in 0..BINS {
                    for k in 0..6 {
                        let dist = [300.0, 600.0, 1000.0][k % 3];
                        let t = V2::from_angle_deg(b as f64 * 22.5 + rng.range(-4.0, 4.0)).scale(dist);
                        let u = t.norm();
                        let perp = V2::new(-u.y, u.x);
                        let m = truth.invert(t).add(u.scale(dist * 0.10 * rng.normal())).add(perp.scale(dist * 0.045 * rng.normal()));
                        obs.push(Observation { target: t, primary: m, bin: bin_of(t) });
                    }
                }
                let cfg = FitConfig { ci_level: level, ..FitConfig::default() };
                let (lo, hi) = bootstrap(&obs, ParamMask::FULL, &cfg);
                for k in 0..5 {
                    let neutral = if k == 4 { 0.0 } else { 1.0 };
                    if lo[k] <= neutral && neutral <= hi[k] {
                        hit[k] += 1;
                    }
                }
            }
            println!("level {level}: coverage sens {:.2} yx {:.2} left {:.2} up {:.2} rot {:.2}", hit[0] as f64 / 60.0, hit[1] as f64 / 60.0, hit[2] as f64 / 60.0, hit[3] as f64 / 60.0, hit[4] as f64 / 60.0);
        }
    }
}
