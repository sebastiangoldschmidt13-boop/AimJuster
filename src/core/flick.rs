// SPDX-License-Identifier: MIT
//! Flick curve: AimJuster's own speed-dependent sensitivity ("acceleration"), set by feel.
//!
//! Slow hand movements get the `slow` multiplier (steadier micro-aim), medium speeds stay at
//! normal sensitivity (1.0x), and fast flicks reach the `fast` multiplier (turn further with less
//! arm). Between the three anchors the curve is a smoothstep on a log-speed scale, so it has no
//! corners you could feel; outside them it is flat.
//!
//!   speed  <= low            -> slow
//!   low .. mid  (mid = √(low·high))   slow -> 1.0
//!   mid .. high                        1.0  -> fast
//!   speed  >= high           -> fast
//!
//! Speed is counts per millisecond of the raw report, the same measure Raw Accel and the
//! distance correction use. The flick curve multiplies with the automatic distance correction;
//! the product (`Gain`) goes to Raw Accel as a lookup table and to AimJuster Driver as its
//! 32-point table.

use crate::core::curve::{report_speed, SpeedCurve};
use crate::core::profile::{Profile, V2};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FlickCurve {
    /// Multiplier for slow movement (0.5 .. 1.0 calms micro-aim; 1.0 = off).
    pub slow: f64,
    /// Multiplier for fast flicks (1.0 = off, 1.5 = 50% more turn on fast flicks).
    pub fast: f64,
    /// Speed (counts/ms) up to which `slow` applies.
    pub low: f64,
    /// Speed (counts/ms) from which `fast` applies.
    pub high: f64,
    /// AimJuster Curve: when set, the curve goes through these points (speed, multiplier) and the
    /// four values above are only the slider settings it started from.
    #[serde(default)]
    pub points: Option<CurvePoints>,
}

/// Most points AimJuster Curve takes.
pub const MAX_POINTS: usize = 12;

/// AimJuster Curve: a speed curve through up to 12 points you drag, like a spline editor. Between
/// points it is a monotone cubic on a log-speed scale (Fritsch–Carlson): smooth, and it never
/// swings above or below the points around it, so what you see is what the driver gets. Outside
/// the first and last point it stays flat.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CurvePoints {
    pub n: usize,
    /// Speeds in counts/ms, increasing.
    pub x: [f64; MAX_POINTS],
    /// Multipliers at those speeds.
    pub y: [f64; MAX_POINTS],
}

impl CurvePoints {
    pub const MIN_Y: f64 = 0.25;
    pub const MAX_Y: f64 = 4.0;

    /// From (speed, multiplier) pairs: sorted by speed, nearly equal speeds merged, multipliers
    /// kept in range. None if fewer than 2 or more than MAX_POINTS points remain.
    pub fn from_slice(pts: &[(f64, f64)]) -> Option<CurvePoints> {
        let mut v: Vec<(f64, f64)> = pts.iter().copied().filter(|(x, y)| x.is_finite() && y.is_finite() && *x > 0.0).collect();
        v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        v.dedup_by(|b, a| b.0 < a.0 * 1.02);
        if v.len() < 2 || v.len() > MAX_POINTS {
            return None;
        }
        let mut c = CurvePoints { n: v.len(), x: [0.0; MAX_POINTS], y: [0.0; MAX_POINTS] };
        for (i, (x, y)) in v.into_iter().enumerate() {
            c.x[i] = x.min(1000.0);
            c.y[i] = y.clamp(Self::MIN_Y, Self::MAX_Y);
        }
        Some(c)
    }

    /// `n` points sampled from a slider curve (to start editing from what you already had).
    pub fn from_curve(f: &FlickCurve, n: usize) -> CurvePoints {
        let n = n.clamp(2, MAX_POINTS);
        let (a, b) = ((f.low / 3.0).max(0.05), (f.high * 3.0).min(400.0));
        let base = FlickCurve { points: None, ..*f };
        let pts: Vec<(f64, f64)> = (0..n).map(|i| {
            let v = a * (b / a).powf(i as f64 / (n - 1) as f64);
            (v, (base.gain(v) * 100.0).round() / 100.0)
        }).collect();
        CurvePoints::from_slice(&pts).unwrap_or(CurvePoints::flat())
    }

    /// Flat at 1.0x (a starting point that changes nothing).
    pub fn flat() -> CurvePoints {
        CurvePoints::from_slice(&[(0.3, 1.0), (3.0, 1.0), (30.0, 1.0)]).unwrap()
    }

    pub fn points(&self) -> Vec<(f64, f64)> {
        (0..self.n.min(MAX_POINTS)).map(|i| (self.x[i], self.y[i])).collect()
    }

    pub fn valid(&self) -> bool {
        (2..=MAX_POINTS).contains(&self.n)
            && (0..self.n).all(|i| self.x[i].is_finite() && self.y[i].is_finite() && self.x[i] > 0.0 && self.x[i] <= 1000.0 && (Self::MIN_Y..=Self::MAX_Y).contains(&self.y[i]))
            && (1..self.n).all(|i| self.x[i] > self.x[i - 1])
    }

    pub fn is_flat(&self) -> bool {
        (0..self.n.min(MAX_POINTS)).all(|i| (self.y[i] - 1.0).abs() < 1e-9)
    }

    /// Multiplier at a speed (counts/ms).
    pub fn gain(&self, speed: f64) -> f64 {
        let n = self.n.clamp(2, MAX_POINTS);
        let (x, y) = (&self.x, &self.y);
        if !(speed > x[0]) {
            return y[0];
        }
        if speed >= x[n - 1] {
            return y[n - 1];
        }
        let mut u = [0.0; MAX_POINTS];
        for i in 0..n {
            u[i] = x[i].ln();
        }
        // Secant slopes, then Fritsch–Carlson tangents (zero at the ends, so the curve meets the
        // flat parts smoothly).
        let mut d = [0.0; MAX_POINTS];
        for k in 0..n - 1 {
            d[k] = (y[k + 1] - y[k]) / (u[k + 1] - u[k]);
        }
        let mut m = [0.0; MAX_POINTS];
        for k in 1..n - 1 {
            m[k] = if d[k - 1] * d[k] <= 0.0 { 0.0 } else { (d[k - 1] + d[k]) / 2.0 };
        }
        for k in 0..n - 1 {
            if d[k] == 0.0 {
                m[k] = 0.0;
                m[k + 1] = 0.0;
            } else {
                let (a, b) = (m[k] / d[k], m[k + 1] / d[k]);
                let s = a * a + b * b;
                if s > 9.0 {
                    let t = 3.0 / s.sqrt();
                    m[k] = t * a * d[k];
                    m[k + 1] = t * b * d[k];
                }
            }
        }
        let v = speed.ln();
        let k = (0..n - 1).find(|&k| v < u[k + 1]).unwrap_or(n - 2);
        let h = u[k + 1] - u[k];
        let t = (v - u[k]) / h;
        let (t2, t3) = (t * t, t * t * t);
        (2.0 * t3 - 3.0 * t2 + 1.0) * y[k] + (t3 - 2.0 * t2 + t) * h * m[k] + (-2.0 * t3 + 3.0 * t2) * y[k + 1] + (t3 - t2) * h * m[k + 1]
    }
}

impl FlickCurve {
    pub fn valid(&self) -> bool {
        if let Some(p) = &self.points {
            return p.valid();
        }
        [self.slow, self.fast, self.low, self.high].iter().all(|v| v.is_finite())
            && (0.4..=1.5).contains(&self.slow)
            && (0.5..=3.0).contains(&self.fast)
            && self.low > 0.0
            && self.high > self.low * 1.5
            && self.high <= 400.0
    }

    pub fn mid(&self) -> f64 {
        (self.low * self.high).sqrt()
    }

    /// Multiplier at a speed in counts per millisecond.
    pub fn gain(&self, speed: f64) -> f64 {
        if let Some(p) = &self.points {
            return p.gain(speed);
        }
        if !(speed > 0.0) {
            return self.slow;
        }
        let smooth = |t: f64| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let (l, m, h, v) = (self.low.ln(), self.mid().ln(), self.high.ln(), speed.ln());
        if v <= l {
            self.slow
        } else if v < m {
            self.slow + (1.0 - self.slow) * smooth((v - l) / (m - l))
        } else if v < h {
            1.0 + (self.fast - 1.0) * smooth((v - m) / (h - m))
        } else {
            self.fast
        }
    }

    /// The same curve made stronger (`k` > 1) or gentler (`k` < 1): every multiplier moves `k`
    /// times as far from 1.0x, the speeds stay. Kept inside the valid ranges.
    pub fn scaled(&self, k: f64) -> FlickCurve {
        let k = k.clamp(0.0, 4.0);
        let s = |v: f64| 1.0 + (v - 1.0) * k;
        let mut f = *self;
        f.slow = s(self.slow).clamp(0.4, 1.5);
        f.fast = s(self.fast).clamp(0.5, 3.0);
        if let Some(p) = self.points {
            let pts: Vec<(f64, f64)> = p.points().into_iter().map(|(x, y)| (x, s(y))).collect();
            f.points = CurvePoints::from_slice(&pts).or(Some(p));
        }
        f
    }

    pub fn is_neutral(&self) -> bool {
        match &self.points {
            Some(p) => p.is_flat(),
            None => (self.slow - 1.0).abs() < 1e-9 && (self.fast - 1.0).abs() < 1e-9,
        }
    }
}

/// Ready-made flick curves. Speeds are for a typical 800-1600 DPI mouse; adjust `low`/`high` to
/// taste (the live graph shows where your own movements land).
pub fn presets() -> Vec<(&'static str, &'static str, FlickCurve)> {
    vec![
        ("Precision", "Calmer micro-aim, a little extra on flicks. Good for tactical shooters.", FlickCurve { slow: 0.80, fast: 1.15, low: 0.8, high: 14.0, points: None }),
        ("Balanced", "Steady when slow, noticeably faster on big flicks.", FlickCurve { slow: 0.90, fast: 1.30, low: 1.0, high: 16.0, points: None }),
        ("Flick", "Strong speed-up for wide turns with little arm movement. Fast-paced shooters.", FlickCurve { slow: 0.85, fast: 1.60, low: 1.0, high: 20.0, points: None }),
        ("Tracking", "Almost flat in the middle, gentle at both ends. Good for tracking aim.", FlickCurve { slow: 0.92, fast: 1.12, low: 0.6, high: 25.0, points: None }),
        ("Assist feel", "Like a controller's slow-down: very calm small corrections, normal flicks. Works on your mouse speed only and never looks at the game.", FlickCurve { slow: 0.60, fast: 1.10, low: 0.5, high: 10.0, points: None }),
    ]
}

/// What a flick test found and the flick curve it suggests.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    /// None: a flat curve is best for this player (their error doesn't change with speed).
    pub curve: Option<FlickCurve>,
    /// Median first-flick distance error with a plain sensitivity change, and with the suggested
    /// curve on top, on flicks the fit never saw.
    pub error_plain: f64,
    pub error_curve: f64,
    /// Overshoot (+) / undershoot (−) of short, medium and long flicks.
    pub short: f64,
    pub medium: f64,
    pub long: f64,
    pub text: String,
}

/// Flick test: fit how this player's error changes with speed (the automatic distance correction
/// does the statistics, including the held-out check against a plain sensitivity change) and turn
/// it into flick-curve settings anchored at the player's own slowest and fastest flicks.
pub fn suggest(trials: &[crate::core::analysis::TrialRecord], metrics: &[crate::core::analysis::TrialMetrics]) -> Suggestion {
    let fit = crate::core::curve::fit_curve(trials, metrics, true);
    let valid: Vec<(f64, f64, f64)> = trials.iter().zip(metrics).filter(|(_, m)| m.valid && m.peak_speed > 0.0).map(|(t, m)| (t.target.len(), m.primary_ratio, m.peak_speed / 1000.0)).collect();
    let mut by_d = valid.clone();
    by_d.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let third = |i: usize| {
        let n = by_d.len();
        let part: Vec<f64> = by_d[(n * i / 3)..(n * (i + 1) / 3).max(n * i / 3)].iter().map(|v| v.1).collect();
        crate::core::fit::median(part) - 1.0
    };
    let (short, medium, long) = if by_d.len() >= 9 { (third(0), third(1), third(2)) } else { (0.0, 0.0, 0.0) };
    let mut out = Suggestion { curve: None, error_plain: fit.cv_constant, error_curve: fit.cv_after, short, medium, long, text: String::new() };
    let pct = |v: f64| format!("{:+.0}%", v * 100.0);
    let pattern = format!("Short flicks {}, medium {}, long {}.", pct(short), pct(medium), pct(long));
    let Some(c) = fit.curve.filter(|_| fit.helps) else {
        out.text = format!("{pattern} Your error barely changes with flick size, so a flat curve (flick curve off) suits you best. Any speed-up would trade one end for the other.");
        return out;
    };
    let mut speeds: Vec<f64> = valid.iter().map(|v| v.2).collect();
    speeds.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let q = |p: f64| speeds[((speeds.len() - 1) as f64 * p).round() as usize];
    let (low, mut high) = (q(0.10).max(0.05), q(0.90));
    if high < low * 1.6 {
        high = low * 1.6;
    }
    let mid = (low * high).sqrt();
    let norm = c.gain(mid);
    let f = FlickCurve { slow: (c.gain(low) / norm).clamp(0.4, 1.2), fast: (c.gain(high) / norm).clamp(0.8, 3.0), low, high, points: None };
    out.curve = Some(f).filter(|f| f.valid() && !f.is_neutral());
    out.text = format!(
        "{pattern} Your error depends on flick speed, so a curve helps: on flicks it never saw, error {:.1}% with a plain sensitivity change → {:.1}% with this curve.",
        fit.cv_constant * 100.0,
        fit.cv_after * 100.0
    );
    out
}

/// Everything that depends on movement speed: the automatic distance correction and the flick
/// curve. Their product is applied to each report before the direction profile.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Gain {
    pub curve: Option<SpeedCurve>,
    pub flick: Option<FlickCurve>,
    /// Straight lines: snap reports within this many degrees of an axis onto it (0 = off).
    pub angle_snap: f64,
}

/// Raw Accel's angle snapping: a report whose direction is within `deg` of horizontal or vertical
/// is turned onto that axis, keeping its length. Small hand wobble on straight sweeps disappears;
/// diagonal movement is untouched.
pub fn snap(d: V2, deg: f64) -> V2 {
    if !(deg > 0.0) || (d.x == 0.0 && d.y == 0.0) {
        return d;
    }
    let len = d.len();
    let a = d.y.atan2(d.x).to_degrees();
    let axis = (a / 90.0).round() * 90.0;
    if (a - axis).abs() <= deg.min(44.0) {
        let r = axis.to_radians();
        V2::new(len * r.cos(), len * r.sin())
    } else {
        d
    }
}

impl Gain {
    pub fn new(curve: Option<SpeedCurve>, flick: Option<FlickCurve>) -> Gain {
        Gain { curve: curve.filter(|c| c.valid()), flick: flick.filter(|f| f.valid() && !f.is_neutral()), angle_snap: 0.0 }
    }
    pub fn with_snap(mut self, deg: f64) -> Gain {
        self.angle_snap = if deg.is_finite() { deg.clamp(0.0, 30.0) } else { 0.0 };
        self
    }
    /// Anything speed-dependent (what the driver's curve table carries).
    pub fn is_some(&self) -> bool {
        self.curve.is_some() || self.flick.is_some()
    }
    pub fn at(&self, speed: f64) -> f64 {
        self.curve.map(|c| c.gain(speed)).unwrap_or(1.0) * self.flick.map(|f| f.gain(speed)).unwrap_or(1.0)
    }
    /// Screen movement of one raw report: straighten, speed-dependent gain, then the profile.
    pub fn apply(&self, profile: &Profile, d: V2, dt_ms: f64) -> V2 {
        let d = snap(d, self.angle_snap);
        let k = if self.is_some() { self.at(report_speed(d.x, d.y, dt_ms)) } else { 1.0 };
        profile.apply(d.scale(k))
    }
    /// `n` log-spaced (speed, multiplier) points from 0.02 to 400 counts/ms.
    pub fn table(&self, n: usize) -> Vec<(f64, f64)> {
        (0..n)
            .map(|i| {
                let v = 0.02 * (400.0f64 / 0.02).powf(i as f64 / (n - 1) as f64);
                (v, self.at(v).clamp(0.25, 4.0))
            })
            .collect()
    }
}

/// Curve hand test: estimate the multiplier the driver really applies at several speeds.
///
/// `base`: windows of (horizontal speed, vertical speed) in counts/ms with the driver neutral;
/// `test`: the same with the curve on horizontal movement only (Raw Accel "by component", so the
/// horizontal speed decides). The player moves in circles, so horizontal and vertical speeds have
/// the same spread: matching them quantile by quantile gives, at each speed, how much the curve
/// changed horizontal movement. `base` corrects for circles that aren't perfectly round.
/// Returns (speed, measured multiplier) at the given quantiles.
pub fn measured_gain(base: &[(f64, f64)], test: &[(f64, f64)], quantiles: &[f64]) -> Option<Vec<(f64, f64)>> {
    let moving = |v: &[(f64, f64)]| -> (Vec<f64>, Vec<f64>) {
        let m: Vec<(f64, f64)> = v.iter().copied().filter(|(x, y)| x.is_finite() && y.is_finite() && x + y > 0.3).collect();
        let mut xs: Vec<f64> = m.iter().map(|p| p.0).collect();
        let mut ys: Vec<f64> = m.iter().map(|p| p.1).collect();
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
        (xs, ys)
    };
    let (bx, by) = moving(base);
    let (tx, ty) = moving(test);
    if bx.len() < 60 || tx.len() < 60 {
        return None;
    }
    let q = |v: &[f64], p: f64| v[((v.len() - 1) as f64 * p.clamp(0.0, 1.0)).round() as usize];
    let mut out = Vec::new();
    for &p in quantiles {
        let (b_x, b_y, t_x, t_y) = (q(&bx, p), q(&by, p), q(&tx, p), q(&ty, p));
        if b_x <= 0.0 || b_y <= 0.0 || t_y <= 0.0 {
            continue;
        }
        let shape = b_x / b_y; // how much more the hand moves sideways than up/down
        let speed = t_y * shape; // the horizontal hand speed at this quantile
        out.push((speed, t_x / speed));
    }
    (out.len() >= 2).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measured_gain_recovers_the_curve_from_circles() {
        use crate::core::rng::Rng;
        let curve = FlickCurve { slow: 0.7, fast: 1.4, low: 1.0, high: 12.0, points: None };
        let mut rng = Rng::new(7);
        // Circles at speeds from slow to fast, slightly wider than tall (shape 1.1).
        let mut circles = |with_curve: bool| -> Vec<(f64, f64)> {
            (0..1500)
                .map(|i| {
                    let speed = 0.4 * (60.0f64).powf(rng.range(0.0, 1.0));
                    let a = i as f64 * 0.37;
                    let (hx, hy) = ((speed * 1.1 * a.cos()).abs(), (speed * a.sin()).abs());
                    let x = if with_curve { hx * curve.gain(hx) } else { hx };
                    (x, hy)
                })
                .collect()
        };
        let base = circles(false);
        let test = circles(true);
        let g = measured_gain(&base, &test, &[0.2, 0.5, 0.85]).unwrap();
        for (v, m) in &g {
            let want = curve.gain(*v);
            assert!((m / want - 1.0).abs() < 0.15, "at {v:.2}: measured {m:.2}, curve {want:.2}");
        }
        // Slow measured below fast, as the curve says.
        assert!(g[0].1 < g[2].1);
        assert!(measured_gain(&base[..20], &test, &[0.5]).is_none());
    }

    #[test]
    fn slow_normal_fast_and_smooth() {
        let f = FlickCurve { slow: 0.8, fast: 1.5, low: 1.0, high: 16.0, points: None };
        assert!(f.valid());
        assert_eq!(f.gain(0.1), 0.8);
        assert!((f.gain(f.mid()) - 1.0).abs() < 1e-12);
        assert_eq!(f.gain(100.0), 1.5);
        // Monotonic and without jumps (largest step over a fine log grid stays tiny).
        let mut prev = f.gain(0.05);
        for i in 1..2000 {
            let v = 0.05 * (1000.0f64).powf(i as f64 / 2000.0);
            let g = f.gain(v);
            assert!(g >= prev - 1e-12, "monotonic at {v}");
            assert!((g - prev).abs() < 0.01, "jump at {v}");
            prev = g;
        }
    }

    #[test]
    fn presets_are_valid_and_neutral_is_skipped() {
        for (_, _, p) in presets() {
            assert!(p.valid(), "{p:?}");
        }
        let n = FlickCurve { slow: 1.0, fast: 1.0, low: 1.0, high: 10.0, points: None };
        assert!(Gain::new(None, Some(n)).flick.is_none());
        assert!(!FlickCurve { slow: 0.8, fast: 1.5, low: 5.0, high: 6.0, points: None }.valid());
    }

    #[test]
    fn flick_test_suggests_a_curve_only_when_error_depends_on_speed() {
        use crate::core::analysis::{analyze, AnalysisConfig};
        use crate::core::calibrate::{plan, Mode};
        use crate::core::rng::Rng;
        use crate::core::sim::{self, SimPlayer};
        let run = |range: f64, seed: u64| {
            let mut p = SimPlayer::new(Profile::IDENTITY, seed);
            p.range_effect = range;
            p.noise_along = 0.07;
            let mut rng = Rng::new(seed ^ 7);
            let trials: Vec<_> = plan(Mode::Standard, seed).iter().enumerate().map(|(i, t)| sim::run_trial(&p, &mut rng, i as u32, V2::from_angle_deg(t.angle_deg).scale(t.distance_frac * 1150.0), 40.0, &Profile::IDENTITY, 0.58 * 1150.0)).collect();
            let m: Vec<_> = trials.iter().map(|t| analyze(t, &AnalysisConfig::default())).collect();
            suggest(&trials, &m)
        };
        // Short flicks long, long flicks short: slow speeds need less gain, fast more.
        let s = run(-0.25, 3);
        let f = s.curve.expect(&s.text);
        assert!(f.slow < 1.0 && f.fast > 1.0, "{f:?}");
        assert!(s.short > s.long, "{}", s.text);
        // No speed effect: flat is best (or at most a near-flat curve).
        let s = run(0.0, 4);
        assert!(s.curve.map(|f| (f.fast - f.slow).abs() < 0.15).unwrap_or(true), "{}", s.text);
    }

    #[test]
    fn angle_snapping_straightens_near_axis_moves_only() {
        let close = |a: V2, b: V2| (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9;
        // 5.7° off horizontal, 5° of snapping: still off -> unchanged; 8° of snapping: straightened.
        let d = V2::new(10.0, 1.0);
        assert!(close(snap(d, 5.0), d));
        assert!(close(snap(d, 8.0), V2::new(d.len(), 0.0)));
        // Left and up work the same; length is kept.
        assert!(close(snap(V2::new(-10.0, 0.5), 5.0), V2::new(-V2::new(-10.0, 0.5).len(), 0.0)));
        assert!(close(snap(V2::new(0.3, -12.0), 5.0), V2::new(0.0, -V2::new(0.3, -12.0).len())));
        // Diagonals and "off" are untouched.
        assert!(close(snap(V2::new(7.0, 7.0), 15.0), V2::new(7.0, 7.0)));
        assert!(close(snap(d, 0.0), d));
    }

    #[test]
    fn aimjuster_curve_goes_through_its_points_without_overshoot() {
        let pts = [(0.5, 0.8), (2.0, 0.85), (6.0, 1.0), (20.0, 1.4), (60.0, 1.5)];
        let c = CurvePoints::from_slice(&pts).unwrap();
        assert!(c.valid());
        for (x, y) in pts {
            assert!((c.gain(x) - y).abs() < 1e-9, "at {x}: {}", c.gain(x));
        }
        // Flat outside the first and last point.
        assert_eq!(c.gain(0.01), 0.8);
        assert_eq!(c.gain(500.0), 1.5);
        // Between two points it never leaves their range (no swing above or below), and it rises
        // monotonically here because the points do.
        let mut prev = 0.0;
        for i in 0..=400 {
            let v = 0.5 * (120.0f64).powf(i as f64 / 400.0);
            let g = c.gain(v);
            assert!(g >= 0.8 - 1e-9 && g <= 1.5 + 1e-9, "{v}: {g}");
            assert!(g >= prev - 1e-9, "not monotone at {v}");
            prev = g;
        }
        // A dip stays a dip: points 1.0, 0.7, 1.0 never go below 0.7 or above 1.0.
        let dip = CurvePoints::from_slice(&[(1.0, 1.0), (4.0, 0.7), (16.0, 1.0)]).unwrap();
        for i in 0..=100 {
            let g = dip.gain(1.0 * 16.0f64.powf(i as f64 / 100.0));
            assert!((0.7 - 1e-9..=1.0 + 1e-9).contains(&g));
        }
    }

    #[test]
    fn aimjuster_curve_inside_the_flick_curve() {
        let base = presets()[1].2;
        let pts = CurvePoints::from_curve(&base, 7);
        assert_eq!(pts.n, 7);
        let f = FlickCurve { points: Some(pts), ..base };
        assert!(f.valid() && !f.is_neutral());
        // It follows the slider curve it started from closely.
        for v in [1.0, 4.0, 16.0] {
            assert!((f.gain(v) - base.gain(v)).abs() < 0.06, "{v}: {} vs {}", f.gain(v), base.gain(v));
        }
        // It goes through Gain (practice preview, driver tables) like any flick curve.
        let g = Gain::new(None, Some(f));
        assert!((g.at(pts.x[3]) - pts.y[3]).abs() < 1e-9);
        // Flat points are neutral; bad input is refused.
        assert!(FlickCurve { points: Some(CurvePoints::flat()), ..base }.is_neutral());
        assert!(CurvePoints::from_slice(&[(1.0, 1.0)]).is_none());
        // Old saved curves (no "points") still load.
        let old: FlickCurve = serde_json::from_str(r#"{"slow":0.9,"fast":1.3,"low":1.0,"high":16.0}"#).unwrap();
        assert!(old.points.is_none() && old.valid());
    }

    #[test]
    fn strength_scales_the_curve_away_from_one() {
        let f = FlickCurve { slow: 0.86, fast: 1.18, low: 3.3, high: 7.9, points: None };
        let strong = f.scaled(2.0);
        assert!((strong.slow - 0.72).abs() < 1e-9 && (strong.fast - 1.36).abs() < 1e-9);
        assert_eq!((strong.low, strong.high), (3.3, 7.9));
        assert!(f.scaled(0.0).is_neutral());
        assert!((f.scaled(10.0).fast - 1.72).abs() < 1e-9); // k capped at 4
        let pts = CurvePoints::from_slice(&[(1.0, 0.9), (10.0, 1.2)]).unwrap();
        let c = FlickCurve { points: Some(pts), ..f }.scaled(1.5);
        let p = c.points.unwrap().points();
        assert!((p[0].1 - 0.85).abs() < 1e-9 && (p[1].1 - 1.3).abs() < 1e-9);
    }

    #[test]
    fn gain_multiplies_curve_and_flick() {
        let c = SpeedCurve { exponent: 0.3, scale: 0.4, floor: 0.75, cap: 1.5 };
        let f = FlickCurve { slow: 0.8, fast: 1.5, low: 1.0, high: 16.0, points: None };
        let g = Gain::new(Some(c), Some(f));
        for v in [0.1, 1.0, 4.0, 30.0] {
            assert!((g.at(v) - c.gain(v) * f.gain(v)).abs() < 1e-12);
        }
        let t = g.table(64);
        assert_eq!(t.len(), 64);
        assert!(t.windows(2).all(|w| w[1].0 > w[0].0));
        assert_eq!(Gain::default().apply(&Profile::IDENTITY, V2::new(3.0, 4.0), 1.0), V2::new(3.0, 4.0));
    }
}
