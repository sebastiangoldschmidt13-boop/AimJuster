// SPDX-License-Identifier: MIT
//! Mousepad measuring: from one sweep edge to edge, either the pad's size (trusting the DPI you
//! set) or, when you know the pad's real width, your mouse's true DPI. Then whether your
//! sensitivity fits the pad.
//!
//! The sweep starts with the mouse's left side on the pad's left edge and ends with its right side
//! on the right edge, so the sensor travels the pad width minus the mouse's own width.

/// A typical gaming mouse is about 6-7 cm wide.
pub const DEFAULT_MOUSE_WIDTH_CM: f64 = 6.5;

/// Distance the sensor travelled, in cm, for `counts` at `dpi`.
pub fn travel_cm(counts: f64, dpi: f64) -> f64 {
    if dpi > 0.0 {
        counts.abs() / dpi * 2.54
    } else {
        0.0
    }
}

/// Pad size from a sweep (trusting `dpi`).
pub fn pad_size_cm(counts: f64, dpi: f64, mouse_width_cm: f64) -> f64 {
    travel_cm(counts, dpi) + mouse_width_cm.max(0.0)
}

/// The mouse's real DPI from a sweep across a pad whose real width you know.
pub fn true_dpi(counts: f64, pad_width_cm: f64, mouse_width_cm: f64) -> Option<f64> {
    let travel = pad_width_cm - mouse_width_cm;
    (travel > 1.0 && counts.abs() > 50.0).then(|| counts.abs() / (travel / 2.54))
}

/// Does a sensitivity (cm per 360°) fit a pad?
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadAdvice {
    /// Room the sensor has from edge to edge (cm).
    pub travel_cm: f64,
    /// Hand travel for a 180° turn at this sensitivity (cm).
    pub half_turn_cm: f64,
    /// Lowest sensitivity (highest cm/360) where a 180° turn still fits in one sweep with a
    /// margin (80% of the travel, so you don't start at the edge).
    pub max_cm360: f64,
    pub fits: bool,
}

pub fn advice(pad_width_cm: f64, mouse_width_cm: f64, cm360: f64) -> Option<PadAdvice> {
    let travel = pad_width_cm - mouse_width_cm;
    if !(travel > 1.0 && cm360 > 0.0) {
        return None;
    }
    let usable = travel * 0.8;
    Some(PadAdvice { travel_cm: travel, half_turn_cm: cm360 / 2.0, max_cm360: usable * 2.0, fits: cm360 / 2.0 <= usable })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pad_size_true_dpi_and_fit() {
        // An 800 DPI mouse swept across a 45 cm pad: 38.5 cm of travel = 12 125.98 counts.
        let counts = 38.5 / 2.54 * 800.0;
        assert!((pad_size_cm(counts, 800.0, 6.5) - 45.0).abs() < 1e-6);
        // The same sweep, but the mouse really reports 6% more than its setting.
        let real = counts * 1.06;
        let dpi = true_dpi(real, 45.0, 6.5).unwrap();
        assert!((dpi - 848.0).abs() < 0.5, "{dpi}");
        assert!(true_dpi(10.0, 45.0, 6.5).is_none() && true_dpi(5000.0, 6.0, 6.5).is_none());
        // 40 cm/360 on that pad: a 180° turn needs 20 cm of 30.8 usable: fits; max ~61.6 cm/360.
        let a = advice(45.0, 6.5, 40.0).unwrap();
        assert!(a.fits && (a.half_turn_cm - 20.0).abs() < 1e-9 && (a.max_cm360 - 61.6).abs() < 1e-9);
        // 70 cm/360 on a small 30 cm pad: 35 cm for a 180° turn, only 18.8 usable.
        let b = advice(30.0, 6.5, 70.0).unwrap();
        assert!(!b.fits && b.max_cm360 < 40.0);
        assert!(advice(5.0, 6.5, 40.0).is_none());
    }
}
