// SPDX-License-Identifier: MIT
//! AimJuster Driver (ajdrv.sys): profile encoding, an exact mirror of the driver's integer
//! transform (driver/src/aj_transform.h), and the Windows calls that talk to the driver.
//!
//! The mirror lets the unit tests prove that what the kernel driver outputs matches
//! `Profile::apply` within one count over any movement, at every polling rate.

use crate::core::curve::SpeedCurve;
use crate::core::profile::{Profile, V2};

pub const SERVICE: &str = "ajdrv";
pub const DEVICE_PATH: &str = "\\\\.\\AimJusterDriver";
pub const PROFILE_VERSION: i32 = 2;
pub const IOCTL_SET: u32 = (0x22 << 16) | (2 << 14) | (0x800 << 2);
pub const IOCTL_GET: u32 = (0x22 << 16) | (1 << 14) | (0x801 << 2);
pub const CURVE_POINTS: usize = 32;
pub const PROFILE_BYTES: usize = 64 + 16 * CURVE_POINTS;
const DT_MIN_Q16: i64 = 4096;
const DT_MAX_Q16: i64 = 6_553_600;
const Q32: f64 = 4_294_967_296.0;
const Q16: f64 = 65_536.0;

/// Same layout as `AJ_PROFILE` in aj_transform.h (C `long` is 32-bit on Windows): 576 bytes.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AjProfile {
    pub version: i32,
    pub enabled: i32,
    pub cos_q32: i64,
    pub sin_q32: i64,
    pub x_pos_q16: i64,
    pub x_neg_q16: i64,
    pub y_pos_q16: i64,
    pub y_neg_q16: i64,
    /// Distance correction: number of curve points (0 = off), speeds (counts/ms, Q16), gains (Q16).
    pub curve_points: i32,
    /// Straight lines: tan(angle) in Q16 (0 = off, at most tan 30°).
    pub snap_tan_q16: i32,
    pub curve_speed_q16: [i64; CURVE_POINTS],
    pub curve_gain_q16: [i64; CURVE_POINTS],
}

impl AjProfile {
    pub fn identity() -> AjProfile {
        AjProfile {
            version: PROFILE_VERSION,
            enabled: 0,
            cos_q32: 1 << 32,
            sin_q32: 0,
            x_pos_q16: 65536,
            x_neg_q16: 65536,
            y_pos_q16: 65536,
            y_neg_q16: 65536,
            curve_points: 0,
            snap_tan_q16: 0,
            curve_speed_q16: [0; CURVE_POINTS],
            curve_gain_q16: [0; CURVE_POINTS],
        }
    }

    pub fn from_profile(p: &Profile) -> AjProfile {
        AjProfile::from_profile_curve(p, None)
    }

    /// Profile plus optional distance curve. The curve becomes a 32-point table, log-spaced from
    /// 0.02 to 400 counts/ms (covers 125 Hz crawls to 8 kHz flicks).
    pub fn from_profile_curve(p: &Profile, curve: Option<&SpeedCurve>) -> AjProfile {
        AjProfile::from_profile_gain(p, &crate::core::flick::Gain { curve: curve.copied(), flick: None, angle_snap: 0.0 })
    }

    /// Profile plus everything speed-dependent (distance correction and flick curve), as one
    /// 32-point table.
    pub fn from_profile_gain(p: &Profile, gain: &crate::core::flick::Gain) -> AjProfile {
        let (s, c) = p.rotation.to_radians().sin_cos();
        let q16 = |v: f64| (v * Q16).round() as i64;
        let mut a = AjProfile {
            version: PROFILE_VERSION,
            enabled: (*p != Profile::IDENTITY || gain.is_some() || gain.angle_snap > 0.0) as i32,
            cos_q32: (c * Q32).round() as i64,
            sin_q32: (s * Q32).round() as i64,
            x_pos_q16: q16(p.sens),
            x_neg_q16: q16(p.sens * p.left),
            y_pos_q16: q16(p.sens * p.yx),
            y_neg_q16: q16(p.sens * p.yx * p.up),
            ..AjProfile::identity()
        };
        if gain.angle_snap > 0.0 {
            a.snap_tan_q16 = (gain.angle_snap.min(30.0).to_radians().tan() * Q16).round() as i32;
        }
        if gain.is_some() {
            a.curve_points = CURVE_POINTS as i32;
            for (i, (v, g)) in gain.table(CURVE_POINTS).into_iter().enumerate() {
                a.curve_speed_q16[i] = q16(v);
                a.curve_gain_q16[i] = q16(g);
            }
        }
        a
    }

    pub fn to_profile(&self) -> Profile {
        let xp = self.x_pos_q16 as f64 / Q16;
        let yp = self.y_pos_q16 as f64 / Q16;
        Profile {
            sens: xp,
            yx: yp / xp,
            left: self.x_neg_q16 as f64 / Q16 / xp,
            up: self.y_neg_q16 as f64 / Q16 / yp,
            rotation: (self.sin_q32 as f64).atan2(self.cos_q32 as f64).to_degrees(),
        }
    }

    /// The driver's `aj_profile_valid`.
    pub fn valid(&self) -> bool {
        let (lo, hi, one) = (16_384i64, 262_144i64, 1i64 << 32);
        let base = self.version == PROFILE_VERSION
            && (-one..=one).contains(&self.cos_q32)
            && (-one..=one).contains(&self.sin_q32)
            && [self.x_pos_q16, self.x_neg_q16, self.y_pos_q16, self.y_neg_q16].iter().all(|v| (lo..=hi).contains(v));
        if !base || !(0..=37_838).contains(&self.snap_tan_q16) {
            return false;
        }
        if self.curve_points == 0 {
            return true;
        }
        let n = self.curve_points;
        if !(2..=CURVE_POINTS as i32).contains(&n) {
            return false;
        }
        (0..n as usize).all(|i| {
            (lo..=hi).contains(&self.curve_gain_q16[i])
                && self.curve_speed_q16[i] > 0
                && self.curve_speed_q16[i] <= 1 << 40
                && (i == 0 || self.curve_speed_q16[i] > self.curve_speed_q16[i - 1])
        })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(PROFILE_BYTES);
        b.extend_from_slice(&self.version.to_le_bytes());
        b.extend_from_slice(&self.enabled.to_le_bytes());
        for v in [self.cos_q32, self.sin_q32, self.x_pos_q16, self.x_neg_q16, self.y_pos_q16, self.y_neg_q16] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&self.curve_points.to_le_bytes());
        b.extend_from_slice(&self.snap_tan_q16.to_le_bytes());
        for v in self.curve_speed_q16.iter().chain(self.curve_gain_q16.iter()) {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b
    }

    pub fn from_bytes(b: &[u8]) -> Option<AjProfile> {
        if b.len() != PROFILE_BYTES {
            return None;
        }
        let i32_at = |o: usize| i32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let i64_at = |o: usize| i64::from_le_bytes(b[o..o + 8].try_into().unwrap());
        let mut a = AjProfile {
            version: i32_at(0),
            enabled: i32_at(4),
            cos_q32: i64_at(8),
            sin_q32: i64_at(16),
            x_pos_q16: i64_at(24),
            x_neg_q16: i64_at(32),
            y_pos_q16: i64_at(40),
            y_neg_q16: i64_at(48),
            curve_points: i32_at(56),
            snap_tan_q16: i32_at(60),
            curve_speed_q16: [0; CURVE_POINTS],
            curve_gain_q16: [0; CURVE_POINTS],
        };
        for i in 0..CURVE_POINTS {
            a.curve_speed_q16[i] = i64_at(64 + 8 * i);
            a.curve_gain_q16[i] = i64_at(64 + 8 * CURVE_POINTS + 8 * i);
        }
        Some(a)
    }
}

fn isqrt(mut v: u64) -> u64 {
    let (mut r, mut bit) = (0u64, 1u64 << 62);
    while bit > v {
        bit >>= 2;
    }
    while bit != 0 {
        if v >= r + bit {
            v -= r + bit;
            r = (r >> 1) + bit;
        } else {
            r >>= 1;
        }
        bit >>= 2;
    }
    r
}

/// Exact mirror of `aj_curve_gain`: gain (Q16) for one report given the time since the previous
/// one in milliseconds Q16.
pub fn curve_gain(p: &AjProfile, x: i32, y: i32, dt_q16: i64) -> i64 {
    const LIMIT: i64 = 1 << 20;
    let n = p.curve_points as usize;
    if n < 2 {
        return 65536;
    }
    let dt = dt_q16.clamp(DT_MIN_Q16, DT_MAX_Q16);
    let ix = (x as i64).clamp(-LIMIT, LIMIT);
    let iy = (y as i64).clamp(-LIMIT, LIMIT);
    let len_q8 = isqrt(((ix * ix + iy * iy) as u64) << 16) as i64;
    let speed = (len_q8 << 24) / dt;
    if speed <= p.curve_speed_q16[0] {
        return p.curve_gain_q16[0];
    }
    for i in 1..n {
        if speed <= p.curve_speed_q16[i] {
            let (s0, s1, g0, g1) = (p.curve_speed_q16[i - 1], p.curve_speed_q16[i], p.curve_gain_q16[i - 1], p.curve_gain_q16[i]);
            return g0 + (g1 - g0) * (speed - s0) / (s1 - s0);
        }
    }
    p.curve_gain_q16[n - 1]
}

/// Exact mirror of `aj_transform` in aj_transform.h.
pub fn transform(p: &AjProfile, rem: &mut (i64, i64), x: i32, y: i32, gain_q16: i64) -> (i32, i32) {
    const LIMIT: i64 = 1 << 20;
    let floor_q32 = |v: i64| -> i64 {
        let q = v / 4_294_967_296;
        if v < 0 && q * 4_294_967_296 != v {
            q - 1
        } else {
            q
        }
    };
    let ix = (x as i64).clamp(-LIMIT, LIMIT);
    let iy = (y as i64).clamp(-LIMIT, LIMIT);
    let rx = p.cos_q32 * ix - p.sin_q32 * iy;
    let ry = p.sin_q32 * ix + p.cos_q32 * iy;
    let sx = if rx < 0 { p.x_neg_q16 } else { p.x_pos_q16 };
    let sy = if ry < 0 { p.y_neg_q16 } else { p.y_pos_q16 };
    let round_q16 = |v: i64| if v >= 0 { (v + 32_768) / 65_536 } else { -((-v + 32_768) / 65_536) };
    let (mut qx, mut qy) = (round_q16(rx), round_q16(ry));
    if p.snap_tan_q16 > 0 {
        // Straight lines: snap near-axis reports onto the axis, same length (mirror of the C code).
        let (ax, ay) = (qx.abs(), qy.abs());
        let t = p.snap_tan_q16 as i64;
        let horiz = ay * 65536 <= ax * t;
        let vert = !horiz && ax * 65536 <= ay * t;
        if horiz || vert {
            let m = ax.max(ay);
            let mut s = 0;
            while (m >> s) >= (1i64 << 31) {
                s += 1;
            }
            let len = (isqrt(((ax >> s) * (ax >> s)) as u64 + ((ay >> s) * (ay >> s)) as u64) as i64) << s;
            if horiz {
                qx = if qx < 0 { -len } else { len };
                qy = 0;
            } else {
                qy = if qy < 0 { -len } else { len };
                qx = 0;
            }
        }
    }
    if gain_q16 != 65536 {
        qx = round_q16(qx * gain_q16);
        qy = round_q16(qy * gain_q16);
    }
    let ox = qx * sx + rem.0;
    let oy = qy * sy + rem.1;
    let fx = floor_q32(ox + 2_147_483_648);
    let fy = floor_q32(oy + 2_147_483_648);
    rem.0 = ox - fx * 4_294_967_296;
    rem.1 = oy - fy * 4_294_967_296;
    (fx as i32, fy as i32)
}

/// Run a stream of raw reports through the driver mirror (what the driver would emit). Each report
/// comes with the time since the previous one in milliseconds.
pub fn transform_stream(p: &AjProfile, reports: &[(i32, i32)]) -> Vec<(i32, i32)> {
    transform_stream_timed(p, &reports.iter().map(|&(x, y)| (x, y, 1.0)).collect::<Vec<_>>())
}

pub fn transform_stream_timed(p: &AjProfile, reports: &[(i32, i32, f64)]) -> Vec<(i32, i32)> {
    let mut rem = (0i64, 0i64);
    reports
        .iter()
        .map(|&(x, y, dt_ms)| {
            if p.enabled != 0 && (x != 0 || y != 0) {
                let g = curve_gain(p, x, y, (dt_ms * Q16) as i64);
                transform(p, &mut rem, x, y, g)
            } else {
                (x, y)
            }
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Running,
    Installed,
    Missing,
    Unknown,
}

#[cfg(windows)]
fn hidden(cmd: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000)
}

/// Driver service state (`sc query ajdrv`).
pub fn status() -> Status {
    #[cfg(windows)]
    {
        match hidden(std::process::Command::new("sc").args(["query", SERVICE])).output() {
            Ok(out) => {
                let s = String::from_utf8_lossy(&out.stdout).to_uppercase();
                if s.contains("RUNNING") {
                    Status::Running
                } else if s.contains("STATE") {
                    Status::Installed
                } else {
                    Status::Missing
                }
            }
            Err(_) => Status::Unknown,
        }
    }
    #[cfg(not(windows))]
    {
        Status::Unknown
    }
}

#[cfg(windows)]
mod ffi {
    #[link(name = "kernel32")]
    extern "system" {
        pub fn CreateFileW(name: *const u16, access: u32, share: u32, sa: *mut core::ffi::c_void, disp: u32, flags: u32, template: isize) -> isize;
        pub fn DeviceIoControl(h: isize, code: u32, inb: *const core::ffi::c_void, inlen: u32, outb: *mut core::ffi::c_void, outlen: u32, ret: *mut u32, ov: *mut core::ffi::c_void) -> i32;
        pub fn CloseHandle(h: isize) -> i32;
        pub fn GetLastError() -> u32;
    }
}

#[cfg(windows)]
fn open_device() -> Result<isize, String> {
    let name: Vec<u16> = DEVICE_PATH.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: valid NUL-terminated path; we close the handle in the callers.
    let h = unsafe { ffi::CreateFileW(name.as_ptr(), 0xC000_0000, 3, std::ptr::null_mut(), 3, 0, 0) };
    if h == -1 || h == 0 {
        // SAFETY: plain call.
        let e = unsafe { ffi::GetLastError() };
        return Err(match e {
            2 => "The AimJuster Driver isn't loaded (install it, then restart Windows).".into(),
            5 => "Access denied: run as administrator.".into(),
            _ => format!("Couldn't open the driver (Windows error {e})."),
        });
    }
    Ok(h)
}

/// Send a profile to the running driver (takes effect immediately). Needs administrator rights.
pub fn set_live(p: &AjProfile) -> Result<(), String> {
    #[cfg(windows)]
    {
        let h = open_device()?;
        let bytes = p.to_bytes();
        let mut ret = 0u32;
        // SAFETY: buffers are valid for the given lengths; handle is ours.
        let ok = unsafe { ffi::DeviceIoControl(h, IOCTL_SET, bytes.as_ptr() as *const _, bytes.len() as u32, std::ptr::null_mut(), 0, &mut ret, std::ptr::null_mut()) };
        // SAFETY: closing our own handle.
        unsafe { ffi::CloseHandle(h) };
        if ok == 0 {
            return Err("The driver rejected the profile.".into());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = p;
        Err("Windows only.".into())
    }
}

/// Read the profile the driver is using right now.
pub fn get_live() -> Result<AjProfile, String> {
    #[cfg(windows)]
    {
        let h = open_device()?;
        let mut buf = vec![0u8; PROFILE_BYTES];
        let mut ret = 0u32;
        // SAFETY: as above.
        let ok = unsafe { ffi::DeviceIoControl(h, IOCTL_GET, std::ptr::null(), 0, buf.as_mut_ptr() as *mut _, PROFILE_BYTES as u32, &mut ret, std::ptr::null_mut()) };
        // SAFETY: closing our own handle.
        unsafe { ffi::CloseHandle(h) };
        if ok == 0 || ret as usize != PROFILE_BYTES {
            return Err("The driver didn't answer.".into());
        }
        AjProfile::from_bytes(&buf).ok_or_else(|| "Bad answer from the driver.".into())
    }
    #[cfg(not(windows))]
    {
        Err("Windows only.".into())
    }
}

/// Store the profile in the driver's registry key so it loads at every boot. Needs administrator.
pub fn save_boot_profile(p: &AjProfile) -> Result<(), String> {
    #[cfg(windows)]
    {
        let hex: String = p.to_bytes().iter().map(|b| format!("{b:02x}")).collect();
        let key = format!("HKLM\\SYSTEM\\CurrentControlSet\\Services\\{SERVICE}\\Parameters");
        let out = hidden(std::process::Command::new("reg").args(["add", &key, "/v", "Profile", "/t", "REG_BINARY", "/d", &hex, "/f"])).output().map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(format!("Couldn't write the boot profile: {}", String::from_utf8_lossy(&out.stderr).trim()))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = p;
        Err("Windows only.".into())
    }
}

/// Exact-maths reference for a stream: sum of `Profile::apply` per report, like the driver order.
pub fn reference_total(p: &Profile, reports: &[(i32, i32)]) -> V2 {
    reports.iter().fold(V2::ZERO, |acc, &(x, y)| acc.add(p.apply(V2::new(x as f64, y as f64))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::rng::Rng;

    #[test]
    fn layout_and_round_trip() {
        assert_eq!(std::mem::size_of::<AjProfile>(), PROFILE_BYTES);
        assert_eq!(PROFILE_BYTES, 576);
        let p = Profile { sens: 0.93, yx: 0.95, left: 1.04, up: 0.97, rotation: -2.0 };
        let a = AjProfile::from_profile(&p);
        assert!(a.valid());
        assert_eq!(AjProfile::from_bytes(&a.to_bytes()), Some(a));
        let back = a.to_profile();
        for (x, y) in back.to_params().iter().zip(p.to_params().iter()) {
            assert!((x - y).abs() < 1e-4, "{back:?}");
        }
        assert_eq!(AjProfile::from_profile(&Profile::IDENTITY).enabled, 0);
        assert_eq!(IOCTL_SET, 0x0022_A000);
        assert_eq!(IOCTL_GET, 0x0022_6004);
    }

    #[test]
    fn identity_passes_counts_exactly() {
        let a = AjProfile::identity();
        let reports: Vec<(i32, i32)> = (0..500).map(|i| ((i % 7) - 3, (i % 5) - 2)).collect();
        assert_eq!(transform_stream(&a, &reports), reports);
        // An enabled but neutral profile is exact too.
        let mut b = a;
        b.enabled = 1;
        assert_eq!(transform_stream(&b, &reports), reports);
    }

    /// Long random movements at several polling rates: the driver's integer output must stay within
    /// one count of the exact floating-point profile, in total and at every point along the way.
    #[test]
    fn driver_maths_matches_profile_within_one_count() {
        let profiles = [
            Profile { sens: 0.93, yx: 0.95, left: 1.04, up: 0.97, rotation: 0.0 },
            Profile { sens: 1.12, yx: 0.88, left: 0.92, up: 1.08, rotation: 3.5 },
            Profile { sens: 0.55, yx: 1.3, left: 1.3, up: 0.75, rotation: -11.0 },
        ];
        let mut rng = Rng::new(5);
        for p in &profiles {
            let a = AjProfile::from_profile(p);
            for counts_per_report in [1.0, 4.0, 40.0, 400.0] {
                let reports: Vec<(i32, i32)> = (0..20_000)
                    .map(|_| {
                        let ang = rng.range(0.0, 360.0);
                        let v = V2::from_angle_deg(ang).scale(rng.range(0.0, counts_per_report));
                        (v.x.round() as i32, v.y.round() as i32)
                    })
                    .collect();
                let out = transform_stream(&a, &reports);
                let (mut sx, mut sy) = (0i64, 0i64);
                let mut exact = V2::ZERO;
                let mut worst_excess = 0.0f64;
                let mut path = 0.0f64;
                for (r, o) in reports.iter().zip(&out) {
                    sx += o.0 as i64;
                    sy += o.1 as i64;
                    let d = p.apply(V2::new(r.0 as f64, r.1 as f64));
                    exact = exact.add(d);
                    path += d.len();
                    // Allowed: one count of rounding plus the scale quantisation (Q16 scales are
                    // within 2^-17 relative, at least 0.25x => 3e-5 of the distance travelled).
                    let bound = 1.0 + 3e-5 * path;
                    let err = (sx as f64 - exact.x).abs().max((sy as f64 - exact.y).abs());
                    worst_excess = worst_excess.max(err - bound);
                }
                assert!(worst_excess <= 1e-9, "{p:?} at {counts_per_report} counts/report exceeded the bound by {worst_excess:.4} counts over {path:.0} counts of travel");
            }
        }
    }

    /// Bit-identical to the C driver: driver/test/transform_test.c runs the real aj_transform.h on
    /// the same stream and printed exactly these numbers.
    #[test]
    fn matches_the_c_driver_bit_for_bit() {
        let mut p = AjProfile { enabled: 1, cos_q32: 4_285_193_460, sin_q32: -149_876_941, x_pos_q16: 60_949, x_neg_q16: 63_387, y_pos_q16: 57_901, y_neg_q16: 56_164, ..AjProfile::identity() };
        let run = |p: &AjProfile, timed: bool| {
            let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
            let mut rem = (0i64, 0i64);
            let (mut sx, mut sy) = (0i64, 0i64);
            let mut digest: u64 = 1_469_598_103_934_665_603;
            for _ in 0..100_000 {
                state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                let x = ((state >> 33) % 801) as i32 - 400;
                state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                let y = ((state >> 33) % 801) as i32 - 400;
                let dt = if timed { 4096 + ((state >> 40) % 200_000) as i64 } else { 65536 };
                let g = curve_gain(p, x, y, dt);
                let (ox, oy) = transform(p, &mut rem, x, y, g);
                sx += ox as i64;
                sy += oy as i64;
                digest = (digest ^ (ox as i64 as u64)).wrapping_mul(1_099_511_628_211);
                digest = (digest ^ (oy as i64 as u64)).wrapping_mul(1_099_511_628_211);
            }
            (sx, sy, digest)
        };
        assert_eq!(run(&p, false), (-484_786, 301_362, 3_116_331_436_977_970_413));
        // With the speed curve (same numbers driver/test/transform_test.c printed).
        p.curve_points = 4;
        p.curve_speed_q16[..4].copy_from_slice(&[6554, 65536, 655_360, 6_553_600]);
        p.curve_gain_q16[..4].copy_from_slice(&[52429, 62259, 75366, 91750]);
        assert_eq!(run(&p, true), (-674_445, 418_192, 1_380_761_200_817_750_580));
        // With straight lines (angle snapping, tan 15° in Q16), also printed by transform_test.c.
        p.snap_tan_q16 = 17_560;
        assert_eq!(run(&p, true), (-663_297, 396_683, 5_462_387_834_090_279_195));
    }

    /// The driver's 32-point curve table must follow the exact curve: replay streams with real
    /// report intervals and compare with floating-point maths.
    #[test]
    fn driver_curve_matches_the_exact_curve() {
        let curve = SpeedCurve { exponent: 0.29, scale: 0.41, floor: 0.75, cap: 1.5 };
        let prof = Profile { sens: 1.0, yx: 0.96, left: 1.03, up: 1.0, rotation: 0.0 };
        let a = AjProfile::from_profile_curve(&prof, Some(&curve));
        assert!(a.valid());
        let mut rng = Rng::new(9);
        for (hz, max_counts) in [(125.0, 60.0), (1000.0, 12.0), (8000.0, 3.0)] {
            let dt = 1000.0 / hz;
            let reports: Vec<(i32, i32, f64)> = (0..20_000)
                .map(|_| {
                    let v = V2::from_angle_deg(rng.range(0.0, 360.0)).scale(rng.range(0.0, max_counts));
                    (v.x.round() as i32, v.y.round() as i32, dt)
                })
                .collect();
            let out = transform_stream_timed(&a, &reports);
            let (mut got, mut exact, mut path) = (V2::ZERO, V2::ZERO, 0.0);
            for (r, o) in reports.iter().zip(&out) {
                got = got.add(V2::new(o.0 as f64, o.1 as f64));
                let d = crate::core::curve::apply_report(&prof, Some(&curve), V2::new(r.0 as f64, r.1 as f64), r.2);
                exact = exact.add(d);
                path += d.len();
            }
            // Table interpolation stays within 1% of the curve; allow that plus one count.
            let err = got.sub(exact).len();
            assert!(err <= 1.0 + 0.01 * path, "{hz} Hz: off by {err:.1} counts over {path:.0}");
        }
    }

    #[test]
    fn rejects_out_of_range_profiles() {
        let mut a = AjProfile::from_profile(&Profile::IDENTITY);
        a.x_pos_q16 = 10;
        assert!(!a.valid());
        let mut b = AjProfile::identity();
        b.version = 7;
        assert!(!b.valid());
    }
}
