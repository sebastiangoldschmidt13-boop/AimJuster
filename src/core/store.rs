// SPDX-License-Identifier: MIT
//! Settings, presets, saved calibration sessions and share codes. Everything is plain JSON in
//! `%APPDATA%\AimJuster` (or `data\` next to the exe when a `portable.txt` file sits beside it).

use crate::core::analysis::TrialRecord;
use crate::core::calibrate::{CalibrationResult, Mode};
use crate::core::games::Game;
use crate::core::profile::Profile;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("AIMJUSTER_HOME") {
        return PathBuf::from(p);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("portable.txt").exists() {
                return dir.join("data");
            }
        }
    }
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("AimJuster")
}

/// Read a saved file; if it's missing or damaged (a crash or power cut at the wrong moment), fall
/// back to the last good copy (`.bak`) kept by [`write_json`].
fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let parse = |p: &Path| std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok());
    parse(path).or_else(|| parse(&path.with_extension("json.bak")))
}

/// [`read_json`] for other modules (training progress): missing or damaged files fall back to
/// the last good copy.
pub fn read_json_pub<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    read_json(path)
}

/// Save safely: write a temporary file, force it onto the disk, keep the previous version as
/// `.bak`, then swap the new file in. A crash, a killed process or a power cut leaves either the
/// old or the new file, never half of one, and the `.bak` covers the rest.
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("tmp");
    let err = |e: std::io::Error| format!("Couldn't save {}: {e}", path.display());
    {
        let mut f = std::fs::File::create(&tmp).map_err(err)?;
        f.write_all(text.as_bytes()).map_err(err)?;
        f.sync_all().map_err(err)?;
    }
    // Keep the last good version (only if it still reads: never back up a damaged file).
    if std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).is_some() {
        let _ = std::fs::copy(path, path.with_extension("json.bak"));
    }
    std::fs::rename(&tmp, path).map_err(err)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub dpi: f64,
    pub game_id: String,
    pub game_sens: f64,
    /// Challenge links also show your Twitch, YouTube, TikTok or Kick channel (from your profile).
    pub link_channel: bool,
    /// Used when the game has no known yaw (or "Any game").
    pub cm360: f64,
    pub fov_h: f64,
    pub mode: Mode,
    pub target_size: f64,
    /// Correction strength 0..1 applied to fitted profiles.
    pub strength: f64,
    /// Also change overall sensitivity (otherwise only the direction balance changes).
    pub include_overall: bool,
    pub dpi_step: f64,
    pub vertical_now: f64,
    pub rawaccel_dir: String,
    pub rawaccel_profile: usize,
    /// The player's own Raw Accel acceleration, saved the first time AimJuster writes to Raw Accel,
    /// so a preset without a speed curve puts it back instead of leaving AimJuster's curve in.
    pub rawaccel_own_accel: Option<serde_json::Value>,
    /// Mousepad (measured or typed in, cm; 0 = not known) and the mouse's own width.
    pub pad_width_cm: f64,
    pub pad_height_cm: f64,
    pub mouse_width_cm: f64,
    /// Input overlay: on, corner (0 top-left, 1 top-right, 2 bottom-left, 3 bottom-right), size,
    /// opacity, style (0 movement keys + mouse, 1 full keyboard + mouse).
    pub overlay_on: bool,
    pub overlay_corner: u8,
    pub overlay_scale: f32,
    pub overlay_opacity: f32,
    pub overlay_style: u8,
    /// Overlay for OBS: a normal window (OBS Window Capture) instead of the see-through one on top;
    /// background 0 transparent, 1 green (OBS Chroma Key), 2 dark; what it shows.
    pub overlay_obs: bool,
    pub overlay_bg: u8,
    pub overlay_keys: bool,
    pub overlay_mouse: bool,
    pub overlay_trail: bool,
    pub overlay_stats: bool,
    /// Overlay position: a corner, or a custom spot you dragged it to (screen pixels); the
    /// controller part; colour (0 = the app's accent, 1.. = theme colours).
    pub overlay_custom_pos: bool,
    pub overlay_x: f32,
    pub overlay_y: f32,
    pub overlay_pad: bool,
    pub overlay_color: u8,
    /// Interface zoom (0.8 - 1.5) and fewer animations.
    pub ui_zoom: f32,
    /// Stats overlay: on, what it shows (bits), ping server, position, size, one line or list,
    /// background (0 transparent, 2 dark, 3 soft panel).
    pub stats_on: bool,
    pub stats_items: u32,
    pub ping_host: String,
    pub stats_x: f32,
    pub stats_y: f32,
    pub stats_scale: f32,
    pub stats_row: bool,
    pub stats_bg: u8,
    /// The version whose update log was last shown (\"What's new\" appears once per update).
    pub last_seen_version: String,
    /// Ask GitHub for a newer version when AimJuster starts (off: only the button checks).
    pub check_updates_on_start: bool,
    /// Set by the setup screen's "Also install Raw Accel": the installed copy starts that install.
    pub rawaccel_after_setup: bool,
    /// Check GitHub for a newer version at start and every 12 hours (on by default).
    pub auto_update_check: bool,
    /// A version the player chose to skip ("Skip this version").
    pub skipped_version: String,
    pub reduce_motion: bool,
    /// Performance mode: no moving background, no animations, no 3D hover, no hit effects.
    pub performance: bool,
    /// Offer the warm-up when one of your games starts.
    pub offer_warmup: bool,
    pub accent: [u8; 3],
    pub show_trails: bool,
    pub sound: bool,
    pub seen_intro: bool,
    pub active_preset: String,
    pub method: crate::core::methods::Method,
    pub tutorial_done: bool,
    /// The last profile AimJuster sent to AimJuster Driver (None = neutral / never).
    pub ajdrv_last: Option<Profile>,
    /// Use the automatic distance correction when it helps on held-out flicks.
    pub distance_correction: bool,
    /// Game mode: while AimJuster is open, switch the driver to each game's preset.
    pub live_enabled: bool,
    /// Game mode rules (program -> preset). Empty = one rule per known game, no preset yet.
    pub live_rules: Vec<crate::core::switcher::Rule>,
    /// Preset for everything that isn't a game in the rules ("" = leave the driver alone).
    pub live_desktop_preset: String,
    /// Global hotkeys (Ctrl+Alt+F9 on/off, Ctrl+Alt+F10 next preset).
    pub live_hotkeys: bool,
    /// Presets the "next preset" hotkey steps through.
    pub live_cycle: Vec<String>,
    /// Auto-tune: refine the active profile from practice and drill rounds.
    pub auto_tune: bool,
    /// Auto-tune also applies the improved profile to the driver at once (game mode backend).
    pub auto_tune_apply: bool,
    /// Game mode learns from your flicks in games (mouse reports and clicks only, stays local).
    pub learn_in_game: bool,
    /// Keep running in the tray when the window is closed (game mode and learning keep working).
    pub run_in_background: bool,
    /// Start with Windows, hidden in the tray.
    pub start_with_windows: bool,
    /// The setup screen was answered (installed, or "just run it").
    pub setup_done: bool,
    /// Keyboard: remapping, last-input-wins, macros.
    pub keys: crate::core::keys::KeyConfig,
    /// Design page: look, own background colour, your crosshair.
    pub design: crate::core::design::DesignSettings,
    /// Edits not saved to a preset yet (flick curve editor, straight-lines angle), kept so a
    /// restart, an update or a crash never loses them.
    pub drafts: Drafts,
    /// Sidebar groups you closed (by title); the group of the open page always shows.
    pub nav_collapsed: Vec<String>,
    /// Where the sidebar sits, tucked away or not, the font, the gun in the 3D room.
    pub layout: LayoutPrefs,
    /// Shortcuts you changed (None = removed); actions not listed use their default.
    #[serde(default)]
    pub shortcuts: std::collections::BTreeMap<String, Option<Shortcut>>,
    #[serde(default)]
    pub profile: LocalProfile,
    /// Microphone, voice changer, mixer and game audio (the Audio page).
    #[serde(default)]
    pub voice: crate::core::voice::VoicePrefs,
    /// Soundboard: boards of sounds with keys, played into the virtual microphone and headphones.
    pub soundboard: crate::core::soundboard::SoundboardPrefs,
    /// Friends: shown as online or invisible, and which messages pop up.
    pub social: SocialPrefs,
    /// The Aim DNA card's style id ("holo", "gold", "neon", "ice", "fire", "accent").
    pub dna_style: String,
    /// Sounds, controller rumble, hit effects and using the app with a controller.
    pub feedback: FeedbackPrefs,
    /// First start: signed in, guest, or not chosen yet (the welcome screen asks).
    pub account_mode: AccountMode,
    /// How the 3D room looks (Design page).
    pub room: RoomLook,
    /// Block-game duels: how the bot looks and how hard it is.
    pub mc: McPrefs,
    /// The quick setup after the welcome screen was finished or skipped.
    pub quick_setup_done: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct McPrefs {
    /// "dummy" (gray training dummy), "character" (the Blender character) or "skin" (your skin file).
    pub opponent: String,
    /// 0 easy, 1 normal, 2 hard.
    pub difficulty: u8,
}

impl Default for McPrefs {
    fn default() -> Self {
        McPrefs { opponent: "dummy".into(), difficulty: 1 }
    }
}

/// The shape of the targets in the 3D room (only a look: hits are judged the same way).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TargetShape {
    #[default]
    Orb,
    Cube,
    Voxel,
    Ring,
}

/// The 3D room's colours and targets. `preset` names the starting point; any colour can be
/// changed after.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomLook {
    pub preset: String,
    pub sky_top: [u8; 3],
    pub sky_bottom: [u8; 3],
    /// Ground fill below the horizon (None = no fill, lines only).
    pub ground: Option<[u8; 3]>,
    pub grid: [u8; 3],
    pub dome: [u8; 3],
    pub show_grid: bool,
    pub show_dome: bool,
    pub shape: TargetShape,
    /// Target colour (None = the accent colour).
    pub target: Option<[u8; 3]>,
}

impl Default for RoomLook {
    fn default() -> Self {
        RoomLook::preset("Night grid")
    }
}

impl RoomLook {
    pub const PRESETS: [&'static str; 6] = ["Night grid", "Daylight", "Void", "Neon", "Concrete", "Meadow"];

    pub fn preset(name: &str) -> RoomLook {
        let base = |preset: &str, top, bottom, ground, grid, dome| RoomLook { preset: preset.into(), sky_top: top, sky_bottom: bottom, ground, grid, dome, show_grid: true, show_dome: true, shape: TargetShape::Orb, target: None };
        match name {
            "Daylight" => base("Daylight", [150, 196, 245], [222, 236, 250], Some([196, 204, 214]), [150, 160, 176], [190, 214, 240]),
            "Void" => RoomLook { show_grid: false, show_dome: false, ..base("Void", [6, 7, 10], [6, 7, 10], None, [30, 34, 44], [24, 28, 36]) },
            "Neon" => RoomLook { target: Some([255, 64, 200]), ..base("Neon", [18, 8, 36], [6, 2, 14], None, [150, 40, 220], [70, 20, 120]) },
            "Concrete" => base("Concrete", [92, 98, 108], [140, 144, 150], Some([110, 112, 116]), [80, 84, 92], [120, 126, 134]),
            "Meadow" => RoomLook { shape: TargetShape::Voxel, target: Some([92, 160, 64]), ..base("Meadow", [120, 168, 255], [178, 210, 255], Some([96, 160, 64]), [80, 140, 54], [150, 190, 250]) },
            _ => base("Night grid", [20, 26, 40], [9, 11, 16], None, [38, 48, 66], [30, 38, 54]),
        }
    }

    /// Target colours that stay easy to see with a colour vision deficiency: (id, name, on dark
    /// rooms, on light rooms).
    pub const VISION: [(&'static str, &'static str, [u8; 3], [u8; 3]); 3] = [
        ("red", "Red weakness", [255, 220, 70], [0, 20, 60]),
        ("green", "Green weakness", [120, 210, 255], [45, 12, 0]),
        ("blue", "Blue weakness", [255, 150, 140], [70, 0, 18]),
    ];

    /// The colour of a VISION set that stands out most from this room's sky and ground.
    pub fn vision_target(&self, id: &str) -> Option<[u8; 3]> {
        let (_, _, bright, dark) = Self::VISION.iter().find(|v| v.0 == id)?;
        let lum = |c: [u8; 3]| {
            let l = c.map(|v| (v as f64 / 255.0).powf(2.2));
            0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2] + 0.05
        };
        let worst = |c: [u8; 3]| [Some(self.sky_top), Some(self.sky_bottom), self.ground].into_iter().flatten().map(|b| (lum(c) / lum(b)).max(lum(b) / lum(c))).fold(f64::MAX, f64::min);
        Some(if worst(*bright) >= worst(*dark) { *bright } else { *dark })
    }

    /// A light or dark room, keeping your target shape and colour.
    pub fn light(&self) -> bool {
        let l = |c: [u8; 3]| (c[0] as u32 * 3 + c[1] as u32 * 6 + c[2] as u32) / 10;
        l(self.sky_bottom) > 120
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AccountMode {
    /// Not chosen yet: the welcome screen shows.
    #[default]
    Unset,
    /// Plays offline; not ranked, not on leaderboards.
    Guest,
    /// Signed in (the sign-in itself is kept encrypted in account.json, not here).
    Online,
}

/// The sound a hit makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum HitSound {
    #[default]
    Pop,
    Click,
    Chime,
    Tick,
    Thud,
    Ding,
    Laser,
}

/// How loud each kind of sound is, 0-1, on top of the main volume (0 = that sound is off).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundLevels {
    pub hit: f32,
    pub miss: f32,
    pub done: f32,
    pub stars: f32,
    pub best: f32,
    pub ui: f32,
}

impl Default for SoundLevels {
    fn default() -> Self {
        SoundLevels { hit: 1.0, miss: 0.8, done: 1.0, stars: 1.0, best: 1.0, ui: 0.7 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FeedbackPrefs {
    /// Sounds in training rounds (hits, misses, stars).
    pub sounds: bool,
    /// 0-1.
    pub volume: f32,
    pub hit_sound: HitSound,
    /// Hits climb in pitch while your streak of first-click hits grows.
    pub combo_pitch: bool,
    /// Soft ticks when you switch pages and toggles.
    pub ui_sounds: bool,
    /// Controller rumble on hits and finished rounds.
    pub rumble: bool,
    /// 0-1.
    pub rumble_strength: f32,
    /// Hit marker, target pop, combo counter and score pop-ups in the 3D room.
    pub effects: bool,
    /// The live coach: one short tip during training rounds, from your last shots.
    pub live_coach: bool,
    /// The ghost crosshair: best you replayed on rounds with fixed targets.
    pub ghost: bool,
    /// Use the whole app with a controller (stick = pointer, A = click, B = back, LB/RB = pages).
    pub controller_nav: bool,
    /// Pointer speed for the controller stick, 0.3-3.
    pub controller_speed: f32,
    /// Tutorial: a soft tick on each step, and how dark the screen dims around the spotlight.
    pub tutorial_sounds: bool,
    pub tutorial_dim: f32,
    /// Each kind of sound's own level.
    pub levels: SoundLevels,
}

impl Default for FeedbackPrefs {
    fn default() -> Self {
        FeedbackPrefs { sounds: true, volume: 0.6, hit_sound: HitSound::Pop, combo_pitch: true, ui_sounds: false, rumble: true, rumble_strength: 0.6, effects: true, live_coach: true, ghost: true, controller_nav: true, controller_speed: 1.0, tutorial_sounds: true, tutorial_dim: 0.62, levels: SoundLevels::default() }
    }
}

/// Where the page list sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NavSide {
    #[default]
    Left,
    Right,
    Top,
}

/// Which hand holds the gun in the 3D room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Hand {
    #[default]
    Right,
    Left,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutPrefs {
    pub side: NavSide,
    /// The sidebar is slid shut to a thin strip of icons.
    pub tucked: bool,
    /// Font id: "segoe", "bahnschrift", "candara", "corbel", "trebuchet", or "file:<name>" for a
    /// font you added (kept in the fonts folder next to the settings).
    pub font: String,
    pub hand: Hand,
    /// Gun shown in the 3D room (index into the gun list; 0 = none).
    pub gun: usize,
    /// Language code (app::i18n::LANGS), e.g. "en-GB", "pt-BR", "de".
    pub lang: String,
    /// The rotating banner on Home.
    pub promo: bool,
    /// 3D hover: cards lift, charts and the banner lean toward the mouse.
    pub tilt: bool,
}

impl Default for LayoutPrefs {
    fn default() -> Self {
        LayoutPrefs { side: NavSide::Left, tucked: false, font: "segoe".into(), hand: Hand::Right, gun: 1, lang: "en-GB".into(), promo: true, tilt: true }
    }
}

/// Your profile on this PC (guests; signed in it's also saved online).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LocalProfile {
    pub name: String,
    pub bio: String,
    pub avatar: u8,
    pub banner: u8,
    /// Your own pictures: file names in <data>/profile ("" = the drawn avatar / gradient banner).
    pub avatar_file: String,
    pub banner_file: String,
    pub links: Vec<ProfileLink>,
    pub fav_games: Vec<FavGame>,
    /// Which stats the profile shows, in order (see `SHOWCASE`).
    pub showcase: Vec<String>,
}

/// Friends: whether friends see you online, and which messages pop up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SocialPrefs {
    /// Friends see you online (off = invisible: you look offline).
    pub visible: bool,
    pub notify_online: bool,
    pub notify_messages: bool,
}

impl Default for SocialPrefs {
    fn default() -> Self {
        SocialPrefs { visible: true, notify_online: true, notify_messages: true }
    }
}

/// Seconds since an ISO 8601 time from the server ("2026-12-04T21:05:16.84+00:00"); None if it
/// can't be read.
pub fn seconds_since_iso(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.len() < 19 {
        return None;
    }
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, mo, d, h, mi, se) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?, n(17, 19)?);
    let days = crate::core::training::days_from_civil(y, mo as u32, d as u32);
    let mut t = days * 86400 + h * 3600 + mi * 60 + se;
    let rest = s[19..].trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    if let Some(sign) = rest.chars().next().filter(|c| *c == '+' || *c == '-') {
        let digits: String = rest[1..].chars().filter(|c| c.is_ascii_digit()).collect();
        let off = digits.get(0..2).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0) * 3600 + digits.get(2..4).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0) * 60;
        t -= if sign == '+' { off } else { -off };
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
    Some((now - t).max(0))
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileLink {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FavGame {
    pub game: String,
    pub hours: u32,
}

/// Everything a profile can show, (id, label). The first six are the default.
pub const SHOWCASE: [(&str, &str); 10] = [
    ("rank", "Ranked"),
    ("level", "Level"),
    ("rounds", "Rounds"),
    ("time", "Time trained"),
    ("stars", "Stars"),
    ("streak", "Day streak"),
    ("best", "Best score"),
    ("badges", "Badges"),
    ("matches", "Ranked matches"),
    ("winrate", "Ranked wins"),
];

pub fn default_showcase() -> Vec<String> {
    SHOWCASE.iter().take(6).map(|s| s.0.to_string()).collect()
}

/// A link as typed, made safe: https only (http is upgraded, a bare "site.com/x" gets https://),
/// a real host name, no spaces or quotes, at most 200 characters. None if it can't be a link.
pub fn clean_link(input: &str) -> Option<String> {
    let t = input.trim();
    if t.is_empty() || t.len() > 200 || t.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '<' | '>' | '\\' | '`')) {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    let rest = if let Some(r) = lower.strip_prefix("https://") {
        &t[t.len() - r.len()..]
    } else if let Some(r) = lower.strip_prefix("http://") {
        &t[t.len() - r.len()..]
    } else if lower.contains("://") || lower.starts_with("javascript:") || lower.starts_with("data:") || lower.starts_with("file:") {
        return None;
    } else {
        t
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let ok_host = host.len() >= 4
        && host.contains('.')
        && !host.starts_with('.')
        && !host.ends_with('.')
        && !host.contains("..")
        && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        && host.rsplit('.').next().map(|tld| tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic())).unwrap_or(false);
    if !ok_host {
        return None;
    }
    let url = format!("https://{rest}");
    (url.len() <= 200).then_some(url)
}

/// The site a link goes to, as a short name ("Discord", "YouTube", ... or the host).
pub fn link_label(url: &str) -> String {
    let host = url.trim_start_matches("https://").split(['/', '?', '#']).next().unwrap_or("").trim_start_matches("www.").to_ascii_lowercase();
    let known = [
        ("discord.gg", "Discord"), ("discord.com", "Discord"), ("youtube.com", "YouTube"), ("youtu.be", "YouTube"),
        ("twitch.tv", "Twitch"), ("tiktok.com", "TikTok"), ("x.com", "X"), ("twitter.com", "X"), ("instagram.com", "Instagram"),
        ("steamcommunity.com", "Steam"), ("linktr.ee", "Linktree"), ("github.com", "GitHub"), ("kick.com", "Kick"),
        ("reddit.com", "Reddit"), ("4fund.com", "4Fund"), ("patreon.com", "Patreon"), ("ko-fi.com", "Ko-fi"),
    ];
    for (h, name) in known {
        if host == h || host.ends_with(&format!(".{h}")) {
            return name.to_string();
        }
    }
    host.chars().take(24).collect()
}

/// A rebindable app shortcut: an egui key name ("B", "F1", ",") and its modifiers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shortcut {
    pub key: String,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Drafts {
    pub flick: Option<crate::core::flick::FlickCurve>,
    pub snap: Option<f64>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            dpi: 800.0,
            game_id: "any".into(),
            game_sens: 1.0,
            link_channel: false,
            cm360: 40.0,
            fov_h: 103.0,
            mode: Mode::Standard,
            target_size: 1.0,
            strength: 1.0,
            include_overall: false,
            dpi_step: 50.0,
            vertical_now: 1.0,
            rawaccel_dir: String::new(),
            rawaccel_profile: 0,
            rawaccel_own_accel: None,
            pad_width_cm: 0.0,
            pad_height_cm: 0.0,
            mouse_width_cm: crate::core::mousepad::DEFAULT_MOUSE_WIDTH_CM,
            overlay_on: false,
            overlay_corner: 2,
            overlay_scale: 1.0,
            overlay_opacity: 0.9,
            overlay_style: 0,
            overlay_obs: false,
            overlay_bg: 0,
            overlay_keys: true,
            overlay_mouse: true,
            overlay_trail: true,
            overlay_stats: false,
            overlay_custom_pos: false,
            overlay_x: 40.0,
            overlay_y: 40.0,
            overlay_pad: false,
            overlay_color: 0,
            ui_zoom: 1.0,
            stats_on: false,
            stats_items: 379,
            ping_host: "1.1.1.1".into(),
            stats_x: 40.0,
            stats_y: 320.0,
            stats_scale: 1.0,
            stats_row: false,
            stats_bg: 3,
            last_seen_version: String::new(),
            check_updates_on_start: false,
            rawaccel_after_setup: false,
            auto_update_check: true,
            skipped_version: String::new(),
            reduce_motion: false,
            performance: false,
            offer_warmup: true,
            accent: [64, 224, 208],
            show_trails: true,
            sound: false,
            seen_intro: false,
            active_preset: String::new(),
            method: crate::core::methods::Method::Robust,
            tutorial_done: false,
            ajdrv_last: None,
            distance_correction: true,
            live_enabled: false,
            live_rules: Vec::new(),
            live_desktop_preset: String::new(),
            live_hotkeys: true,
            live_cycle: Vec::new(),
            auto_tune: true,
            auto_tune_apply: true,
            learn_in_game: true,
            run_in_background: true,
            start_with_windows: false,
            setup_done: false,
            keys: crate::core::keys::KeyConfig::default(),
            design: crate::core::design::DesignSettings::default(),
            drafts: Drafts::default(),
            nav_collapsed: Vec::new(),
            layout: LayoutPrefs::default(),
            shortcuts: Default::default(),
            profile: LocalProfile::default(),
            voice: Default::default(),
            soundboard: Default::default(),
            social: Default::default(),
            dna_style: "holo".into(),
            feedback: FeedbackPrefs::default(),
            account_mode: AccountMode::Unset,
            room: RoomLook::default(),
            mc: McPrefs::default(),
            quick_setup_done: false,
        }
    }
}

/// A folder AimJuster may run programs from: a local absolute path (no network share, no
/// relative path, no device path). Anything else is dropped.
pub fn safe_local_dir(p: &str) -> bool {
    let t = p.trim();
    if t.is_empty() {
        return true;
    }
    let path = Path::new(t);
    path.is_absolute() && !t.starts_with("\\\\") && !t.starts_with("//") && !t.contains("..")
}

impl Settings {
    /// Nothing moves on its own: "Fewer animations" or performance mode.
    pub fn calm(&self) -> bool {
        self.reduce_motion || self.performance
    }

    pub fn load(dir: &Path) -> Settings {
        let mut s: Settings = read_json(&dir.join("settings.json")).unwrap_or_default();
        if !safe_local_dir(&s.rawaccel_dir) {
            s.rawaccel_dir.clear();
        }
        s.profile.name = s.profile.name.chars().take(20).collect();
        s.profile.bio = s.profile.bio.chars().take(160).collect();
        s.profile.avatar %= 64;
        s.profile.banner %= 64;
        // Pictures are plain file names inside the profile folder; links must be safe https.
        for f in [&mut s.profile.avatar_file, &mut s.profile.banner_file] {
            if f.contains(['/', '\\', ':']) || f.contains("..") || f.len() > 80 {
                f.clear();
            }
        }
        s.profile.links = s.profile.links.iter().filter_map(|l| clean_link(&l.url).map(|url| ProfileLink { label: l.label.chars().take(24).collect(), url })).take(6).collect();
        s.profile.fav_games.retain(|g| !g.game.trim().is_empty());
        s.profile.fav_games.truncate(5);
        for g in &mut s.profile.fav_games {
            g.game = g.game.chars().take(40).collect();
            g.hours = g.hours.min(100_000);
        }
        s.profile.showcase.retain(|id| SHOWCASE.iter().any(|x| x.0 == id));
        s.profile.showcase.dedup();
        s.soundboard.sanitize();
        // A custom font is only ever a bare file name inside the fonts folder.
        if let Some(f) = s.layout.font.strip_prefix("file:") {
            if f.is_empty() || f.contains(['/', '\\', ':']) || f.contains("..") {
                s.layout.font = "segoe".into();
            }
        }
        // Updated from an older version (it already saw a version, but not this one): their game,
        // DPI and look are set, so the new quick setup is skipped. The welcome screen (the new
        // optional account) and What's new still show once.
        if !s.quick_setup_done && !s.last_seen_version.is_empty() && s.last_seen_version != crate::APP_VERSION {
            s.quick_setup_done = true;
        }
        s
    }
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        write_json(&dir.join("settings.json"), self)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub profile: Profile,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub game_id: String,
    #[serde(default)]
    pub created: String,
    /// "built-in", "calibration", "manual" or "imported".
    #[serde(default)]
    pub source: String,
    /// For calibrations: the driver profile (Raw Accel or AimJuster Driver) that was active while
    /// the flicks were recorded. Applying writes `profile ∘ measured_on`, so applying twice gives
    /// the same result as once, and a recalibration on top of an applied profile refines it.
    #[serde(default)]
    pub measured_on: Option<Profile>,
    /// Automatic distance correction (speed curve), if this profile uses one.
    #[serde(default)]
    pub curve: Option<crate::core::curve::SpeedCurve>,
    /// Flick curve (slow / normal / fast sensitivity by speed), if this profile uses one.
    #[serde(default)]
    pub flick: Option<crate::core::flick::FlickCurve>,
    /// Straight lines: movements within this many degrees of horizontal/vertical are snapped onto
    /// the axis (0 = off). Raw Accel's "Degrees of angle snapping".
    #[serde(default)]
    pub angle_snap: f64,
}

impl Preset {
    /// Everything speed-dependent this preset puts into the driver.
    pub fn gain(&self) -> crate::core::flick::Gain {
        crate::core::flick::Gain::new(self.curve, self.flick)
    }
}

pub fn builtin_presets() -> Vec<Preset> {
    let mk = |name: &str, p: Profile, notes: &str| Preset { name: name.into(), profile: p, notes: notes.into(), game_id: String::new(), created: String::new(), source: "built-in".into(), measured_on: None, curve: None, flick: None, angle_snap: 0.0 };
    vec![
        mk("Neutral", Profile::IDENTITY, "No change. Use it to undo a profile."),
        mk("Calmer vertical (-5%)", Profile { yx: 0.95, ..Profile::IDENTITY }, "Starting point for players who pull too far up and down."),
        mk("Calmer vertical (-10%)", Profile { yx: 0.90, ..Profile::IDENTITY }, "A stronger version; common with tactical shooters' small heads."),
        mk("Faster vertical (+5%)", Profile { yx: 1.05, ..Profile::IDENTITY }, "For players who fall short on vertical flicks."),
    ]
}

fn slug(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        "preset".into()
    } else {
        s.chars().take(60).collect()
    }
}

pub fn presets_dir(dir: &Path) -> PathBuf {
    dir.join("presets")
}

pub fn load_presets(dir: &Path) -> Vec<Preset> {
    let mut v: Vec<Preset> = std::fs::read_dir(presets_dir(dir))
        .map(|rd| rd.filter_map(|e| e.ok()).filter(|e| e.path().extension().map(|x| x == "json").unwrap_or(false)).filter_map(|e| read_json::<Preset>(&e.path())).filter(|p| p.profile.is_finite()).collect())
        .unwrap_or_default();
    v.sort_by(|a, b| b.created.cmp(&a.created).then(a.name.cmp(&b.name)));
    v
}

pub fn save_preset(dir: &Path, p: &Preset) -> Result<PathBuf, String> {
    if !p.profile.is_finite() {
        return Err("Preset has invalid numbers.".into());
    }
    let path = presets_dir(dir).join(format!("{}.json", slug(&p.name)));
    write_json(&path, p)?;
    Ok(path)
}

pub fn delete_preset(dir: &Path, name: &str) -> Result<(), String> {
    let path = presets_dir(dir).join(format!("{}.json", slug(name)));
    std::fs::remove_file(&path).map_err(|e| e.to_string())
}

/// A saved calibration: raw trials (so it can be re-analysed later) plus the result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub app_version: String,
    pub created: String,
    pub dpi: f64,
    pub game_id: String,
    pub deg_per_count: f64,
    pub fov_h: f64,
    pub trials: Vec<TrialRecord>,
    pub result: Option<CalibrationResult>,
    /// Driver profile active while these flicks were recorded (None = nothing active).
    #[serde(default)]
    pub measured_on: Option<Profile>,
}

pub fn sessions_dir(dir: &Path) -> PathBuf {
    dir.join("sessions")
}

pub fn save_session(dir: &Path, s: &Session) -> Result<PathBuf, String> {
    // Only letters, digits and dashes (a name from an imported file can't leave the folder).
    let clean: String = s.created.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).take(64).collect();
    let name = format!("{}.json", if clean.trim_matches('-').is_empty() { "session".to_string() } else { clean });
    let path = sessions_dir(dir).join(name);
    write_json(&path, s)?;
    Ok(path)
}

pub fn list_sessions(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(sessions_dir(dir)).map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map(|x| x == "json").unwrap_or(false)).collect()).unwrap_or_default();
    v.sort();
    v.reverse();
    v
}

pub fn load_session(path: &Path) -> Option<Session> {
    read_json(path)
}

pub fn delete_session(path: &Path) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|e| e.to_string())
}

/// Everything AimJuster stores, in one file: settings, presets, custom games and all sessions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Backup {
    pub app: String,
    pub app_version: String,
    pub created: String,
    pub settings: Settings,
    pub presets: Vec<Preset>,
    pub custom_games: Vec<Game>,
    pub sessions: Vec<Session>,
    /// Training progress (stars, bests, history, league); missing in backups before 1.2.
    #[serde(default)]
    pub training: Option<crate::core::training::Progress>,
}

pub fn make_backup(dir: &Path) -> Backup {
    Backup {
        app: "AimJuster".into(),
        app_version: crate::APP_VERSION.into(),
        created: now_stamp(),
        settings: Settings::load(dir),
        presets: load_presets(dir),
        custom_games: load_custom_games(dir),
        sessions: list_sessions(dir).iter().filter_map(|p| load_session(p)).collect(),
        training: Some(crate::core::training::Progress::load(dir)),
    }
}

/// Restore a backup. Presets, games and sessions are merged (same names are replaced); settings
/// are replaced only when `with_settings` is true. Returns a short report.
pub fn restore_backup(dir: &Path, b: &Backup, with_settings: bool) -> Result<String, String> {
    if b.app != "AimJuster" {
        return Err("That file isn't an AimJuster backup.".into());
    }
    let mut n_p = 0;
    for p in &b.presets {
        if p.profile.is_finite() {
            save_preset(dir, p)?;
            n_p += 1;
        }
    }
    let mut games = load_custom_games(dir);
    for g in &b.custom_games {
        games.retain(|x| x.id != g.id);
        games.push(g.clone());
    }
    save_custom_games(dir, &games)?;
    for s in b.sessions.iter().take(2000) {
        save_session(dir, s)?;
    }
    if with_settings {
        // Machine-specific settings stay as they are on this PC: never take a folder AimJuster
        // runs programs from (Raw Accel), driver state or install answers from a file.
        let here = Settings::load(dir);
        let mut s = b.settings.clone();
        s.rawaccel_dir = here.rawaccel_dir.clone();
        s.rawaccel_profile = here.rawaccel_profile;
        s.ajdrv_last = here.ajdrv_last;
        s.setup_done = here.setup_done;
        s.start_with_windows = here.start_with_windows;
        s.account_mode = here.account_mode;
        if s.layout.font.starts_with("file:") {
            s.layout.font = here.layout.font.clone();
        }
        s.save(dir)?;
    }
    // Training progress: the backup's is kept only if it has more rounds than this PC's.
    if let Some(t) = &b.training {
        let here = crate::core::training::Progress::load(dir);
        if t.history.len() > here.history.len() {
            t.save(dir)?;
        }
    }
    Ok(format!("Restored {} presets, {} custom games and {} sessions{}.", n_p, b.custom_games.len(), b.sessions.len(), if with_settings { " plus settings" } else { "" }))
}

pub fn load_backup(path: &Path) -> Result<Backup, String> {
    // Real backups are a few MB at most; refuse anything huge before reading it.
    if std::fs::metadata(path).map(|m| m.len() > 64 * 1024 * 1024).unwrap_or(false) {
        return Err("That file is too big to be an AimJuster backup.".into());
    }
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|_| "That file isn't an AimJuster backup.".to_string())
}

pub fn load_custom_games(dir: &Path) -> Vec<Game> {
    read_json(&dir.join("games.json")).unwrap_or_default()
}

pub fn save_custom_games(dir: &Path, games: &[Game]) -> Result<(), String> {
    write_json(&dir.join("games.json"), &games.to_vec())
}

// ------------------------------------------------------------------ share codes

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len() * 4 / 3 + 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        let chars = chunk.len() + 1;
        for i in 0..chars {
            out.push(B64[((n >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut vals = Vec::with_capacity(s.len());
    for c in s.bytes() {
        vals.push(B64.iter().position(|x| *x == c)? as u32);
    }
    let mut out = Vec::with_capacity(vals.len() * 3 / 4);
    for chunk in vals.chunks(4) {
        if chunk.len() < 2 {
            return None;
        }
        let mut n = 0u32;
        for (i, v) in chunk.iter().enumerate() {
            n |= v << (18 - 6 * i);
        }
        for i in 0..chunk.len() - 1 {
            out.push(((n >> (16 - 8 * i)) & 0xFF) as u8);
        }
    }
    Some(out)
}

/// A short text code that carries a preset, e.g. to paste in Discord.
pub fn share_code(p: &Preset) -> String {
    let compact = serde_json::json!({
        "n": p.name,
        "p": [p.profile.sens, p.profile.yx, p.profile.left, p.profile.up, p.profile.rotation],
        "g": p.game_id,
    });
    format!("AJ1-{}", b64_encode(compact.to_string().as_bytes()))
}

pub fn parse_share_code(code: &str) -> Result<Preset, String> {
    let body = code.trim().strip_prefix("AJ1-").ok_or("Share codes start with AJ1-")?;
    let bytes = b64_decode(body).ok_or("The code is damaged (bad characters).")?;
    let v: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| "The code is damaged.")?;
    let arr = v["p"].as_array().ok_or("The code has no profile.")?;
    let get = |i: usize| arr.get(i).and_then(|x| x.as_f64()).ok_or("The code has a broken number.");
    let profile = Profile { sens: get(0)?, yx: get(1)?, left: get(2)?, up: get(3)?, rotation: get(4)? };
    if !profile.is_finite() {
        return Err("The code has invalid numbers.".into());
    }
    let profile = profile.clamped(&crate::core::profile::Limits::default());
    Ok(Preset {
        name: v["n"].as_str().unwrap_or("Imported").chars().take(60).collect(),
        profile,
        notes: "Imported from a share code.".into(),
        game_id: v["g"].as_str().unwrap_or("").into(),
        created: now_stamp(),
        source: "imported".into(),
        measured_on: None,
        curve: None,
        flick: None,
        angle_snap: 0.0,
    })
}

// ------------------------------------------------------------------ time

#[cfg(windows)]
#[repr(C)]
struct SystemTime16 {
    year: u16,
    month: u16,
    dow: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    ms: u16,
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(st: *mut SystemTime16);
}

/// Local time as "YYYY-MM-DD HH:MM:SS".
pub fn now_stamp() -> String {
    #[cfg(windows)]
    {
        let mut st = SystemTime16 { year: 0, month: 0, dow: 0, day: 0, hour: 0, minute: 0, second: 0, ms: 0 };
        // SAFETY: GetLocalTime only writes the SYSTEMTIME struct we pass.
        unsafe { GetLocalTime(&mut st) };
        if st.year > 0 {
            return format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", st.year, st.month, st.day, st.hour, st.minute, st.second);
        }
    }
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Civil-from-days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", y, m, d, rem / 3600, rem % 3600 / 60, rem % 60)
}

#[cfg(test)]
mod profile_link_tests {
    use super::*;

    #[test]
    fn server_times_read_as_seconds_ago() {
        assert!(seconds_since_iso("nope").is_none());
        let s = seconds_since_iso("2026-01-01T00:00:00+00:00").unwrap();
        let s2 = seconds_since_iso("2026-01-01T01:00:00.5+01:00").unwrap();
        assert!((s - s2).abs() <= 1, "same moment in two time zones");
        assert_eq!(seconds_since_iso("2999-01-01T00:00:00Z"), Some(0), "the future reads as now");
        assert!(SocialPrefs::default().visible);
    }

    #[test]
    fn links_are_cleaned_to_safe_https() {
        assert_eq!(clean_link("https://discord.gg/abc").as_deref(), Some("https://discord.gg/abc"));
        assert_eq!(clean_link("http://youtube.com/@me").as_deref(), Some("https://youtube.com/@me"));
        assert_eq!(clean_link("  linktr.ee/FrSpeefe ").as_deref(), Some("https://linktr.ee/FrSpeefe"));
        for bad in ["javascript:alert(1)", "data:text/html,x", "file:///c:/x", "ftp://x.com", "https://", "https://localhost", "https://exa mple.com", "https://x..com", "https://a.b\"<", "https://1.2.3.4", ""] {
            assert_eq!(clean_link(bad), None, "{bad}");
        }
        assert_eq!(clean_link(&format!("https://x.com/{}", "a".repeat(300))), None);
        assert_eq!(link_label("https://www.youtube.com/@me"), "YouTube");
        assert_eq!(link_label("https://discord.gg/x"), "Discord");
        assert_eq!(link_label("https://my-site.dev/a"), "my-site.dev");
    }

    #[test]
    fn profile_pictures_stay_inside_their_folder() {
        let d = std::env::temp_dir().join(format!("aimjuster-profile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("settings.json"), r#"{"profile": {"avatar_file": "..\\..\\evil.png", "banner_file": "banner-1.gif", "links": [{"url": "javascript:x"}, {"url": "twitch.tv/me"}], "showcase": ["rank", "nope", "level"]}}"#).unwrap();
        let s = Settings::load(&d);
        assert_eq!(s.profile.avatar_file, "");
        assert_eq!(s.profile.banner_file, "banner-1.gif");
        assert_eq!(s.profile.links.len(), 1);
        assert_eq!(s.profile.links[0].url, "https://twitch.tv/me");
        assert_eq!(s.profile.showcase, vec!["rank".to_string(), "level".to_string()]);
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_blind_targets_stand_out_in_every_room() {
        // How each vision type sees a colour (Machado 2009, full severity, linear light).
        let see = |id: &str, c: [u8; 3]| {
            let m = match id {
                "red" => [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
                "green" => [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]],
                _ => [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]],
            };
            let l = c.map(|v| (v as f64 / 255.0).powf(2.2));
            let s = m.map(|r| (r[0] * l[0] + r[1] * l[1] + r[2] * l[2]).clamp(0.0, 1.0));
            0.2126 * s[0] + 0.7152 * s[1] + 0.0722 * s[2] + 0.05
        };
        for (id, ..) in RoomLook::VISION {
            for name in RoomLook::PRESETS {
                let r = RoomLook::preset(name);
                let t = see(id, r.vision_target(id).unwrap());
                for b in [Some(r.sky_top), Some(r.sky_bottom), r.ground].into_iter().flatten() {
                    let b = see(id, b);
                    let contrast = (t / b).max(b / t);
                    assert!(contrast >= 2.5, "{id} in {name}: {contrast:.2}");
                }
            }
        }
        assert!(RoomLook::default().vision_target("?").is_none());
    }

    #[test]
    fn updating_from_an_older_version_skips_the_new_quick_setup() {
        let d = std::env::temp_dir().join(format!("aimjuster-upgrade-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // A settings file as 1.1.1 wrote it: none of 1.2's fields.
        std::fs::write(d.join("settings.json"), r#"{"dpi": 1600.0, "game_id": "cs2", "game_sens": 1.2, "last_seen_version": "1.1.1", "tutorial_done": true}"#).unwrap();
        let s = Settings::load(&d);
        assert_eq!((s.dpi, s.game_id.as_str()), (1600.0, "cs2"), "old values kept");
        assert!(s.quick_setup_done, "no new quick setup for someone updating");
        assert_eq!(s.account_mode, AccountMode::Unset, "the welcome screen (optional account) still shows once");
        // A brand-new install gets the quick setup.
        let _ = std::fs::remove_file(d.join("settings.json"));
        assert!(!Settings::load(&d).quick_setup_done);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_imported_backup_cannot_point_aimjuster_at_a_program_or_leave_its_folder() {
        let d = std::env::temp_dir().join(format!("aimjuster-sec-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        // An absolute local folder on this system (Windows or Unix).
        let local = if cfg!(windows) { r"C:\Tools\RawAccel" } else { "/opt/rawaccel" };
        let mine = Settings { rawaccel_dir: local.into(), ..Settings::default() };
        mine.save(&d).unwrap();
        // A shared backup that tries to run writer.exe from a network share, with a session name
        // that tries to climb out of the sessions folder and a font path outside the fonts folder.
        let mut b = make_backup(&d);
        b.settings.rawaccel_dir = r"\\evil-share\x".into();
        b.settings.layout.font = r"file:..\..\x.ttf".into();
        b.settings.dpi = 1234.0;
        b.sessions = vec![Session { app_version: "1".into(), created: r"..\..\..\Windows\evil".into(), dpi: 800.0, game_id: "any".into(), deg_per_count: 0.03, fov_h: 103.0, trials: Vec::new(), result: None, measured_on: None }];
        restore_backup(&d, &b, true).unwrap();
        let s = Settings::load(&d);
        assert_eq!(s.rawaccel_dir, local, "this PC's Raw Accel folder is kept");
        assert_eq!(s.dpi, 1234.0, "the rest of the settings are imported");
        assert!(!s.layout.font.contains(".."), "font path refused");
        for p in list_sessions(&d) {
            assert_eq!(p.parent().unwrap(), sessions_dir(&d), "session stays in its folder");
        }
        // A settings file edited by hand to a share or a relative folder is dropped at load.
        for bad in [r"\\server\share", "relative\\dir", r"C:\a\..\b"] {
            let s = Settings { rawaccel_dir: bad.into(), ..Settings::default() };
            s.save(&d).unwrap();
            assert_eq!(Settings::load(&d).rawaccel_dir, "", "{bad} refused");
        }
        assert!(safe_local_dir(if cfg!(windows) { r"C:\Program Files\RawAccel" } else { "/usr/local/rawaccel" }));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_damaged_settings_file_falls_back_to_the_last_good_copy() {
        let d = std::env::temp_dir().join(format!("aimjuster-crash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut s = Settings { dpi: 1600.0, ..Settings::default() };
        s.save(&d).unwrap();
        s.dpi = 3200.0;
        s.save(&d).unwrap(); // the 1600 version is now the .bak
        assert_eq!(Settings::load(&d).dpi, 3200.0);
        // A power cut left a cut-off file: the last good copy is used instead of the defaults.
        std::fs::write(d.join("settings.json"), "{\"dpi\": 32").unwrap();
        assert_eq!(Settings::load(&d).dpi, 1600.0);
        // An empty file (written but never flushed) too.
        std::fs::write(d.join("settings.json"), "").unwrap();
        assert_eq!(Settings::load(&d).dpi, 1600.0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn share_code_round_trip() {
        let p = Preset { name: "My flicks ✓".into(), profile: Profile { sens: 0.97, yx: 0.93, left: 1.04, up: 0.98, rotation: -1.2 }, notes: String::new(), game_id: "cs2".into(), created: String::new(), source: "calibration".into(), measured_on: None, curve: None, flick: None, angle_snap: 0.0 };
        let code = share_code(&p);
        assert!(code.starts_with("AJ1-"));
        let back = parse_share_code(&code).unwrap();
        assert_eq!(back.name, p.name);
        assert_eq!(back.game_id, "cs2");
        assert!((back.profile.left - 1.04).abs() < 1e-12 && (back.profile.rotation + 1.2).abs() < 1e-12);
        assert!(parse_share_code("AJ1-%%%").is_err());
        assert!(parse_share_code("hello").is_err());
    }

    #[test]
    fn b64_all_lengths() {
        for n in 0..40u8 {
            let data: Vec<u8> = (0..n).map(|i| i.wrapping_mul(37).wrapping_add(n)).collect();
            assert_eq!(b64_decode(&b64_encode(&data)).unwrap_or_default(), data, "len {n}");
        }
    }

    #[test]
    fn presets_and_settings_persist() {
        let dir = std::env::temp_dir().join(format!("aimjuster-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = Settings::default();
        s.dpi = 1600.0;
        s.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir).dpi, 1600.0);
        let p = Preset { name: "Test A".into(), profile: Profile { yx: 0.9, ..Profile::IDENTITY }, notes: "n".into(), game_id: String::new(), created: now_stamp(), source: "manual".into(), measured_on: None, curve: None, flick: None, angle_snap: 0.0 };
        save_preset(&dir, &p).unwrap();
        let all = load_presets(&dir);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0], p);
        delete_preset(&dir, "Test A").unwrap();
        assert!(load_presets(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn backup_round_trip() {
        let a = std::env::temp_dir().join(format!("aimjuster-bk-a-{}", std::process::id()));
        let b = std::env::temp_dir().join(format!("aimjuster-bk-b-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&b);
        let mut s = Settings::default();
        s.dpi = 1234.0;
        s.save(&a).unwrap();
        save_preset(&a, &Preset { name: "Mine".into(), profile: Profile { up: 0.95, ..Profile::IDENTITY }, notes: String::new(), game_id: String::new(), created: now_stamp(), source: "manual".into(), measured_on: None, curve: None, flick: None, angle_snap: 0.0 }).unwrap();
        save_session(&a, &Session { app_version: "1".into(), created: "2026-11-28 10:00:00".into(), dpi: 800.0, game_id: "any".into(), deg_per_count: 0.03, fov_h: 103.0, trials: Vec::new(), result: None, measured_on: None }).unwrap();
        let bk = make_backup(&a);
        let file = a.join("backup.json");
        write_json(&file, &bk).unwrap();
        let report = restore_backup(&b, &load_backup(&file).unwrap(), true).unwrap();
        assert!(report.contains("1 presets") && report.contains("1 sessions"), "{report}");
        assert_eq!(Settings::load(&b).dpi, 1234.0);
        assert_eq!(load_presets(&b)[0].name, "Mine");
        assert_eq!(list_sessions(&b).len(), 1);
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&b);
    }

    #[test]
    fn stamp_looks_right() {
        let s = now_stamp();
        assert_eq!(s.len(), 19, "{s}");
        assert!(s.starts_with("20"));
    }
}
