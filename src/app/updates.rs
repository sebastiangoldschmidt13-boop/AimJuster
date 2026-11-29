// SPDX-License-Identifier: MIT
//! "Check for updates": asks GitHub for the newest AimJuster release (only when you press the
//! button, or at start if you turned that on) and compares it with this version. Downloading
//! opens the release page; starting the new exe then replaces the installed copy.

use super::theme::*;
use super::App;
use egui::RichText;
use std::sync::mpsc::Receiver;

#[derive(Debug, Clone, PartialEq)]
pub enum UpdateState {
    /// A newer release: its version and page.
    Newer { version: String, url: String },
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

/// Ask GitHub (runs in the background). Linux and macOS use the system's `curl`.
#[cfg(not(windows))]
pub fn check() -> Result<UpdateState, String> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", repo_path());
    let out = std::process::Command::new("curl")
        .args(["-sS", "-m", "15", "-H", "User-Agent: AimJuster", "-H", "Accept: application/vnd.github+json", "-w", "\n%{http_code}", &url])
        .output()
        .map_err(|e| format!("Couldn't reach GitHub: curl didn't start ({e})"))?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let (body, code) = text.rsplit_once('\n').unwrap_or((&text, ""));
    match code.trim() {
        "404" => return Ok(UpdateState::NoRelease),
        "200" => {}
        c => return Err(format!("Couldn't reach GitHub (answer {c}): {}", String::from_utf8_lossy(&out.stderr).trim())),
    }
    let v: serde_json::Value = serde_json::from_str(body).map_err(|e| format!("Unexpected answer from GitHub: {e}"))?;
    let tag = v["tag_name"].as_str().unwrap_or("").to_string();
    let page = v["html_url"].as_str().unwrap_or("").to_string();
    if tag.is_empty() {
        return Err("Unexpected answer from GitHub: no tag".into());
    }
    Ok(if is_newer(&tag, aimjuster::APP_VERSION) { UpdateState::Newer { version: tag.trim_start_matches('v').to_string(), url: page } } else { UpdateState::UpToDate { version: tag.trim_start_matches('v').to_string() } })
}

/// Ask GitHub (runs in the background).
#[cfg(windows)]
pub fn check() -> Result<UpdateState, String> {
    let script = format!(
        "$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'; [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; try {{ $r = Invoke-RestMethod 'https://api.github.com/repos/{}/releases/latest' -Headers @{{'User-Agent'='AimJuster'}} -TimeoutSec 15; \"OK|$($r.tag_name)|$($r.html_url)\" }} catch {{ if ($_.Exception.Response -and [int]$_.Exception.Response.StatusCode -eq 404) {{ 'NONE' }} else {{ throw }} }}",
        repo_path()
    );
    let line = super::tools::run_ps(&script).map_err(|e| format!("Couldn't reach GitHub: {e}"))?;
    if line.trim() == "NONE" {
        return Ok(UpdateState::NoRelease);
    }
    let mut parts = line.trim().split('|');
    match (parts.next(), parts.next(), parts.next()) {
        (Some("OK"), Some(tag), Some(url)) if is_newer(tag, aimjuster::APP_VERSION) => Ok(UpdateState::Newer { version: tag.trim_start_matches('v').to_string(), url: url.to_string() }),
        (Some("OK"), Some(tag), _) => Ok(UpdateState::UpToDate { version: tag.trim_start_matches('v').to_string() }),
        _ => Err(format!("Unexpected answer from GitHub: {line}")),
    }
}

pub fn start_check() -> Receiver<Result<UpdateState, String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(check());
    });
    rx
}

impl App {
    /// Pick up a finished check.
    pub fn poll_update_check(&mut self) {
        if let Some(rx) = &self.update_rx {
            if let Ok(r) = rx.try_recv() {
                self.update_result = Some(r);
                self.update_rx = None;
            }
        }
    }

    pub fn updates_card(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        self.poll_update_check();
        card(ui, "Updates", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("You have AimJuster {}", aimjuster::APP_VERSION)).font(strong_font(15.0)).color(TEXT));
                ui.add_space(10.0);
                let busy = self.update_rx.is_some();
                if primary(ui, if busy { "Checking…" } else { "Check for updates" }, acc).clicked() && !busy {
                    self.update_rx = Some(start_check());
                    self.update_result = None;
                }
            });
            if self.update_rx.is_some() {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            }
            match &self.update_result {
                Some(Ok(UpdateState::Newer { version, url })) => {
                    ui.label(RichText::new(format!("AimJuster {version} is available.")).font(strong_font(15.0)).color(GOOD));
                    let url = url.clone();
                    if primary(ui, &format!("Download {version}"), acc).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                    }
                    ui.label(RichText::new("Start the downloaded AimJuster.exe: it offers to replace this one and keeps all your settings and presets.").size(12.0).color(DIM));
                }
                Some(Ok(UpdateState::UpToDate { version })) => {
                    ui.label(RichText::new(format!("✔ You're up to date (newest release: {version}).")).color(GOOD));
                }
                Some(Ok(UpdateState::NoRelease)) => {
                    ui.label(RichText::new("No release has been published on the project page yet.").color(DIM));
                }
                Some(Err(e)) => {
                    ui.label(RichText::new(e).color(WARN));
                }
                None => {}
            }
            if ui.checkbox(&mut self.settings.check_updates_on_start, "Check for updates when AimJuster starts").changed() {
                self.save_settings();
            }
            ui.label(RichText::new(format!("The check asks GitHub ({}) for the newest release; nothing about you is sent. It only runs when you press the button or turn on the check at start.", aimjuster::REPO_URL)).size(12.0).color(FAINT));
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
}
