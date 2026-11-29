// SPDX-License-Identifier: MIT
//! The directional sensitivity profile and its exact transform.
//!
//! The transform follows the order Raw Accel's driver uses (MIT-licensed, github.com/a1xd/rawaccel,
//! `common/rawaccel.hpp`, `modify`): rotate, then scale (overall and Y/X), then the left and up
//! multipliers on whatever points left (x < 0) or up (y < 0, Windows screen space) after that.
//! Keeping the same order means a profile measured here behaves the same once the driver runs it.

use serde::{Deserialize, Serialize};

/// A 2D vector in mouse counts. +x is right, +y is down (Windows raw input convention).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct V2 {
    pub x: f64,
    pub y: f64,
}

impl V2 {
    pub const ZERO: V2 = V2 { x: 0.0, y: 0.0 };
    #[inline]
    pub fn new(x: f64, y: f64) -> V2 {
        V2 { x, y }
    }
    #[inline]
    pub fn len(self) -> f64 {
        self.x.hypot(self.y)
    }
    #[inline]
    pub fn dot(self, o: V2) -> f64 {
        self.x * o.x + self.y * o.y
    }
    /// z of the 3D cross product: positive when `o` is clockwise of `self` on screen (y down).
    #[inline]
    pub fn cross(self, o: V2) -> f64 {
        self.x * o.y - self.y * o.x
    }
    #[inline]
    pub fn scale(self, k: f64) -> V2 {
        V2 { x: self.x * k, y: self.y * k }
    }
    #[inline]
    pub fn add(self, o: V2) -> V2 {
        V2 { x: self.x + o.x, y: self.y + o.y }
    }
    #[inline]
    pub fn sub(self, o: V2) -> V2 {
        V2 { x: self.x - o.x, y: self.y - o.y }
    }
    pub fn norm(self) -> V2 {
        let l = self.len();
        if l > 0.0 {
            self.scale(1.0 / l)
        } else {
            V2::ZERO
        }
    }
    /// Unit vector for a screen angle in degrees: 0 = right, 90 = down, 180 = left, 270 = up.
    pub fn from_angle_deg(deg: f64) -> V2 {
        let r = deg.to_radians();
        V2 { x: r.cos(), y: r.sin() }
    }
    /// Screen angle in degrees in [0, 360).
    pub fn angle_deg(self) -> f64 {
        let a = self.y.atan2(self.x).to_degrees();
        if a < 0.0 {
            a + 360.0
        } else {
            a
        }
    }
    /// Rotate like Raw Accel's `rotate(v, direction(deg))`.
    #[inline]
    pub fn rotate_deg(self, deg: f64) -> V2 {
        let (s, c) = deg.to_radians().sin_cos();
        V2 { x: self.x * c - self.y * s, y: self.x * s + self.y * c }
    }
}

/// A directional sensitivity profile. All multipliers are relative (1.0 = unchanged).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    /// Overall multiplier (Raw Accel "Output DPI" / 1000).
    pub sens: f64,
    /// Vertical / horizontal ratio (Raw Accel "Y/X output DPI ratio").
    pub yx: f64,
    /// Extra multiplier for leftward output (Raw Accel "L/R output DPI ratio").
    pub left: f64,
    /// Extra multiplier for upward output (Raw Accel "U/D output DPI ratio").
    pub up: f64,
    /// Rotation in degrees (Raw Accel "Degrees of rotation"). Positive turns clockwise on screen.
    pub rotation: f64,
}

impl Default for Profile {
    fn default() -> Self {
        Profile::IDENTITY
    }
}

/// Which parameters a fit may move. Used for the export tiers (mouse DPI, game, driver).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ParamMask {
    pub sens: bool,
    pub yx: bool,
    pub left: bool,
    pub up: bool,
    pub rotation: bool,
}

impl ParamMask {
    pub const NONE: ParamMask = ParamMask { sens: false, yx: false, left: false, up: false, rotation: false };
    pub const SENS: ParamMask = ParamMask { sens: true, ..ParamMask::NONE };
    pub const AXES: ParamMask = ParamMask { sens: true, yx: true, ..ParamMask::NONE };
    pub const DIRECTIONAL: ParamMask = ParamMask { sens: true, yx: true, left: true, up: true, rotation: false };
    pub const FULL: ParamMask = ParamMask { sens: true, yx: true, left: true, up: true, rotation: true };

    pub fn count(&self) -> usize {
        [self.sens, self.yx, self.left, self.up, self.rotation].iter().filter(|b| **b).count()
    }
    pub fn as_array(&self) -> [bool; 5] {
        [self.sens, self.yx, self.left, self.up, self.rotation]
    }
}

impl Profile {
    pub const IDENTITY: Profile = Profile { sens: 1.0, yx: 1.0, left: 1.0, up: 1.0, rotation: 0.0 };

    /// The exact driver transform: counts in, counts out.
    #[inline]
    pub fn apply(&self, v: V2) -> V2 {
        let mut o = if self.rotation != 0.0 { v.rotate_deg(self.rotation) } else { v };
        o.x *= self.sens;
        o.y *= self.sens * self.yx;
        if o.x < 0.0 {
            o.x *= self.left;
        }
        if o.y < 0.0 {
            o.y *= self.up;
        }
        o
    }

    /// Exact inverse of [`Profile::apply`]. The multipliers are positive, so signs survive and the
    /// branch is known from the output itself.
    #[inline]
    pub fn invert(&self, o: V2) -> V2 {
        let mut v = o;
        if v.x < 0.0 {
            v.x /= self.left;
        }
        if v.y < 0.0 {
            v.y /= self.up;
        }
        v.x /= self.sens;
        v.y /= self.sens * self.yx;
        if self.rotation != 0.0 {
            v.rotate_deg(-self.rotation)
        } else {
            v
        }
    }

    /// How much longer (or shorter) a movement in this screen direction comes out.
    pub fn gain_at(&self, angle_deg: f64) -> f64 {
        self.apply(V2::from_angle_deg(angle_deg)).len()
    }

    /// How far (degrees) a movement in this direction gets turned.
    pub fn turn_at(&self, angle_deg: f64) -> f64 {
        let u = V2::from_angle_deg(angle_deg);
        let o = self.apply(u);
        u.cross(o).atan2(u.dot(o)).to_degrees()
    }

    /// Mean of log gain over all directions: 0 means the profile keeps the overall speed.
    pub fn mean_log_gain(&self) -> f64 {
        let n = 720;
        (0..n).map(|i| self.gain_at(i as f64 * 360.0 / n as f64).ln()).sum::<f64>() / n as f64
    }

    /// Same direction balance, overall speed renormalised so the average gain is 1.
    pub fn balanced(&self) -> Profile {
        let mut p = *self;
        p.sens /= self.mean_log_gain().exp();
        p
    }

    /// Scale the correction strength in log space: 0 = identity, 1 = this profile.
    pub fn strength(&self, k: f64) -> Profile {
        let lerp_log = |v: f64| (v.ln() * k).exp();
        Profile {
            sens: lerp_log(self.sens),
            yx: lerp_log(self.yx),
            left: lerp_log(self.left),
            up: lerp_log(self.up),
            rotation: self.rotation * k,
        }
    }

    /// Keep values in a sane, validated range (Raw Accel rejects non-positive ratios).
    pub fn clamped(&self, limits: &Limits) -> Profile {
        Profile {
            sens: self.sens.clamp(limits.sens_min, limits.sens_max),
            yx: self.yx.clamp(1.0 / limits.ratio_max, limits.ratio_max),
            left: self.left.clamp(1.0 / limits.ratio_max, limits.ratio_max),
            up: self.up.clamp(1.0 / limits.ratio_max, limits.ratio_max),
            rotation: self.rotation.clamp(-limits.rotation_max, limits.rotation_max),
        }
    }

    pub fn is_finite(&self) -> bool {
        [self.sens, self.yx, self.left, self.up, self.rotation].iter().all(|v| v.is_finite())
            && self.sens > 0.0
            && self.yx > 0.0
            && self.left > 0.0
            && self.up > 0.0
    }

    /// Internal coordinates for fitting: logs for the multipliers, degrees for rotation.
    pub fn to_params(&self) -> [f64; 5] {
        [self.sens.ln(), self.yx.ln(), self.left.ln(), self.up.ln(), self.rotation]
    }
    pub fn from_params(p: &[f64; 5]) -> Profile {
        Profile { sens: p[0].exp(), yx: p[1].exp(), left: p[2].exp(), up: p[3].exp(), rotation: p[4] }
    }

    /// Mask a profile: parameters not in the mask go back to neutral.
    pub fn masked(&self, m: ParamMask) -> Profile {
        Profile {
            sens: if m.sens { self.sens } else { 1.0 },
            yx: if m.yx { self.yx } else { 1.0 },
            left: if m.left { self.left } else { 1.0 },
            up: if m.up { self.up } else { 1.0 },
            rotation: if m.rotation { self.rotation } else { 0.0 },
        }
    }

    /// Gains for the four main directions: (right, down, left, up).
    pub fn cardinal_gains(&self) -> [f64; 4] {
        [self.gain_at(0.0), self.gain_at(90.0), self.gain_at(180.0), self.gain_at(270.0)]
    }

    /// Short human summary, e.g. "left -4.1%  up +2.0%  vertical -6.0%  rot 1.2°".
    pub fn summary(&self) -> String {
        let pct = |v: f64| {
            let p = (v - 1.0) * 100.0;
            format!("{:+.1}%", if p.abs() < 0.05 { 0.0 } else { p })
        };
        format!(
            "overall {}  vertical {}  left {}  up {}  rotation {:+.1}°",
            pct(self.sens),
            pct(self.yx),
            pct(self.left),
            pct(self.up),
            if self.rotation.abs() < 0.05 { 0.0 } else { self.rotation }
        )
    }
}

/// Safety limits applied to every profile AimJuster writes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Limits {
    pub sens_min: f64,
    pub sens_max: f64,
    pub ratio_max: f64,
    pub rotation_max: f64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { sens_min: 0.5, sens_max: 2.0, ratio_max: 1.35, rotation_max: 12.0 }
    }
}

/// Composition `outer ∘ inner`, expressed again as a single driver profile.
/// Exact when it is representable; otherwise the best least-squares match over all directions.
/// Returns the profile and the worst relative error in any direction.
pub fn compose(outer: &Profile, inner: &Profile) -> (Profile, f64) {
    let samples: Vec<(V2, V2)> = (0..360)
        .map(|i| {
            let u = V2::from_angle_deg(i as f64 + 0.5);
            (u, outer.apply(inner.apply(u)))
        })
        .collect();
    // Start from the obvious product guess and refine with Gauss-Newton on the forward map.
    let guess = Profile {
        sens: outer.sens * inner.sens,
        yx: outer.yx * inner.yx,
        left: outer.left * inner.left,
        up: outer.up * inner.up,
        rotation: outer.rotation + inner.rotation,
    };
    let mut p = guess.to_params();
    let resid = |p: &[f64; 5]| -> Vec<f64> {
        let prof = Profile::from_params(p);
        let mut r = Vec::with_capacity(samples.len() * 2);
        for (u, target) in &samples {
            let o = prof.apply(*u);
            r.push(o.x - target.x);
            r.push(o.y - target.y);
        }
        r
    };
    let mut lambda = 1e-3;
    let mut cost: f64 = resid(&p).iter().map(|v| v * v).sum();
    for _ in 0..60 {
        let r0 = resid(&p);
        let mut jt = vec![vec![0.0; r0.len()]; 5];
        for k in 0..5 {
            let h = 1e-6;
            let mut pp = p;
            pp[k] += h;
            let mut pm = p;
            pm[k] -= h;
            let (rp, rm) = (resid(&pp), resid(&pm));
            for i in 0..r0.len() {
                jt[k][i] = (rp[i] - rm[i]) / (2.0 * h);
            }
        }
        let mut a = [[0.0; 5]; 5];
        let mut g = [0.0; 5];
        for i in 0..5 {
            for j in 0..5 {
                a[i][j] = jt[i].iter().zip(&jt[j]).map(|(x, y)| x * y).sum();
            }
            g[i] = -jt[i].iter().zip(&r0).map(|(x, y)| x * y).sum::<f64>();
        }
        let mut improved = false;
        for _ in 0..8 {
            let mut al = a;
            for i in 0..5 {
                al[i][i] *= 1.0 + lambda;
                al[i][i] += 1e-12;
            }
            if let Some(d) = crate::core::linalg::solve5(&al, &g) {
                let mut np = p;
                for i in 0..5 {
                    np[i] += d[i];
                }
                let nc: f64 = resid(&np).iter().map(|v| v * v).sum();
                if nc < cost {
                    p = np;
                    cost = nc;
                    lambda = (lambda * 0.3).max(1e-9);
                    improved = true;
                    break;
                }
            }
            lambda *= 10.0;
        }
        if !improved || cost < 1e-24 {
            break;
        }
    }
    let prof = Profile::from_params(&p);
    let worst = samples
        .iter()
        .map(|(u, t)| prof.apply(*u).sub(*t).len() / t.len().max(1e-12))
        .fold(0.0, f64::max);
    (prof, worst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn identity_does_nothing() {
        let v = V2::new(-37.0, 12.5);
        assert_eq!(Profile::IDENTITY.apply(v), v);
        assert_eq!(Profile::IDENTITY.invert(v), v);
    }

    #[test]
    fn driver_order_matches_raw_accel() {
        // Hand-computed with Raw Accel's order: rotate, x*=sens, y*=sens*yx, x<0 *= lr, y<0 *= ud.
        let p = Profile { sens: 1.2, yx: 0.9, left: 1.1, up: 0.8, rotation: 90.0 };
        // (1,0) rotated +90° (cos 0, sin 1) -> (0, 1): y = 1 * 1.2 * 0.9 = 1.08, down so no 'up' factor.
        let o = p.apply(V2::new(1.0, 0.0));
        assert!(close(o.x, 0.0, 1e-12) && close(o.y, 1.08, 1e-12), "{o:?}");
        // (0,1) rotated +90° -> (-1, 0): x = -1 * 1.2 * 1.1 = -1.32.
        let o = p.apply(V2::new(0.0, 1.0));
        assert!(close(o.x, -1.32, 1e-12) && close(o.y, 0.0, 1e-12), "{o:?}");
        // Up movement without rotation gets sens*yx*up.
        let q = Profile { rotation: 0.0, ..p };
        let o = q.apply(V2::new(0.0, -10.0));
        assert!(close(o.y, -10.0 * 1.2 * 0.9 * 0.8, 1e-12));
    }

    #[test]
    fn invert_round_trips_every_direction() {
        let p = Profile { sens: 0.93, yx: 1.07, left: 0.95, up: 1.04, rotation: -3.5 };
        for i in 0..720 {
            let v = V2::from_angle_deg(i as f64 * 0.5).scale(1.0 + i as f64);
            let back = p.invert(p.apply(v));
            assert!(back.sub(v).len() < 1e-9 * v.len().max(1.0), "{i}: {v:?} -> {back:?}");
        }
    }

    #[test]
    fn balanced_keeps_average_speed() {
        let p = Profile { sens: 0.8, yx: 0.9, left: 1.1, up: 0.95, rotation: 2.0 };
        assert!(p.balanced().mean_log_gain().abs() < 1e-9);
        assert!(close(p.balanced().yx, p.yx, 1e-12));
    }

    #[test]
    fn strength_zero_is_identity_and_one_is_same() {
        let p = Profile { sens: 0.8, yx: 0.9, left: 1.1, up: 0.95, rotation: 2.0 };
        assert!(p.strength(0.0).to_params().iter().all(|v| v.abs() < 1e-12));
        let s1 = p.strength(1.0);
        for (a, b) in s1.to_params().iter().zip(p.to_params().iter()) {
            assert!(close(*a, *b, 1e-12));
        }
    }

    #[test]
    fn compose_without_rotation_is_exact_product() {
        let a = Profile { sens: 1.1, yx: 0.9, left: 1.05, up: 0.97, rotation: 0.0 };
        let b = Profile { sens: 0.95, yx: 1.02, left: 0.98, up: 1.01, rotation: 0.0 };
        let (c, worst) = compose(&a, &b);
        assert!(worst < 1e-8, "worst {worst}");
        assert!(close(c.left, 1.05 * 0.98, 1e-6) && close(c.yx, 0.9 * 1.02, 1e-6));
    }

    #[test]
    fn compose_with_rotation_stays_close() {
        let a = Profile { sens: 1.0, yx: 0.95, left: 1.03, up: 0.98, rotation: 2.0 };
        let b = Profile { sens: 1.0, yx: 1.04, left: 0.99, up: 1.02, rotation: -1.0 };
        let (_, worst) = compose(&a, &b);
        assert!(worst < 0.01, "worst {worst}");
    }

    #[test]
    fn turn_and_gain_report_rotation() {
        let p = Profile { rotation: 5.0, ..Profile::IDENTITY };
        for a in [0.0, 45.0, 200.0] {
            assert!(close(p.turn_at(a), 5.0, 1e-9));
            assert!(close(p.gain_at(a), 1.0, 1e-12));
        }
    }
}
