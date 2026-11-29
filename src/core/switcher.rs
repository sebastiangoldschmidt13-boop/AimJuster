// SPDX-License-Identifier: MIT
//! Game mode: switch the driver profile to the right preset for the game in front.
//!
//! Pure logic lives here (rules, matching, the values each preset puts into the driver, the Raw
//! Accel write); the Windows side (watching the foreground window, global hotkeys) is in
//! `app::live`. Nothing here looks inside a game: the only input is the name of the program whose
//! window is in front, the same thing Discord or OBS read to show "now playing".

use crate::core::curve::SpeedCurve;
use crate::core::profile::{compose, Limits, Profile};
use crate::core::rawaccel::{self, RaFile, K_ACCEL};
use crate::core::store::Preset;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// "When this program is in front, use this preset."
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    /// Program file names, e.g. "cs2.exe" (case doesn't matter, path is ignored).
    pub exes: Vec<String>,
    /// Preset name ("" = don't switch for this program).
    pub preset: String,
    /// What the rule is for (game name), for the UI.
    #[serde(default)]
    pub label: String,
}

/// File name of a path, lowercase ("C:\\Games\\cs2.exe" -> "cs2.exe").
pub fn exe_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).trim().to_ascii_lowercase()
}

pub fn matches(exe: &str, patterns: &[String]) -> bool {
    let e = exe_name(exe);
    !e.is_empty() && patterns.iter().any(|p| exe_name(p) == e)
}

/// The preset that belongs to the program in front: the first rule that matches, else the
/// desktop preset. AimJuster's own window keeps whatever is active (so it never fights the user
/// while they use the app).
pub fn decide<'a>(exe: &str, rules: &'a [Rule], desktop: &'a str) -> Option<&'a str> {
    if exe_name(exe) == "aimjuster.exe" {
        return None;
    }
    for r in rules {
        if !r.preset.is_empty() && matches(exe, &r.exes) {
            return Some(r.preset.as_str());
        }
    }
    if desktop.is_empty() {
        None
    } else {
        Some(desktop)
    }
}

/// What a preset puts into the driver: its correction stacked on the profile it was measured
/// with (exactly what the Apply page writes), clamped to the safe limits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriverValues {
    pub profile: Profile,
    pub curve: Option<SpeedCurve>,
    pub flick: Option<crate::core::flick::FlickCurve>,
    /// Straight lines (degrees, 0 = off).
    pub angle_snap: f64,
}

impl DriverValues {
    pub fn gain(&self) -> crate::core::flick::Gain {
        crate::core::flick::Gain::new(self.curve, self.flick).with_snap(self.angle_snap)
    }
}

pub fn driver_values(p: &Preset) -> DriverValues {
    let base = p.measured_on.unwrap_or(Profile::IDENTITY);
    let g = p.gain();
    DriverValues { profile: compose(&p.profile, &base).0.clamped(&Limits::default()), curve: g.curve, flick: g.flick, angle_snap: p.angle_snap.clamp(0.0, 30.0) }
}

/// Neutral: what "correction off" puts into the driver.
pub const OFF: DriverValues = DriverValues { profile: Profile::IDENTITY, curve: None, flick: None, angle_snap: 0.0 };

/// Write `v` into one Raw Accel profile. `own_accel` is the accel section the user had before
/// game mode started: presets without a distance correction put it back, so switching never
/// destroys the player's own Raw Accel acceleration.
pub fn write_rawaccel(file: &mut RaFile, index: usize, v: &DriverValues, own_accel: Option<&Value>) -> Result<(), String> {
    rawaccel::patch(file, index, &v.profile)?;
    rawaccel::patch_snap(file, index, v.angle_snap)?;
    let g = v.gain();
    match (&g.flick, &g.curve) {
        // A flick curve (with or without the distance correction): any shape, as a lookup table.
        (Some(_), _) => rawaccel::patch_lut(file, index, &g.table(64))?,
        // Only the distance correction: Raw Accel's own power mode, exact.
        (None, Some(c)) => rawaccel::patch_curve(file, index, c)?,
        (None, None) => {
            let restore = match own_accel {
                Some(a) => Some(a.clone()),
                // Nothing saved, but the profile still holds a table AimJuster wrote: back to no
                // acceleration, so turning the flick curve off really turns it off.
                None if rawaccel::accel_mode(file, index) == "lut" => rawaccel::default_settings("1.7.1")["profiles"][0].get(K_ACCEL).cloned(),
                None => None,
            };
            if let Some(a) = restore {
                let prof = file.json["profiles"].get_mut(index).ok_or("That Raw Accel profile doesn't exist.")?;
                prof.as_object_mut().ok_or("The Raw Accel profile isn't an object.")?.insert(K_ACCEL.into(), a);
            }
        }
    }
    Ok(())
}

/// The accel section of one Raw Accel profile (to restore later).
pub fn accel_section(file: &RaFile, index: usize) -> Option<Value> {
    file.json["profiles"].get(index)?.get(K_ACCEL).cloned()
}

/// Next preset in the hotkey cycle after `current`.
pub fn cycle_next<'a>(list: &'a [String], current: &str) -> Option<&'a str> {
    if list.is_empty() {
        return None;
    }
    let i = list.iter().position(|n| n == current).map(|i| (i + 1) % list.len()).unwrap_or(0);
    Some(list[i].as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> Vec<Rule> {
        vec![
            Rule { exes: vec!["cs2.exe".into()], preset: "CS2 tuned".into(), label: "CS2".into() },
            Rule { exes: vec!["VALORANT-Win64-Shipping.exe".into(), "VALORANT.exe".into()], preset: "Valo".into(), label: "VALORANT".into() },
            Rule { exes: vec!["r5apex.exe".into()], preset: String::new(), label: "Apex".into() },
        ]
    }

    #[test]
    fn matches_by_file_name_ignoring_case_and_path() {
        assert!(matches(r"C:\Program Files\Steam\steamapps\common\Counter-Strike Global Offensive\game\bin\win64\CS2.EXE", &["cs2.exe".into()]));
        assert!(!matches("cs2.exe.bak", &["cs2.exe".into()]));
        assert!(!matches("", &["cs2.exe".into()]));
    }

    #[test]
    fn decides_per_game_then_desktop() {
        let r = rules();
        assert_eq!(decide(r"D:\x\cs2.exe", &r, "Desktop"), Some("CS2 tuned"));
        assert_eq!(decide("valorant-win64-shipping.exe", &r, "Desktop"), Some("Valo"));
        // A rule with no preset doesn't switch: the desktop preset stays.
        assert_eq!(decide("r5apex.exe", &r, "Desktop"), Some("Desktop"));
        assert_eq!(decide("chrome.exe", &r, "Desktop"), Some("Desktop"));
        assert_eq!(decide("chrome.exe", &r, ""), None);
        // AimJuster itself never triggers a switch.
        assert_eq!(decide(r"C:\AimJuster\AimJuster.exe", &r, "Desktop"), None);
    }

    #[test]
    fn driver_values_match_the_apply_page() {
        let p = Preset { name: "x".into(), profile: Profile { yx: 0.9, ..Profile::IDENTITY }, notes: String::new(), game_id: String::new(), created: String::new(), source: String::new(), measured_on: Some(Profile { yx: 0.95, ..Profile::IDENTITY }), curve: None, flick: None, angle_snap: 0.0 };
        let v = driver_values(&p);
        assert!((v.profile.yx - 0.855).abs() < 1e-6, "{:?}", v.profile);
    }

    #[test]
    fn rawaccel_switch_restores_the_players_own_accel() {
        let mut f = RaFile { path: "settings.json".into(), json: rawaccel::default_settings("1.7.1") };
        f.json["profiles"][0][K_ACCEL]["mode"] = serde_json::json!("classic");
        let own = accel_section(&f, 0);
        let curve = SpeedCurve { exponent: 0.3, scale: 0.4, floor: 0.75, cap: 1.5 };
        write_rawaccel(&mut f, 0, &DriverValues { profile: Profile { yx: 0.9, ..Profile::IDENTITY }, curve: Some(curve), flick: None, angle_snap: 0.0 }, own.as_ref()).unwrap();
        assert_eq!(rawaccel::accel_mode(&f, 0), "power");
        // A flick curve goes in as a lookup table (with the distance curve multiplied in).
        let flick = crate::core::flick::FlickCurve { slow: 0.85, fast: 1.5, low: 1.0, high: 16.0, points: None };
        write_rawaccel(&mut f, 0, &DriverValues { profile: Profile::IDENTITY, curve: Some(curve), flick: Some(flick), angle_snap: 4.0 }, own.as_ref()).unwrap();
        assert_eq!(rawaccel::accel_mode(&f, 0), "lut");
        let data = f.json["profiles"][0][K_ACCEL]["data"].as_array().unwrap().clone();
        assert_eq!(data.len(), 128);
        assert_eq!(f.json["profiles"][0][K_ACCEL]["Gain / Velocity"], serde_json::json!(false));
        let (x, y) = (data[80].as_f64().unwrap(), data[81].as_f64().unwrap());
        assert!((y - curve.gain(x) * flick.gain(x)).abs() < 1e-3, "point ({x}, {y})");
        assert_eq!(f.json["profiles"][0]["Degrees of angle snapping"], serde_json::json!(4.0));
        write_rawaccel(&mut f, 0, &OFF, own.as_ref()).unwrap();
        assert_eq!(rawaccel::accel_mode(&f, 0), "classic");
        assert_eq!(rawaccel::profiles(&f)[0].current, Profile::IDENTITY);
        // No saved acceleration but AimJuster's table still in: turning the curve off removes it.
        write_rawaccel(&mut f, 0, &DriverValues { profile: Profile::IDENTITY, curve: None, flick: Some(flick), angle_snap: 0.0 }, None).unwrap();
        assert_eq!(rawaccel::accel_mode(&f, 0), "lut");
        write_rawaccel(&mut f, 0, &OFF, None).unwrap();
        assert_eq!(rawaccel::accel_mode(&f, 0), "noaccel");
    }

    #[test]
    fn cycles_through_the_list() {
        let l: Vec<String> = vec!["A".into(), "B".into(), "C".into()];
        assert_eq!(cycle_next(&l, "A"), Some("B"));
        assert_eq!(cycle_next(&l, "C"), Some("A"));
        assert_eq!(cycle_next(&l, "zzz"), Some("A"));
        assert_eq!(cycle_next(&[], "A"), None);
    }
}
