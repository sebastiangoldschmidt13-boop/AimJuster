// SPDX-License-Identifier: MIT
//! Setup: the same small exe installs itself (no admin rights, current user only).
//!
//! Install copies AimJuster.exe to %LOCALAPPDATA%\Programs\AimJuster, adds desktop and Start menu
//! shortcuts, optionally starts with Windows (hidden in the tray), and registers an entry under
//! Windows' "Installed apps" whose Uninstall runs `AimJuster.exe --uninstall`. Your presets and
//! sessions live in %APPDATA%\AimJuster and are never touched by install or uninstall.

use super::theme::*;
use super::App;
use egui::{Color32, RichText};
use std::path::{Path, PathBuf};

/// Every place setup writes to. `real()` for the app; `check()` points them all into a scratch
/// folder and test-named registry entries, for `--setup-check`.
#[derive(Debug, Clone)]
pub struct Paths {
    pub install_dir: PathBuf,
    pub desktop_lnk: Option<PathBuf>,
    pub start_menu_lnk: Option<PathBuf>,
    pub uninstall_key: String,
    pub run_value: String,
}

impl Paths {
    pub fn real() -> Paths {
        Paths {
            install_dir: dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("Programs").join("AimJuster"),
            desktop_lnk: dirs::desktop_dir().map(|d| d.join("AimJuster.lnk")),
            start_menu_lnk: dirs::data_dir().map(|d| d.join("Microsoft").join("Windows").join("Start Menu").join("Programs").join("AimJuster.lnk")),
            uninstall_key: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\AimJuster".into(),
            run_value: "AimJuster".into(),
        }
    }
    pub fn check(root: &Path) -> Paths {
        Paths {
            install_dir: root.join("Programs").join("AimJuster"),
            desktop_lnk: Some(root.join("Desktop").join("AimJuster.lnk")),
            start_menu_lnk: Some(root.join("StartMenu").join("AimJuster.lnk")),
            uninstall_key: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\AimJusterSetupCheck".into(),
            run_value: "AimJusterSetupCheck".into(),
        }
    }
    pub fn exe(&self) -> PathBuf {
        self.install_dir.join("AimJuster.exe")
    }
}

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

pub fn install_dir() -> PathBuf {
    Paths::real().install_dir
}

pub fn installed_exe() -> PathBuf {
    Paths::real().exe()
}
/// Is this exe the installed copy?
pub fn running_installed() -> bool {
    match (std::env::current_exe(), std::fs::canonicalize(installed_exe())) {
        (Ok(me), Ok(inst)) => std::fs::canonicalize(me).map(|m| m == inst).unwrap_or(false),
        _ => false,
    }
}

/// Is this exe a different build than the installed copy (a download of a newer version)?
pub fn differs_from_installed() -> bool {
    let (Ok(me), inst) = (std::env::current_exe(), installed_exe()) else { return false };
    match (std::fs::read(&me), std::fs::read(&inst)) {
        (Ok(a), Ok(b)) => a != b,
        _ => false,
    }
}

/// Copy this exe over the installed one (the old copy must have quit), retrying while Windows
/// still holds the old file for a moment.
pub fn update_installed() -> Result<PathBuf, String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let inst = installed_exe();
    let mut last = String::new();
    for _ in 0..50 {
        match std::fs::copy(&me, &inst) {
            Ok(_) => return Ok(inst),
            Err(e) => last = e.to_string(),
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err(format!("Couldn't replace {}: {last}", inst.display()))
}

/// Portable mode: a `portable.txt` next to the exe (data stays beside it, no setup).
pub fn portable() -> bool {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("portable.txt").exists())).unwrap_or(false)
}

fn hidden(cmd: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
}

fn reg(args: &[&str]) -> Result<(), String> {
    let st = hidden(std::process::Command::new("reg").args(args)).status().map_err(|e| e.to_string())?;
    if st.success() {
        Ok(())
    } else {
        Err(format!("Windows refused a registry entry ({}).", args.get(1).unwrap_or(&"")))
    }
}

/// A Windows shortcut (.lnk) through the WScript.Shell COM object.
fn create_shortcut(lnk: &Path, target: &Path, args: &str, desc: &str) -> Result<(), String> {
    let q = |s: &str| s.replace('\'', "''");
    if let Some(d) = lnk.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.Arguments='{}';$s.WorkingDirectory='{}';$s.IconLocation='{},0';$s.Description='{}';$s.Save()",
        q(&lnk.display().to_string()),
        q(&target.display().to_string()),
        q(args),
        q(&target.parent().map(|p| p.display().to_string()).unwrap_or_default()),
        q(&target.display().to_string()),
        q(desc)
    );
    let st = hidden(std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script])).status().map_err(|e| e.to_string())?;
    if st.success() && lnk.exists() {
        Ok(())
    } else {
        Err(format!("Couldn't create the shortcut {}", lnk.display()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    pub desktop: bool,
    pub start_menu: bool,
    pub autostart: bool,
    pub tray: bool,
    /// Also install Raw Accel right after (the installed copy starts it).
    pub rawaccel: bool,
}

// Ticked by default; the box only shows (and only counts) while Raw Accel's driver isn't running.

impl Default for Options {
    fn default() -> Self {
        Options { desktop: true, start_menu: true, autostart: false, tray: true, rawaccel: true }
    }
}

/// Install for the current user. Returns the installed exe.
pub fn install(o: &Options) -> Result<PathBuf, String> {
    install_to(o, &Paths::real())
}

pub fn install_to(o: &Options, p: &Paths) -> Result<PathBuf, String> {
    let dir = &p.install_dir;
    std::fs::create_dir_all(dir).map_err(|e| format!("Couldn't create {}: {e}", dir.display()))?;
    let exe = p.exe();
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let same = std::fs::canonicalize(&me).ok() == std::fs::canonicalize(&exe).ok();
    if !same {
        std::fs::copy(&me, &exe).map_err(|e| format!("Couldn't copy AimJuster to {}: {e} (is an older AimJuster still open?)", exe.display()))?;
    }
    // AimJuster Driver's files go beside the program (nothing is loaded or installed into
    // Windows: that stays a separate step on the Apply page).
    #[cfg(windows)]
    if super::driver_files::bundled() {
        let _ = super::driver_files::write_to(dir);
    }
    let desc = "AimJuster: directional aim calibration";
    if o.desktop {
        if let Some(l) = &p.desktop_lnk {
            create_shortcut(l, &exe, "", desc)?;
        }
    }
    if o.start_menu {
        if let Some(l) = &p.start_menu_lnk {
            create_shortcut(l, &exe, "", desc)?;
        }
    }
    if o.autostart {
        reg(&["add", RUN_KEY, "/v", &p.run_value, "/t", "REG_SZ", "/d", &format!("\"{}\" --background", exe.display()), "/f"])?;
    } else {
        let _ = reg(&["delete", RUN_KEY, "/v", &p.run_value, "/f"]);
    }
    let size_kb = std::fs::metadata(&exe).map(|m| m.len() / 1024).unwrap_or(0).to_string();
    let exe_s = exe.display().to_string();
    let dir_s = dir.display().to_string();
    for (name, kind, value) in [
        ("DisplayName", "REG_SZ", "AimJuster".to_string()),
        ("DisplayVersion", "REG_SZ", aimjuster::APP_VERSION.to_string()),
        ("Publisher", "REG_SZ", "FrDevSpeefe".to_string()),
        ("DisplayIcon", "REG_SZ", format!("{exe_s},0")),
        ("InstallLocation", "REG_SZ", dir_s.clone()),
        ("UninstallString", "REG_SZ", format!("\"{exe_s}\" --uninstall")),
        ("NoModify", "REG_DWORD", "1".into()),
        ("NoRepair", "REG_DWORD", "1".into()),
        ("EstimatedSize", "REG_DWORD", size_kb.clone()),
    ] {
        reg(&["add", &p.uninstall_key, "/v", name, "/t", kind, "/d", &value, "/f"])?;
    }
    Ok(exe)
}

/// Remove the app (shortcuts, start-with-Windows, the Installed-apps entry, the program folder).
/// Your data in %APPDATA%\AimJuster stays.
pub fn uninstall() -> Result<(), String> {
    uninstall_from(&Paths::real(), true)
}

/// `deferred`: remove the program folder after this process exits (needed when the running exe
/// is the installed one).
pub fn uninstall_from(p: &Paths, deferred: bool) -> Result<(), String> {
    for l in [&p.desktop_lnk, &p.start_menu_lnk].into_iter().flatten() {
        let _ = std::fs::remove_file(l);
    }
    let _ = reg(&["delete", RUN_KEY, "/v", &p.run_value, "/f"]);
    let _ = reg(&["delete", &p.uninstall_key, "/f"]);
    let dir = &p.install_dir;
    if dir.exists() {
        if deferred {
            // A running exe can't delete itself: a hidden cmd removes the folder once we've exited.
            let script = format!("ping 127.0.0.1 -n 3 > nul & rmdir /s /q \"{}\"", dir.display());
            hidden(std::process::Command::new("cmd").args(["/c", &script])).spawn().map_err(|e| e.to_string())?;
        } else {
            std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// `--setup-check <scratch dir>`: install into the scratch folder (shortcuts, test-named
/// registry entries), verify every piece, uninstall, verify it is all gone.
pub fn setup_check(root: &Path) -> Result<String, String> {
    let p = Paths::check(root);
    let _ = std::fs::remove_dir_all(root);
    let o = Options { desktop: true, start_menu: true, autostart: true, tray: true, rawaccel: false };
    let mut lines = Vec::new();
    let exe = install_to(&o, &p)?;
    let size = std::fs::metadata(&exe).map(|m| m.len()).unwrap_or(0);
    let me = std::fs::metadata(std::env::current_exe().map_err(|e| e.to_string())?).map(|m| m.len()).unwrap_or(1);
    if size != me {
        return Err(format!("installed exe is {size} bytes, expected {me}"));
    }
    lines.push(format!("installed: {} ({size} bytes)", exe.display()));
    // AimJuster Driver comes with the install (files only; nothing is loaded into Windows).
    #[cfg(windows)]
    if super::driver_files::bundled() {
        let d = p.install_dir.join("driver");
        for f in ["ajdrv.sys", "install.ps1", "uninstall.ps1", "sign-test.ps1", "README.md"] {
            if !d.join(f).is_file() {
                return Err(format!("driver file {f} missing in {}", d.display()));
            }
        }
        let sys = std::fs::metadata(d.join("ajdrv.sys")).map(|m| m.len()).unwrap_or(0);
        lines.push(format!("driver folder ok: ajdrv.sys ({sys} bytes) with install, uninstall and test-signing scripts"));
    } else {
        lines.push("driver folder: this build carries no driver (driver\\build\\ajdrv.sys wasn't built)".into());
    }
    for l in [&p.desktop_lnk, &p.start_menu_lnk].into_iter().flatten() {
        let q = |s: &str| s.replace('\'', "''");
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &format!("(New-Object -ComObject WScript.Shell).CreateShortcut('{}').TargetPath", q(&l.display().to_string()))])
            .output()
            .map_err(|e| e.to_string())?;
        let target = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !target.eq_ignore_ascii_case(&exe.display().to_string()) {
            return Err(format!("shortcut {} points to '{target}'", l.display()));
        }
        lines.push(format!("shortcut ok: {} -> AimJuster.exe", l.file_name().and_then(|n| n.to_str()).unwrap_or("?")));
    }
    let q = |key: &str, value: &str| -> String {
        std::process::Command::new("reg").args(["query", key, "/v", value]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
    };
    let un = q(&p.uninstall_key, "UninstallString");
    if !un.contains("--uninstall") {
        return Err("Installed-apps entry missing its uninstall command".into());
    }
    lines.push("Installed-apps entry ok (name, version, icon, uninstall command)".into());
    if !q(RUN_KEY, &p.run_value).contains("--background") {
        return Err("start-with-Windows entry missing".into());
    }
    lines.push("start with Windows ok (starts hidden in the tray)".into());
    uninstall_from(&p, false)?;
    let left: Vec<String> = [Some(p.install_dir.clone()), p.desktop_lnk.clone(), p.start_menu_lnk.clone()].into_iter().flatten().filter(|x| x.exists()).map(|x| x.display().to_string()).collect();
    if !left.is_empty() {
        return Err(format!("uninstall left: {}", left.join(", ")));
    }
    if q(&p.uninstall_key, "UninstallString").contains("--uninstall") || q(RUN_KEY, &p.run_value).contains("--background") {
        return Err("uninstall left registry entries".into());
    }
    lines.push("uninstalled: program folder, shortcuts and both registry entries gone".into());
    let _ = std::fs::remove_dir_all(root);
    Ok(lines.join("\n"))
}
/// Native Yes/No box (used by `--uninstall`, which runs without the main window).
#[cfg(windows)]
pub fn confirm(title: &str, text: &str) -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(h: isize, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (t, c) = (w(text), w(title));
    // SAFETY: valid null-terminated strings; MB_YESNO | MB_ICONQUESTION.
    unsafe { MessageBoxW(0, t.as_ptr(), c.as_ptr(), 0x4 | 0x20) == 6 }
}
#[cfg(not(windows))]
pub fn confirm(_title: &str, _text: &str) -> bool {
    false
}

#[cfg(windows)]
pub fn notify(title: &str, text: &str) {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(h: isize, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (t, c) = (w(text), w(title));
    // SAFETY: valid strings; MB_OK | MB_ICONINFORMATION.
    unsafe { MessageBoxW(0, t.as_ptr(), c.as_ptr(), 0x40) };
}
#[cfg(not(windows))]
pub fn notify(_title: &str, _text: &str) {}

/// Wait until another process has exited (the setup's old copy), at most `secs`.
#[cfg(windows)]
pub fn wait_for_pid(pid: u32, secs: u32) {
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn WaitForSingleObject(h: isize, ms: u32) -> u32;
        fn CloseHandle(h: isize) -> i32;
    }
    // SAFETY: SYNCHRONIZE handle to wait on, closed afterwards.
    unsafe {
        let h = OpenProcess(0x0010_0000, 0, pid);
        if h != 0 {
            WaitForSingleObject(h, secs * 1000);
            CloseHandle(h);
        }
    }
}
#[cfg(not(windows))]
pub fn wait_for_pid(_pid: u32, _secs: u32) {}

// ---------------------------------------------------------------------------------- the screen

#[derive(Debug, Clone, PartialEq)]
pub enum Stage {
    Welcome,
    Failed(String),
}

pub struct SetupState {
    pub opts: Options,
    pub stage: Stage,
    pub started: f64,
}

impl SetupState {
    pub fn new(now: f64) -> SetupState {
        SetupState { opts: Options::default(), stage: Stage::Welcome, started: now }
    }
}

/// Should the setup screen open? Only for a downloaded copy that isn't installed or portable.
pub fn wanted(app: &App) -> bool {
    // Linux and macOS copies run where they are (the archive or the .app bundle): no installer.
    cfg!(windows) && app.tour.is_none() && !app.settings.setup_done && !portable() && !running_installed()
}

fn ease(t: f64) -> f32 {
    let t = t.clamp(0.0, 1.0);
    (1.0 - (1.0 - t).powi(3)) as f32
}

/// The full-window setup screen. Returns true while it is showing.
pub fn show(app: &mut App, ctx: &egui::Context) -> bool {
    let Some(st) = &app.setup else { return false };
    let acc = app.acc();
    let ra_missing = app.ra.status != aimjuster::core::rawaccel::DriverStatus::Running;
    let t = app.time - st.started;
    let fade = ease(t / 0.6);
    let mut action: Option<&str> = None;
    let mut opts = st.opts;
    let stage = st.stage.clone();
    egui::CentralPanel::default().frame(egui::Frame::none().fill(BG())).show(ctx, |ui| {
        let r = ui.max_rect();
        let p = ui.painter();
        // Soft animated glow behind the logo.
        let c = egui::pos2(r.center().x, r.top() + 150.0);
        for i in 0..6 {
            let k = i as f32 / 6.0;
            let pulse = 1.0 + 0.04 * ((app.time * 1.6) as f32 + k * 3.0).sin();
            let a = (1.0 - k) * 0.10 * fade;
            p.circle_filled(c, (60.0 + 70.0 * k) * pulse, Color32::from_rgb((BG().r() as f32 + (acc.r() as f32 - BG().r() as f32) * a) as u8, (BG().g() as f32 + (acc.g() as f32 - BG().g() as f32) * a) as u8, (BG().b() as f32 + (acc.b() as f32 - BG().b() as f32) * a) as u8));
        }
        if let Some(tex) = &app.icon {
            let s = 92.0 * (0.85 + 0.15 * fade);
            let rect = egui::Rect::from_center_size(c, egui::vec2(s, s));
            p.image(tex.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(egui::pos2(r.center().x, r.top() + 470.0 + 20.0 * (1.0 - fade)), egui::vec2(520.0, 560.0))), |ui| {
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(crate::app::i18n::s("AimJuster")).font(strong_font(34.0)).color(TEXT()));
                ui.label(RichText::new(format!("v{}  ·  directional aim calibration", aimjuster::APP_VERSION)).size(14.0).color(DIM()));
                ui.add_space(22.0);
            });
            match &stage {
                Stage::Welcome => {
                    egui::Frame::none().fill(CARD()).rounding(14.0).inner_margin(egui::Margin::same(22.0)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(crate::app::i18n::s("Set up")).font(strong_font(18.0)).color(TEXT()));
                        ui.add_space(6.0);
                        ui.checkbox(&mut opts.desktop, crate::app::i18n::s("Desktop shortcut"));
                        ui.checkbox(&mut opts.start_menu, crate::app::i18n::s("Start menu shortcut"));
                        ui.checkbox(&mut opts.tray, crate::app::i18n::s("Keep running in the tray when I close it (game mode keeps working)"));
                        ui.checkbox(&mut opts.autostart, crate::app::i18n::s("Start with Windows, hidden in the tray"));
                        if ra_missing {
                            ui.checkbox(&mut opts.rawaccel, crate::app::i18n::s("Also install Raw Accel: the free, Microsoft-signed mouse driver that carries your settings into games (Windows asks for permission once; restart afterwards)"));
                        }
                        ui.add_space(8.0);
                        ui.label(RichText::new(format!("Installs for you only, no administrator rights: {}", super::theme::show_path(&install_dir()))).size(12.0).color(FAINT()));
                        ui.label(RichText::new(crate::app::i18n::s("Uninstall any time from Windows Settings → Apps. Your presets and sessions are kept separately.")).size(12.0).color(FAINT()));
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            if primary(ui, "Install", acc).clicked() {
                                action = Some("install");
                            }
                            if secondary(ui, "Just run it (portable)").clicked() {
                                action = Some("skip");
                            }
                        });
                    });
                }
                Stage::Failed(e) => {
                    egui::Frame::none().fill(CARD()).rounding(14.0).inner_margin(egui::Margin::same(22.0)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(crate::app::i18n::s("Setup didn't finish")).font(strong_font(18.0)).color(BAD));
                        ui.label(RichText::new(e).color(DIM()));
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if primary(ui, "Try again", acc).clicked() {
                                action = Some("retry");
                            }
                            if secondary(ui, "Just run it (portable)").clicked() {
                                action = Some("skip");
                            }
                        });
                    });
                }
            }
        });
    });
    if fade < 1.0 {
        ctx.request_repaint();
    } else {
        ctx.request_repaint_after(std::time::Duration::from_millis(33)); // the glow breathes
    }
    if let Some(s) = &mut app.setup {
        s.opts = opts;
    }
    match action {
        Some("install") => {
            let res = install(&opts);
            app.settings.run_in_background = opts.tray;
            app.settings.start_with_windows = opts.autostart;
            app.settings.setup_done = true;
            app.settings.rawaccel_after_setup = opts.rawaccel && ra_missing && res.is_ok();
            app.save_settings();
            match res {
                // One click: start the installed copy right away.
                Ok(_) => {
                    let exe = installed_exe();
                    let _ = std::process::Command::new(&exe).args(["--wait-pid", &std::process::id().to_string()]).spawn();
                    app.force_quit = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Err(e) => {
                    if let Some(s) = &mut app.setup {
                        s.stage = Stage::Failed(e);
                        s.started = app.time;
                    }
                }
            }
        }
        Some("retry") => {
            if let Some(s) = &mut app.setup {
                s.stage = Stage::Welcome;
            }
        }
        Some("skip") => {
            app.settings.setup_done = true;
            app.save_settings();
            app.setup = None;
        }
        _ => {}
    }
    true
}
