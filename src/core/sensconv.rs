// SPDX-License-Identifier: MIT
//! Sensitivity maths for the Sensitivity page: converting hip-fire sensitivity between games,
//! zoom / ADS matching by monitor distance, and matching a new mouse to an old one by hand
//! swipes. Pure functions, no UI.
//!
//! The monitor-distance maths is derived from the rectilinear (pinhole) projection every 3D
//! shooter uses: a point at a fraction `k` of the half screen width from the centre sits at the
//! angle `atan(k * tan(fov / 2))` from the view direction.

use crate::core::games;

/// Converted hip-fire sensitivity, game A to game B, at one DPI.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Conversion {
    /// cm of mouse travel per 360 degree turn (the same in both games).
    pub cm360: f64,
    /// Degrees turned per mouse count.
    pub deg_per_count: f64,
    /// Game B's sensitivity, if B's yaw is known.
    pub sens_b: Option<f64>,
}

/// Convert from game A to game B.
/// `yaw_a` / `yaw_b`: degrees per count at sensitivity 1 (`None` = unknown).
/// `sens_a` is used when A's yaw is known; otherwise `cm360_a` is the input.
pub fn convert(yaw_a: Option<f64>, sens_a: f64, cm360_a: f64, yaw_b: Option<f64>, dpi: f64) -> Conversion {
    let cm360 = match yaw_a {
        Some(y) => games::cm_per_360(y, sens_a, dpi),
        None => if cm360_a > 0.0 && dpi > 0.0 { cm360_a } else { 0.0 },
    };
    let deg_per_count = games::deg_per_count(cm360, dpi);
    let sens_b = match yaw_b {
        Some(yb) if yb > 0.0 && deg_per_count > 0.0 => Some(deg_per_count / yb),
        _ => None,
    };
    Conversion { cm360, deg_per_count, sens_b }
}

/// Sensitivity in a game with `yaw` (degrees per count at sens 1) that gives `cm360` at `dpi`.
pub fn sens_for_cm360(yaw: f64, cm360: f64, dpi: f64) -> f64 {
    let d = games::deg_per_count(cm360, dpi);
    if yaw <= 0.0 || d <= 0.0 {
        return 0.0;
    }
    d / yaw
}

/// eDPI as players quote it: DPI times in-game sensitivity (only comparable within one game).
pub fn edpi(dpi: f64, sens: f64) -> f64 {
    if dpi <= 0.0 || sens <= 0.0 {
        return 0.0;
    }
    dpi * sens
}

// ------------------------------------------------------------------------- zoom / ADS matching

/// Horizontal FOV (degrees) from a vertical FOV and an aspect ratio (width / height).
pub fn hfov_from_vfov(vfov_deg: f64, aspect: f64) -> f64 {
    if vfov_deg <= 0.0 || aspect <= 0.0 {
        return 0.0;
    }
    2.0 * ((vfov_deg.to_radians() / 2.0).tan() * aspect).atan().to_degrees()
}

/// Vertical FOV (degrees) from a horizontal FOV and an aspect ratio (width / height).
pub fn vfov_from_hfov(hfov_deg: f64, aspect: f64) -> f64 {
    if hfov_deg <= 0.0 || aspect <= 0.0 {
        return 0.0;
    }
    2.0 * ((hfov_deg.to_radians() / 2.0).tan() / aspect).atan().to_degrees()
}

/// Angle (radians) from the screen centre to a point at fraction `k` of the half width, for a
/// horizontal FOV in degrees.
pub fn angle_at(k: f64, hfov_deg: f64) -> f64 {
    (k * (hfov_deg.to_radians() / 2.0).tan()).atan()
}

/// Monitor distance match: the zoom multiplier (zoomed degrees per count divided by hip-fire
/// degrees per count) that makes a flick to the point at fraction `k` of the half screen width
/// take the same hand movement zoomed and unzoomed. Both FOVs horizontal, in degrees.
///
/// `m(k) = atan(k * tan(zoom / 2)) / atan(k * tan(hip / 2))`. At `k = 0` this is the limit
/// `tan(zoom / 2) / tan(hip / 2)` (the focal-length ratio); at `k = 1` it is `zoom / hip`.
/// Returns 0 for invalid FOVs (outside 0..180).
pub fn mdm_multiplier(k: f64, hip_deg: f64, zoom_deg: f64) -> f64 {
    let ok = |f: f64| f > 0.0 && f < 180.0;
    if !ok(hip_deg) || !ok(zoom_deg) || k < 0.0 {
        return 0.0;
    }
    if k < 1e-9 {
        return focal_ratio(hip_deg, zoom_deg);
    }
    angle_at(k, zoom_deg) / angle_at(k, hip_deg)
}

/// 0% monitor distance: the focal-length ratio `tan(zoom / 2) / tan(hip / 2)`.
pub fn focal_ratio(hip_deg: f64, zoom_deg: f64) -> f64 {
    let th = (hip_deg.to_radians() / 2.0).tan();
    if th <= 0.0 || !th.is_finite() {
        return 0.0;
    }
    (zoom_deg.to_radians() / 2.0).tan() / th
}

/// One row of the zoom table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoomMatch {
    pub name: &'static str,
    /// Fraction of the half screen width (None = 360 distance).
    pub k: Option<f64>,
    pub explain: &'static str,
}

/// The matches shown on the page, in order.
pub const ZOOM_MATCHES: [ZoomMatch; 5] = [
    ZoomMatch { name: "0% (focal length)", k: Some(0.0), explain: "Tiny moves near the crosshair feel the same zoomed and unzoomed; big turns feel slower zoomed." },
    ZoomMatch { name: "56.25%", k: Some(0.5625), explain: "Matches a flick to a point 56.25% of the way from the crosshair to the side edge (as far out as the top edge of a 16:9 screen)." },
    ZoomMatch { name: "75%", k: Some(0.75), explain: "Matches a flick to a point 75% of the way from the crosshair to the side edge (where a 4:3 picture ends on a 16:9 screen)." },
    ZoomMatch { name: "100%", k: Some(1.0), explain: "Matches a flick to the left or right edge of the screen: the ratio of the two FOVs." },
    ZoomMatch { name: "360 distance", k: None, explain: "A full turn takes the same hand movement zoomed and unzoomed, so zoomed aim feels fast." },
];

/// The multiplier for one row.
pub fn zoom_multiplier(m: &ZoomMatch, hip_deg: f64, zoom_deg: f64) -> f64 {
    match m.k {
        Some(k) => mdm_multiplier(k, hip_deg, zoom_deg),
        None => 1.0,
    }
}

// ------------------------------------------------------------------------- new mouse matcher

/// Mean of the recorded swipe lengths (counts), ignoring zero or negative ones.
pub fn mean_counts(swipes: &[f64]) -> f64 {
    let v: Vec<f64> = swipes.iter().copied().filter(|c| *c > 0.0).collect();
    if v.is_empty() {
        return 0.0;
    }
    v.iter().sum::<f64>() / v.len() as f64
}

/// How far apart repeated swipes are, as (max - min) / mean (0 with fewer than two swipes).
pub fn spread(swipes: &[f64]) -> f64 {
    let v: Vec<f64> = swipes.iter().copied().filter(|c| *c > 0.0).collect();
    if v.len() < 2 {
        return 0.0;
    }
    let lo = v.iter().cloned().fold(f64::INFINITY, f64::min);
    let hi = v.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let m = mean_counts(&v);
    if m > 0.0 {
        (hi - lo) / m
    } else {
        0.0
    }
}

/// Result of matching a new mouse to an old one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseMatch {
    /// New mouse counts / old mouse counts for the same hand movement (= real DPI ratio).
    pub ratio: f64,
    /// DPI to set on the new mouse for the old feel, before rounding.
    pub exact_dpi: f64,
    /// The same, rounded to the mouse's DPI step.
    pub rounded_dpi: f64,
    /// Multiply the in-game sensitivity by this if the new mouse stays at its current DPI.
    pub sens_factor: f64,
    /// Multiply the in-game sensitivity by this after setting `rounded_dpi`, to remove the
    /// rounding error (1.0 when the step hits it exactly).
    pub sens_after_rounding: f64,
}

/// Round a DPI to the mouse's step (a step of 0 or less = no rounding), never below one step.
pub fn round_dpi(dpi: f64, step: f64) -> f64 {
    if step <= 0.0 {
        return dpi;
    }
    ((dpi / step).round() * step).max(step)
}

/// Match the new mouse to the old one from the counts each gave for the same hand distance.
/// `new_dpi_now` is the DPI the new mouse was set to while recording.
pub fn match_mouse(old_counts: f64, new_counts: f64, new_dpi_now: f64, dpi_step: f64) -> Option<MouseMatch> {
    if old_counts <= 0.0 || new_counts <= 0.0 || new_dpi_now <= 0.0 {
        return None;
    }
    let ratio = new_counts / old_counts;
    let exact_dpi = new_dpi_now / ratio;
    let rounded_dpi = round_dpi(exact_dpi, dpi_step);
    let sens_factor = 1.0 / ratio;
    let sens_after_rounding = if rounded_dpi > 0.0 { exact_dpi / rounded_dpi } else { 1.0 };
    Some(MouseMatch { ratio, exact_dpi, rounded_dpi, sens_factor, sens_after_rounding })
}

/// Real counts per inch from a swipe of known length in cm (0 if unknown).
pub fn measured_cpi(counts: f64, cm: f64) -> f64 {
    if counts <= 0.0 || cm <= 0.0 {
        return 0.0;
    }
    counts / (cm / 2.54)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn cs2_to_valorant_keeps_cm360() {
        // CS2 sens 2 at 800 DPI -> VALORANT: 2 * 0.022 / 0.07.
        let c = convert(Some(0.022), 2.0, 0.0, Some(0.07), 800.0);
        assert!(close(c.sens_b.unwrap(), 2.0 * 0.022 / 0.07, 1e-12));
        assert!(close(c.cm360, games::cm_per_360(0.022, 2.0, 800.0), 1e-9));
        assert!(close(c.cm360, games::cm_per_360(0.07, c.sens_b.unwrap(), 800.0), 1e-9));
        assert!(close(c.deg_per_count, 0.044, 1e-12));
    }

    #[test]
    fn unknown_yaw_uses_cm360() {
        let c = convert(None, 0.0, 30.0, Some(0.022), 800.0);
        assert!(close(c.cm360, 30.0, 1e-12));
        assert!(close(games::cm_per_360(0.022, c.sens_b.unwrap(), 800.0), 30.0, 1e-9));
        let d = convert(Some(0.022), 1.0, 0.0, None, 800.0);
        assert!(d.sens_b.is_none());
        assert!(d.cm360 > 0.0);
        assert!(close(sens_for_cm360(0.022, d.cm360, 800.0), 1.0, 1e-12));
    }

    #[test]
    fn bad_inputs_give_zero() {
        let c = convert(Some(0.022), 0.0, 0.0, Some(0.07), 800.0);
        assert_eq!(c.cm360, 0.0);
        assert!(c.sens_b.is_none());
        assert_eq!(edpi(0.0, 1.0), 0.0);
        assert_eq!(edpi(800.0, 1.5), 1200.0);
    }

    #[test]
    fn fov_conversion_round_trip() {
        // 90 degrees horizontal at 16:9 is about 58.72 vertical.
        let v = vfov_from_hfov(90.0, 16.0 / 9.0);
        assert!(close(v, 2.0 * (9.0f64 / 16.0).atan().to_degrees(), 1e-9));
        assert!(close(hfov_from_vfov(v, 16.0 / 9.0), 90.0, 1e-9));
    }

    #[test]
    fn zero_percent_is_focal_ratio() {
        let (h, z) = (103.0f64, 40.0f64);
        let want = (z.to_radians() / 2.0).tan() / (h.to_radians() / 2.0).tan();
        assert!(close(mdm_multiplier(0.0, h, z), want, 1e-12));
        assert!(close(focal_ratio(h, z), want, 1e-12));
        // The general formula tends to the same value as k -> 0.
        assert!(close(mdm_multiplier(1e-6, h, z), want, 1e-9));
    }

    #[test]
    fn hundred_percent_is_angle_ratio() {
        let (h, z) = (103.0f64, 40.0f64);
        assert!(close(mdm_multiplier(1.0, h, z), z / h, 1e-12));
    }

    #[test]
    fn general_formula_matches_geometry() {
        let (h, z, k) = (90.0f64, 50.0f64, 0.75f64);
        let want = (k * (z.to_radians() / 2.0).tan()).atan() / (k * (h.to_radians() / 2.0).tan()).atan();
        assert!(close(mdm_multiplier(k, h, z), want, 1e-12));
        // Zoomed in: the multiplier grows with k from the focal ratio to the FOV ratio.
        let m0 = mdm_multiplier(0.0, h, z);
        let m56 = mdm_multiplier(0.5625, h, z);
        let m75 = mdm_multiplier(0.75, h, z);
        let m100 = mdm_multiplier(1.0, h, z);
        assert!(m0 < m56 && m56 < m75 && m75 < m100 && m100 < 1.0);
    }

    #[test]
    fn same_fov_gives_one() {
        for k in [0.0, 0.5625, 0.75, 1.0] {
            assert!(close(mdm_multiplier(k, 90.0, 90.0), 1.0, 1e-12));
        }
        for m in &ZOOM_MATCHES {
            assert!(close(zoom_multiplier(m, 80.0, 80.0), 1.0, 1e-12));
        }
        assert_eq!(zoom_multiplier(&ZOOM_MATCHES[4], 103.0, 30.0), 1.0);
        assert_eq!(mdm_multiplier(0.5, 0.0, 30.0), 0.0);
        assert_eq!(mdm_multiplier(0.5, 103.0, 180.0), 0.0);
    }

    #[test]
    fn new_mouse_direction() {
        // Old mouse gives 800 counts, the new one (set to 1600) gives 1600 for the same swipe:
        // set the new mouse to 800, or halve the in-game sensitivity.
        let m = match_mouse(800.0, 1600.0, 1600.0, 50.0).unwrap();
        assert!(close(m.ratio, 2.0, 1e-12));
        assert!(close(m.exact_dpi, 800.0, 1e-9));
        assert!(close(m.rounded_dpi, 800.0, 1e-9));
        assert!(close(m.sens_factor, 0.5, 1e-12));
        assert!(close(m.sens_after_rounding, 1.0, 1e-12));
    }

    #[test]
    fn new_mouse_rounding() {
        // A mouse labelled 800 that really reads 5% faster than the old one.
        let m = match_mouse(1000.0, 1050.0, 800.0, 50.0).unwrap();
        assert!(close(m.exact_dpi, 800.0 / 1.05, 1e-9));
        assert_eq!(m.rounded_dpi, 750.0);
        assert!(close(m.rounded_dpi * m.sens_after_rounding, m.exact_dpi, 1e-9));
        assert!(match_mouse(0.0, 10.0, 800.0, 50.0).is_none());
        assert_eq!(round_dpi(812.0, 0.0), 812.0);
        assert_eq!(round_dpi(10.0, 50.0), 50.0);
    }

    #[test]
    fn swipe_stats() {
        assert_eq!(mean_counts(&[]), 0.0);
        assert!(close(mean_counts(&[100.0, 110.0, 90.0]), 100.0, 1e-12));
        assert!(close(spread(&[100.0, 110.0, 90.0]), 0.2, 1e-12));
        assert_eq!(spread(&[100.0]), 0.0);
        assert!(close(measured_cpi(800.0, 2.54), 800.0, 1e-12));
    }
}
