// SPDX-License-Identifier: MIT
//! Game controllers (Xbox through XInput, PlayStation DualShock 4 / DualSense from their HID
//! reports): one common state, stick drift and range measurement, deadzone advice. Pure logic;
//! the Windows readers live in `app::pad`.
//!
//! AimJuster reads controllers; it doesn't change what games receive from them (that needs a
//! virtual-controller driver, which anti-cheats often flag), and it adds no aim assist that looks
//! at targets: controller aim assist is a game setting.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadKind {
    Xbox,
    DualShock4,
    DualSense,
}

impl PadKind {
    pub fn name(&self) -> &'static str {
        match self {
            PadKind::Xbox => "Xbox controller (XInput)",
            PadKind::DualShock4 => "PlayStation DualShock 4",
            PadKind::DualSense => "PlayStation DualSense",
        }
    }
    /// Button labels in this controller's own style, in `BUTTONS` order.
    pub fn labels(&self) -> [&'static str; 16] {
        match self {
            PadKind::Xbox => ["A", "B", "X", "Y", "LB", "RB", "View", "Menu", "LS", "RS", "Up", "Down", "Left", "Right", "Xbox", "-"],
            _ => ["Cross", "Circle", "Square", "Triangle", "L1", "R1", if matches!(self, PadKind::DualSense) { "Create" } else { "Share" }, "Options", "L3", "R3", "Up", "Down", "Left", "Right", "PS", "Touchpad"],
        }
    }
}

/// Button bits (same meaning on every controller: bottom face button is SOUTH, and so on).
pub mod btn {
    pub const SOUTH: u32 = 1 << 0;
    pub const EAST: u32 = 1 << 1;
    pub const WEST: u32 = 1 << 2;
    pub const NORTH: u32 = 1 << 3;
    pub const LB: u32 = 1 << 4;
    pub const RB: u32 = 1 << 5;
    pub const BACK: u32 = 1 << 6;
    pub const START: u32 = 1 << 7;
    pub const LS: u32 = 1 << 8;
    pub const RS: u32 = 1 << 9;
    pub const UP: u32 = 1 << 10;
    pub const DOWN: u32 = 1 << 11;
    pub const LEFT: u32 = 1 << 12;
    pub const RIGHT: u32 = 1 << 13;
    pub const GUIDE: u32 = 1 << 14;
    pub const PAD: u32 = 1 << 15;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadState {
    pub kind: PadKind,
    /// Sticks in -1..1, up and right positive.
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
    /// Triggers in 0..1.
    pub lt: f32,
    pub rt: f32,
    pub buttons: u32,
    /// Battery in percent, if the controller reports it.
    pub battery: Option<u8>,
    pub wired: bool,
}

impl PadState {
    pub fn pressed(&self, b: u32) -> bool {
        self.buttons & b != 0
    }
}

fn axis_u8(v: u8) -> f32 {
    ((v as f32 - 127.5) / 127.5).clamp(-1.0, 1.0)
}

/// D-pad hat (0 = up, clockwise, 8 = none) to button bits.
fn hat(h: u8) -> u32 {
    use btn::*;
    match h & 0x0F {
        0 => UP,
        1 => UP | RIGHT,
        2 => RIGHT,
        3 => DOWN | RIGHT,
        4 => DOWN,
        5 => DOWN | LEFT,
        6 => LEFT,
        7 => UP | LEFT,
        _ => 0,
    }
}

/// Face buttons in the high nibble of the hat byte (Square, Cross, Circle, Triangle).
fn face(b: u8) -> u32 {
    use btn::*;
    let mut v = 0;
    if b & 0x10 != 0 {
        v |= WEST;
    }
    if b & 0x20 != 0 {
        v |= SOUTH;
    }
    if b & 0x40 != 0 {
        v |= EAST;
    }
    if b & 0x80 != 0 {
        v |= NORTH;
    }
    v
}

/// Shoulder / menu / stick buttons byte (L1 R1 L2 R2 Share/Create Options L3 R3).
fn shoulders(b: u8) -> u32 {
    use btn::*;
    let mut v = 0;
    for (bit, flag) in [(0, LB), (1, RB), (4, BACK), (5, START), (6, LS), (7, RS)] {
        if b & (1 << bit) != 0 {
            v |= flag;
        }
    }
    v
}

/// DualShock 4 input report: USB report 0x01, or Bluetooth report 0x11 (two bytes further in).
/// Layout as documented by the Linux hid-playstation / hid-sony drivers.
pub fn parse_ds4(r: &[u8]) -> Option<PadState> {
    let o = match r.first()? {
        0x01 => 1,
        0x11 => 3,
        _ => return None,
    };
    if r.len() < o + 31 {
        return None;
    }
    let d = &r[o..];
    let mut buttons = hat(d[4]) | face(d[4]) | shoulders(d[5]);
    if d[6] & 0x01 != 0 {
        buttons |= btn::GUIDE;
    }
    if d[6] & 0x02 != 0 {
        buttons |= btn::PAD;
    }
    let bat = d[29];
    let wired = bat & 0x10 != 0;
    let level = (bat & 0x0F).min(10);
    Some(PadState { kind: PadKind::DualShock4, lx: axis_u8(d[0]), ly: -axis_u8(d[1]), rx: axis_u8(d[2]), ry: -axis_u8(d[3]), lt: d[7] as f32 / 255.0, rt: d[8] as f32 / 255.0, buttons, battery: Some(level * 10), wired })
}

/// DualSense input report: USB report 0x01, or Bluetooth report 0x31 (one byte further in).
pub fn parse_dualsense(r: &[u8]) -> Option<PadState> {
    let o = match r.first()? {
        0x01 => 1,
        0x31 => 2,
        _ => return None,
    };
    if r.len() < o + 53 {
        return None;
    }
    let d = &r[o..];
    let mut buttons = hat(d[7]) | face(d[7]) | shoulders(d[8]);
    if d[9] & 0x01 != 0 {
        buttons |= btn::GUIDE;
    }
    if d[9] & 0x02 != 0 {
        buttons |= btn::PAD;
    }
    let bat = d[52];
    let level = (bat & 0x0F).min(10);
    let wired = (bat >> 4) & 0x0F == 1 || (bat >> 4) & 0x0F == 2;
    Some(PadState { kind: PadKind::DualSense, lx: axis_u8(d[0]), ly: -axis_u8(d[1]), rx: axis_u8(d[2]), ry: -axis_u8(d[3]), lt: d[4] as f32 / 255.0, rt: d[5] as f32 / 255.0, buttons, battery: Some((level * 10 + 5).min(100)), wired })
}

/// Sony product ids AimJuster knows (vendor 0x054C).
pub fn sony_kind(product: u16) -> Option<PadKind> {
    match product {
        0x05C4 | 0x09CC | 0x0BA0 => Some(PadKind::DualShock4),
        0x0CE6 | 0x0DF2 => Some(PadKind::DualSense),
        _ => None,
    }
}

/// XInput's gamepad fields to the common state.
pub fn from_xinput(buttons: u16, lt: u8, rt: u8, lx: i16, ly: i16, rx: i16, ry: i16) -> PadState {
    use btn::*;
    let map = [(0x0001, UP), (0x0002, DOWN), (0x0004, LEFT), (0x0008, RIGHT), (0x0010, START), (0x0020, BACK), (0x0040, LS), (0x0080, RS), (0x0100, LB), (0x0200, RB), (0x0400, GUIDE), (0x1000, SOUTH), (0x2000, EAST), (0x4000, WEST), (0x8000, NORTH)];
    let mut b = 0;
    for (x, f) in map {
        if buttons & x != 0 {
            b |= f;
        }
    }
    let s = |v: i16| (v as f32 / if v < 0 { 32768.0 } else { 32767.0 }).clamp(-1.0, 1.0);
    PadState { kind: PadKind::Xbox, lx: s(lx), ly: s(ly), rx: s(rx), ry: s(ry), lt: lt as f32 / 255.0, rt: rt as f32 / 255.0, buttons: b, battery: None, wired: true }
}

// ---------------------------------------------------------------------------- stick checks

/// Hands off the stick: how far it rests from the centre, and the deadzone that hides it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drift {
    /// Average resting position.
    pub mean: (f32, f32),
    /// Furthest resting point from the centre (0..1).
    pub max: f32,
    /// Deadzone that hides it with a margin (0..1).
    pub deadzone: f32,
}

pub fn drift(samples: &[(f32, f32)]) -> Option<Drift> {
    if samples.len() < 20 {
        return None;
    }
    let n = samples.len() as f32;
    let mean = (samples.iter().map(|s| s.0).sum::<f32>() / n, samples.iter().map(|s| s.1).sum::<f32>() / n);
    let max = samples.iter().map(|s| (s.0 * s.0 + s.1 * s.1).sqrt()).fold(0.0f32, f32::max);
    let deadzone = ((max * 1.25 + 0.015) * 100.0).ceil() / 100.0;
    Some(Drift { mean, max, deadzone: deadzone.clamp(0.02, 0.40) })
}

/// Stick pushed all the way round: how far it reaches in its weakest direction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    /// Reach in the weakest and on average over 36 directions (1.0 = full).
    pub weakest: f32,
    pub average: f32,
    /// Directions covered (of 36).
    pub covered: usize,
}

pub fn range(samples: &[(f32, f32)]) -> Option<Range> {
    let mut best = [0.0f32; 36];
    for &(x, y) in samples {
        let r = (x * x + y * y).sqrt();
        if r < 0.5 {
            continue;
        }
        let a = y.atan2(x).to_degrees().rem_euclid(360.0);
        let i = ((a / 10.0) as usize).min(35);
        best[i] = best[i].max(r.min(1.5));
    }
    let hit: Vec<f32> = best.iter().copied().filter(|&r| r > 0.0).collect();
    if hit.len() < 24 {
        return None;
    }
    Some(Range { weakest: hit.iter().copied().fold(f32::MAX, f32::min).min(1.0), average: (hit.iter().sum::<f32>() / hit.len() as f32).min(1.0), covered: hit.len() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_dualshock4_usb_report() {
        let mut r = vec![0u8; 64];
        r[0] = 0x01;
        r[1] = 255; // LX right
        r[2] = 0; // LY up
        r[3] = 128;
        r[4] = 128;
        r[5] = 0x20 | 2; // Cross + d-pad right
        r[6] = 0x01 | 0x20; // L1 + Options
        r[7] = 0x01; // PS
        r[8] = 255; // L2 full
        r[9] = 0;
        r[30] = 0x10 | 8; // cable, level 8
        let s = parse_ds4(&r).unwrap();
        assert!(s.lx > 0.99 && s.ly > 0.99 && s.rx.abs() < 0.01);
        assert!(s.pressed(btn::SOUTH) && s.pressed(btn::RIGHT) && s.pressed(btn::LB) && s.pressed(btn::START) && s.pressed(btn::GUIDE));
        assert!(!s.pressed(btn::EAST) && !s.pressed(btn::UP));
        assert!((s.lt - 1.0).abs() < 1e-6 && s.rt == 0.0);
        assert_eq!((s.battery, s.wired), (Some(80), true));
        // Bluetooth report 0x11: same data two bytes further in.
        let mut bt = vec![0u8; 80];
        bt[0] = 0x11;
        bt[3..3 + 63].copy_from_slice(&r[1..64]);
        assert_eq!(parse_ds4(&bt).unwrap().buttons, s.buttons);
    }

    #[test]
    fn reads_a_dualsense_usb_report() {
        let mut r = vec![0u8; 64];
        r[0] = 0x01;
        r[1] = 128;
        r[2] = 128;
        r[3] = 0; // RX left
        r[4] = 255; // RY down
        r[5] = 0;
        r[6] = 200; // R2
        r[8] = 0x80 | 8; // Triangle, d-pad none
        r[9] = 0x02 | 0x80; // R1 + R3
        r[10] = 0x02; // touchpad click
        r[53] = 0x20 | 5;
        let s = parse_dualsense(&r).unwrap();
        assert!(s.rx < -0.99 && s.ry < -0.99 && s.lx.abs() < 0.01);
        assert!(s.pressed(btn::NORTH) && s.pressed(btn::RB) && s.pressed(btn::RS) && s.pressed(btn::PAD));
        assert!(!s.pressed(btn::UP) && !s.pressed(btn::SOUTH));
        assert!((s.rt - 200.0 / 255.0).abs() < 1e-6);
        assert_eq!(s.battery, Some(55));
        assert!(parse_dualsense(&[0x05, 1, 2]).is_none());
    }

    #[test]
    fn reads_xinput() {
        let s = from_xinput(0x1000 | 0x0100 | 0x0001, 0, 255, 32767, -32768, 0, 0);
        assert!(s.pressed(btn::SOUTH) && s.pressed(btn::LB) && s.pressed(btn::UP));
        assert!((s.lx - 1.0).abs() < 1e-6 && (s.ly + 1.0).abs() < 1e-6 && s.rt == 1.0);
        assert_eq!(sony_kind(0x0CE6), Some(PadKind::DualSense));
        assert_eq!(sony_kind(0x1234), None);
    }

    #[test]
    fn drift_and_range() {
        // A stick resting a little up-right, wobbling.
        let rest: Vec<(f32, f32)> = (0..100).map(|i| (0.05 + (i % 3) as f32 * 0.004, 0.03 - (i % 2) as f32 * 0.003)).collect();
        let d = drift(&rest).unwrap();
        assert!(d.max > 0.05 && d.max < 0.07);
        assert!(d.deadzone >= 0.08 && d.deadzone <= 0.10, "{}", d.deadzone);
        assert!(drift(&rest[..5]).is_none());
        // Pushed all the way round, a bit short to the lower left.
        let round: Vec<(f32, f32)> = (0..720)
            .map(|i| {
                let a = (i as f32 * 0.5).to_radians();
                let r = if a.to_degrees() > 200.0 && a.to_degrees() < 250.0 { 0.88 } else { 1.0 };
                (r * a.cos(), r * a.sin())
            })
            .collect();
        let g = range(&round).unwrap();
        assert_eq!(g.covered, 36);
        assert!((g.weakest - 0.88).abs() < 0.01 && g.average > 0.97);
        assert!(range(&round[..100]).is_none());
    }
}
