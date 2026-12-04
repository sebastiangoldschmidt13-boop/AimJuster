// SPDX-License-Identifier: MIT
//! Extra tools: the mouse drivers that carry AimJuster's corrections into games.
//!
//! - Raw Accel (free, MIT, Microsoft-signed driver): install from its official GitHub release
//!   (checksum from GitHub and the driver's Microsoft signature checked first; Windows asks the
//!   player for administrator permission), open, uninstall.
//! - Settings come back after a restart: Raw Accel's driver forgets them when Windows starts, so
//!   AimJuster runs `writer.exe settings.json` each time it starts.
//! - Driver test: proves on the player's own PC that Raw Accel really changes what games get.
//!   It scales vertical speed for a few seconds while the player moves the mouse in circles and
//!   compares raw input before and during; the player's file is put back after.

use super::theme::*;
use super::App;
use aimjuster::core::rawaccel::{self, DriverStatus};
use egui::RichText;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::Instant;

pub const RAWACCEL_RELEASES: &str = "https://github.com/RawAccelOfficial/rawaccel/releases/latest";
pub const CUSTOM_CURVE_SITE: &str = "https://mouseacceleration.com/";

/// Where AimJuster puts Raw Accel (next to its own install).
pub fn rawaccel_home() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("Programs").join("RawAccel")
}

#[cfg(windows)]
fn hidden(cmd: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}
#[cfg(not(windows))]
fn hidden(_cmd: &mut std::process::Command) {}

/// Run a PowerShell script (written to a temp file) without a console window; its last output
/// line is the result, a thrown error becomes Err.
pub(crate) fn run_ps(script: &str) -> Result<String, String> {
    let path = std::env::temp_dir().join(format!("aimjuster-tool-{}.ps1", std::process::id()));
    // UTF-8 with BOM so Windows PowerShell 5.1 reads non-ASCII paths right.
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(script.as_bytes());
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(&path);
    hidden(&mut cmd);
    let out = cmd.output().map_err(|e| format!("Couldn't start PowerShell: {e}"));
    let _ = std::fs::remove_file(&path);
    let out = out?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        Ok(stdout.lines().last().unwrap_or("").to_string())
    } else {
        let first = stderr.lines().find(|l| !l.trim().is_empty()).unwrap_or("PowerShell failed").to_string();
        Err(if first.contains("canceled by the user") { "Windows' administrator prompt was declined; nothing was installed.".into() } else { first })
    }
}

const INSTALL_PS: &str = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$h = @{ 'User-Agent' = 'AimJuster' }
$rel = Invoke-RestMethod 'https://api.github.com/repos/RawAccelOfficial/rawaccel/releases/latest' -Headers $h
$a = $rel.assets | Where-Object { $_.name -like 'RawAccel_*.zip' } | Select-Object -First 1
if (-not $a) { throw 'The latest Raw Accel release has no download.' }
if (-not $a.digest) { throw 'GitHub gave no checksum for the download, so it was not installed.' }
$want = ($a.digest -replace '^sha256:', '').ToLower()
$tmp = Join-Path $env:TEMP ('aimjuster-rawaccel-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $tmp | Out-Null
try {
  $zip = Join-Path $tmp $a.name
  Invoke-WebRequest $a.browser_download_url -OutFile $zip -UseBasicParsing
  $got = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
  if ($got -ne $want) { throw "The download's checksum doesn't match GitHub's, so it was not installed." }
  Expand-Archive $zip (Join-Path $tmp 'x')
  $inst = Get-ChildItem (Join-Path $tmp 'x') -Recurse -Filter installer.exe | Select-Object -First 1
  if (-not $inst) { throw 'The download has no installer.exe.' }
  $root = $inst.Directory.FullName
  $sig = Get-AuthenticodeSignature (Join-Path $root 'driver\rawaccel.sys')
  if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notlike '*Microsoft*') { throw 'The driver is not Microsoft-signed, so it was not installed.' }
  $dst = Join-Path $env:LOCALAPPDATA 'Programs\RawAccel'
  if (Get-Process installer, uninstaller, rawaccel -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -like '*RawAccel*' -or $_.ProcessName -eq 'rawaccel' }) { throw 'A Raw Accel window (installer, uninstaller or Raw Accel itself) is still open: close it and try again.' }
  New-Item -ItemType Directory $dst -Force | Out-Null
  Copy-Item (Join-Path $root '*') $dst -Recurse -Force
  Start-Process (Join-Path $dst 'installer.exe') -WorkingDirectory $dst -Verb RunAs -Wait
  "OK|$dst|$($rel.tag_name)"
} finally {
  Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
"#;

const VBCABLE_PS: &str = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$tmp = Join-Path $env:TEMP ('aimjuster-vbcable-' + [guid]::NewGuid().ToString('N'))
$x = Join-Path $tmp 'x'
New-Item -ItemType Directory $x -Force | Out-Null
try {
  $dl = Join-Path $env:USERPROFILE 'Downloads'
  $found = Get-ChildItem $dl -Recurse -Depth 3 -Filter 'VBCABLE_Setup_x64.exe' -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
  $zip = Get-ChildItem $dl -Filter 'VBCABLE_Driver_Pack*.zip' -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
  if ($found) {
    Copy-Item (Join-Path $found.Directory.FullName '*') $x -Recurse -Force
    $source = 'your Downloads folder'
  } elseif ($zip) {
    Expand-Archive $zip.FullName $x
    $source = $zip.Name + ' in Downloads'
  } else {
    $page = Invoke-WebRequest 'https://vb-audio.com/Cable/' -UseBasicParsing -Headers @{ 'User-Agent' = 'Mozilla/5.0 AimJuster' }
    $links = [regex]::Matches($page.Content, 'https://download\.vb-audio\.com/Download_CABLE/VBCABLE_Driver_Pack(\d+)\.zip') | Sort-Object { [int]$_.Groups[1].Value } -Descending
    if (-not $links -or $links.Count -eq 0) { throw "Couldn't find the VB-CABLE download on vb-audio.com." }
    $url = $links[0].Value
    $z = Join-Path $tmp 'vbcable.zip'
    Invoke-WebRequest $url -OutFile $z -UseBasicParsing -Headers @{ 'User-Agent' = 'Mozilla/5.0 AimJuster' }
    Expand-Archive $z $x
    $source = 'vb-audio.com'
  }
  $exe = Get-ChildItem $x -Recurse -Filter 'VBCABLE_Setup_x64.exe' | Select-Object -First 1
  if (-not $exe) { throw 'The VB-CABLE package has no VBCABLE_Setup_x64.exe.' }
  $sig = Get-AuthenticodeSignature $exe.FullName
  if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch 'Vincent Burel|VB-Audio') { throw "The installer isn't signed by VB-Audio, so it wasn't run." }
  Start-Process $exe.FullName -WorkingDirectory $exe.Directory.FullName -Verb RunAs -Wait
  "OK|$source"
} finally {
  Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
"#;

/// VB-CABLE (the free virtual microphone) in one click: a copy already in Downloads is used if
/// there is one, otherwise the newest Windows pack is downloaded from vb-audio.com; the installer
/// must be validly signed by VB-Audio; then VB-Audio's own installer runs with Windows'
/// administrator prompt (press "Install Driver"). A restart finishes it. Ok = where it came from.
pub fn install_vbcable() -> Result<String, String> {
    let line = run_ps(VBCABLE_PS)?;
    match line.split_once('|') {
        Some(("OK", src)) => Ok(src.to_string()),
        _ => Err(format!("Unexpected installer result: {line}")),
    }
}

/// Download the latest official Raw Accel, check it, copy it to Programs\RawAccel and run its
/// installer (Windows asks the player for administrator permission). Ok: (folder, version).
pub fn install_rawaccel() -> Result<(PathBuf, String), String> {
    let line = run_ps(INSTALL_PS)?;
    let mut parts = line.split('|');
    match (parts.next(), parts.next(), parts.next()) {
        (Some("OK"), Some(dir), Some(ver)) => Ok((PathBuf::from(dir), ver.to_string())),
        _ => Err(format!("Unexpected installer result: {line}")),
    }
}

/// Raw Accel's own uninstaller (administrator prompt; a restart finishes it).
pub fn uninstall_rawaccel(dir: &Path) -> Result<(), String> {
    let exe = dir.join("uninstaller.exe");
    if !exe.is_file() {
        return Err(format!("No uninstaller.exe in {}", dir.display()));
    }
    let script = format!("$ErrorActionPreference='Stop'; Start-Process '{}' -WorkingDirectory '{}' -Verb RunAs -Wait; 'OK'", exe.display().to_string().replace('\'', "''"), dir.display().to_string().replace('\'', "''"));
    run_ps(&script).map(|_| ())
}

/// Open Raw Accel's own window.
pub fn open_rawaccel(dir: &Path) -> Result<(), String> {
    std::process::Command::new(dir.join("rawaccel.exe")).current_dir(dir).spawn().map(|_| ()).map_err(|e| format!("Couldn't open Raw Accel: {e}"))
}

/// Put the saved settings back into the driver (it forgets them at every Windows start). Runs in
/// the background; does nothing unless the driver runs and the folder has a settings.json.
pub fn reapply_in_background(dir: PathBuf) {
    if rawaccel::driver_status() != DriverStatus::Running || !dir.join("settings.json").is_file() || !dir.join("writer.exe").is_file() {
        return;
    }
    let _ = std::thread::Builder::new().name("aimjuster-reapply".into()).spawn(move || {
        let _ = rawaccel::activate(&dir);
    });
}

// ---------------------------------------------------------------------------- writing to Raw Accel

/// Write `text` as settings.json and activate it; the first AimJuster write keeps a backup.
fn save_and_activate(file: &rawaccel::RaFile, dir: &Path) -> Result<(), String> {
    if rawaccel::backups(dir).is_empty() {
        rawaccel::save_with_backup(file, &aimjuster::core::store::now_stamp().replace([':', ' '], "-"))?;
    } else {
        let text = serde_json::to_string_pretty(&file.json).map_err(|e| e.to_string())?;
        std::fs::write(&file.path, text).map_err(|e| format!("Couldn't write {}: {e}", file.path.display()))?;
    }
    rawaccel::activate(dir)
}

/// Every kind of setting AimJuster writes, sent through AimJuster's own writing code to the real
/// Raw Accel (`--rawaccel-check <dir>`, and Check everything when the driver runs): direction
/// values with straight lines, the distance correction (power mode), and a flick curve (look-up
/// table). Mild values, a second or two each; the player's file and settings come back at the end.
pub fn rawaccel_format_check(dir: &Path) -> Result<String, String> {
    use aimjuster::core::curve::SpeedCurve;
    use aimjuster::core::profile::Profile;
    use aimjuster::core::switcher::{write_rawaccel, DriverValues};
    if rawaccel::driver_status() != DriverStatus::Running {
        return Err("Raw Accel's driver isn't running.".into());
    }
    let path = dir.join("settings.json");
    let original = std::fs::read_to_string(&path).map_err(|e| format!("Can't read {}: {e}", path.display()))?;
    let flick = aimjuster::core::flick::presets()[1].2;
    let variants = [
        ("direction values + straight lines", DriverValues { profile: Profile { yx: 0.97, left: 1.02, up: 0.99, rotation: 0.5, ..Profile::IDENTITY }, curve: None, flick: None, angle_snap: 3.0 }),
        ("distance correction (power curve)", DriverValues { profile: Profile::IDENTITY, curve: Some(SpeedCurve { exponent: 0.3, scale: 0.4, floor: 0.75, cap: 1.5 }), flick: None, angle_snap: 0.0 }),
        ("flick curve (look-up table)", DriverValues { profile: Profile::IDENTITY, curve: None, flick: Some(flick), angle_snap: 0.0 }),
    ];
    let mut lines = Vec::new();
    let mut fail = None;
    for (name, v) in variants {
        let r = rawaccel::load(&path).and_then(|mut f| {
            write_rawaccel(&mut f, 0, &v, None)?;
            let text = serde_json::to_string_pretty(&f.json).map_err(|e| e.to_string())?;
            std::fs::write(&path, text).map_err(|e| e.to_string())?;
            rawaccel::activate(dir)
        });
        match r {
            Ok(()) => lines.push(format!("{name}: accepted by Raw Accel's writer and sent to the driver")),
            Err(e) => {
                lines.push(format!("{name}: REJECTED ({e})"));
                fail.get_or_insert(name);
            }
        }
        // Put the original back between variants so each starts from the player's file.
        let _ = std::fs::write(&path, &original);
    }
    // Training rounds: the neutral values from a separate file, settings.json untouched.
    let neutral = rawaccel::load(&path).and_then(|mut f| {
        write_rawaccel(&mut f, 0, &aimjuster::core::switcher::OFF, None)?;
        f.json["profiles"][0][rawaccel::K_ACCEL] = rawaccel::default_settings("1.7.1")["profiles"][0][rawaccel::K_ACCEL].clone();
        let text = serde_json::to_string_pretty(&f.json).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(NEUTRAL_FILE), text).map_err(|e| e.to_string())?;
        rawaccel::activate_file(dir, NEUTRAL_FILE)
    });
    let _ = std::fs::remove_file(dir.join(NEUTRAL_FILE));
    // The curve hand test's file: a table on horizontal only, "by component".
    let by_component = rawaccel::load(&path).and_then(|mut f| {
        let plain = rawaccel::default_settings("1.7.1")["profiles"][0][rawaccel::K_ACCEL].clone();
        write_rawaccel(&mut f, 0, &aimjuster::core::switcher::OFF, None)?;
        rawaccel::patch_lut(&mut f, 0, &aimjuster::core::flick::Gain::new(None, Some(flick)).table(64))?;
        f.json["profiles"][0]["Vertical accel parameters"] = plain;
        f.json["profiles"][0]["Input speed calculation parameters"]["Whole/combined accel (set false for 'by component' mode)"] = serde_json::json!(false);
        let text = serde_json::to_string_pretty(&f.json).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(CURVE_TEST_FILE), text).map_err(|e| e.to_string())?;
        rawaccel::activate_file(dir, CURVE_TEST_FILE)
    });
    let _ = std::fs::remove_file(dir.join(CURVE_TEST_FILE));
    match by_component {
        Ok(()) => lines.push("curve hand test file (horizontal only, by component): accepted".into()),
        Err(e) => {
            lines.push(format!("curve hand test file: REJECTED ({e})"));
            fail.get_or_insert("curve test file");
        }
    }
    match neutral {
        Ok(()) => lines.push("neutral file for training rounds: accepted, settings.json untouched".into()),
        Err(e) => {
            lines.push(format!("neutral file for training rounds: REJECTED ({e})"));
            fail.get_or_insert("neutral file");
        }
    }
    let restored = rawaccel::activate(dir);
    lines.push(match &restored {
        Ok(()) => "your own settings.json written back and active again".to_string(),
        Err(e) => format!("putting your settings back failed: {e}"),
    });
    match (fail, restored) {
        (None, Ok(())) => Ok(lines.join("\n")),
        (Some(n), _) => Err(format!("Raw Accel rejected the {n}.\n{}", lines.join("\n"))),
        (None, Err(_)) => Err(lines.join("\n")),
    }
}

impl App {
    /// The player's own Raw Accel acceleration, saved the first time AimJuster writes (never a
    /// table AimJuster wrote itself).
    pub fn own_accel_for(&mut self, f: &rawaccel::RaFile, idx: usize) -> Option<serde_json::Value> {
        if self.settings.rawaccel_own_accel.is_none() && rawaccel::accel_mode(f, idx) != "lut" {
            self.settings.rawaccel_own_accel = aimjuster::core::switcher::accel_section(f, idx);
            self.save_settings();
        }
        self.settings.rawaccel_own_accel.clone()
    }

    /// Send the active preset (direction values, distance correction, flick curve, straight
    /// lines) to Raw Accel now. None: nothing to do (Raw Accel not set up or not running, or game
    /// mode already handles the driver).
    pub fn push_active_to_rawaccel(&mut self) -> Option<Result<(), String>> {
        // The screenshot tour and a running training round never write to the real driver.
        if self.live.is_some() || self.tour.is_some() || self.driver_held {
            return None;
        }
        let dir = PathBuf::from(self.settings.rawaccel_dir.trim());
        if self.settings.rawaccel_dir.trim().is_empty() || !dir.join("writer.exe").is_file() || rawaccel::driver_status() != DriverStatus::Running {
            return None;
        }
        let idx = self.settings.rawaccel_profile;
        let r = rawaccel::load(&dir.join("settings.json")).and_then(|mut f| {
            let own = self.own_accel_for(&f, idx);
            aimjuster::core::switcher::write_rawaccel(&mut f, idx, &aimjuster::core::switcher::driver_values(&self.active), own.as_ref())?;
            save_and_activate(&f, &dir)
        });
        self.reload_rawaccel();
        Some(r)
    }

    /// While a training round runs, Raw Accel goes neutral (no direction values, no curve, no
    /// straight lines) and game mode pauses: the round reads your raw hand and applies the preset
    /// in software, so calibration measures you and practice feels like the game, not doubled.
    /// The neutral values go in a separate file; settings.json stays untouched, so even a crash
    /// mid-round is undone at the next start.
    pub fn hold_driver_neutral(&mut self) {
        if self.driver_held || self.tour.is_some() {
            return;
        }
        let dir = PathBuf::from(self.settings.rawaccel_dir.trim());
        if self.settings.rawaccel_dir.trim().is_empty() || !dir.join("settings.json").is_file() || rawaccel::driver_status() != DriverStatus::Running {
            return;
        }
        if let Some(l) = self.live.take() {
            l.stop(); // game mode puts the driver back as it found it
            self.live_paused = true;
        }
        let idx = self.settings.rawaccel_profile;
        let r = rawaccel::load(&dir.join("settings.json")).and_then(|mut f| {
            aimjuster::core::switcher::write_rawaccel(&mut f, idx, &aimjuster::core::switcher::OFF, None)?;
            // Always plain: no acceleration at all, whatever the player had.
            let plain = rawaccel::default_settings("1.7.1")["profiles"][0].get(rawaccel::K_ACCEL).cloned().ok_or("no default accel section")?;
            f.json["profiles"][idx][rawaccel::K_ACCEL] = plain;
            let text = serde_json::to_string_pretty(&f.json).map_err(|e| e.to_string())?;
            std::fs::write(dir.join(NEUTRAL_FILE), text).map_err(|e| e.to_string())?;
            rawaccel::activate_file(&dir, NEUTRAL_FILE)
        });
        match r {
            Ok(()) => self.driver_held = true,
            Err(e) => {
                self.toast(format!("Couldn't set Raw Accel neutral for the round: {e}"), WARN);
                if self.live_paused {
                    self.live_paused = false;
                    self.sync_live();
                }
            }
        }
    }

    /// End of the round: the player's own settings.json back into the driver, game mode back on.
    pub fn release_driver(&mut self) {
        if !self.driver_held {
            return;
        }
        self.driver_held = false;
        let dir = PathBuf::from(self.settings.rawaccel_dir.trim());
        if let Err(e) = rawaccel::activate(&dir) {
            self.toast(format!("Couldn't put your Raw Accel settings back: {e}. Open Extra tools and press Refresh, or restart AimJuster."), BAD);
        }
        let _ = std::fs::remove_file(dir.join(NEUTRAL_FILE));
        if self.live_paused {
            self.live_paused = false;
            self.sync_live();
        }
    }
}

/// The temporary neutral settings file used while a training round runs.
pub const NEUTRAL_FILE: &str = "aimjuster-neutral.json";

// ---------------------------------------------------------------------------- driver test

/// Phase 1: vertical speed x this through Raw Accel's direction values.
pub const TEST_FACTOR: f64 = 0.4;
/// Phase 2: every movement x this through a speed table (the flick-curve path), with vertical
/// set to 1 / this so only horizontal movement shrinks: the vertical/horizontal ratio grows by
/// 1 / this.
pub const TABLE_FACTOR: f64 = 0.4;
const WARMUP: f64 = 0.8;
const MEASURE: f64 = 3.0;
/// Raw Accel waits about a second before new settings take effect.
const SETTLE: f64 = 1.4;

#[derive(Debug, Clone, PartialEq)]
pub enum TestOutcome {
    /// Both phases changed movement by the expected factors: the driver and the flick-curve table
    /// really change what games get.
    Works { ratio: f64, table_ratio: f64 },
    /// Nothing changed: the driver doesn't touch the mouse (not started, or another driver first).
    NoEffect { ratio: f64 },
    /// Direction values work, but the speed table (flick curve) didn't change movement.
    TableNoEffect { ratio: f64, table_ratio: f64 },
    /// Too little movement, or too uneven to tell.
    Unclear(String),
    Failed(String),
}

enum Stage {
    Baseline { from: f64 },
    Switching { phase: usize, rx: Receiver<Result<(), String>> },
    Settling { phase: usize, until: f64 },
    Measure { phase: usize, from: f64 },
    Restoring { rx: Receiver<Result<(), String>> },
    Done,
}

pub struct DriverTest {
    cap: super::rawinput::RawCapture,
    dir: PathBuf,
    original: String,
    /// settings.json text of each phase.
    phases: [String; 2],
    started: Instant,
    stage: Stage,
    /// Sums of |dx|, |dy| from real mice (software-sent moves don't pass the driver): baseline,
    /// phase 1, phase 2.
    sums: [(f64, f64); 3],
    pub outcome: Option<TestOutcome>,
    restored: bool,
}

fn write_and_activate(dir: PathBuf, text: String) -> Receiver<Result<(), String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let r = std::fs::write(dir.join("settings.json"), text).map_err(|e| e.to_string()).and_then(|_| rawaccel::activate(&dir));
        let _ = tx.send(r);
    });
    rx
}

/// How the vertical/horizontal ratio changed from `a` to `b` (sums of |dx|, |dy|).
fn ratio(a: (f64, f64), b: (f64, f64)) -> f64 {
    (b.1 / b.0) / (a.1 / a.0)
}

/// Pure decision from the three measurements, kept apart for testing.
pub fn judge(base: (f64, f64), p1: (f64, f64), p2: (f64, f64)) -> TestOutcome {
    const MIN: f64 = 400.0;
    if [base, p1, p2].iter().any(|s| s.0 < MIN || s.1 < MIN) {
        return TestOutcome::Unclear(format!(
            "Not enough movement on both axes (counts: before {:.0}/{:.0}, phase 1 {:.0}/{:.0}, phase 2 {:.0}/{:.0}). Move in big circles the whole time.",
            base.0, base.1, p1.0, p1.1, p2.0, p2.1
        ));
    }
    let r1 = ratio(base, p1);
    let r2 = ratio(base, p2);
    let near = |r: f64, want: f64| (r / want).ln().abs() < 1.45f64.ln();
    let unchanged = |r: f64| r > 0.8 && r < 1.25;
    let want2 = 1.0 / TABLE_FACTOR;
    if near(r1, TEST_FACTOR) && near(r2, want2) {
        TestOutcome::Works { ratio: r1, table_ratio: r2 }
    } else if unchanged(r1) && unchanged(r2) {
        TestOutcome::NoEffect { ratio: r1 }
    } else if near(r1, TEST_FACTOR) && unchanged(r2) {
        TestOutcome::TableNoEffect { ratio: r1, table_ratio: r2 }
    } else {
        TestOutcome::Unclear(format!("Movement changed by x{r1:.2} (expected x{TEST_FACTOR}) and x{r2:.2} (expected x{want2:.1}). Your circles may have changed shape; try again with steady circles."))
    }
}

impl DriverTest {
    /// Start the test on the Raw Accel folder `dir`, profile `index`.
    pub fn start(dir: &Path, index: usize) -> Result<DriverTest, String> {
        if rawaccel::driver_status() != DriverStatus::Running {
            return Err("Raw Accel's driver isn't running yet (restart Windows after installing).".into());
        }
        let path = dir.join("settings.json");
        let original = std::fs::read_to_string(&path).map_err(|e| format!("Can't read {}: {e}", path.display()))?;
        let yx_now = |f: &rawaccel::RaFile| f.json["profiles"].get(index).and_then(|p| p.get(rawaccel::K_YX)).and_then(|v| v.as_f64()).unwrap_or(1.0);
        // Phase 1: direction values (vertical x0.4).
        let mut f1 = rawaccel::load(&path)?;
        let yx = yx_now(&f1);
        f1.json["profiles"].get_mut(index).ok_or("That Raw Accel profile doesn't exist.")?[rawaccel::K_YX] = serde_json::json!(yx * TEST_FACTOR);
        // Phase 2: the speed table AimJuster writes for flick curves, flat at x0.4, with vertical
        // x2.5 so only horizontal shrinks.
        let mut f2 = rawaccel::load(&path)?;
        rawaccel::patch_lut(&mut f2, index, &[(0.01, TABLE_FACTOR), (1000.0, TABLE_FACTOR)])?;
        f2.json["profiles"][index][rawaccel::K_YX] = serde_json::json!(yx / TABLE_FACTOR);
        let text = |f: &rawaccel::RaFile| serde_json::to_string_pretty(&f.json).map_err(|e| e.to_string());
        let phases = [text(&f1)?, text(&f2)?];
        let cap = super::rawinput::RawCapture::start()?;
        Ok(DriverTest { cap, dir: dir.to_path_buf(), original, phases, started: Instant::now(), stage: Stage::Baseline { from: WARMUP }, sums: [(0.0, 0.0); 3], outcome: None, restored: false })
    }

    fn t(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn restore_now(&mut self) {
        self.stage = Stage::Restoring { rx: write_and_activate(self.dir.clone(), self.original.clone()) };
    }

    /// One frame: read the mouse, move through the stages. Returns a short status line.
    pub fn step(&mut self) -> String {
        let t = self.t();
        let events: Vec<_> = self.cap.drain().into_iter().filter(|e| e.device != 0).collect();
        let add = |slot: usize, sums: &mut [(f64, f64); 3]| {
            for e in &events {
                sums[slot].0 += (e.dx as f64).abs();
                sums[slot].1 += (e.dy as f64).abs();
            }
        };
        match &mut self.stage {
            Stage::Baseline { from } => {
                if t < *from {
                    return "Start moving your mouse in big, steady circles…".into();
                }
                let end = *from + MEASURE;
                add(0, &mut self.sums);
                if t >= end {
                    self.stage = Stage::Switching { phase: 0, rx: write_and_activate(self.dir.clone(), self.phases[0].clone()) };
                }
                format!("1/3 Measuring your normal movement… keep circling ({:.0} s)", (end - t).max(0.0).ceil())
            }
            Stage::Switching { phase, rx } => {
                let phase = *phase;
                match rx.try_recv() {
                    Ok(Ok(())) => {
                        self.stage = Stage::Settling { phase, until: t + SETTLE };
                        "Test setting sent to the driver… keep circling".into()
                    }
                    Ok(Err(e)) => {
                        self.outcome = Some(TestOutcome::Failed(e));
                        self.restore_now();
                        "Putting your settings back…".into()
                    }
                    Err(_) => "Test setting going to the driver… keep circling".into(),
                }
            }
            Stage::Settling { phase, until } => {
                if t >= *until {
                    self.stage = Stage::Measure { phase: *phase, from: t };
                }
                "Waiting for the driver to switch (it delays changes by a second)… keep circling".into()
            }
            Stage::Measure { phase, from } => {
                let (phase, end) = (*phase, *from + MEASURE);
                add(phase + 1, &mut self.sums);
                if t >= end {
                    if phase == 0 {
                        self.stage = Stage::Switching { phase: 1, rx: write_and_activate(self.dir.clone(), self.phases[1].clone()) };
                    } else {
                        self.outcome = Some(judge(self.sums[0], self.sums[1], self.sums[2]));
                        self.restore_now();
                    }
                }
                let left = (end - t).max(0.0).ceil();
                if phase == 0 {
                    format!("2/3 Vertical movement x{TEST_FACTOR} through Raw Accel… keep circling ({left:.0} s)")
                } else {
                    format!("3/3 Horizontal movement x{TABLE_FACTOR} through the flick-curve table… keep circling ({left:.0} s)")
                }
            }
            Stage::Restoring { rx } => match rx.try_recv() {
                Ok(r) => {
                    self.restored = true;
                    if let Err(e) = r {
                        self.outcome = Some(TestOutcome::Failed(format!("Couldn't put your settings back: {e}. Your file is unchanged on disk; open Raw Accel and press Apply.")));
                    }
                    self.stage = Stage::Done;
                    "Done".into()
                }
                Err(_) => "Putting your settings back…".into(),
            },
            Stage::Done => "Done".into(),
        }
    }

    pub fn done(&self) -> bool {
        matches!(self.stage, Stage::Done)
    }

    /// If the window closes mid-test, put the player's settings back now.
    pub fn abort(&mut self) {
        if !self.restored {
            let _ = std::fs::write(self.dir.join("settings.json"), &self.original);
            let _ = rawaccel::activate(&self.dir);
            self.restored = true;
        }
    }
}

impl Drop for DriverTest {
    fn drop(&mut self) {
        self.abort();
    }
}

// ---------------------------------------------------------------------------- curve test

/// The temporary file the curve test activates (settings.json stays untouched).
pub const CURVE_TEST_FILE: &str = "aimjuster-curvetest.json";
const CURVE_MEASURE: f64 = 6.0;

#[derive(Debug, Clone, PartialEq)]
pub enum CurveOutcome {
    /// Per speed: (speed counts/ms, measured multiplier, what the curve should give).
    Works(Vec<(f64, f64, f64)>),
    NoEffect(Vec<(f64, f64, f64)>),
    Unclear(String, Vec<(f64, f64, f64)>),
    Failed(String),
}

enum CStage {
    Switch { phase: u8, rx: Receiver<Result<(), String>> },
    Settle { phase: u8, until: f64 },
    Measure { phase: u8, from: f64 },
    Restore { rx: Receiver<Result<(), String>> },
    Done,
}

/// Hand test of the flick curve through the real driver (see `core::flick::measured_gain`).
pub struct CurveTest {
    cap: super::rawinput::RawCapture,
    dir: PathBuf,
    texts: [String; 2],
    gain: aimjuster::core::flick::Gain,
    started: Instant,
    stage: CStage,
    win: (f64, f64, f64),
    samples: [Vec<(f64, f64)>; 2],
    pub outcome: Option<CurveOutcome>,
    restored: bool,
}

fn write_file_and_activate(dir: PathBuf, name: &'static str, text: String) -> Receiver<Result<(), String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let r = std::fs::write(dir.join(name), text).map_err(|e| e.to_string()).and_then(|_| rawaccel::activate_file(&dir, name));
        let _ = tx.send(r);
    });
    rx
}

/// Judge measured vs expected multipliers.
pub fn judge_curve(points: Vec<(f64, f64, f64)>) -> CurveOutcome {
    if points.len() < 2 {
        return CurveOutcome::Unclear("Not enough movement to measure.".into(), points);
    }
    let mut errs: Vec<f64> = points.iter().map(|(_, m, e)| (m / e - 1.0).abs()).collect();
    errs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = errs[errs.len() / 2];
    let (e_lo, e_hi) = (points.first().unwrap().2, points.last().unwrap().2);
    let (m_lo, m_hi) = (points.first().unwrap().1, points.last().unwrap().1);
    let expected_change = e_hi / e_lo;
    let measured_change = m_hi / m_lo;
    let flat_measured = points.iter().all(|(_, m, _)| (m - 1.0).abs() < 0.06);
    let curve_varies = (expected_change - 1.0).abs() > 0.12;
    let follows = !curve_varies || (measured_change - 1.0).signum() == (expected_change - 1.0).signum() && (measured_change - 1.0).abs() >= (expected_change - 1.0).abs() * 0.5;
    if median < 0.15 && follows {
        CurveOutcome::Works(points)
    } else if flat_measured && points.iter().any(|(_, _, e)| (e - 1.0).abs() > 0.08) {
        CurveOutcome::NoEffect(points)
    } else {
        CurveOutcome::Unclear("The measured multipliers don't match the curve closely. Move the same way in both parts (big slow circles and fast small ones, mixed) and try again.".into(), points)
    }
}

impl CurveTest {
    pub fn start(dir: &Path, index: usize, gain: aimjuster::core::flick::Gain) -> Result<CurveTest, String> {
        use aimjuster::core::switcher::{write_rawaccel, OFF};
        if rawaccel::driver_status() != DriverStatus::Running {
            return Err("Raw Accel's driver isn't running.".into());
        }
        if !gain.is_some() {
            return Err("The active preset has no flick curve or distance correction to test.".into());
        }
        let path = dir.join("settings.json");
        let plain = rawaccel::default_settings("1.7.1")["profiles"][0][rawaccel::K_ACCEL].clone();
        // Baseline: everything neutral.
        let mut base = rawaccel::load(&path)?;
        write_rawaccel(&mut base, index, &OFF, None)?;
        base.json["profiles"][index][rawaccel::K_ACCEL] = plain.clone();
        // Test: the same, plus the curve on horizontal movement only ("by component").
        let mut test = base.clone();
        rawaccel::patch_lut(&mut test, index, &gain.table(64))?;
        let prof = &mut test.json["profiles"][index];
        prof["Vertical accel parameters"] = plain;
        prof["Input speed calculation parameters"]["Whole/combined accel (set false for 'by component' mode)"] = serde_json::json!(false);
        let text = |f: &rawaccel::RaFile| serde_json::to_string_pretty(&f.json).map_err(|e| e.to_string());
        let texts = [text(&base)?, text(&test)?];
        let cap = super::rawinput::RawCapture::start()?;
        let rx = write_file_and_activate(dir.to_path_buf(), CURVE_TEST_FILE, texts[0].clone());
        Ok(CurveTest { cap, dir: dir.to_path_buf(), texts, gain, started: Instant::now(), stage: CStage::Switch { phase: 0, rx }, win: (0.0, 0.0, -1.0), samples: [Vec::new(), Vec::new()], outcome: None, restored: false })
    }

    pub fn done(&self) -> bool {
        matches!(self.stage, CStage::Done)
    }

    fn restore(&mut self) {
        self.stage = CStage::Restore { rx: write_and_activate_settings(self.dir.clone()) };
    }

    pub fn step(&mut self) -> String {
        let t = self.started.elapsed().as_secs_f64();
        let events: Vec<_> = self.cap.drain().into_iter().filter(|e| e.device != 0).collect();
        match &mut self.stage {
            CStage::Switch { phase, rx } => {
                let phase = *phase;
                match rx.try_recv() {
                    Ok(Ok(())) => {
                        self.stage = CStage::Settle { phase, until: t + SETTLE };
                        "Setting sent to the driver… start moving in circles".into()
                    }
                    Ok(Err(e)) => {
                        self.outcome = Some(CurveOutcome::Failed(e));
                        self.restore();
                        "Putting your settings back…".into()
                    }
                    Err(_) => "Setting going to the driver…".into(),
                }
            }
            CStage::Settle { phase, until } => {
                if t >= *until {
                    self.stage = CStage::Measure { phase: *phase, from: t };
                    self.win = (0.0, 0.0, -1.0);
                }
                "Get ready: circles, mixing big slow ones and fast small ones…".into()
            }
            CStage::Measure { phase, from } => {
                let (phase, end) = (*phase, *from + CURVE_MEASURE);
                // 10 ms windows of horizontal and vertical speed (counts per ms).
                for e in &events {
                    if self.win.2 < 0.0 {
                        self.win.2 = e.t;
                    }
                    self.win.0 += (e.dx as f64).abs();
                    self.win.1 += (e.dy as f64).abs();
                    let span = (e.t - self.win.2) * 1000.0;
                    if span >= 10.0 {
                        self.samples[phase as usize].push((self.win.0 / span, self.win.1 / span));
                        self.win = (0.0, 0.0, e.t);
                    }
                }
                if t >= end {
                    if phase == 0 {
                        let rx = write_file_and_activate(self.dir.clone(), CURVE_TEST_FILE, self.texts[1].clone());
                        self.stage = CStage::Switch { phase: 1, rx };
                    } else {
                        let pts = aimjuster::core::flick::measured_gain(&self.samples[0], &self.samples[1], &[0.15, 0.35, 0.6, 0.85]).unwrap_or_default();
                        let full: Vec<(f64, f64, f64)> = pts.into_iter().map(|(v, m)| (v, m, self.gain.at(v))).collect();
                        self.outcome = Some(judge_curve(full));
                        self.restore();
                    }
                }
                format!("{}/2 {} keep circling, slow and fast mixed ({:.0} s)", phase + 1, if phase == 0 { "Without the curve:" } else { "With your curve:" }, (end - t).max(0.0).ceil())
            }
            CStage::Restore { rx } => match rx.try_recv() {
                Ok(r) => {
                    self.restored = true;
                    let _ = std::fs::remove_file(self.dir.join(CURVE_TEST_FILE));
                    if let Err(e) = r {
                        self.outcome = Some(CurveOutcome::Failed(format!("Couldn't put your settings back: {e}. Open Extra tools and press Refresh.")));
                    }
                    self.stage = CStage::Done;
                    "Done".into()
                }
                Err(_) => "Putting your settings back…".into(),
            },
            CStage::Done => "Done".into(),
        }
    }

    pub fn abort(&mut self) {
        if !self.restored {
            let _ = rawaccel::activate(&self.dir);
            let _ = std::fs::remove_file(self.dir.join(CURVE_TEST_FILE));
            self.restored = true;
        }
    }
}

impl Drop for CurveTest {
    fn drop(&mut self) {
        self.abort();
    }
}

/// Activate the player's own settings.json again (in the background).
fn write_and_activate_settings(dir: PathBuf) -> Receiver<Result<(), String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(rawaccel::activate(&dir));
    });
    rx
}

// ---------------------------------------------------------------------------- the page

pub enum Job {
    Install(Receiver<Result<(PathBuf, String), String>>),
    Uninstall(Receiver<Result<(), String>>),
}

impl App {
    /// Download, check and install Raw Accel in the background (Extra tools shows the progress).
    pub fn start_rawaccel_install(&mut self) {
        if self.tools_job.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(install_rawaccel());
        });
        self.tools_job = Some(Job::Install(rx));
        self.tools_msg = Some(("Downloading the official release and checking it. Then Windows asks for administrator permission (click Yes), and Raw Accel's installer opens a small window: close it when it says it's done.".into(), self.acc()));
    }

    pub fn page_tools(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Extra tools", "The drivers that carry your corrections into every game, and the tools around them. Everything here is free unless it says otherwise.");

        // Finished background jobs.
        if let Some(job) = &self.tools_job {
            let done = match job {
                Job::Install(rx) => rx.try_recv().ok().map(|r| match r {
                    Ok((dir, ver)) => {
                        self.ra.dir = dir.display().to_string();
                        self.settings.rawaccel_dir = self.ra.dir.clone();
                        (format!("Raw Accel {ver} installed in {}. Restart Windows once so the driver starts; then come back here and press \"Test the driver\".", dir.display()), GOOD, true)
                    }
                    Err(e) => (e, BAD, false),
                }),
                Job::Uninstall(rx) => rx.try_recv().ok().map(|r| match r {
                    Ok(()) => ("Raw Accel's uninstaller finished. Restart Windows to remove the driver completely.".to_string(), GOOD, true),
                    Err(e) => (e, BAD, false),
                }),
            };
            if let Some((m, c, ok)) = done {
                self.tools_msg = Some((m, c));
                self.tools_job = None;
                if ok {
                    self.save_settings();
                }
                self.ra.status = rawaccel::driver_status();
                self.reload_rawaccel();
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            }
        }
        let busy = self.tools_job.is_some();

        card(ui, "Raw Accel (free, recommended)", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("A free, open-source mouse driver signed by Microsoft. AimJuster writes your direction profile, flick curve and straight lines into it, and it applies them to every game and the desktop, including games with anti-cheat (its makers report it working in FACEIT and VALORANT).")).size(12.5).color(DIM()));
            let status = self.ra.status;
            let dir = PathBuf::from(self.ra.dir.trim());
            let has = !self.ra.dir.trim().is_empty() && dir.join("writer.exe").is_file();
            ui.horizontal(|ui| {
                let (t, c) = match status {
                    DriverStatus::Running => ("Driver running", GOOD),
                    DriverStatus::Installed => ("Installed: restart Windows to start it", WARN),
                    DriverStatus::Missing => ("Not installed", DIM()),
                    DriverStatus::Unknown => ("Status unknown", DIM()),
                };
                pill(ui, t, c);
                if ui.small_button(crate::app::i18n::s("Refresh")).clicked() {
                    self.ra.status = rawaccel::driver_status();
                    if self.ra.dir.trim().is_empty() && rawaccel_home().join("writer.exe").is_file() {
                        self.ra.dir = rawaccel_home().display().to_string();
                        self.settings.rawaccel_dir = self.ra.dir.clone();
                        self.save_settings();
                    }
                    self.reload_rawaccel();
                }
            });
            if has {
                ui.label(RichText::new(format!("Folder: {}", show_path(&dir))).size(12.0).color(FAINT()));
            }
            ui.horizontal_wrapped(|ui| {
                let label = if status == DriverStatus::Missing { "Install Raw Accel" } else { "Reinstall / update" };
                if primary(ui, if busy { "Working…" } else { label }, acc).clicked() && !busy {
                    self.start_rawaccel_install();
                }
                if has && secondary(ui, "Open Raw Accel").clicked() {
                    if let Err(e) = open_rawaccel(&dir) {
                        self.toast(e, BAD);
                    }
                }
                if secondary(ui, "Official page").clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(RAWACCEL_RELEASES));
                }
                if has && status != DriverStatus::Missing && ui.small_button(crate::app::i18n::s("Uninstall")).clicked() && !busy {
                    let d = dir.clone();
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(uninstall_rawaccel(&d));
                    });
                    self.tools_job = Some(Job::Uninstall(rx));
                }
            });
            ui.label(RichText::new(crate::app::i18n::s("Install downloads the latest release from Raw Accel's official GitHub, checks it against GitHub's checksum and checks the driver's Microsoft signature before anything runs. It needs the Visual C++ 2019 runtime and .NET Framework 4.7.2, which Windows 11 normally has.")).size(12.0).color(FAINT()));
            ui.add_space(4.0);
            let autostart = self.settings.start_with_windows;
            ui.label(RichText::new(format!("{}  Raw Accel's driver forgets its settings when Windows restarts. AimJuster puts them back each time it starts{}.", if autostart { "✔" } else { "●" }, if autostart { " (it starts with Windows)" } else { ", but it doesn't start with Windows yet" })).size(12.5).color(if autostart { GOOD } else { WARN }));
            if !autostart && secondary(ui, "Start AimJuster with Windows").clicked() {
                self.settings.start_with_windows = true;
                self.save_settings();
                let ctx = ui.ctx().clone();
                self.sync_background(&ctx);
            }
        });
        if let Some((m, c)) = &self.tools_msg {
            ui.add_space(6.0);
            ui.label(RichText::new(m).color(*c));
        }
        ui.add_space(12.0);

        card(ui, "Test the driver and the flick curve: do they really change your mouse?", |ui| {
            ui.label(RichText::new(format!("For about 13 seconds, move your mouse in big, steady circles. AimJuster measures your normal movement, then makes vertical movement x{TEST_FACTOR} through Raw Accel, then horizontal movement x{TABLE_FACTOR} through the same speed table your flick curve uses, and puts your settings back. If both really change, every game gets your corrections and your flick curve too (games read the same mouse data). Only your real mouse counts.")).size(12.5).color(DIM()));
            let dir = PathBuf::from(self.ra.dir.trim());
            let ready = self.ra.status == DriverStatus::Running && dir.join("settings.json").is_file();
            if let Some(test) = self.driver_test.as_mut() {
                let line = test.step();
                ui.label(RichText::new(line).font(strong_font(16.0)).color(acc));
                ui.ctx().request_repaint();
                if test.done() {
                    self.driver_result = test.outcome.clone();
                    self.driver_test = None;
                }
            } else if !ready {
                ui.label(RichText::new(match self.ra.status {
                    DriverStatus::Running => "Raw Accel has no settings.json yet: open Raw Accel once (or apply a profile on the Apply page).",
                    DriverStatus::Installed => "Restart Windows first: the driver starts after a restart.",
                    _ => "Install Raw Accel first (above).",
                }).color(WARN));
            } else if self.live.is_some() {
                ui.label(RichText::new(crate::app::i18n::s("Turn Game mode off for the test (both would write to Raw Accel at once).")).color(WARN));
            } else if primary(ui, "Test the driver", acc).clicked() {
                match DriverTest::start(&dir, self.settings.rawaccel_profile) {
                    Ok(t) => {
                        self.driver_result = None;
                        self.driver_test = Some(t);
                    }
                    Err(e) => self.driver_result = Some(TestOutcome::Failed(e)),
                }
            }
            if let Some(r) = &self.driver_result {
                let (text, colour) = match r {
                    TestOutcome::Works { ratio, table_ratio } => (format!("✔ It works: direction values changed vertical movement by x{ratio:.2} (asked x{TEST_FACTOR}), and the flick-curve table changed the vertical/horizontal balance by x{table_ratio:.2} (asked x{:.1}). Raw Accel really applies AimJuster's settings and flick curve to your mouse, so games get them too. Your settings are back.", 1.0 / TABLE_FACTOR), GOOD),
                    TestOutcome::TableNoEffect { ratio, table_ratio } => (format!("Direction values work (x{ratio:.2}), but the flick-curve table changed nothing (x{table_ratio:.2}). This Raw Accel version may read tables differently; tell us. Your settings are back."), WARN),
                    TestOutcome::NoEffect { ratio } => (format!("✖ Nothing changed (x{ratio:.2}). The driver isn't changing your mouse: restart Windows, and make sure no other mouse driver (Custom Curve, Interception) runs. Your settings are back."), BAD),
                    TestOutcome::Unclear(m) => (format!("? {m} Your settings are back."), WARN),
                    TestOutcome::Failed(m) => (format!("✖ {m}"), BAD),
                };
                ui.label(RichText::new(text).color(colour));
            }
        });
        ui.add_space(12.0);

        card(ui, "Test your flick curve on your hand", |ui| {
            let g = self.active.gain();
            ui.label(RichText::new(format!("Proves, speed by speed, what the driver really does with \"{}\"'s curve. About 15 s: move in circles, mixing big slow ones and fast small ones, the same way twice. First without the curve, then with it on horizontal movement only (vertical stays as it is, so the two can be compared). Your settings come back afterwards.", self.active.name)).size(12.5).color(DIM()));
            let dir = PathBuf::from(self.ra.dir.trim());
            let ready = self.ra.status == DriverStatus::Running && dir.join("settings.json").is_file();
            if let Some(test) = self.curve_test.as_mut() {
                let line = test.step();
                ui.label(RichText::new(line).font(strong_font(16.0)).color(acc));
                ui.ctx().request_repaint();
                if test.done() {
                    self.curve_result = test.outcome.clone();
                    self.curve_test = None;
                }
            } else if !g.is_some() {
                ui.label(RichText::new(crate::app::i18n::s("The active preset has no flick curve yet: set one on the Flick curve page.")).color(WARN));
            } else if !ready {
                ui.label(RichText::new(crate::app::i18n::s("Raw Accel needs to run first (above).")).color(WARN));
            } else if self.live.is_some() {
                ui.label(RichText::new(crate::app::i18n::s("Turn Game mode off for the test.")).color(WARN));
            } else if primary(ui, "Test my flick curve", acc).clicked() {
                match CurveTest::start(&dir, self.settings.rawaccel_profile, g) {
                    Ok(t) => {
                        self.curve_result = None;
                        self.curve_test = Some(t);
                    }
                    Err(e) => self.curve_result = Some(CurveOutcome::Failed(e)),
                }
            }
            let cms = |v: f64| v * 1000.0 / self.settings.dpi.max(1.0) * 2.54;
            let table = |ui: &mut egui::Ui, pts: &[(f64, f64, f64)]| {
                for (v, m, e) in pts {
                    ui.label(RichText::new(format!("at {:.0} cm/s of hand speed: measured x{m:.2}, your curve x{e:.2}", cms(*v))).color(DIM()));
                }
            };
            match &self.curve_result {
                Some(CurveOutcome::Works(p)) => {
                    ui.label(RichText::new(crate::app::i18n::s("✔ The driver applies your curve: slow and fast movements get the multipliers the curve says, so every game gets them too.")).color(GOOD));
                    table(ui, p);
                    if p.iter().all(|(_, _, e)| (e - 1.0).abs() < 0.2) {
                        ui.label(RichText::new(crate::app::i18n::s("Your curve is gentle (all within ±20%), so in games it can feel like a small sensitivity change. For a clearer feel, try the Flick preset or raise the fast multiplier.")).size(12.0).color(FAINT()));
                    }
                }
                Some(CurveOutcome::NoEffect(p)) => {
                    ui.label(RichText::new(crate::app::i18n::s("✖ The driver didn't change your movement at any speed. Restart Windows (or restart the mouse in Windows), and make sure no other mouse driver runs.")).color(BAD));
                    table(ui, p);
                }
                Some(CurveOutcome::Unclear(m, p)) => {
                    ui.label(RichText::new(format!("? {m}")).color(WARN));
                    table(ui, p);
                }
                Some(CurveOutcome::Failed(m)) => {
                    ui.label(RichText::new(format!("✖ {m}")).color(BAD));
                }
                None => {}
            }
        });
        ui.add_space(12.0);

        card(ui, "AimJuster Driver (our own)", |ui| {
            let (t, c) = match self.aj_status {
                aimjuster::core::ajdriver::Status::Running => ("Running", GOOD),
                _ => ("Not loaded", DIM()),
            };
            pill(ui, t, c);
            ui.label(RichText::new(crate::app::i18n::s("Our own Rust/C driver: same corrections, about 10 ns per mouse report. Windows only loads it with test signing (Secure Boot off) until it has a Microsoft signature, so Raw Accel is the way today. Use one driver at a time.")).size(12.5).color(DIM()));
        });
        ui.add_space(12.0);

        card(ui, "Custom Curve (paid, another acceleration tool)", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("A paid program (you buy a key) with its own Microsoft-signed driver and a spline curve editor. Its makers say to run it alone, not next to another mouse driver, so don't install it next to Raw Accel. AimJuster can't write into it; its flick curve covers the same idea for free.")).size(12.5).color(DIM()));
            if secondary(ui, "Open its website").clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(CUSTOM_CURVE_SITE));
            }
        });
        ui.add_space(12.0);

        card(ui, "DPI: what software can and can't change", |ui| {
            for t in [
                "Your mouse's real DPI (sensor resolution) is stored in the mouse. Only its maker's software (Logitech G HUB, Razer Synapse, ...) or a button on the mouse changes it.",
                "Raw Accel's \"Output DPI\" multiplies every movement: it feels exactly like changing DPI for sensitivity, without touching the sensor. AimJuster's overall sensitivity goes there.",
                "Set the DPI you use in AimJuster (Settings) to your mouse's real value, so cm per 360° and the flick-curve speeds are right.",
            ] {
                ui.label(RichText::new(format!("•  {t}")).color(DIM()));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn judge_tells_working_from_not_working() {
        let base = (3000.0, 3000.0);
        // Circles: vertical x0.4 in phase 1; horizontal x0.4 (ratio x2.5) in phase 2.
        assert!(matches!(judge(base, (3000.0, 1200.0), (1200.0, 3000.0)), TestOutcome::Works { .. }));
        // Slightly different circles each time: still clearly working.
        assert!(matches!(judge((3000.0, 2800.0), (3200.0, 1300.0), (1300.0, 2900.0)), TestOutcome::Works { .. }));
        // Nothing changed at all.
        assert!(matches!(judge(base, (2900.0, 2800.0), (3100.0, 3000.0)), TestOutcome::NoEffect { .. }));
        // Direction values work, the table doesn't.
        assert!(matches!(judge(base, (3000.0, 1200.0), (3000.0, 2900.0)), TestOutcome::TableNoEffect { .. }));
        // Barely moved.
        assert!(matches!(judge((100.0, 3000.0), (3000.0, 1200.0), (1200.0, 3000.0)), TestOutcome::Unclear(_)));
    }
}
