// SPDX-License-Identifier: MIT
//! Raw Accel export: patch a real `settings.json` and optionally activate it with `writer.exe`.
//!
//! Raw Accel (MIT, github.com/RawAccelOfficial/rawaccel) is a signed mouse filter driver. Once settings are
//! written to the driver, no program has to keep running: the driver applies them to every game.
//! Its settings format requires every profile field, so AimJuster never builds one from memory
//! when a real file exists. It changes only the five directional fields of one profile, keeps
//! everything else byte-for-byte in order, and backs the old file up first.

use crate::core::profile::{compose, Profile};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const K_OUTPUT_DPI: &str = "Output DPI";
pub const K_YX: &str = "Y/X output DPI ratio (vertical sens multiplier)";
pub const K_LR: &str = "L/R output DPI ratio (left sens multiplier)";
pub const K_UD: &str = "U/D output DPI ratio (up sens multiplier)";
pub const K_ROT: &str = "Degrees of rotation";
/// Raw Accel's DPI that means "1 count in, 1 count out".
pub const NORMALIZED_DPI: f64 = 1000.0;

#[derive(Debug, Clone, PartialEq)]
pub struct RaFile {
    pub path: PathBuf,
    pub json: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RaProfileInfo {
    pub index: usize,
    pub name: String,
    pub current: Profile,
}

pub fn load(path: &Path) -> Result<RaFile, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("Can't read {}: {e}", path.display()))?;
    let json: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{} is not valid JSON: {e}", path.display()))?;
    if !json.get("profiles").map(|p| p.is_array()).unwrap_or(false) {
        return Err(format!("{} doesn't look like a Raw Accel settings file (no \"profiles\" list).", path.display()));
    }
    Ok(RaFile { path: path.to_path_buf(), json })
}

fn num(v: &Value, key: &str, default: f64) -> f64 {
    v.get(key).and_then(|x| x.as_f64()).unwrap_or(default)
}

/// The profiles in the file and their current directional values.
/// The DPI set in Raw Accel's default device config (0 = not set). When set, Raw Accel scales both
/// speed and output by 1000 / DPI, so "Output DPI" and curve scale must account for it.
pub fn device_dpi(file: &RaFile) -> f64 {
    file.json["defaultDeviceConfig"].get("DPI (normalizes input speed unit: counts/ms -> in/s)").and_then(|v| v.as_f64()).unwrap_or(0.0)
}

/// "Output DPI" that gives a multiplier of 1.0 with this file's device DPI setting.
pub fn unit_output_dpi(file: &RaFile) -> f64 {
    let d = device_dpi(file);
    if d > 0.0 {
        d
    } else {
        NORMALIZED_DPI
    }
}

pub fn profiles(file: &RaFile) -> Vec<RaProfileInfo> {
    let unit = unit_output_dpi(file);
    file.json["profiles"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .enumerate()
                .map(|(i, p)| RaProfileInfo {
                    index: i,
                    name: p.get("name").and_then(|n| n.as_str()).unwrap_or("default").to_string(),
                    current: Profile {
                        sens: num(p, K_OUTPUT_DPI, unit) / unit,
                        yx: num(p, K_YX, 1.0),
                        left: num(p, K_LR, 1.0),
                        up: num(p, K_UD, 1.0),
                        rotation: num(p, K_ROT, 0.0),
                    },
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn version(file: &RaFile) -> String {
    file.json.get("version").and_then(|v| v.as_str()).unwrap_or("unknown").to_string()
}

/// How the new correction meets what Raw Accel already does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Merge {
    /// The calibration was measured with this Raw Accel profile active: stack the correction on it.
    Combine,
    /// Ignore the file's directional values and write the correction as measured.
    Replace,
}

/// The values that will be written, plus the worst direction error of the combination.
pub fn planned(current: &Profile, correction: &Profile, merge: Merge) -> (Profile, f64) {
    match merge {
        Merge::Replace => (*correction, 0.0),
        Merge::Combine => compose(correction, current),
    }
}

fn round(v: f64, digits: i32) -> f64 {
    let k = 10f64.powi(digits);
    (v * k).round() / k
}

/// Write the values into profile `index`, leaving every other field untouched.
pub fn patch(file: &mut RaFile, index: usize, p: &Profile) -> Result<(), String> {
    if !p.is_finite() {
        return Err("The profile has invalid numbers; nothing was written.".into());
    }
    let unit = unit_output_dpi(file);
    let prof = file.json["profiles"].get_mut(index).ok_or("That Raw Accel profile doesn't exist.")?;
    let obj = prof.as_object_mut().ok_or("The Raw Accel profile isn't an object.")?;
    obj.insert(K_OUTPUT_DPI.into(), json!(round(p.sens * unit, 3)));
    obj.insert(K_YX.into(), json!(round(p.yx, 5)));
    obj.insert(K_LR.into(), json!(round(p.left, 5)));
    obj.insert(K_UD.into(), json!(round(p.up, 5)));
    obj.insert(K_ROT.into(), json!(round(p.rotation, 3)));
    Ok(())
}

pub const K_ACCEL: &str = "Whole or horizontal accel parameters";

/// Write AimJuster's distance-correction curve as Raw Accel "power" acceleration in velocity
/// (legacy) mode with an output floor and cap. Only touches the accel fields of one profile.
pub fn patch_curve(file: &mut RaFile, index: usize, c: &crate::core::curve::SpeedCurve) -> Result<(), String> {
    if !c.valid() {
        return Err("The distance correction has invalid numbers; nothing was written.".into());
    }
    let d = device_dpi(file);
    // Raw Accel's speed is counts/ms x (1000 / DPI) when a DPI is set.
    let scale = if d > 0.0 { c.scale * d / 1000.0 } else { c.scale };
    let prof = file.json["profiles"].get_mut(index).ok_or("That Raw Accel profile doesn't exist.")?;
    let accel = prof.get_mut(K_ACCEL).and_then(|a| a.as_object_mut()).ok_or("The Raw Accel profile has no accel section.")?;
    accel.insert("mode".into(), json!("power"));
    accel.insert("Gain / Velocity".into(), json!(false));
    accel.insert("scale".into(), json!(round(scale, 6)));
    accel.insert("exponentPower".into(), json!(round(c.exponent, 5)));
    accel.insert("outputOffset".into(), json!(round(c.floor, 4)));
    accel.insert("Cap / Jump".into(), json!({ "x": 0.0, "y": round(c.cap, 4) }));
    accel.insert("Cap mode".into(), json!("output"));
    if let Some(sp) = prof.get_mut("Input speed calculation parameters").and_then(|s| s.as_object_mut()) {
        sp.insert("Whole/combined accel (set false for 'by component' mode)".into(), json!(true));
    }
    Ok(())
}

/// The accel mode currently set in a profile ("noaccel", "power", ...).
/// Write any speed curve as Raw Accel's look-up-table mode (its settings file calls it "lut";
/// "lookup" is rejected by Raw Accel 1.7's writer, checked on a real install): `data` is a flat list x1, y1, x2, y2, …
/// with "Gain / Velocity" off, so each y is the sensitivity multiplier at input speed x (Raw Accel
/// interpolates linearly and holds the end values flat; see its accel-lookup.hpp). Speeds are
/// converted to Raw Accel's unit when the profile sets a device DPI.
pub fn patch_lut(file: &mut RaFile, index: usize, points: &[(f64, f64)]) -> Result<(), String> {
    if points.len() < 2 || points.iter().any(|(x, y)| !(x.is_finite() && y.is_finite() && *x > 0.0 && *y > 0.0)) || points.windows(2).any(|w| w[1].0 <= w[0].0) {
        return Err("The speed curve has invalid points; nothing was written.".into());
    }
    let d = device_dpi(file);
    let k = if d > 0.0 { 1000.0 / d } else { 1.0 };
    let data: Vec<Value> = points.iter().flat_map(|(x, y)| [json!(round(x * k, 6)), json!(round(*y, 5))]).collect();
    let prof = file.json["profiles"].get_mut(index).ok_or("That Raw Accel profile doesn't exist.")?;
    let accel = prof.get_mut(K_ACCEL).and_then(|a| a.as_object_mut()).ok_or("The Raw Accel profile has no accel section.")?;
    accel.insert("mode".into(), json!("lut"));
    accel.insert("Gain / Velocity".into(), json!(false));
    accel.insert("data".into(), Value::Array(data));
    Ok(())
}

/// Raw Accel's built-in angle snapping ("Degrees of angle snapping"; 0 = off).
pub fn patch_snap(file: &mut RaFile, index: usize, degrees: f64) -> Result<(), String> {
    if !degrees.is_finite() || !(0.0..=45.0).contains(&degrees) {
        return Err("Angle snapping must be 0 to 45 degrees.".into());
    }
    let prof = file.json["profiles"].get_mut(index).ok_or("That Raw Accel profile doesn't exist.")?;
    prof.as_object_mut().ok_or("The Raw Accel profile isn't an object.")?.insert("Degrees of angle snapping".into(), json!(round(degrees, 2)));
    Ok(())
}

pub fn accel_mode(file: &RaFile, index: usize) -> String {
    file.json["profiles"].get(index).and_then(|p| p.get(K_ACCEL)).and_then(|a| a.get("mode")).and_then(|m| m.as_str()).unwrap_or("noaccel").to_string()
}

/// Copy the current file next to itself with a timestamp, then save the patched JSON.
pub fn save_with_backup(file: &RaFile, stamp: &str) -> Result<PathBuf, String> {
    let backup = file.path.with_file_name(format!("settings.aimjuster-backup-{stamp}.json"));
    if file.path.exists() {
        std::fs::copy(&file.path, &backup).map_err(|e| format!("Couldn't back up the old settings: {e}"))?;
    }
    let text = serde_json::to_string_pretty(&file.json).map_err(|e| e.to_string())?;
    std::fs::write(&file.path, text).map_err(|e| format!("Couldn't write {}: {e}", file.path.display()))?;
    Ok(backup)
}

pub fn backups(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with("settings.aimjuster-backup-")).unwrap_or(false)).collect())
        .unwrap_or_default();
    v.sort();
    v.reverse();
    v
}

/// A complete default settings file, used only when the Raw Accel folder has none yet.
/// Field names come from Raw Accel's `wrapper.cpp`; values from `rawaccel-base.hpp` defaults.
pub fn default_settings(version: &str) -> Value {
    let accel = json!({
        "mode": "noaccel",
        "Gain / Velocity": true,
        "inputOffset": 0.0,
        "outputOffset": 0.0,
        "acceleration": 0.005,
        "decayRate": 0.1,
        "gamma": 1.0,
        "motivity": 1.5,
        "exponentClassic": 2.0,
        "scale": 1.0,
        "exponentPower": 0.05,
        "limit": 1.5,
        "syncSpeed": 5.0,
        "smooth": 0.5,
        "Cap / Jump": { "x": 15.0, "y": 1.5 },
        "Cap mode": "output",
        "data": []
    });
    json!({
        "version": version,
        "defaultDeviceConfig": {
            "disable": false,
            "Use constant time interval based on polling rate": false,
            "DPI (normalizes input speed unit: counts/ms -> in/s)": 0,
            "Polling rate Hz (keep at 0 for automatic adjustment)": 0
        },
        "profiles": [{
            "name": "default",
            "Stretches domain for horizontal vs vertical inputs": { "x": 1.0, "y": 1.0 },
            "Stretches accel range for horizontal vs vertical inputs": { "x": 1.0, "y": 1.0 },
            "Whole or horizontal accel parameters": accel.clone(),
            "Vertical accel parameters": accel,
            "Input speed calculation parameters": {
                "Whole/combined accel (set false for 'by component' mode)": true,
                "lpNorm": 2.0,
                "Time in ms after which an input is weighted at half its original value.": 0.0,
                "Time in ms after which scale is weighted at half its original value.": 0.0,
                "Time in ms after which an output is weighted at half its original value.": 0.0
            },
            "Output DPI": 1000.0,
            "Y/X output DPI ratio (vertical sens multiplier)": 1.0,
            "L/R output DPI ratio (left sens multiplier)": 1.0,
            "U/D output DPI ratio (up sens multiplier)": 1.0,
            "Degrees of rotation": 0.0,
            "Degrees of angle snapping": 0.0,
            "Input Speed Cap": 0.0
        }],
        "devices": []
    })
}

/// Folders that contain Raw Accel's `writer.exe`, searched in the usual places (two levels deep).
pub fn find_installs() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for d in [dirs::desktop_dir(), dirs::download_dir(), dirs::document_dir(), dirs::home_dir(), dirs::data_local_dir().map(|d| d.join("Programs"))].into_iter().flatten() {
        roots.push(d);
    }
    for p in ["C:\\Program Files", "C:\\Program Files (x86)", "C:\\", "D:\\"] {
        roots.push(PathBuf::from(p));
    }
    let mut found = Vec::new();
    let looks_like = |p: &Path| p.join("writer.exe").is_file();
    for root in roots {
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        for e in rd.filter_map(|e| e.ok()) {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
            if !name.contains("raw") && !name.contains("accel") {
                continue;
            }
            if looks_like(&p) {
                found.push(p.clone());
            }
            if let Ok(rd2) = std::fs::read_dir(&p) {
                for e2 in rd2.filter_map(|e| e.ok()) {
                    let p2 = e2.path();
                    if p2.is_dir() && looks_like(&p2) {
                        found.push(p2);
                    }
                }
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

/// Is the Raw Accel driver service installed / running? (`sc query rawaccel`)
pub fn driver_status() -> DriverStatus {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        match std::process::Command::new("sc").args(["query", "rawaccel"]).creation_flags(CREATE_NO_WINDOW).output() {
            Ok(out) => {
                let s = String::from_utf8_lossy(&out.stdout).to_uppercase();
                if s.contains("RUNNING") {
                    DriverStatus::Running
                } else if s.contains("STATE") {
                    DriverStatus::Installed
                } else {
                    DriverStatus::Missing
                }
            }
            Err(_) => DriverStatus::Unknown,
        }
    }
    #[cfg(not(windows))]
    {
        DriverStatus::Unknown
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriverStatus {
    Running,
    Installed,
    Missing,
    Unknown,
}

/// Activate `settings.json` with Raw Accel's own `writer.exe`. On success the writer is silent;
/// on a bad file it shows its own message box and exits with code 1.
pub fn activate(dir: &Path) -> Result<(), String> {
    activate_file(dir, "settings.json")
}

/// Activate another settings file in the Raw Accel folder (e.g. a temporary neutral one), leaving
/// the player's settings.json untouched on disk.
pub fn activate_file(dir: &Path, name: &str) -> Result<(), String> {
    let writer = dir.join("writer.exe");
    if !writer.is_file() {
        return Err(format!("writer.exe not found in {}", dir.display()));
    }
    let mut cmd = std::process::Command::new(&writer);
    cmd.arg(name).current_dir(dir).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    let mut child = cmd.spawn().map_err(|e| format!("Couldn't start writer.exe: {e}"))?;
    // On a file it doesn't accept, the writer shows a message box and waits for OK. Never hang on
    // it (game mode would freeze): give it 10 s, then close it and report.
    let t = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(_)) => return Err("Raw Accel's writer rejected the settings. Your backup is next to settings.json.".into()),
            Ok(None) if t.elapsed() < std::time::Duration::from_secs(10) => std::thread::sleep(std::time::Duration::from_millis(25)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Raw Accel's writer didn't accept the settings (it stopped with a message about the format). Your backup is next to settings.json.".into());
            }
            Err(e) => return Err(format!("writer.exe: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("aimjuster-test-{name}-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        d
    }

    #[test]
    fn patch_changes_only_directional_fields() {
        let dir = tmp("patch");
        let path = dir.join("settings.json");
        let mut original = default_settings("1.7.1");
        original["profiles"][0]["Whole or horizontal accel parameters"]["mode"] = json!("classic");
        original["profiles"][0]["Degrees of angle snapping"] = json!(5.0);
        std::fs::write(&path, serde_json::to_string_pretty(&original).unwrap()).unwrap();
        let mut f = load(&path).unwrap();
        let p = Profile { sens: 0.95, yx: 0.93, left: 1.04, up: 0.97, rotation: -1.5 };
        patch(&mut f, 0, &p).unwrap();
        let backup = save_with_backup(&f, "test").unwrap();
        assert!(backup.exists());
        let back = load(&path).unwrap();
        let info = &profiles(&back)[0];
        assert!((info.current.sens - 0.95).abs() < 1e-9 && (info.current.left - 1.04).abs() < 1e-9 && (info.current.rotation + 1.5).abs() < 1e-9);
        // Everything else identical, same key order.
        let mut expect = original.clone();
        for (k, v) in [(K_OUTPUT_DPI, 950.0), (K_YX, 0.93), (K_LR, 1.04), (K_UD, 0.97), (K_ROT, -1.5)] {
            expect["profiles"][0][k] = json!(v);
        }
        assert_eq!(back.json, expect);
        let keys_a: Vec<&String> = back.json["profiles"][0].as_object().unwrap().keys().collect();
        let keys_b: Vec<&String> = original["profiles"][0].as_object().unwrap().keys().collect();
        assert_eq!(keys_a, keys_b);
        assert_eq!(backups(&dir).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_file_has_every_required_profile_field() {
        let v = default_settings("1.7.1");
        let p = v["profiles"][0].as_object().unwrap();
        for k in [
            "name",
            "Stretches domain for horizontal vs vertical inputs",
            "Stretches accel range for horizontal vs vertical inputs",
            "Whole or horizontal accel parameters",
            "Vertical accel parameters",
            "Input speed calculation parameters",
            K_OUTPUT_DPI,
            K_YX,
            K_LR,
            K_UD,
            K_ROT,
            "Degrees of angle snapping",
            "Input Speed Cap",
        ] {
            assert!(p.contains_key(k), "missing {k}");
        }
        for k in ["version", "defaultDeviceConfig", "profiles", "devices"] {
            assert!(v.get(k).is_some(), "missing {k}");
        }
    }

    #[test]
    fn combine_stacks_on_existing_values() {
        let current = Profile { sens: 1.0, yx: 0.9, left: 1.0, up: 1.0, rotation: 0.0 };
        let corr = Profile { sens: 1.0, yx: 0.95, left: 1.03, up: 1.0, rotation: 0.0 };
        let (p, worst) = planned(&current, &corr, Merge::Combine);
        assert!((p.yx - 0.855).abs() < 1e-6 && (p.left - 1.03).abs() < 1e-6 && worst < 1e-6);
        assert_eq!(planned(&current, &corr, Merge::Replace).0, corr);
    }

    /// Writing the same calibration twice must give the same file as writing it once.
    #[test]
    fn applying_twice_equals_applying_once() {
        let dir = tmp("twice");
        let path = dir.join("settings.json");
        let mut original = default_settings("1.7.1");
        original["profiles"][0][K_YX] = json!(0.9);
        std::fs::write(&path, serde_json::to_string_pretty(&original).unwrap()).unwrap();
        // Calibrated while Raw Accel had vertical 0.9 active.
        let measured_on = profiles(&load(&path).unwrap())[0].current;
        let correction = Profile { yx: 0.95, left: 1.03, ..Profile::IDENTITY };
        let mut after = Vec::new();
        for round in 0..2 {
            let mut f = load(&path).unwrap();
            let (p, _) = planned(&measured_on, &correction, Merge::Combine);
            patch(&mut f, 0, &p).unwrap();
            save_with_backup(&f, &format!("r{round}")).unwrap();
            after.push(profiles(&load(&path).unwrap())[0].current);
        }
        assert_eq!(after[0], after[1]);
        assert!((after[0].yx - 0.855).abs() < 1e-6, "{:?}", after[0]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn device_dpi_is_respected_for_sens_and_curve() {
        let dir = tmp("dpi");
        let path = dir.join("settings.json");
        let mut v = default_settings("1.7.1");
        v["defaultDeviceConfig"]["DPI (normalizes input speed unit: counts/ms -> in/s)"] = json!(1600);
        std::fs::write(&path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        let mut f = load(&path).unwrap();
        // With DPI 1600 set, "Output DPI" 1600 means 1.0x.
        patch(&mut f, 0, &Profile { sens: 0.9, ..Profile::IDENTITY }).unwrap();
        assert_eq!(f.json["profiles"][0][K_OUTPUT_DPI], json!(1440.0));
        assert!((profiles(&f)[0].current.sens - 0.9).abs() < 1e-9);
        let c = crate::core::curve::SpeedCurve { exponent: 0.3, scale: 0.4, floor: 0.75, cap: 1.5 };
        patch_curve(&mut f, 0, &c).unwrap();
        let a = &f.json["profiles"][0][K_ACCEL];
        assert_eq!(a["mode"], json!("power"));
        assert_eq!(a["Gain / Velocity"], json!(false));
        assert_eq!(a["scale"], json!(0.64)); // 0.4 x 1600 / 1000
        assert_eq!(a["outputOffset"], json!(0.75));
        assert_eq!(a["Cap / Jump"]["y"], json!(1.5));
        assert_eq!(accel_mode(&f, 0), "power");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_files_that_are_not_raw_accel() {
        let dir = tmp("bad");
        let path = dir.join("settings.json");
        std::fs::write(&path, "{\"hello\": 1}").unwrap();
        assert!(load(&path).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
