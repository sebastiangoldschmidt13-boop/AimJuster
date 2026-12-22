// SPDX-License-Identifier: MIT
//! Updates. AimJuster asks GitHub for the newest release at start and every 12 hours (it can be
//! turned off), or when you press "Check for updates". A newer version shows an "Update" button in
//! the sidebar and, once, a window with that version's update log.
//!
//! Windows: "Update now" downloads the new AimJuster exe, checks it against the release's
//! SHA256SUMS.txt, then starts it with `--apply-update`: the new exe waits for this one to close,
//! copies itself over it (the installed or portable copy, wherever it runs) and starts again.
//! Settings and presets live in the data folder and stay. Linux and macOS: the button downloads the
//! .deb / .dmg / .tar.gz through the browser.
//!
//! For tests, `AIMJUSTER_UPDATE_FEED=<folder>` replaces GitHub with a folder holding
//! `release.json` (GitHub's release format, asset URLs may be `file:///…`) and `CHANGELOG.md`.

use super::theme::*;
use super::App;
use egui::RichText;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

/// A newer release: version, page, downloads (name, URL) and the update log of every version
/// newer than this one.
#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub version: String,
    pub page: String,
    pub assets: Vec<(String, String)>,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UpdateState {
    Newer(Release),
    UpToDate { version: String },
    /// The project has no published release yet.
    NoRelease,
}

/// "v1.2.3" / "1.2.3" → (1, 2, 3).
pub fn parse_version(v: &str) -> Option<(u32, u32, u32)> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let mut it = v.split(|c: char| c == '.' || c == '-' || c == '+').map(|p| p.parse::<u32>());
    Some((it.next()?.ok()?, it.next().and_then(|r| r.ok()).unwrap_or(0), it.next().and_then(|r| r.ok()).unwrap_or(0)))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    matches!((parse_version(latest), parse_version(current)), (Some(a), Some(b)) if a > b)
}

/// owner/repo from the project page address.
fn repo_path() -> String {
    aimjuster::REPO_URL.trim_end_matches('/').trim_start_matches("https://github.com/").to_string()
}

fn feed() -> Option<PathBuf> {
    std::env::var_os("AIMJUSTER_UPDATE_FEED").map(PathBuf::from).filter(|p| p.is_dir())
}

/// The update-log sections ("## vX …") of every version newer than `current`, newest first.
pub fn newer_sections(changelog: &str, current: &str) -> String {
    let mut out = String::new();
    let mut keep = false;
    for line in changelog.lines() {
        if line.starts_with("## ") {
            keep = is_newer(&super::changelog_ui::section_version(line), current);
        }
        if keep {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The download meant for this system.
pub fn pick_asset<'a>(assets: &'a [(String, String)], os: &str) -> Option<&'a (String, String)> {
    let want: &[&str] = match os {
        "windows" => &["-windows-x64.exe"],
        "macos" => &[".dmg", "-macos-universal.zip"],
        _ => {
            if std::path::Path::new("/usr/bin/dpkg").exists() {
                &["_amd64.deb", "-linux-x64.tar.gz"]
            } else {
                &["-linux-x64.tar.gz"]
            }
        }
    };
    want.iter().find_map(|w| assets.iter().find(|(n, _)| n.ends_with(w)))
}

static FETCH_N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// GET a URL: (HTTP status, body). `file:///` URLs read the local file (test feeds). Uses the
/// system's curl (Windows 10 / 11, macOS and Linux all have it), PowerShell as a fallback.
fn fetch(url: &str) -> Result<(u16, Vec<u8>), String> {
    if let Some(p) = url.strip_prefix("file:///") {
        let p = p.replace("%20", " ");
        let path = if cfg!(windows) { PathBuf::from(p) } else { PathBuf::from(format!("/{p}")) };
        return std::fs::read(&path).map(|b| (200, b)).or_else(|_| Ok((404, Vec::new())));
    }
    let out = std::env::temp_dir().join(format!("aimjuster-fetch-{}-{}", std::process::id(), FETCH_N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    let mut cmd = std::process::Command::new(super::online::curl_path());
    cmd.args(["-q", "-sSL", "-m", "120", "-H", "User-Agent: AimJuster", "-o"]).arg(&out).args(["-w", "%{http_code}", url]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    let res = match cmd.output() {
        Ok(o) => {
            let code: u16 = String::from_utf8_lossy(&o.stdout).trim().parse().unwrap_or(0);
            if code == 0 {
                Err(format!("couldn't reach {url}: {}", String::from_utf8_lossy(&o.stderr).trim()))
            } else {
                Ok((code, std::fs::read(&out).unwrap_or_default()))
            }
        }
        Err(_) if cfg!(windows) => {
            let script = format!(
                "$ProgressPreference='SilentlyContinue'; [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; try {{ $r = Invoke-WebRequest -Uri '{url}' -OutFile '{}' -UseBasicParsing -Headers @{{'User-Agent'='AimJuster'}} -TimeoutSec 120 -PassThru; [int]$r.StatusCode }} catch {{ if ($_.Exception.Response) {{ [int]$_.Exception.Response.StatusCode }} else {{ throw }} }}",
                out.display()
            );
            super::tools::run_ps(&script).map(|l| (l.trim().parse().unwrap_or(0), std::fs::read(&out).unwrap_or_default()))
        }
        Err(e) => Err(format!("curl didn't start ({e})")),
    };
    let _ = std::fs::remove_file(&out);
    res
}

/// Parse GitHub's release JSON against this version (and fetch the new update log).
pub fn parse_release(json: &str, current: &str, changelog: Option<&str>) -> Result<UpdateState, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("Unexpected answer from GitHub: {e}"))?;
    let tag = v["tag_name"].as_str().unwrap_or("").to_string();
    if tag.is_empty() {
        return Err("Unexpected answer from GitHub: no version tag".into());
    }
    let version = tag.trim_start_matches('v').to_string();
    if !is_newer(&tag, current) {
        return Ok(UpdateState::UpToDate { version });
    }
    let assets = v["assets"].as_array().map(|a| a.iter().filter_map(|x| Some((x["name"].as_str()?.to_string(), x["browser_download_url"].as_str()?.to_string()))).collect()).unwrap_or_default();
    let mut notes = changelog.map(|c| newer_sections(c, current)).unwrap_or_default();
    if notes.trim().is_empty() {
        notes = format!("## v{version}\n{}", v["body"].as_str().unwrap_or(""));
    }
    Ok(UpdateState::Newer(Release { version, page: v["html_url"].as_str().unwrap_or(aimjuster::REPO_URL).to_string(), assets, notes }))
}

/// Ask GitHub (runs in the background).
pub fn check() -> Result<UpdateState, String> {
    let (url, log_url) = match feed() {
        Some(f) => (format!("file:///{}", f.join("release.json").display()), Some(format!("file:///{}", f.join("CHANGELOG.md").display()))),
        None => (format!("https://api.github.com/repos/{}/releases/latest", repo_path()), None),
    };
    let (code, body) = fetch(&url).map_err(|e| format!("Couldn't reach GitHub: {e}"))?;
    match code {
        404 => return Ok(UpdateState::NoRelease),
        200 => {}
        c => return Err(format!("GitHub answered {c}; try again later.")),
    }
    let json = String::from_utf8_lossy(&body).to_string();
    // The new version's own CHANGELOG.md, for its numbered update log.
    let tag = serde_json::from_str::<serde_json::Value>(&json).ok().and_then(|v| v["tag_name"].as_str().map(|s| s.to_string())).unwrap_or_default();
    let log_url = log_url.unwrap_or_else(|| format!("https://raw.githubusercontent.com/{}/{tag}/CHANGELOG.md", repo_path()));
    let changelog = if is_newer(&tag, aimjuster::APP_VERSION) { fetch(&log_url).ok().filter(|(c, _)| *c == 200).map(|(_, b)| String::from_utf8_lossy(&b).to_string()) } else { None };
    parse_release(&json, aimjuster::APP_VERSION, changelog.as_deref())
}

pub fn start_check() -> Receiver<Result<UpdateState, String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(check());
    });
    rx
}

/// Windows: download the new exe and check it against SHA256SUMS.txt. Ok: where it was saved.
pub fn download_verified(rel: &Release) -> Result<PathBuf, String> {
    let (name, url) = pick_asset(&rel.assets, "windows").ok_or("This release has no Windows download.")?;
    let (_, sums_url) = rel.assets.iter().find(|(n, _)| n == "SHA256SUMS.txt").ok_or("This release has no SHA256SUMS.txt, so the download can't be checked. Get it from the release page instead.")?;
    let (code, sums) = fetch(sums_url)?;
    if code != 200 {
        return Err(format!("Couldn't get SHA256SUMS.txt (answer {code})."));
    }
    let expected = aimjuster::core::sha256::lookup(&String::from_utf8_lossy(&sums), name).ok_or(format!("SHA256SUMS.txt doesn't list {name}."))?;
    // Already downloaded (the antivirus was still checking it last time): use that file again.
    let dir = std::env::temp_dir().join("AimJuster-update");
    let path = dir.join(name);
    if std::fs::read(&path).map(|b| aimjuster::core::sha256::hex(&b) == expected).unwrap_or(false) {
        return Ok(path);
    }
    let (code, bytes) = fetch(url)?;
    if code != 200 {
        return Err(format!("The download failed (answer {code})."));
    }
    let actual = aimjuster::core::sha256::hex(&bytes);
    if actual != expected {
        return Err(format!("The download doesn't match its checksum (got {}…, expected {}…), so it wasn't used.", &actual[..12], &expected[..12]));
    }
    if bytes.len() < 1_000_000 || &bytes[..2] != b"MZ" {
        return Err("The download isn't a Windows program.".into());
    }
    let _ = std::fs::create_dir_all(&dir);
    std::fs::write(&path, &bytes).map_err(|e| start_problem("Couldn't save the update", &e))?;
    Ok(path)
}

/// What to say when Windows won't save or start the new version. An antivirus that is still
/// checking an unknown program answers "access denied" (5), often only after a minute, or says it
/// holds a virus or unwanted program (225, 226).
pub fn start_problem(what: &str, e: &std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::PermissionDenied || matches!(e.raw_os_error(), Some(225 | 226)) {
        super::i18n::s("Your antivirus is still checking this version. Nothing was changed: try again later, AimJuster keeps working until then.")
    } else {
        format!("{}: {e}", super::i18n::t(what))
    }
}

/// Start the downloaded exe on its own thread: an antivirus can hold the start for a minute, and
/// the window must not wait for it.
fn start_apply(path: PathBuf) -> Receiver<Result<(), String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let target = std::env::current_exe().unwrap_or_else(|_| super::setup::installed_exe());
        let r = std::process::Command::new(&path).args(["--apply-update", &std::process::id().to_string()]).arg(&target).spawn();
        let _ = tx.send(r.map(|_| ()).map_err(|e| start_problem("Couldn't start the update", &e)));
    });
    rx
}

/// `--apply-update <pid> <target>` in the new exe: wait for the old copy to close, copy this exe
/// over it and start it. Retries while Windows still holds the old file.
pub fn apply_update(pid: u32, target: &std::path::Path) -> Result<(), String> {
    super::setup::wait_for_pid(pid, 20);
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut last = String::new();
    for _ in 0..100 {
        match std::fs::copy(&me, target) {
            Ok(_) => {
                std::process::Command::new(target).current_dir(target.parent().unwrap_or(std::path::Path::new("."))).spawn().map_err(|e| format!("Updated, but couldn't start it: {e}"))?;
                return Ok(());
            }
            Err(e) => last = e.to_string(),
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err(format!("Couldn't replace {}: {last}", super::theme::show_path(target)))
}

impl App {
    /// Pick up a finished check or download; start the automatic check when it's due.
    pub fn poll_update_check(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.update_rx {
            if let Ok(r) = rx.try_recv() {
                self.update_rx = None;
                if let Ok(UpdateState::Newer(rel)) = &r {
                    if rel.version != self.settings.skipped_version && !self.update_popup_shown {
                        self.update_window = true;
                        self.update_popup_shown = true;
                    }
                }
                self.update_result = Some(r);
            }
        }
        if let Some(rx) = &self.update_dl {
            if let Ok(r) = rx.try_recv() {
                self.update_dl = None;
                match r {
                    Ok(path) => self.update_start = Some(start_apply(path)),
                    Err(e) => self.update_msg = Some(e),
                }
            }
        }
        // The new exe runs: close, it replaces this copy and starts again.
        if let Some(rx) = &self.update_start {
            if let Ok(r) = rx.try_recv() {
                self.update_start = None;
                match r {
                    Ok(()) => {
                        self.force_quit = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(e) => self.update_msg = Some(e),
                }
            }
        }
        let due = if self.update_checked_at < 0.0 { self.time > 3.0 } else { self.time - self.update_checked_at > 12.0 * 3600.0 };
        if self.update_rx.is_some() || self.update_dl.is_some() || self.update_start.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(300));
        }
        if self.settings.auto_update_check && due && self.update_rx.is_none() && self.tour.is_none() && self.setup.is_none() {
            self.update_checked_at = self.time;
            self.update_rx = Some(start_check());
        }
    }

    /// The newer release, unless the player skipped it.
    pub fn update_available(&self) -> Option<Release> {
        match &self.update_result {
            Some(Ok(UpdateState::Newer(r))) if r.version != self.settings.skipped_version => Some(r.clone()),
            _ => None,
        }
    }

    /// "Update now" / "Download" and the progress, shared by the window and the About card.
    fn update_actions(&mut self, ui: &mut egui::Ui, rel: &Release) {
        let acc = self.acc();
        let starting = self.update_start.is_some();
        let busy = self.update_dl.is_some() || starting;
        ui.horizontal_wrapped(|ui| {
            if cfg!(windows) {
                if primary(ui, if starting { "Starting…" } else if busy { "Downloading…" } else { "Update now" }, acc).clicked() && !busy {
                    let r = rel.clone();
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(download_verified(&r));
                    });
                    self.update_dl = Some(rx);
                    self.update_msg = None;
                }
                if busy {
                    ui.spinner();
                }
            } else if let Some((name, url)) = pick_asset(&rel.assets, if cfg!(target_os = "macos") { "macos" } else { "linux" }) {
                if primary(ui, &format!("Download {name}"), acc).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                    self.update_msg = Some(if cfg!(target_os = "macos") { "Open the downloaded .dmg and drag AimJuster onto Applications (replace the old one).".into() } else { "Open the downloaded .deb (or unpack the .tar.gz) to install the new version over this one.".into() });
                }
            }
            if secondary(ui, "Release page").clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(&rel.page));
            }
        });
        if busy {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        }
        if starting {
            ui.label(RichText::new(crate::app::i18n::s("If your antivirus checks new programs first, this can take a minute. You can keep using AimJuster.")).size(12.5).color(DIM()));
        }
        if let Some(m) = &self.update_msg {
            ui.label(RichText::new(m).size(12.5).color(WARN));
        }
        if cfg!(windows) {
            ui.label(RichText::new(crate::app::i18n::s("Downloads the new version from GitHub, checks it against the release's checksums, replaces this copy and starts it again. Your settings, presets and sessions stay.")).size(12.0).color(FAINT()));
        }
    }

    /// Sidebar button for a newer version.
    pub fn update_sidebar_button(&mut self, ui: &mut egui::Ui) {
        let Some(rel) = self.update_available() else { return };
        let acc = self.acc();
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            let w = ui.available_width() - 8.0;
            if ui.add_sized([w, 34.0], egui::Button::new(RichText::new(format!("⬆  Update to v{}", rel.version)).font(strong_font(14.0)).color(cl(10, 14, 20, on_color(acc)))).fill(acc).rounding(9.0)).clicked() {
                self.update_window = true;
            }
        });
        ui.add_space(6.0);
    }

    /// The "AimJuster vX is available" window: its update log, numbered, and the update button.
    pub fn update_window(&mut self, ctx: &egui::Context) {
        // (The tour opens it once for its picture; the automatic check never runs in the tour.)
        if !self.update_window || self.setup.is_some() {
            return;
        }
        let Some(rel) = self.update_available() else {
            self.update_window = false;
            return;
        };
        let acc = self.acc();
        let mut open = true;
        let (mut later, mut skip) = (false, false);
        modal_backdrop(ctx);
        egui::Window::new(format!("AimJuster {} is available", rel.version))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .default_width(760.0)
            .show(ctx, |ui| {
                super::changelog_ui::banner(ui, 140.0, &rel.version, super::changelog_ui::count_changes(&rel.notes), acc, self.icon.as_ref());
                ui.label(RichText::new(format!("You have {}. What's new:", aimjuster::APP_VERSION)).color(DIM()));
                egui::ScrollArea::vertical().id_salt("update-notes").max_height(500.0).show(ui, |ui| super::changelog_ui::render(ui, &rel.notes, acc, false));
                ui.add_space(8.0);
                self.update_actions(ui, &rel);
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.link(crate::app::i18n::s("Later")).clicked() {
                        later = true;
                    }
                    ui.label(RichText::new("·").color(FAINT()));
                    if ui.link(crate::app::i18n::s("Skip this version")).clicked() {
                        skip = true;
                    }
                });
            });
        if skip {
            self.settings.skipped_version = rel.version.clone();
            self.save_settings();
        }
        if !open || later || skip {
            self.update_window = false;
        }
    }

    pub fn updates_card(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        card(ui, "Updates", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("You have AimJuster {}", aimjuster::APP_VERSION)).font(strong_font(15.0)).color(TEXT()));
                ui.add_space(10.0);
                let busy = self.update_rx.is_some();
                if primary(ui, if busy { "Checking…" } else { "Check for updates" }, acc).clicked() && !busy {
                    self.update_checked_at = self.time;
                    self.update_rx = Some(start_check());
                    self.update_result = None;
                }
            });
            if self.update_rx.is_some() {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            }
            match self.update_result.clone() {
                Some(Ok(UpdateState::Newer(rel))) => {
                    ui.label(RichText::new(format!("AimJuster {} is available.", rel.version)).font(strong_font(15.0)).color(GOOD));
                    if ui.link(crate::app::i18n::s("See what's new")).clicked() {
                        self.settings.skipped_version.clear();
                        self.update_window = true;
                    }
                    self.update_actions(ui, &rel);
                }
                Some(Ok(UpdateState::UpToDate { version })) => {
                    ui.label(RichText::new(format!("✔ You're up to date (newest release: {version}).")).color(GOOD));
                }
                Some(Ok(UpdateState::NoRelease)) => {
                    ui.label(RichText::new(crate::app::i18n::s("No release has been published on the project page yet.")).color(DIM()));
                }
                Some(Err(e)) => {
                    ui.label(RichText::new(e).color(WARN));
                }
                None => {}
            }
            if ui.checkbox(&mut self.settings.auto_update_check, crate::app::i18n::s("Check for updates automatically (at start and every 12 hours)")).changed() {
                self.save_settings();
            }
            ui.label(RichText::new(format!("The check asks GitHub ({}) for the newest release and its update log; nothing about you is sent.", aimjuster::REPO_URL)).size(12.0).color(FAINT()));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("2.0"), Some((2, 0, 0)));
        assert!(is_newer("v1.0.1", "1.0.0"));
        assert!(is_newer("1.10.0", "1.9.9"));
        assert!(!is_newer("v1.0.0", "1.0.0"));
        assert!(!is_newer("0.9.0", "1.0.0"));
        assert!(!is_newer("nightly", "1.0.0"));
    }

    #[test]
    fn an_antivirus_hold_is_explained_in_plain_words() {
        let held = start_problem("Couldn't start the update", &std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        assert!(held.contains("antivirus") && held.contains("try again later"), "{held}");
        assert_eq!(start_problem("Couldn't start the update", &std::io::Error::from_raw_os_error(225)), held);
        let other = start_problem("Couldn't start the update", &std::io::Error::from(std::io::ErrorKind::NotFound));
        assert!(other.starts_with("Couldn't start the update: "), "{other}");
    }

    const LOG: &str = "# Update log\n\nintro\n\n## v1.2.0 (2027-02-01)\n\n### App\n- **Faster**: quicker.\n- **Nicer**: prettier.\n\n## v1.1.0 (2027-01-01)\n\n- **Fix**: a fix that matters.\n\n## v1.0.0 (2026-11-29)\n\n- **First**: the first release.\n";

    #[test]
    fn takes_only_the_newer_update_log_sections() {
        let s = newer_sections(LOG, "1.0.0");
        assert!(s.starts_with("## v1.2.0"));
        assert!(s.contains("## v1.1.0") && !s.contains("## v1.0.0"));
        assert_eq!(super::super::changelog_ui::count_changes(&s), 3);
        assert_eq!(newer_sections(LOG, "1.2.0"), "");
    }

    #[test]
    fn reads_a_github_release() {
        let json = r#"{"tag_name":"v1.2.0","html_url":"https://github.com/x/y/releases/tag/v1.2.0","body":"notes","assets":[
            {"name":"AimJuster-v1.2.0-windows-x64.exe","browser_download_url":"https://e/x.exe"},
            {"name":"AimJuster-v1.2.0-windows-x64.zip","browser_download_url":"https://e/x.zip"},
            {"name":"AimJuster-v1.2.0-macos-universal.dmg","browser_download_url":"https://e/x.dmg"},
            {"name":"AimJuster-v1.2.0-linux-x64.tar.gz","browser_download_url":"https://e/x.tgz"},
            {"name":"SHA256SUMS.txt","browser_download_url":"https://e/s.txt"}]}"#;
        match parse_release(json, "1.0.0", Some(LOG)).unwrap() {
            UpdateState::Newer(r) => {
                assert_eq!(r.version, "1.2.0");
                assert_eq!(pick_asset(&r.assets, "windows").unwrap().0, "AimJuster-v1.2.0-windows-x64.exe");
                assert_eq!(pick_asset(&r.assets, "macos").unwrap().0, "AimJuster-v1.2.0-macos-universal.dmg");
                assert!(r.notes.starts_with("## v1.2.0") && !r.notes.contains("v1.0.0"));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(parse_release(json, "1.2.0", None).unwrap(), UpdateState::UpToDate { version: "1.2.0".into() });
        // Without a fetched update log, the release text is shown instead.
        match parse_release(json, "1.0.0", None).unwrap() {
            UpdateState::Newer(r) => assert!(r.notes.contains("notes")),
            other => panic!("{other:?}"),
        }
    }
}
