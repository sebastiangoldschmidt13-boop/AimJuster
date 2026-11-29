// SPDX-License-Identifier: MIT
//! Alternative ways to compute the profile from the same flicks.
//!
//! Every method ends in the same driver profile (overall, vertical, left, up, rotation), so it can
//! be applied anywhere, and every method is scored the same honest way: 5-fold cross-validation,
//! i.e. the median distance from the target of flicks the method never saw, after correction.
//! `Auto` picks whichever scores best for this player.

use crate::core::fit::{self, FitConfig, Observation, TierFit, BINS};
use crate::core::linalg;
use crate::core::profile::{ParamMask, Profile, V2};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Method {
    Auto,
    Robust,
    Medians,
    Harmonic,
    Matrix,
}

impl Method {
    pub const ALL: [Method; 5] = [Method::Auto, Method::Robust, Method::Medians, Method::Harmonic, Method::Matrix];
    pub const CONCRETE: [Method; 4] = [Method::Robust, Method::Medians, Method::Harmonic, Method::Matrix];

    pub fn label(self) -> &'static str {
        match self {
            Method::Auto => "Auto (best on unseen flicks)",
            Method::Robust => "Robust + statistical gate (recommended)",
            Method::Medians => "Direction medians",
            Method::Harmonic => "Harmonic curve",
            Method::Matrix => "Linear matrix",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Method::Auto => "Auto",
            Method::Robust => "Robust",
            Method::Medians => "Medians",
            Method::Harmonic => "Harmonic",
            Method::Matrix => "Matrix",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Method::Auto => "Runs every method and uses the one that predicted your held-out flicks best. Picking the winner on the same data makes it less careful than Robust (more small false corrections in testing).",
            Method::Robust => "Robust regression (Huber, then Tukey weights) on every flick; each directional value must pass a family-wise bootstrap test or it stays at 'no change'. The most careful method.",
            Method::Medians => "Takes the median landing point in each of 16 directions, then fits the profile to those 16 points. Simple and very hard to fool with outliers, but uses less information.",
            Method::Harmonic => "Fits a smooth Fourier curve (4 harmonics) of your gain around the circle, then converts it to the profile. Good when your error changes gradually with direction.",
            Method::Matrix => "Classic 2x2 least-squares map from where you aimed to where you landed, inverted. Captures overall, vertical and rotation; can't see left/right or up/down differences.",
        }
    }
}

/// One method's outcome on this player's data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MethodResult {
    pub method: Method,
    pub profile: Profile,
    /// Median distance from target after correction, on held-out flicks (relative).
    pub cv_error: f64,
    /// False when the correction did not beat "no change" on held-out flicks; then it is not
    /// recommended (see `MethodResult::recommended`).
    #[serde(default = "yes")]
    pub helps: bool,
}

fn yes() -> bool {
    true
}

impl MethodResult {
    /// The profile to actually use: the method's profile only if it helps on unseen flicks.
    pub fn recommended(&self) -> Profile {
        if self.helps {
            self.profile
        } else {
            Profile::IDENTITY
        }
    }
}

/// A correction must beat "no change" on held-out flicks by at least this share (0.5%) to count.
pub const HELP_MARGIN: f64 = 0.995;

/// Turn a description "a raw primary of length/turn g(θ) for target direction θ" into pseudo
/// observations and fit the driver profile to them (plain fit, no gate).
fn profile_from_curve(points: &[(V2, V2)], allowed: ParamMask, cfg: &FitConfig) -> Profile {
    let obs: Vec<Observation> = points.iter().map(|(t, m)| Observation { target: *t, primary: *m, bin: fit::bin_of(*t) }).collect();
    let mut c = *cfg;
    c.irls_iters = 6;
    // The curve is already a summary, so the prior shouldn't shrink it further.
    c.prior_tau = [5.0, 5.0, 5.0, 5.0, 90.0];
    fit::fit_mask(&obs, allowed, &c).profile
}

fn medians(obs: &[Observation], allowed: ParamMask, cfg: &FitConfig) -> Profile {
    let bins = fit::direction_bins(obs);
    let pts: Vec<(V2, V2)> = bins
        .iter()
        .filter(|b| b.count >= 2)
        .map(|b| {
            let u = V2::from_angle_deg(b.angle).scale(1000.0);
            (u, u.rotate_deg(b.angle_error).scale(b.ratio))
        })
        .collect();
    if pts.len() < 6 {
        return Profile::IDENTITY;
    }
    profile_from_curve(&pts, allowed, cfg)
}

/// Robust least squares for y ≈ X b (Huber IRLS). Returns coefficients.
fn robust_lsq(rows: &[(Vec<f64>, f64)], iters: usize) -> Option<Vec<f64>> {
    let k = rows.first()?.0.len();
    let mut w = vec![1.0; rows.len()];
    let mut b = vec![0.0; k];
    for _ in 0..iters {
        let mut a = vec![vec![0.0; k]; k];
        let mut g = vec![0.0; k];
        for ((x, y), wi) in rows.iter().zip(&w) {
            for i in 0..k {
                g[i] += wi * x[i] * y;
                for j in 0..k {
                    a[i][j] += wi * x[i] * x[j];
                }
            }
        }
        for (i, row) in a.iter_mut().enumerate() {
            row[i] += 1e-9;
        }
        b = linalg::solve(&a, &g)?;
        let res: Vec<f64> = rows.iter().map(|(x, y)| y - x.iter().zip(&b).map(|(p, q)| p * q).sum::<f64>()).collect();
        let s = (1.4826 * fit::median(res.iter().map(|r| r.abs()).collect())).max(1e-4);
        w = res.iter().map(|r| if (r / s).abs() <= 1.5 { 1.0 } else { 1.5 / (r / s).abs() }).collect();
    }
    Some(b)
}

fn harmonic(obs: &[Observation], allowed: ParamMask, cfg: &FitConfig) -> Profile {
    // Four harmonics: the left/up multipliers switch exactly at the axes, which puts a kink in
    // the gain curve that two harmonics smear into the overall and vertical values.
    let feat = |a: f64| {
        let r = a.to_radians();
        let mut f = vec![1.0];
        for k in 1..=4 {
            let kr = k as f64 * r;
            f.push(kr.cos());
            f.push(kr.sin());
        }
        f
    };
    let mut gain_rows = Vec::new();
    let mut turn_rows = Vec::new();
    for o in obs {
        let u = o.target.norm();
        let along = o.primary.dot(u) / o.target.len().max(1e-9);
        if along <= 0.05 {
            continue;
        }
        let a = o.target.angle_deg();
        gain_rows.push((feat(a), along.ln()));
        let turn = u.cross(o.primary).atan2(u.dot(o.primary)).to_degrees();
        turn_rows.push((feat(a), turn));
    }
    let (Some(gb), Some(tb)) = (robust_lsq(&gain_rows, 8), robust_lsq(&turn_rows, 8)) else { return Profile::IDENTITY };
    let pts: Vec<(V2, V2)> = (0..72)
        .map(|i| {
            let a = i as f64 * 5.0;
            let f = feat(a);
            let lg: f64 = f.iter().zip(&gb).map(|(p, q)| p * q).sum();
            let turn: f64 = f.iter().zip(&tb).map(|(p, q)| p * q).sum();
            let u = V2::from_angle_deg(a).scale(1000.0);
            (u, u.rotate_deg(turn).scale(lg.exp()))
        })
        .collect();
    profile_from_curve(&pts, allowed, cfg)
}

/// Weighted least squares for M ≈ B T (T is exact, so this is unbiased), then correction = B⁻¹.
fn matrix(obs: &[Observation], allowed: ParamMask, cfg: &FitConfig) -> Profile {
    let (mut mt, mut tt) = ([[0.0f64; 2]; 2], [[0.0f64; 2]; 2]);
    for o in obs {
        let w = 1.0 / o.target.len().max(1e-9).powi(2);
        let (m, t) = (o.primary, o.target);
        let mv = [m.x, m.y];
        let tv = [t.x, t.y];
        for i in 0..2 {
            for j in 0..2 {
                mt[i][j] += w * mv[i] * tv[j];
                tt[i][j] += w * tv[i] * tv[j];
            }
        }
    }
    let det = tt[0][0] * tt[1][1] - tt[0][1] * tt[1][0];
    if det.abs() < 1e-12 {
        return Profile::IDENTITY;
    }
    let inv = [[tt[1][1] / det, -tt[0][1] / det], [-tt[1][0] / det, tt[0][0] / det]];
    let mut b = [[0.0; 2]; 2];
    for i in 0..2 {
        for j in 0..2 {
            b[i][j] = mt[i][0] * inv[0][j] + mt[i][1] * inv[1][j];
        }
    }
    let pts: Vec<(V2, V2)> = (0..72)
        .map(|i| {
            let u = V2::from_angle_deg(i as f64 * 5.0).scale(1000.0);
            (u, V2::new(b[0][0] * u.x + b[0][1] * u.y, b[1][0] * u.x + b[1][1] * u.y))
        })
        .collect();
    let allowed = ParamMask { left: false, up: false, ..allowed };
    profile_from_curve(&pts, allowed, cfg)
}

/// Fit one non-gated method on these observations.
pub fn fit_method(obs: &[Observation], method: Method, allowed: ParamMask, cfg: &FitConfig) -> Profile {
    let p = match method {
        Method::Medians => medians(obs, allowed, cfg),
        Method::Harmonic => harmonic(obs, allowed, cfg),
        Method::Matrix => matrix(obs, allowed, cfg),
        Method::Robust | Method::Auto => fit::fit_mask(obs, allowed, cfg).profile,
    };
    if p.is_finite() {
        p
    } else {
        Profile::IDENTITY
    }
}

/// Held-out median error of a method (5-fold, same folds for every method).
pub fn cv_error(obs: &[Observation], method: Method, allowed: ParamMask, cfg: &FitConfig) -> f64 {
    let k = cfg.folds.max(2);
    let f = fit::folds(obs, k);
    let mut errs = vec![f64::NAN; obs.len()];
    for fold in 0..k {
        let train: Vec<Observation> = obs.iter().zip(&f).filter(|(_, g)| **g != fold).map(|(o, _)| *o).collect();
        if train.len() < 8 {
            continue;
        }
        let p = fit_method(&train, method, allowed, cfg);
        for (i, o) in obs.iter().enumerate() {
            if f[i] == fold {
                errs[i] = p.apply(o.primary).sub(o.target).len() / o.target.len().max(1e-9);
            }
        }
    }
    fit::median(errs.into_iter().filter(|e| e.is_finite()).collect())
}

/// Every concrete method on the same data. `robust` is the already-computed gated tier (its
/// held-out error comes from the same folds).
pub fn compare_all(obs: &[Observation], allowed: ParamMask, robust: &TierFit, cfg: &FitConfig) -> Vec<MethodResult> {
    let mut v = vec![MethodResult { method: Method::Robust, profile: robust.profile, cv_error: robust.cv_error_after, helps: true }];
    for m in [Method::Medians, Method::Harmonic, Method::Matrix] {
        v.push(MethodResult { method: m, profile: fit_method(obs, m, allowed, cfg), cv_error: cv_error(obs, m, allowed, cfg), helps: true });
    }
    for r in v.iter_mut() {
        r.helps = r.profile == Profile::IDENTITY || r.cv_error < robust.cv_error_before * HELP_MARGIN;
    }
    v
}

/// The method `Auto` would use: lowest held-out error; Robust wins near-ties (within 0.1 points)
/// because it is the most conservative.
pub fn auto_pick(results: &[MethodResult]) -> Option<&MethodResult> {
    let robust = results.iter().find(|r| r.method == Method::Robust);
    // Only methods that actually help on unseen flicks compete; if none do, Robust (no change).
    let Some(best) = results.iter().filter(|r| r.helps).min_by(|a, b| a.cv_error.partial_cmp(&b.cv_error).unwrap_or(std::cmp::Ordering::Equal)) else {
        return robust;
    };
    match robust {
        Some(r) if r.cv_error <= best.cv_error + 0.001 => Some(r),
        _ => Some(best),
    }
}

/// Profile for a chosen method from a list of results.
pub fn pick(results: &[MethodResult], method: Method) -> Option<&MethodResult> {
    match method {
        Method::Auto => auto_pick(results),
        m => results.iter().find(|r| r.method == m),
    }
}

#[allow(dead_code)]
const _BINS_USED: usize = BINS;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::rng::Rng;

    fn synthetic(truth: &Profile, noise: f64, seed: u64) -> Vec<Observation> {
        let mut rng = Rng::new(seed);
        let mut out = Vec::new();
        for b in 0..16 {
            for k in 0..6 {
                let dist = [350.0, 650.0, 1000.0][k % 3];
                let t = V2::from_angle_deg(b as f64 * 22.5 + rng.range(-4.0, 4.0)).scale(dist);
                let u = t.norm();
                let perp = V2::new(-u.y, u.x);
                let m = truth.invert(t).add(u.scale(dist * noise * rng.normal())).add(perp.scale(dist * noise * 0.45 * rng.normal()));
                out.push(Observation { target: t, primary: m, bin: fit::bin_of(t) });
            }
        }
        out
    }

    #[test]
    fn every_method_recovers_a_clean_profile() {
        let truth = Profile { sens: 0.92, yx: 0.94, left: 1.05, up: 0.97, rotation: 2.0 };
        let obs = synthetic(&truth, 0.0, 1);
        for m in [Method::Medians, Method::Harmonic] {
            let p = fit_method(&obs, m, ParamMask::FULL, &FitConfig::default());
            for (a, b) in p.to_params().iter().zip(truth.to_params().iter()) {
                assert!((a - b).abs() < 0.02, "{m:?}: {p:?}");
            }
        }
        // The matrix can't see left/up, but gets overall and rotation for an axis-only player.
        let axis_truth = Profile { sens: 0.92, yx: 0.94, rotation: 2.0, ..Profile::IDENTITY };
        let p = fit_method(&synthetic(&axis_truth, 0.0, 2), Method::Matrix, ParamMask::FULL, &FitConfig::default());
        assert!((p.sens - 0.92).abs() < 0.005 && (p.yx - 0.94).abs() < 0.005 && (p.rotation - 2.0).abs() < 0.1, "{p:?}");
    }

    #[test]
    fn auto_prefers_robust_on_near_ties() {
        let r = |m, e| MethodResult { method: m, profile: Profile::IDENTITY, cv_error: e, helps: true };
        let v = vec![r(Method::Robust, 0.0805), r(Method::Medians, 0.0800), r(Method::Matrix, 0.09)];
        assert_eq!(auto_pick(&v).unwrap().method, Method::Robust);
        let v = vec![r(Method::Robust, 0.0850), r(Method::Medians, 0.0800)];
        assert_eq!(auto_pick(&v).unwrap().method, Method::Medians);
    }

    #[test]
    fn cv_error_is_lower_for_the_right_model() {
        let truth = Profile { sens: 0.9, yx: 0.92, left: 1.07, ..Profile::IDENTITY };
        let obs = synthetic(&truth, 0.07, 3);
        let good = cv_error(&obs, Method::Harmonic, ParamMask::FULL, &FitConfig::default());
        let none: Vec<f64> = obs.iter().map(|o| o.primary.sub(o.target).len() / o.target.len()).collect();
        assert!(good < fit::median(none), "{good}");
    }
}

#[cfg(test)]
mod guard_tests {
    use super::*;

    #[test]
    fn unhelpful_methods_recommend_no_change_and_auto_skips_them() {
        let p = Profile { yx: 1.05, ..Profile::IDENTITY };
        let a = MethodResult { method: Method::Robust, profile: p, cv_error: 0.16, helps: false };
        let b = MethodResult { method: Method::Matrix, profile: p, cv_error: 0.10, helps: true };
        assert_eq!(a.recommended(), Profile::IDENTITY);
        assert_eq!(b.recommended(), p);
        assert_eq!(auto_pick(&[a.clone(), b.clone()]).unwrap().method, Method::Matrix);
        let c = MethodResult { helps: false, ..b };
        assert_eq!(auto_pick(&[a, c]).unwrap().method, Method::Robust);
    }
}
