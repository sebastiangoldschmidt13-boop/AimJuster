// SPDX-License-Identifier: MIT
//! Low delay: the settings that really change input and network delay, checked on your PC, each
//! with a one-click fix or the Windows page that holds it, plus a connection test (ping, jitter,
//! packet loss). Nothing changes until you press a button, and every change can be undone the
//! same way.
//!
//! Left out on purpose: "internet boosters", TCP registry tweaks (Nagle, TcpAckFrequency) and
//! "timer resolution" tools. Games send their traffic over UDP, which those tweaks don't touch,
//! and Windows 11 already handles timer resolution per program; they'd be placebo.

use super::theme::*;
use super::App;
use egui::RichText;
use std::sync::{Arc, Mutex};

/// Windows' built-in power plans (their ids are the same on every PC).
pub const HIGH_PERF: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
pub const ULTIMATE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";
pub const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DelayChecks {
    /// Active power plan: (id, name as Windows shows it).
    pub plan: Option<(String, String)>,
    /// Plans this PC has (ids), to offer only one that exists.
    pub plans: Vec<String>,
    /// Game Mode (on when the value is missing, as Windows does).
    pub game_mode: Option<bool>,
    /// Hardware-accelerated GPU scheduling.
    pub hags: Option<bool>,
    /// Windows' own mouse acceleration.
    pub pointer_precision: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PingResult {
    pub host: String,
    pub sent: u32,
    pub times: Vec<f64>,
}

impl PingResult {
    pub fn avg(&self) -> f64 {
        if self.times.is_empty() {
            return 0.0;
        }
        self.times.iter().sum::<f64>() / self.times.len() as f64
    }
    /// Jitter: the average change between one reply and the next (as RFC 3550 describes it).
    pub fn jitter(&self) -> f64 {
        if self.times.len() < 2 {
            return 0.0;
        }
        self.times.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / (self.times.len() - 1) as f64
    }
    pub fn loss(&self) -> f64 {
        if self.sent == 0 {
            return 0.0;
        }
        1.0 - self.times.len() as f64 / self.sent as f64
    }
}

#[derive(Default)]
pub struct DelayUi {
    pub checks: Option<DelayChecks>,
    pub host: String,
    pub ping: Option<Arc<Mutex<Option<PingResult>>>>,
    pub last: Option<PingResult>,
}

/// Reply times out of `ping` output, in any Windows language: every "=12ms" / "<1ms" token.
pub fn parse_ping(out: &str) -> Vec<f64> {
    let mut v = vec![];
    for line in out.lines() {
        let l = line.to_ascii_lowercase();
        let Some(ms) = l.find("ms ").or_else(|| l.find("ms\t")).or_else(|| if l.ends_with("ms") { Some(l.len() - 2) } else { None }) else { continue };
        // The number just before "ms", after '=' or '<'.
        let head = &l[..ms];
        let start = head.rfind(['=', '<']).map(|i| i + 1).unwrap_or(head.len());
        let num = head[start..].trim();
        if num.is_empty() || !num.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',') {
            continue;
        }
        // Lines like "Minimum = 10ms, Maximum = 20ms" (the summary) have commas after: skip them.
        if l.contains(',') && l.matches("ms").count() > 1 {
            continue;
        }
        if let Ok(x) = num.replace(',', ".").parse::<f64>() {
            v.push(if head.ends_with('<') || l[..ms].contains('<') && x <= 1.0 { 0.5 } else { x });
        }
    }
    v
}

#[cfg(windows)]
fn system32(exe: &str) -> std::path::PathBuf {
    let win = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    std::path::Path::new(&win).join("System32").join(exe)
}

#[cfg(windows)]
fn run_hidden(exe: &str, args: &[&str]) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new(system32(exe)).args(args).creation_flags(0x0800_0000).output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The first GUID-looking word in a line, and the text in brackets after it.
fn guid_and_name(line: &str) -> Option<(String, String)> {
    let g = line.split_whitespace().find(|w| w.len() == 36 && w.matches('-').count() == 4)?.to_ascii_lowercase();
    let name = line.split_once('(').map(|(_, r)| r.trim_end().trim_end_matches(['*', ' ']).trim_end_matches(')').to_string()).unwrap_or_default();
    Some((g, name))
}

#[cfg(windows)]
fn reg_dword(root: isize, sub: &str, value: &str) -> Option<u32> {
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(key: isize, sub: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut core::ffi::c_void, len: *mut u32) -> i32;
    }
    const RRF_RT_REG_DWORD: u32 = 0x10;
    let s: Vec<u16> = sub.encode_utf16().chain([0]).collect();
    let v: Vec<u16> = value.encode_utf16().chain([0]).collect();
    let mut d = 0u32;
    let mut len = 4u32;
    // SAFETY: null-terminated names, a 4-byte buffer for a DWORD.
    let rc = unsafe { RegGetValueW(root, s.as_ptr(), v.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), &mut d as *mut u32 as *mut _, &mut len) };
    (rc == 0).then_some(d)
}

#[cfg(windows)]
pub fn check() -> DelayChecks {
    const HKCU: isize = 0x8000_0001u32 as i32 as isize;
    const HKLM: isize = 0x8000_0002u32 as i32 as isize;
    let active = run_hidden("powercfg.exe", &["/getactivescheme"]).and_then(|o| o.lines().find_map(guid_and_name));
    let plans = run_hidden("powercfg.exe", &["/list"]).map(|o| o.lines().filter_map(guid_and_name).map(|g| g.0).collect()).unwrap_or_default();
    DelayChecks {
        plan: active,
        plans,
        game_mode: Some(reg_dword(HKCU, r"Software\Microsoft\GameBar", "AutoGameModeEnabled").map(|v| v != 0).unwrap_or(true)),
        hags: reg_dword(HKLM, r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode").map(|v| v == 2),
        pointer_precision: super::winsettings::check().pointer_precision,
    }
}

#[cfg(not(windows))]
pub fn check() -> DelayChecks {
    DelayChecks::default()
}

/// Switch power plan (Windows' own powercfg; switch back the same way).
#[cfg(windows)]
fn set_plan(id: &str) -> bool {
    run_hidden("powercfg.exe", &["/setactive", id]).is_some()
}
#[cfg(not(windows))]
fn set_plan(_id: &str) -> bool {
    false
}

#[cfg(windows)]
fn open(uri: &str) {
    let _ = std::process::Command::new(system32("..").join("explorer.exe")).arg(uri).spawn();
}
#[cfg(not(windows))]
fn open(_uri: &str) {}

/// Ping a host 20 times in the background (Windows' own ping; nothing else is sent).
fn start_ping(host: String) -> Arc<Mutex<Option<PingResult>>> {
    let slot = Arc::new(Mutex::new(None));
    let s2 = slot.clone();
    std::thread::spawn(move || {
        #[cfg(windows)]
        let out = run_hidden("ping.exe", &["-n", "20", "-w", "1000", &host]).unwrap_or_default();
        #[cfg(not(windows))]
        let out = std::process::Command::new("ping").args(["-c", "20", "-W", "1", &host]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        let times = parse_ping(&out);
        *s2.lock().unwrap() = Some(PingResult { host, sent: 20, times });
    });
    slot
}

/// A host name or IP address only (it goes on ping's command line).
fn valid_host(h: &str) -> bool {
    !h.is_empty() && h.len() <= 253 && !h.starts_with('-') && h.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == ':')
}

impl App {
    pub fn low_delay_card(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        card(ui, "Low delay", |ui| {
            ui.label(RichText::new(super::i18n::t("Settings that really change input and network delay on this PC. Nothing changes until you press a button.")).color(DIM()));
            ui.add_space(6.0);
            if self.delay.checks.is_none() {
                self.delay.checks = Some(check());
            }
            let c = self.delay.checks.clone().unwrap_or_default();
            let row = |ui: &mut egui::Ui, ok: Option<bool>, text: &str| {
                let (mark, col) = match ok {
                    Some(true) => ("✔", GOOD),
                    Some(false) => ("●", WARN),
                    None => ("○", FAINT()),
                };
                ui.label(RichText::new(format!("{mark}  {}", super::i18n::t(text))).color(col));
            };
            let mut recheck = false;
            // Power plan.
            let fast = c.plan.as_ref().map(|p| p.0 == HIGH_PERF || p.0 == ULTIMATE);
            let name = c.plan.as_ref().map(|p| p.1.clone()).unwrap_or_default();
            row(ui, fast, &format!("Power plan: {}", if name.is_empty() { "unknown".to_string() } else { name }));
            ui.horizontal(|ui| {
                let target = if c.plans.iter().any(|p| p == ULTIMATE) { Some(ULTIMATE) } else if c.plans.iter().any(|p| p == HIGH_PERF) { Some(HIGH_PERF) } else { None };
                if fast == Some(false) {
                    if let Some(t) = target {
                        if secondary(ui, "Use High performance").on_hover_text(super::i18n::t("The CPU stays at full speed instead of waking up for each input. Uses more power on a laptop.")).clicked() {
                            if !set_plan(t) {
                                self.toast(crate::app::i18n::s("Windows refused the change."), BAD);
                            }
                            recheck = true;
                        }
                    } else if secondary(ui, "Open power mode").on_hover_text(super::i18n::t("This PC uses Windows' power modes: pick Best performance while you play.")).clicked() {
                        open("ms-settings:powersleep");
                    }
                }
                if fast == Some(true) && c.plans.iter().any(|p| p == BALANCED) && ui.small_button(super::i18n::t("Back to Balanced")).clicked() {
                    set_plan(BALANCED);
                    recheck = true;
                }
            });
            row(ui, c.game_mode, if c.game_mode == Some(false) { "Game Mode is off: Windows may run updates and background work during games" } else { "Game Mode is on (Windows holds back background work during games)" });
            if c.game_mode == Some(false) && secondary(ui, "Open Game Mode").clicked() {
                open("ms-settings:gaming-gamemode");
            }
            row(ui, if c.hags == Some(true) { Some(true) } else { None }, match c.hags {
                Some(true) => "GPU scheduling (hardware-accelerated) is on",
                Some(false) => "GPU scheduling (hardware-accelerated) is off: on most recent GPUs turning it on lowers delay a little; test both",
                None => "GPU scheduling: left at Windows' default on this PC (open graphics settings to see or test it)",
            });
            if c.hags != Some(true) && secondary(ui, "Open graphics settings").clicked() {
                open("ms-settings:display-advancedgraphics");
            }
            row(ui, Some(!c.pointer_precision), if c.pointer_precision { "\"Enhance pointer precision\" is on (Windows' own mouse acceleration)" } else { "\"Enhance pointer precision\" is off" });
            if c.pointer_precision && secondary(ui, "Turn it off").clicked() {
                if !super::winsettings::fix_pointer_precision() {
                    self.toast(crate::app::i18n::s("Windows refused the change."), BAD);
                }
                self.win_checks = None;
                recheck = true;
            }
            row(ui, None, "USB power saving: Windows can put the mouse's USB port to sleep; turn off \"USB selective suspend\" in the power plan's advanced settings");
            if ui.small_button(super::i18n::t("Open power plan settings")).clicked() {
                #[cfg(windows)]
                let _ = std::process::Command::new(system32("control.exe")).arg("powercfg.cpl").spawn();
            }
            if ui.small_button(super::i18n::t("Check again")).clicked() {
                recheck = true;
            }
            if recheck {
                self.delay.checks = None;
            }

            ui.add_space(10.0);
            ui.label(RichText::new(super::i18n::t("Connection test")).strong());
            ui.label(RichText::new(super::i18n::t("Pings a server 20 times: steadiness (jitter) and lost packets matter more than the number itself. Your game shows the ping to its own servers.")).size(12.0).color(DIM()));
            if self.delay.host.is_empty() {
                self.delay.host = "1.1.1.1".into();
            }
            let running = self.delay.ping.as_ref().map(|p| p.lock().unwrap().is_none()).unwrap_or(false);
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.delay.host).desired_width(160.0));
                for (label, h) in [("Cloudflare", "1.1.1.1"), ("Google", "8.8.8.8")] {
                    if ui.small_button(label).clicked() {
                        self.delay.host = h.into();
                    }
                }
                let host = self.delay.host.trim().to_string();
                if !running && primary(ui, "Test", acc).clicked() {
                    if valid_host(&host) {
                        self.delay.ping = Some(start_ping(host));
                    } else {
                        self.toast(crate::app::i18n::s("Type a server name or IP address."), WARN);
                    }
                }
            });
            if running {
                ui.label(RichText::new(super::i18n::t("Testing… (about 20 seconds)")).color(DIM()));
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
            } else if let Some(r) = self.delay.ping.take().and_then(|p| p.lock().unwrap().clone()) {
                self.delay.last = Some(r);
            }
            if let Some(r) = &self.delay.last {
                if r.times.is_empty() {
                    ui.label(RichText::new(format!("{} {}", super::i18n::t("No replies from"), r.host)).color(WARN));
                } else {
                    let (j, l) = (r.jitter(), r.loss());
                    ui.horizontal_wrapped(|ui| {
                        stat(ui, "Ping", &format!("{:.0} ms", r.avg()), "average reply time", acc);
                        stat(ui, "Jitter", &format!("{j:.1} ms"), "how much it changes", if j > 8.0 { WARN } else { GOOD });
                        stat(ui, "Lost", &format!("{:.0}%", l * 100.0), "packets with no reply", if l > 0.02 { WARN } else { GOOD });
                    });
                    let verdict = if l > 0.02 {
                        "Packets are being lost: use a cable instead of Wi-Fi if you can, and check for downloads or streams running."
                    } else if j > 8.0 {
                        "Your connection is unsteady (high jitter): a cable instead of Wi-Fi helps most; pause downloads and streams."
                    } else {
                        "Steady connection. Nothing to fix here."
                    };
                    ui.label(RichText::new(super::i18n::t(verdict)).color(if l > 0.02 || j > 8.0 { WARN } else { GOOD }));
                }
            }

            ui.add_space(10.0);
            ui.label(RichText::new(super::i18n::t("In your game")).strong());
            for tip in [
                "Turn on NVIDIA Reflex or AMD Anti-Lag if the game has it.",
                "Use fullscreen (or Windows' \"optimisations for windowed games\"); avoid borderless without it.",
                "With G-Sync / FreeSync: cap the frame rate a few fps under your monitor's refresh rate; without it, uncapped or as high as is steady.",
                "Mouse polling 1000 Hz or more if your PC keeps up (Your devices shows what it really runs at).",
                "Skipped on purpose: \"internet boosters\" and TCP registry tweaks. Games use UDP, which they don't touch.",
            ] {
                ui.label(RichText::new(format!("•  {}", super::i18n::t(tip))).size(12.5).color(DIM()));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_ping_output_in_english_and_portuguese() {
        let en = "Pinging 1.1.1.1 with 32 bytes of data:\r\nReply from 1.1.1.1: bytes=32 time=12ms TTL=57\r\nReply from 1.1.1.1: bytes=32 time<1ms TTL=57\r\nRequest timed out.\r\n\r\nPing statistics for 1.1.1.1:\r\n    Packets: Sent = 3, Received = 2, Lost = 1 (33% loss),\r\nApproximate round trip times in milli-seconds:\r\n    Minimum = 0ms, Maximum = 12ms, Average = 6ms\r\n";
        assert_eq!(parse_ping(en), vec![12.0, 0.5]);
        let pt = "Resposta de 8.8.8.8: bytes=32 tempo=18ms TTL=117\r\nResposta de 8.8.8.8: bytes=32 tempo=21ms TTL=117\r\n    Mínimo = 18ms, Máximo = 21ms, Média = 19ms\r\n";
        assert_eq!(parse_ping(pt), vec![18.0, 21.0]);
        let r = PingResult { host: "x".into(), sent: 4, times: vec![10.0, 14.0, 10.0] };
        assert!((r.jitter() - 4.0).abs() < 1e-9);
        assert!((r.loss() - 0.25).abs() < 1e-9);
    }

    #[test]
    fn reads_power_plans_and_refuses_odd_hosts() {
        let line = "Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced) *";
        assert_eq!(guid_and_name(line), Some((BALANCED.to_string(), "Balanced".to_string())));
        assert!(valid_host("1.1.1.1") && valid_host("eu.example.com"));
        assert!(!valid_host("-t") && !valid_host("a b") && !valid_host("x&calc"));
    }
}
