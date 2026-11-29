// SPDX-License-Identifier: MIT
//! Accuracy benchmark: many simulated players with known hidden biases go through the full
//! calibration pipeline (raw reports → parser → robust fit → model choice). We then score the
//! resulting profile on fresh flicks against the perfect correction and against doing nothing.

use crate::core::analysis::AnalysisConfig;
use crate::core::calibrate::{self, Mode};
use crate::core::fit::FitConfig;
use crate::core::profile::{Profile, V2};
use crate::core::rng::Rng;
use crate::core::sim::{self, SimPlayer};

#[derive(Debug, Clone, Default)]
pub struct BenchReport {
    pub players: usize,
    pub failed: usize,
    /// Median primary error with no correction / AimJuster's profile / the perfect profile.
    pub err_none: f64,
    pub err_fit: f64,
    pub err_ideal: f64,
    /// Mean absolute overshoot (along target) with no correction / AimJuster / perfect.
    pub over_none: f64,
    pub over_fit: f64,
    pub over_ideal: f64,
    /// Share of the achievable improvement AimJuster captured (1.0 = perfect).
    pub captured: f64,
    /// Players made worse than doing nothing (beyond 0.2 % noise).
    pub worse: usize,
    /// Unbiased players who got a directional change anyway (false corrections).
    pub false_corrections: usize,
    pub unbiased_players: usize,
    /// Mean absolute parameter error in % (yx, left, up) and degrees (rotation).
    pub param_err_yx: f64,
    pub param_err_left: f64,
    pub param_err_up: f64,
    pub param_err_rot: f64,
    pub mean_valid_share: f64,
    /// Largest relative increase of median error for any player (0.01 = 1% worse).
    pub worst_delta: f64,
    /// Largest directional change given to an unbiased player (percent, or degrees for rotation).
    pub worst_false: f64,
    /// Mean signed error of overall / vertical (sum, divided at report time).
    pub sens_bias: f64,
    pub yx_bias: f64,
    pub sens_bias_n: usize,
    /// Players who got a distance curve.
    pub curve_players: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct BenchConfig {
    pub players: usize,
    pub mode: Mode,
    pub seed: u64,
    pub noise_scale: f64,
    /// Share of players with no bias at all.
    pub unbiased_share: f64,
    pub strength: f64,
    /// Force one polling rate for every player (None = realistic mix).
    pub polling_hz: Option<f64>,
    /// Score the app default: direction balance only (overall speed left alone).
    pub balanced: bool,
    /// Which calculation method to score.
    pub method: crate::core::methods::Method,
    /// Score at report level (replaying fresh flicks' reports) and include the distance curve.
    pub use_curve: bool,
    /// Override every player's range effect (distance error), e.g. -0.2.
    pub range_effect: Option<f64>,
}

impl Default for BenchConfig {
    fn default() -> Self {
        BenchConfig { players: 40, mode: Mode::Standard, seed: 1, noise_scale: 1.0, unbiased_share: 0.2, strength: 1.0, polling_hz: None, balanced: false, method: crate::core::methods::Method::Robust, use_curve: false, range_effect: None }
    }
}

/// Score a profile (and optional distance curve) by replaying the reports of fresh simulated
/// flicks, exactly as the driver would transform them. Same scores as `sim::evaluate`.
pub fn evaluate_reports(p: &SimPlayer, profile: &Profile, curve: Option<&crate::core::curve::SpeedCurve>, flicks: usize, seed: u64) -> sim::Evaluation {
    let mut rng = Rng::new(seed);
    let mut quiet = p.clone();
    quiet.misfire_rate = 0.0;
    let mut errs = Vec::with_capacity(flicks);
    let (mut over, mut hits, mut n) = (0.0, 0usize, 0usize);
    for i in 0..flicks {
        let target = V2::from_angle_deg(rng.range(0.0, 360.0)).scale(rng.range(250.0, 1100.0));
        let mut tr = sim::run_trial(&quiet, &mut rng, i as u32, target, 35.0, &Profile::IDENTITY, 0.58 * 1150.0);
        tr.applied = *profile;
        tr.curve = curve.copied();
        let m = crate::core::analysis::analyze(&tr, &AnalysisConfig::default());
        if m.primary_screen.len() <= 0.0 {
            continue;
        }
        let e = m.primary_screen.sub(target);
        let dist = target.len();
        errs.push(e.len() / dist);
        over += (e.dot(target.norm()) / dist).abs();
        if e.len() <= 0.04 * dist {
            hits += 1;
        }
        n += 1;
    }
    errs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    sim::Evaluation { median_error: errs.get(errs.len() / 2).copied().unwrap_or(0.0), mean_overshoot: over / n.max(1) as f64, primary_hit_rate: hits as f64 / n.max(1) as f64 }
}

/// A random but realistic player.
pub fn random_player(rng: &mut Rng, unbiased: bool, noise_scale: f64, seed: u64) -> SimPlayer {
    let bias = if unbiased {
        Profile { sens: rng.range(0.92, 1.08), ..Profile::IDENTITY }
    } else {
        Profile {
            sens: rng.range(0.85, 1.15),
            yx: if rng.f64() < 0.75 { rng.range(0.88, 1.10) } else { 1.0 },
            left: if rng.f64() < 0.6 { rng.range(0.92, 1.08) } else { 1.0 },
            up: if rng.f64() < 0.6 { rng.range(0.92, 1.08) } else { 1.0 },
            rotation: if rng.f64() < 0.4 { rng.range(-5.0, 5.0) } else { 0.0 },
        }
    };
    let mut p = SimPlayer::new(bias, seed);
    p.noise_along = rng.range(0.06, 0.13) * noise_scale;
    p.noise_perp = rng.range(0.03, 0.06) * noise_scale;
    p.range_effect = rng.range(-0.08, 0.02);
    p.misfire_rate = rng.range(0.0, 0.07);
    p.polling_hz = [125.0, 500.0, 1000.0, 1000.0, 2000.0, 4000.0, 8000.0][rng.below(7)];
    p.reaction_mean = rng.range(0.19, 0.30);
    p
}

/// Run a whole calibration for one simulated player, the way the app does.
pub fn calibrate_player(p: &SimPlayer, mode: Mode, acfg: &AnalysisConfig, fcfg: &FitConfig) -> calibrate::CalibrationResult {
    let mut rng = Rng::new(p.seed ^ 0xCA11);
    let targets = calibrate::plan(mode, p.seed);
    // Trainer geometry like a typical setup: max distance ~ 1100 counts, radius 4% of max.
    let max_counts = 1150.0;
    let trials: Vec<_> = targets
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let target = V2::from_angle_deg(t.angle_deg).scale(t.distance_frac * max_counts);
            sim::run_trial(p, &mut rng, i as u32, target, max_counts * 0.035, &Profile::IDENTITY, 0.58 * max_counts)
        })
        .collect();
    calibrate::calibrate(&trials, acfg, fcfg).0
}

pub fn run(cfg: &BenchConfig, acfg: &AnalysisConfig, fcfg: &FitConfig) -> BenchReport {
    let mut rng = Rng::new(cfg.seed);
    let mut r = BenchReport { players: cfg.players, ..Default::default() };
    let (mut e0, mut e1, mut e2, mut o0, mut o1, mut o2) = (Vec::new(), Vec::new(), Vec::new(), 0.0, 0.0, 0.0);
    let (mut pe_yx, mut pe_l, mut pe_u, mut pe_r, mut n_b) = (0.0, 0.0, 0.0, 0.0, 0usize);
    let mut valid_share = 0.0;
    for i in 0..cfg.players {
        let unbiased = rng.f64() < cfg.unbiased_share;
        let seed = cfg.seed.wrapping_mul(1000).wrapping_add(i as u64);
        let mut p = random_player(&mut rng, unbiased, cfg.noise_scale, seed);
        if let Some(hz) = cfg.polling_hz {
            p.polling_hz = hz;
        }
        if let Some(r) = cfg.range_effect {
            p.range_effect = r;
        }
        if let Ok(m) = std::env::var("AIMJUSTER_BENCH_MISFIRE") {
            if let Ok(m) = m.parse::<f64>() {
                p.misfire_rate = m;
            }
        }
        let res = calibrate_player(&p, cfg.mode, acfg, fcfg);
        // Signed (not absolute) errors reveal systematic bias in the pipeline.
        r.sens_bias += res.driver.profile.sens / p.bias.sens - 1.0;
        r.yx_bias += res.driver.profile.yx / p.bias.yx - 1.0;
        r.sens_bias_n += 1;
        valid_share += res.n_valid as f64 / res.n_trials.max(1) as f64;
        if !res.ok {
            r.failed += 1;
            continue;
        }
        let chosen = crate::core::methods::pick(&res.methods, cfg.method).map(|m| m.recommended()).unwrap_or(res.driver.profile);
        let fitted = if cfg.balanced { chosen.strength(cfg.strength).balanced() } else { chosen.strength(cfg.strength) };
        let curve = if cfg.use_curve { res.curve.as_ref().filter(|c| c.helps).and_then(|c| c.curve) } else { None };
        // With the curve, the direction profile keeps only the balance (the curve sets the gain).
        let fitted = if curve.is_some() { fitted.balanced() } else { fitted };
        let (ev_none, ev_fit) = if cfg.use_curve {
            (evaluate_reports(&p, &Profile::IDENTITY, None, 600, seed ^ 0xE0), evaluate_reports(&p, &fitted, curve.as_ref(), 600, seed ^ 0xE0))
        } else {
            (sim::evaluate(&p, &Profile::IDENTITY, 4000, seed ^ 0xE0), sim::evaluate(&p, &fitted, 4000, seed ^ 0xE0))
        };
        if curve.is_some() {
            r.curve_players += 1;
        }
        let ideal = if cfg.balanced { p.bias.balanced() } else { p.bias };
        let ev_ideal = if cfg.use_curve { evaluate_reports(&p, &ideal, None, 600, seed ^ 0xE0) } else { sim::evaluate(&p, &ideal, 4000, seed ^ 0xE0) };
        e0.push(ev_none.median_error);
        e1.push(ev_fit.median_error);
        e2.push(ev_ideal.median_error);
        o0 += ev_none.mean_overshoot;
        o1 += ev_fit.mean_overshoot;
        o2 += ev_ideal.mean_overshoot;
        if ev_fit.median_error > ev_none.median_error * 1.002 {
            r.worse += 1;
        }
        r.worst_delta = r.worst_delta.max(ev_fit.median_error / ev_none.median_error - 1.0);
        if std::env::var("AIMJUSTER_BENCH_VERBOSE").is_ok() && ev_fit.median_error > ev_none.median_error * 1.002 {
            eprintln!(
                "player {i}: hz {} noise {:.3}/{:.3} range {:.3} misfire {:.3}\n  bias   {}\n  fitted {}\n  mask {:?}  err none {:.4} fit {:.4} ideal {:.4}  valid {}/{}",
                p.polling_hz, p.noise_along, p.noise_perp, p.range_effect, p.misfire_rate, p.bias.summary(), fitted.summary(), res.driver.mask, ev_none.median_error, ev_fit.median_error, ev_ideal.median_error, res.n_valid, res.n_trials
            );
            if let Some(cf) = &res.curve {
                eprintln!("  curve {:?} helps {} cv {:.4} -> {:.4}  slope d {:.3} v {:.3}", cf.curve, cf.helps, cf.cv_before, cf.cv_after, cf.distance_slope, cf.speed_slope);
            }
            let bins: Vec<String> = res.bins.iter().map(|b| format!("{:.0}°:{:.3}(n{})", b.angle, b.ratio, b.count)).collect();
            eprintln!("  bins {}", bins.join(" "));
        }
        if unbiased {
            r.unbiased_players += 1;
            let d = chosen;
            let dev = ((d.yx - 1.0).abs() * 100.0).max((d.left - 1.0).abs() * 100.0).max((d.up - 1.0).abs() * 100.0).max(d.rotation.abs());
            r.worst_false = r.worst_false.max(dev);
            if (d.yx - 1.0).abs() > 0.02 || (d.left - 1.0).abs() > 0.02 || (d.up - 1.0).abs() > 0.02 || d.rotation.abs() > 1.0 {
                r.false_corrections += 1;
            }
        }
        let d = chosen;
        pe_yx += (d.yx / p.bias.yx - 1.0).abs() * 100.0;
        pe_l += (d.left / p.bias.left - 1.0).abs() * 100.0;
        pe_u += (d.up / p.bias.up - 1.0).abs() * 100.0;
        pe_r += (d.rotation - p.bias.rotation).abs();
        n_b += 1;
    }
    let med = |mut v: Vec<f64>| {
        if v.is_empty() {
            return 0.0;
        }
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[v.len() / 2]
    };
    let n = e0.len().max(1) as f64;
    r.err_none = med(e0);
    r.err_fit = med(e1);
    r.err_ideal = med(e2);
    r.over_none = o0 / n;
    r.over_fit = o1 / n;
    r.over_ideal = o2 / n;
    let gain_possible = r.over_none - r.over_ideal;
    r.captured = if gain_possible > 0.0 { (r.over_none - r.over_fit) / gain_possible } else { 1.0 };
    let nb = n_b.max(1) as f64;
    r.param_err_yx = pe_yx / nb;
    r.param_err_left = pe_l / nb;
    r.param_err_up = pe_u / nb;
    r.param_err_rot = pe_r / nb;
    r.mean_valid_share = valid_share / cfg.players.max(1) as f64;
    r
}

impl BenchReport {
    pub fn text(&self) -> String {
        format!(
            "players {} (failed {}), usable flicks {:.0}%\n\
             median primary error   none {:.2}%  AimJuster {:.2}%  perfect {:.2}%\n\
             mean |overshoot|       none {:.2}%  AimJuster {:.2}%  perfect {:.2}%\n\
             improvement captured   {:.0}% of what a perfect profile gets\n\
             players made worse     {} (largest change {:+.2}% error)\n\
             false corrections      {} of {} unbiased players (largest {:.2})\n\
             parameter error        vertical {:.2}%  left {:.2}%  up {:.2}%  rotation {:.2}°\n\
             systematic bias        overall {:+.2}%  vertical {:+.2}%\n\
             distance curve used    {} players",
            self.players,
            self.failed,
            self.mean_valid_share * 100.0,
            self.err_none * 100.0,
            self.err_fit * 100.0,
            self.err_ideal * 100.0,
            self.over_none * 100.0,
            self.over_fit * 100.0,
            self.over_ideal * 100.0,
            self.captured * 100.0,
            self.worse,
            self.worst_delta * 100.0,
            self.false_corrections,
            self.unbiased_players,
            self.worst_false,
            self.param_err_yx,
            self.param_err_left,
            self.param_err_up,
            self.param_err_rot,
            self.sens_bias * 100.0 / self.sens_bias_n.max(1) as f64,
            self.yx_bias * 100.0 / self.sens_bias_n.max(1) as f64,
            self.curve_players
        )
    }
}

#[cfg(test)]
mod pipeline_check {
    use super::*;
    use crate::core::fit;

    /// Replicate unbiased players through the whole pipeline: is the spread of fitted values what
    /// the bootstrap says, and is the mean zero? (run with --ignored --nocapture)
    #[test]
    #[ignore]
    fn bootstrap_matches_true_spread() {

        for hz in [1000.0, 125.0] {
            let runs = 60;
            let mut est: Vec<[f64; 5]> = Vec::new();
            let mut boot: Vec<[f64; 5]> = Vec::new();
            for s in 0..runs {
                let mut prng = Rng::new(9000 + s);
                let mut p = random_player(&mut prng, true, 1.0, 7000 + s);
                if hz < 200.0 {
                    p.polling_hz = hz;
                }
                if std::env::var("AJ_NO_RANGE").is_ok() {
                    p.range_effect = 0.0;
                }
                let mut rng = Rng::new(p.seed ^ 0xCA11);
                let targets = calibrate::plan(Mode::Standard, p.seed);
                let max_counts = 1150.0;
                let trials: Vec<_> = targets
                    .iter()
                    .enumerate()
                    .map(|(i, t)| sim::run_trial(&p, &mut rng, i as u32, V2::from_angle_deg(t.angle_deg).scale(t.distance_frac * max_counts), max_counts * 0.035, &Profile::IDENTITY, 0.58 * max_counts))
                    .collect();
                let metrics: Vec<_> = trials.iter().map(|t| crate::core::analysis::analyze(t, &AnalysisConfig::default())).collect();
                let obs = fit::observations(&trials, &metrics);
                let cfg = FitConfig::default();
                est.push(fit::fit_mask(&obs, crate::core::profile::ParamMask::FULL, &cfg).profile.to_params());
                let tier = fit::fit_tier(&obs, crate::core::profile::ParamMask::FULL, &cfg);
                let m = tier.mask;
                if m.yx || m.left || m.up || m.rotation {
                    println!("  seed {s}: kept {:?} -> {}", m, tier.profile.summary());
                }
                boot.push(fit::bootstrap_sd(&obs, crate::core::profile::ParamMask::FULL, &cfg));
            }
            let n = runs as f64;
            for (k, name) in ["sens", "yx", "left", "up", "rot"].iter().enumerate() {
                let mean = est.iter().map(|e| e[k]).sum::<f64>() / n;
                let sd = (est.iter().map(|e| (e[k] - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
                let bsd = boot.iter().map(|b| b[k]).sum::<f64>() / n;
                println!("{hz} Hz {name}: mean {mean:+.4}  true sd {sd:.4}  bootstrap sd {bsd:.4}  ratio {:.2}", sd / bsd.max(1e-12));
            }
        }
    }
}
