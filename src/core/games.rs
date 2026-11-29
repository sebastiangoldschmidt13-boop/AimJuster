// SPDX-License-Identifier: MIT
//! Games: how to turn in-game sensitivity into angle per count, and which games let you set
//! vertical sensitivity yourself. The table is editable: custom games live in `games.json`.
//!
//! Only facts we could back up are marked as such; everything else says "check in game".

use crate::core::profile::Profile;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Vertical {
    /// No vertical setting in the game: use Raw Accel or mouse X/Y DPI instead.
    None,
    /// One "vertical multiplier" setting (1.0 = same as horizontal).
    Multiplier { label: String },
    /// Separate X and Y sensitivity values.
    SeparateY { x_label: String, y_label: String },
    /// Source-style yaw/pitch commands: vertical = pitch / yaw.
    PitchYaw { pitch_cmd: String, yaw_cmd: String, base: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Game {
    pub id: String,
    pub name: String,
    /// Degrees turned per count at in-game sensitivity 1.0 (if the game is linear and known).
    pub yaw: Option<f64>,
    pub sens_label: String,
    pub vertical: Vertical,
    /// Where the numbers come from and how sure we are.
    pub note: String,
    #[serde(default)]
    pub custom: bool,
    /// Program file names of the game, for game mode's automatic switching.
    #[serde(default)]
    pub exes: Vec<String>,
}

fn g(id: &str, name: &str, yaw: Option<f64>, sens_label: &str, vertical: Vertical, note: &str) -> Game {
    Game { id: id.into(), name: name.into(), yaw, sens_label: sens_label.into(), vertical, note: note.into(), custom: false, exes: default_exes(id) }
}

/// Program names of the built-in games (the window's own .exe, not the launcher).
pub fn default_exes(id: &str) -> Vec<String> {
    let v: &[&str] = match id {
        "cs2" => &["cs2.exe"],
        "source" => &["hl2.exe", "tf_win64.exe", "tf.exe", "cstrike_win64.exe", "gmod.exe"],
        "quakelive" => &["quakelive_steam.exe"],
        "apex" => &["r5apex.exe", "r5apex_dx12.exe"],
        "valorant" => &["VALORANT-Win64-Shipping.exe"],
        "ow2" => &["Overwatch.exe"],
        "pubg" => &["TslGame.exe"],
        "fortnite" => &["FortniteClient-Win64-Shipping.exe"],
        "r6" => &["RainbowSix.exe", "RainbowSix_BE.exe", "RainbowSix_Vulkan.exe"],
        _ => &[],
    };
    v.iter().map(|s| s.to_string()).collect()
}

pub fn builtin() -> Vec<Game> {
    vec![
        g("any", "Any game (enter cm/360)", None, "Sensitivity", Vertical::None, "Enter your cm per 360° turn. Works for every game."),
        g(
            "cs2",
            "Counter-Strike 2",
            Some(0.022),
            "sensitivity",
            Vertical::PitchYaw { pitch_cmd: "m_pitch".into(), yaw_cmd: "m_yaw".into(), base: 0.022 },
            "Yaw 0.022 is the long-standing Source default. m_pitch is a console command; some players report it not changing aim in CS2, so test it (or use Raw Accel).",
        ),
        g(
            "source",
            "Other Source games (TF2, CS:S, Garry's Mod)",
            Some(0.022),
            "sensitivity",
            Vertical::PitchYaw { pitch_cmd: "m_pitch".into(), yaw_cmd: "m_yaw".into(), base: 0.022 },
            "Source engine defaults: m_yaw and m_pitch 0.022. Put the line in autoexec.cfg so it loads every time.",
        ),
        g(
            "quakelive",
            "Quake Live",
            Some(0.022),
            "sensitivity",
            Vertical::PitchYaw { pitch_cmd: "m_pitch".into(), yaw_cmd: "m_yaw".into(), base: 0.022 },
            "id Tech defaults: m_yaw and m_pitch 0.022. Put the line in autoexec.cfg.",
        ),
        g("apex", "Apex Legends", Some(0.022), "Mouse sensitivity", Vertical::None, "Yaw 0.022 (Source engine, same as CS2). No vertical slider in the menu: use Raw Accel or mouse X/Y DPI."),
        g("valorant", "VALORANT", Some(0.07), "Sensitivity", Vertical::None, "Yaw 0.07 is the community-measured constant. No vertical setting: use Raw Accel or mouse X/Y DPI."),
        g("ow2", "Overwatch 2", Some(0.0066), "Sensitivity", Vertical::None, "Yaw 0.0066 is the community-measured constant. No vertical setting: use Raw Accel or mouse X/Y DPI."),
        g(
            "pubg",
            "PUBG: Battlegrounds",
            None,
            "General sensitivity",
            Vertical::Multiplier { label: "Vertical Sensitivity Multiplier".into() },
            "PUBG has a vertical multiplier (1.0 = same as horizontal). Its sensitivity scale isn't linear, so enter cm/360 for the trainer.",
        ),
        g(
            "fortnite",
            "Fortnite",
            None,
            "Mouse Sensitivity X",
            Vertical::SeparateY { x_label: "Mouse Sensitivity X".into(), y_label: "Mouse Sensitivity Y".into() },
            "Fortnite has separate X and Y mouse sensitivity. Check the names in your version's menu. Enter cm/360 for the trainer.",
        ),
        g(
            "r6",
            "Rainbow Six Siege",
            None,
            "MouseYawSensitivity",
            Vertical::SeparateY { x_label: "MouseYawSensitivity (GameSettings.ini)".into(), y_label: "MousePitchSensitivity (GameSettings.ini)".into() },
            "Siege keeps yaw and pitch sensitivity in GameSettings.ini. Values are whole numbers, so the ratio gets rounded. Enter cm/360 for the trainer.",
        ),
    ]
}

/// Built-in games plus the user's own (custom entries with the same id replace built-ins).
pub fn merged(custom: &[Game]) -> Vec<Game> {
    let mut v = builtin();
    for c in custom {
        let mut c = c.clone();
        c.custom = true;
        if let Some(slot) = v.iter_mut().find(|g| g.id == c.id) {
            *slot = c;
        } else {
            v.push(c);
        }
    }
    v
}

/// Centimetres per 360° turn.
pub fn cm_per_360(yaw: f64, sens: f64, dpi: f64) -> f64 {
    if yaw <= 0.0 || sens <= 0.0 || dpi <= 0.0 {
        return 0.0;
    }
    360.0 / (yaw * sens * dpi) * 2.54
}

/// Degrees turned per mouse count for a given cm/360 and DPI.
pub fn deg_per_count(cm360: f64, dpi: f64) -> f64 {
    if cm360 <= 0.0 || dpi <= 0.0 {
        return 0.0;
    }
    360.0 / (cm360 / 2.54 * dpi)
}

/// In-game values for a profile's axis part. `sens` = current in-game sensitivity,
/// `vertical_now` = current vertical value in the game's own unit (multiplier, Y value or pitch).
/// Returns (setting, value) pairs, or an explanation when the game can't do it.
pub fn game_values(game: &Game, axes: &Profile, sens: f64, vertical_now: f64, include_overall: bool) -> Vec<(String, String)> {
    let new_sens = if include_overall { sens * axes.sens } else { sens };
    let mut out = Vec::new();
    let fmt = |v: f64| {
        let s = format!("{v:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    if include_overall && (axes.sens - 1.0).abs() > 1e-6 {
        out.push((game.sens_label.clone(), fmt(new_sens)));
    }
    match &game.vertical {
        Vertical::None => out.push(("Vertical".into(), "Not available in this game: use the Raw Accel or mouse DPI tab.".into())),
        Vertical::Multiplier { label } => out.push((label.clone(), fmt(vertical_now * axes.yx))),
        Vertical::SeparateY { x_label, y_label } => {
            if include_overall {
                out.push((x_label.clone(), fmt(new_sens)));
                out.push((y_label.clone(), fmt(vertical_now * axes.sens * axes.yx)));
            } else {
                out.push((y_label.clone(), fmt(vertical_now * axes.yx)));
            }
        }
        Vertical::PitchYaw { pitch_cmd, yaw_cmd, base } => {
            // A pitch is a small number (0.022 by default). Anything else in `vertical_now` is
            // a multiplier from another game, so fall back to the engine default.
            let pitch_now = if vertical_now > 0.0 && vertical_now < 0.2 { vertical_now } else { *base };
            out.push((yaw_cmd.clone(), fmt(*base)));
            out.push((pitch_cmd.clone(), fmt(pitch_now * axes.yx)));
            let mut line = format!("{yaw_cmd} \"{}\"; {pitch_cmd} \"{}\"", fmt(*base), fmt(pitch_now * axes.yx));
            if include_overall && (axes.sens - 1.0).abs() > 1e-6 {
                line = format!("sensitivity \"{}\"; {line}", fmt(new_sens));
            }
            out.push(("Console / autoexec line".into(), line));
        }
    }
    out
}

/// Mouse onboard DPI: separate X and Y values rounded to the mouse's DPI step.
/// Returns (x_dpi, y_dpi, achieved vertical ratio).
pub fn mouse_dpi(dpi: f64, axes: &Profile, step: f64, include_overall: bool) -> (f64, f64, f64) {
    let step = step.max(1.0);
    let x = if include_overall { dpi * axes.sens } else { dpi };
    let xr = ((x / step).round() * step).max(step);
    let yr = ((xr * axes.yx / step).round() * step).max(step);
    (xr, yr, yr / xr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cm360_known_values() {
        // CS2: 800 DPI at sens 1.0 = 51.95 cm/360.
        assert!((cm_per_360(0.022, 1.0, 800.0) - 51.9545).abs() < 0.01);
        // Round trip with deg per count.
        let c = cm_per_360(0.07, 0.35, 1600.0);
        assert!((deg_per_count(c, 1600.0) - 0.07 * 0.35).abs() < 1e-12);
    }

    #[test]
    fn mouse_dpi_rounds_to_step() {
        let p = Profile { yx: 0.93, ..Profile::IDENTITY };
        let (x, y, r) = mouse_dpi(800.0, &p, 50.0, false);
        assert_eq!(x, 800.0);
        assert_eq!(y, 750.0);
        assert!((r - 0.9375).abs() < 1e-12);
        let (_, y1, _) = mouse_dpi(800.0, &p, 1.0, false);
        assert_eq!(y1, 744.0);
    }

    #[test]
    fn game_values_for_each_kind() {
        let p = Profile { sens: 0.9, yx: 0.95, ..Profile::IDENTITY };
        let games = builtin();
        let cs = games.iter().find(|g| g.id == "cs2").unwrap();
        let v = game_values(cs, &p, 1.2, 0.0, false);
        assert!(v.iter().any(|(k, val)| k == "m_pitch" && val == "0.0209"), "{v:?}");
        // The default "1.0" from another game's multiplier must not be read as a pitch.
        let v = game_values(cs, &p, 1.2, 1.0, false);
        assert!(v.iter().any(|(k, val)| k == "m_pitch" && val == "0.0209"), "{v:?}");
        assert!(v.iter().any(|(k, val)| k.starts_with("Console") && val == "m_yaw \"0.022\"; m_pitch \"0.0209\""), "{v:?}");
        let pubg = games.iter().find(|g| g.id == "pubg").unwrap();
        let v = game_values(pubg, &p, 40.0, 1.0, true);
        assert!(v.iter().any(|(_, val)| val == "0.95"), "{v:?}");
        assert!(v.iter().any(|(_, val)| val == "36"), "{v:?}");
    }

    #[test]
    fn custom_games_override_builtins() {
        let mut c = builtin()[1].clone();
        c.yaw = Some(0.03);
        let m = merged(&[c]);
        assert_eq!(m.iter().find(|g| g.id == "cs2").unwrap().yaw, Some(0.03));
        assert_eq!(m.len(), builtin().len());
    }
}
