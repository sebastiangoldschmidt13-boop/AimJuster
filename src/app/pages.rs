// SPDX-License-Identifier: MIT
//! Every page of the window.

use super::charts::{self, Layer};
use super::theme::*;
use super::trainer::Kind;
use super::{App, Page};
use aimjuster::core::calibrate::Mode;
use aimjuster::core::games::{self, Vertical};
use aimjuster::core::profile::{Limits, Profile, V2};
use aimjuster::core::rawaccel::{self, DriverStatus, Merge};
use aimjuster::core::store::{self, Preset};
use egui::{Color32, RichText};
use std::path::PathBuf;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Native Windows file / folder dialog through PowerShell (no extra dependencies).
pub(super) fn dialog(kind: &str, filter: &str, name: &str) -> Option<PathBuf> {
    let q = |s: &str| s.replace('\'', "''");
    let script = match kind {
        "folder" => "Add-Type -AssemblyName System.Windows.Forms; [Console]::OutputEncoding=[System.Text.Encoding]::UTF8; $d = New-Object System.Windows.Forms.FolderBrowserDialog; if ($d.ShowDialog() -eq 'OK') { [Console]::Out.Write($d.SelectedPath) }".to_string(),
        k => format!(
            "Add-Type -AssemblyName System.Windows.Forms; [Console]::OutputEncoding=[System.Text.Encoding]::UTF8; $d = New-Object System.Windows.Forms.{}FileDialog; $d.Filter = '{}'; $d.FileName = '{}'; if ($d.ShowDialog() -eq 'OK') {{ [Console]::Out.Write($d.FileName) }}",
            if k == "save" { "Save" } else { "Open" },
            q(filter),
            q(name)
        ),
    };
    let mut cmd = std::process::Command::new("powershell");
    cmd.args(["-NoProfile", "-STA", "-Command", &script]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(PathBuf::from(s))
    }
}

/// Run this exe with `args` as administrator (Windows asks first) and return its result line.
fn run_elevated(args: &[String]) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let result = std::env::temp_dir().join(format!("aimjuster-elevated-{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&result);
    let mut all: Vec<String> = args.to_vec();
    all.push("--result-file".into());
    all.push(result.display().to_string());
    let q = |s: &str| format!("'{}'", s.replace('\'', "''"));
    let arg_list = all.iter().map(|a| q(&format!("\"{a}\""))).collect::<Vec<_>>().join(",");
    let script = format!("Start-Process -FilePath {} -ArgumentList {} -Verb RunAs -Wait -WindowStyle Hidden", q(&exe.display().to_string()), arg_list);
    let mut cmd = std::process::Command::new("powershell");
    cmd.args(["-NoProfile", "-Command", &script]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let _ = cmd.output().map_err(|e| e.to_string())?;
    let text = std::fs::read_to_string(&result).map_err(|_| "Cancelled (administrator permission wasn't given).".to_string())?;
    let _ = std::fs::remove_file(&result);
    let mut lines = text.lines();
    let code = lines.next().unwrap_or("1").trim().to_string();
    let msg = lines.collect::<Vec<_>>().join(" ");
    if code == "0" {
        Ok(msg)
    } else {
        Err(msg)
    }
}

pub(super) fn open_in_explorer(path: &std::path::Path) {
    let opener = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let _ = std::process::Command::new(opener).arg(path).spawn();
}

fn copy_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).color(DIM()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button(crate::app::i18n::s("Copy")).clicked() {
                ui.ctx().copy_text(value.to_string());
            }
            ui.label(RichText::new(value).font(strong_font(15.0)).color(TEXT()));
        });
    });
}

fn pct_slider(ui: &mut egui::Ui, label: &str, v: &mut f64, max_dev: f64) -> bool {
    let mut p = (*v - 1.0) * 100.0;
    let r = ui
        .horizontal(|ui| {
            ui.add_sized([96.0, 20.0], egui::Label::new(RichText::new(label).color(DIM())));
            ui.add(egui::Slider::new(&mut p, -max_dev * 100.0..=max_dev * 100.0).step_by(0.1).custom_formatter(|x, _| format!("{x:+.1}%")).custom_parser(|s| s.trim_end_matches('%').trim().parse().ok()))
        })
        .inner;
    if r.changed() {
        *v = 1.0 + p / 100.0;
    }
    r.changed()
}

fn profile_chart(ui: &mut egui::Ui, size: f32, p: &Profile, label: &str, acc: Color32) {
    let f = |a: f64| p.gain_at(a);
    let one = |_a: f64| 1.0;
    charts::polar(ui, size, &[Layer { label: "No change", color: FAINT(), dashed: true, f: &one }, Layer { label, color: acc, dashed: false, f: &f }], None, acc);
}

fn status_text(s: DriverStatus) -> (&'static str, Color32) {
    match s {
        DriverStatus::Running => ("Raw Accel driver running", GOOD),
        DriverStatus::Installed => ("Raw Accel installed (restart may be needed)", WARN),
        DriverStatus::Missing => ("Raw Accel not installed", DIM()),
        DriverStatus::Unknown => ("Raw Accel status unknown", DIM()),
    }
}

impl App {
    // ------------------------------------------------------------------ Home

    pub fn page_home(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        self.promo_banner(ui);
        ui.add_space(14.0);
        heading(ui, "Directional aim calibration", "AimJuster measures where your flicks land in every direction and builds a profile that cancels your steady overshoot.");
        if !self.settings.seen_intro {
            card(ui, "How it works", |ui| {
                let steps = if cfg!(windows) {
                    [
                        ("1", "Calibrate: flick to about 100 targets in 16 directions. AimJuster reads your raw mouse counts, not the cursor."),
                        ("2", "It finds the steady part of your error per direction (overall, vertical, left, up, rotation) and ignores misfires."),
                        ("3", "Verify with a blind A/B round, then apply it to Raw Accel's driver, your mouse's X/Y DPI, or a game's vertical setting."),
                        ("4", "Your profile lives in the mouse driver, so it works in every game and on the desktop. Nothing is injected into games, and AimJuster can stay quietly in the tray."),
                    ]
                } else {
                    [
                        ("1", "Calibrate: flick to about 100 targets in 16 directions. AimJuster reads your raw mouse counts, not the cursor."),
                        ("2", "It finds the steady part of your error per direction (overall, vertical, left, up, rotation) and ignores misfires."),
                        ("3", "Verify with a blind A/B round, then find your best sensitivity and try it in the 3D flick test."),
                        ("4", "Apply shows the numbers to set: your mouse's X/Y DPI and your game's sensitivity and vertical setting. Nothing is injected into games."),
                    ]
                };
                for (n, t) in steps {
                    ui.horizontal(|ui| {
                        pill(ui, n, acc);
                        ui.label(t);
                    });
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if primary(ui, "Take the 2-minute tutorial", acc).clicked() {
                        super::tutorial::start(self);
                    }
                    if secondary(ui, "Got it").clicked() {
                        self.settings.seen_intro = true;
                        self.save_settings();
                    }
                });
            });
            ui.add_space(12.0);
        }
        self.home_quick(ui);
        ui.add_space(12.0);
        ui.columns(2, |cols| {
            card(&mut cols[0], "Active profile", |ui| {
                ui.label(RichText::new(&self.active.name).font(strong_font(18.0)).color(acc));
                ui.label(RichText::new(self.active.profile.summary()).size(12.5).color(DIM()));
                ui.add_space(4.0);
                let p = self.active.profile;
                profile_chart(ui, 330.0, &p, "Gain by direction", acc);
                ui.horizontal(|ui| {
                    if primary(ui, "Apply it", acc).clicked() {
                        self.page = Page::Apply;
                    }
                    if secondary(ui, "Practice with it").clicked() {
                        self.start_trainer(Kind::Practice, p);
                    }
                });
            });
            let ui = &mut cols[1];
            card(ui, "Your steps", |ui| {
                let calibrated = self.result.as_ref().map(|r| r.ok).unwrap_or(false);
                let verified = self.verify.is_some();
                let applied = self.active.name != "Neutral";
                for (done, title, sub, page) in [
                    (calibrated, "Calibrate", "About 3 minutes of flicks.", Page::Calibrate),
                    (verified, "Verify", "Blind A/B round, 40 flicks.", Page::Verify),
                    (applied, "Apply", "Raw Accel, mouse DPI or game.", Page::Apply),
                ] {
                    ui.horizontal(|ui| {
                        pill(ui, if done { "done" } else { "to do" }, if done { GOOD } else { FAINT() });
                        ui.vertical(|ui| {
                            ui.label(RichText::new(title).font(strong_font(15.0)));
                            ui.label(RichText::new(sub).size(12.0).color(DIM()));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(crate::app::i18n::s("Open")).clicked() {
                                self.page = page;
                            }
                        });
                    });
                    ui.add_space(2.0);
                }
            });
            ui.add_space(10.0);
            card(ui, "Setup", |ui| {
                let g = self.game();
                copy_row(ui, "Game", &g.name);
                copy_row(ui, "Mouse DPI", &format!("{:.0}", self.settings.dpi));
                copy_row(ui, "cm / 360°", &format!("{:.1}", self.cm360()));
                let (t, c) = status_text(self.ra.status);
                ui.horizontal(|ui| pill(ui, t, c));
                if ui.link(crate::app::i18n::s("Change setup")).clicked() {
                    self.page = Page::Settings;
                }
            });
            if let Some(r) = self.result.as_ref().filter(|r| r.ok) {
                ui.add_space(10.0);
                card(ui, "Last calibration", |ui| {
                    ui.label(format!("{} clean flicks of {}.", r.n_valid, r.n_trials));
                    ui.label(RichText::new(format!("First-flick error {:.1}% → {:.1}% on unseen flicks.", r.driver.cv_error_before * 100.0, r.driver.cv_error_after * 100.0)).color(DIM()));
                    if ui.link(crate::app::i18n::s("See results")).clicked() {
                        self.page = Page::Results;
                    }
                });
            }
        });
    }

    // ------------------------------------------------------------------ Calibrate

    pub(super) fn setup_fields(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        let games = self.games();
        egui::Grid::new("setup").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
            ui.label(RichText::new(crate::app::i18n::s("Game")).color(DIM()));
            let cur = self.game();
            egui::ComboBox::from_id_salt("game").selected_text(&cur.name).width(260.0).show_ui(ui, |ui| {
                for g in &games {
                    if ui.selectable_label(g.id == self.settings.game_id, &g.name).clicked() {
                        self.settings.game_id = g.id.clone();
                        changed = true;
                    }
                }
            });
            ui.end_row();
            ui.label(RichText::new(crate::app::i18n::s("Mouse DPI")).color(DIM()));
            changed |= ui.add(egui::DragValue::new(&mut self.settings.dpi).range(50.0..=32000.0).speed(10.0)).changed();
            ui.end_row();
            let g = self.game();
            if g.yaw.is_some() {
                ui.label(RichText::new(format!("In-game {}", g.sens_label)).color(DIM()));
                changed |= ui.add(egui::DragValue::new(&mut self.settings.game_sens).range(0.001..=100.0).speed(0.005).max_decimals(4)).changed();
            } else {
                ui.label(RichText::new(crate::app::i18n::s("cm per 360° turn")).color(DIM()));
                changed |= ui.add(egui::DragValue::new(&mut self.settings.cm360).range(5.0..=200.0).speed(0.1).max_decimals(2)).changed();
            }
            ui.end_row();
            ui.label(RichText::new(crate::app::i18n::s("Horizontal FOV")).color(DIM()));
            changed |= ui.add(egui::Slider::new(&mut self.settings.fov_h, 60.0..=130.0).step_by(1.0).suffix("°")).changed();
            ui.end_row();
            ui.label(RichText::new(crate::app::i18n::s("Result")).color(DIM()));
            ui.label(RichText::new(format!("{:.1} cm/360°  ·  {:.4}° per count", self.cm360(), self.deg_per_count())).color(self.acc()));
            ui.end_row();
        });
        ui.label(RichText::new(self.game().note).size(12.0).color(FAINT()));
        if changed {
            self.save_settings();
        }
        changed
    }

    pub fn page_calibrate(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Calibrate", "Match your in-game feel, pick a length, and flick. Raw mouse counts are recorded while the trainer is open — nothing else.");
        self.sens_finder_card(ui);
        ui.add_space(12.0);
        self.arena_card(ui);
        ui.add_space(12.0);
        ui.columns(2, |cols| {
            card(&mut cols[0], "Your setup", |ui| {
                self.setup_fields(ui);
            });
            let ui = &mut cols[1];
            card(ui, "Length", |ui| {
                for m in Mode::ALL {
                    let sel = self.settings.mode == m;
                    let mins = m.trials() as f64 * 1.35 / 60.0;
                    let text = format!("{}  ·  {} targets  ·  about {:.0} min", m.label(), m.trials(), mins.ceil());
                    if ui.selectable_label(sel, RichText::new(text).size(14.5)).clicked() {
                        self.settings.mode = m;
                        self.save_settings();
                    }
                }
                ui.label(RichText::new(crate::app::i18n::s("Standard is the sweet spot. Precision narrows the intervals for players with very steady aim.")).size(12.0).color(FAINT()));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::app::i18n::s("Target size")).color(DIM()));
                    if ui.add(egui::Slider::new(&mut self.settings.target_size, 0.6..=1.8).step_by(0.05).custom_formatter(|v, _| format!("{:.0}%", v * 100.0))).changed() {
                        self.save_settings();
                    }
                });
            });
            ui.add_space(10.0);
            card(ui, "Before you start", |ui| {
                for t in [
                    "Use your normal grip, mousepad and posture. Warm up for a minute first.",
                    "Each target appears after you hold still. Flick and click like in a game: fast and natural.",
                    "Don't slow down to be perfect — your natural first flick is what gets measured.",
                    "Esc pauses. Switching windows pauses too.",
                ] {
                    ui.label(RichText::new(format!("•  {t}")).color(DIM()));
                }
                if !cfg!(windows) {
                    let note = super::rawinput::input_note();
                    ui.add_space(4.0);
                    if note.is_empty() {
                        ui.label(RichText::new(if cfg!(target_os = "macos") { "macOS asks once to allow Input Monitoring so AimJuster can read exact mouse counts." } else { "AimJuster reads exact mouse counts from /dev/input (needs the input group) or falls back to the window's movement." }).size(12.0).color(FAINT()));
                    } else {
                        ui.label(RichText::new(format!("Mouse reading: {note}")).size(12.0).color(if note.starts_with("Window") { WARN } else { FAINT() }));
                    }
                }
            });
        });
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            let label = if self.session_trials.is_empty() { "Start calibration" } else { "Add a round to this session" };
            if primary(ui, label, acc).clicked() {
                self.start_trainer(Kind::Calibration, Profile::IDENTITY);
            }
            if secondary(ui, "Warm up (not recorded)").clicked() {
                self.start_trainer(Kind::Practice, Profile::IDENTITY);
            }
            if !self.session_trials.is_empty() {
                ui.label(RichText::new(format!("This session has {} flicks.", self.session_trials.len())).color(DIM()));
                if ui.link(crate::app::i18n::s("Start a fresh session")).clicked() {
                    self.new_session();
                }
            }
        });
    }

    // ------------------------------------------------------------------ Results

    pub fn page_results(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Results", "What your flicks say, and the profile that follows from them.");
        if self.analyzing.is_some() {
            card(ui, "", |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("Analysing {} flicks: parsing each flick, fitting 5 models, cross-checking on held-out flicks…", self.session_trials.len()));
                });
            });
            return;
        }
        let Some(r) = self.result.clone() else {
            card(ui, "No calibration yet", |ui| {
                ui.label(RichText::new(crate::app::i18n::s("Run a calibration to see where your flicks land.")).color(DIM()));
                if primary(ui, "Go to Calibrate", acc).clicked() {
                    self.page = Page::Calibrate;
                }
            });
            self.sessions_card(ui);
            return;
        };
        if !r.ok {
            card(ui, "Not enough data yet", |ui| {
                ui.label(&r.message);
                ui.horizontal(|ui| {
                    if primary(ui, "Add a round", acc).clicked() {
                        self.start_trainer(Kind::Calibration, Profile::IDENTITY);
                    }
                    if secondary(ui, "Start fresh").clicked() {
                        self.new_session();
                        self.page = Page::Calibrate;
                    }
                });
                self.rejects_list(ui, &r);
            });
            return;
        }
        let (rec, _axes) = self.recommended().unwrap_or((Profile::IDENTITY, Profile::IDENTITY));
        ui.horizontal(|ui| {
            pill(ui, &r.message, if r.driver.mask.count() > 0 { GOOD } else { acc });
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            stat(ui, "Clean flicks", &format!("{} / {}", r.n_valid, r.n_trials), "misfires are ignored", TEXT());
            stat(ui, "Flick spread", &format!("{:.1}%", r.sigma_along * 100.0), "lower = steadier aim", TEXT());
            stat(ui, "Corrections", &format!("{:.2}", r.mean_corrections), "extra movements per flick", TEXT());
            stat(ui, "Hit rate", &format!("{:.0}%", r.hit_rate * 100.0), "clicks on target", TEXT());
            stat(ui, "Reaction", &format!("{:.0} ms", r.mean_reaction * 1000.0), "target to first move", TEXT());
        });
        ui.add_space(12.0);
        ui.columns(2, |cols| {
            card(&mut cols[0], "Where your first flick lands", |ui| {
                ui.label(RichText::new(crate::app::i18n::s("Outside the white ring = overshoot in that direction, inside = undershoot. Bars show your middle 50%.")).size(12.0).color(DIM()));
                let model = r.driver.profile;
                let fit_line = |a: f64| {
                    let u = V2::from_angle_deg(a);
                    model.invert(u).dot(u)
                };
                charts::polar(ui, 380.0, &[Layer { label: "Fitted", color: VIOLET, dashed: false, f: &fit_line }], Some(&r.bins), acc);
            });
            card(&mut cols[1], "Your profile", |ui| {
                ui.label(RichText::new(crate::app::i18n::s("How much each direction gets scaled once applied.")).size(12.0).color(DIM()));
                profile_chart(ui, 380.0, &rec, "Recommended", acc);
            });
        });
        ui.add_space(12.0);
        ui.columns(2, |cols| {
            card(&mut cols[0], "Expected effect", |ui| {
                ui.label(RichText::new(crate::app::i18n::s("Measured on flicks the fit never saw (cross-validation), at full strength.")).size(12.0).color(DIM()));
                ui.add_space(4.0);
                charts::before_after(ui, "Distance from target after the first flick (median)", r.driver.cv_error_before, r.driver.cv_error_after, acc);
                ui.add_space(6.0);
                ui.label(format!("{:.0}% of unseen flicks would have landed closer.", r.driver.cv_improved_share * 100.0));
                if r.driver.mask.count() == 0 {
                    ui.label(RichText::new(crate::app::i18n::s("No correction is supported by your data, so nothing changes. That's a good sign.")).color(GOOD));
                }
            });
            let ui = &mut cols[1];
            card(ui, "Details", |ui| {
                let fitted = r.driver.profile;
                egui::Grid::new("params").num_columns(4).spacing([18.0, 6.0]).striped(false).show(ui, |ui| {
                    for h in ["", "Recommended", "90% range", ""] {
                        ui.label(RichText::new(h).size(12.0).color(FAINT()));
                    }
                    ui.end_row();
                    let rows: [(&str, f64, f64, f64, bool, bool); 5] = [
                        ("Overall", rec.sens, r.driver.ci_low[0], r.driver.ci_high[0], r.driver.mask.sens, false),
                        ("Vertical", rec.yx, r.driver.ci_low[1], r.driver.ci_high[1], r.driver.mask.yx, false),
                        ("Left", rec.left, r.driver.ci_low[2], r.driver.ci_high[2], r.driver.mask.left, false),
                        ("Up", rec.up, r.driver.ci_low[3], r.driver.ci_high[3], r.driver.mask.up, false),
                        ("Rotation", rec.rotation, r.driver.ci_low[4], r.driver.ci_high[4], r.driver.mask.rotation, true),
                    ];
                    // With overall sensitivity left alone (or set by the distance curve), "Overall"
                    // is only the factor that keeps the direction balance neutral on average.
                    let overall_balanced = !self.settings.include_overall || self.recommended_curve().is_some();
                    for (name, v, lo, hi, kept, deg) in rows {
                        ui.label(RichText::new(name).color(DIM()));
                        if name == "Overall" && overall_balanced {
                            ui.label(RichText::new(pct(v)).font(strong_font(14.5)).color(FAINT()));
                            ui.label(RichText::new(format!("fitted {} … {}", pct(lo), pct(hi))).size(12.5).color(FAINT()));
                            ui.label(RichText::new(if self.recommended_curve().is_some() { "set by the curve" } else { "balance only" }).size(12.0).color(FAINT()));
                            ui.end_row();
                            continue;
                        }
                        ui.label(RichText::new(if deg { format!("{v:+.1}°") } else { pct(v) }).font(strong_font(14.5)).color(if kept { TEXT() } else { FAINT() }));
                        ui.label(RichText::new(if !kept { "—".into() } else if deg { format!("{lo:+.1}° … {hi:+.1}°") } else { format!("{} … {}", pct(lo), pct(hi)) }).size(12.5).color(DIM()));
                        ui.label(RichText::new(if kept { "kept" } else { "not supported" }).size(12.0).color(if kept { GOOD } else { FAINT() }));
                        ui.end_row();
                    }
                });
                let _ = fitted;
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::app::i18n::s("Strength")).color(DIM()));
                    if ui.add(egui::Slider::new(&mut self.settings.strength, 0.0..=1.0).step_by(0.05).custom_formatter(|v, _| format!("{:.0}%", v * 100.0))).changed() {
                        self.save_settings();
                    }
                });
                if ui.checkbox(&mut self.settings.include_overall, crate::app::i18n::s("Also change overall sensitivity (otherwise only the direction balance)")).changed() {
                    self.save_settings();
                }
                if self.settings.include_overall {
                    ui.label(RichText::new(format!("Your flicks overshoot by {:.1}% overall; this would correct it.", (1.0 / r.driver.profile.sens - 1.0) * 100.0)).size(12.0).color(FAINT()));
                }
            });
        });
        if let Some(cf) = r.curve.clone() {
            ui.add_space(12.0);
            card(ui, "Automatic distance correction", |ui| {
                ui.label(RichText::new(crate::app::i18n::s("Corrects flicks that go too far or fall short depending on their size, by giving fast (long) flicks a little more gain and slow (short) ones a little less. It works on the mouse signal only, like any acceleration curve, in every game.")).size(12.5).color(DIM()));
                ui.add_space(4.0);
                match cf.curve {
                    Some(c) => {
                        ui.label(format!("Your flicks: {} per doubling of distance. Curve exponent {:.3} (floor {:.2}x, cap {:.2}x).", if cf.distance_slope < 0.0 { format!("{:+.1}% shorter", ((2f64).powf(cf.distance_slope) - 1.0) * 100.0) } else { format!("{:+.1}% longer", ((2f64).powf(cf.distance_slope) - 1.0) * 100.0) }, c.exponent, c.floor, c.cap));
                        charts::before_after(ui, "Distance error of the first flick on unseen flicks (median)", cf.cv_before, cf.cv_after, acc);
                        if cf.cv_constant > 0.0 {
                            ui.label(RichText::new(format!("A plain sensitivity change instead: {:.1}%. The curve is only used when it beats both.", cf.cv_constant * 100.0)).size(12.0).color(DIM()));
                        }
                        if cf.helps {
                            pill(ui, "Helps on flicks it never saw", GOOD);
                        } else if cf.cv_after < cf.cv_before * aimjuster::core::methods::HELP_MARGIN {
                            pill(ui, "A plain sensitivity change does as well: curve not used", WARN);
                            ui.label(RichText::new(crate::app::i18n::s("Your flicks are mostly too fast or too slow overall, not different by distance. Turn on \"Also change overall sensitivity\" above to correct that.")).size(12.0).color(DIM()));
                        } else {
                            pill(ui, "Wouldn't help on unseen flicks: not used", WARN);
                        }
                    }
                    None => {
                        ui.label(RichText::new(crate::app::i18n::s("No distance pattern to correct in this calibration.")).color(GOOD));
                    }
                }
                if ui.checkbox(&mut self.settings.distance_correction, crate::app::i18n::s("Use the distance correction when it helps")).changed() {
                    self.save_settings();
                }
            });
        }
        if !r.methods.is_empty() {
            ui.add_space(12.0);
            card(ui, "Calculation method", |ui| {
                ui.label(RichText::new(crate::app::i18n::s("Same flicks, different maths. Each method is scored on flicks it never saw (lower is better).")).size(12.5).color(DIM()));
                ui.add_space(4.0);
                let auto = aimjuster::core::methods::auto_pick(&r.methods).map(|m| m.method);
                let best = r.methods.iter().min_by(|a, b| a.cv_error.partial_cmp(&b.cv_error).unwrap_or(std::cmp::Ordering::Equal)).map(|m| m.method);
                egui::Grid::new("methods").num_columns(8).spacing([16.0, 6.0]).show(ui, |ui| {
                    for h in ["", "Method", "Overall", "Vertical", "Left", "Up", "Rotation", "Unseen-flick error"] {
                        ui.label(RichText::new(h).size(12.0).color(FAINT()));
                    }
                    ui.end_row();
                    for m in aimjuster::core::methods::Method::ALL {
                        let row = aimjuster::core::methods::pick(&r.methods, m);
                        let Some(row) = row else { continue };
                        let sel = self.settings.method == m;
                        if ui.radio(sel, "").clicked() && !sel {
                            self.settings.method = m;
                            self.save_settings();
                        }
                        let name = if m == aimjuster::core::methods::Method::Auto { format!("Auto → {}", row.method.short()) } else { m.label().to_string() };
                        ui.label(RichText::new(name).color(if sel { acc } else { TEXT() })).on_hover_text(m.description());
                        let p = row.profile;
                        for v in [p.sens, p.yx, p.left, p.up] {
                            ui.label(RichText::new(pct(v)).size(13.0).color(DIM()));
                        }
                        ui.label(RichText::new(format!("{:+.1}°", if p.rotation.abs() < 0.05 { 0.0 } else { p.rotation })).size(13.0).color(DIM()));
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{:.2}%", row.cv_error * 100.0)).font(strong_font(13.5)));
                            if !row.helps {
                                pill(ui, "wouldn't help", WARN);
                            } else if m != aimjuster::core::methods::Method::Auto && Some(m) == best {
                                pill(ui, "lowest", GOOD);
                            }
                        });
                        ui.end_row();
                    }
                });
                let _ = auto;
                ui.add_space(4.0);
                ui.label(RichText::new(self.settings.method.description()).size(12.0).color(FAINT()));
                ui.label(RichText::new(crate::app::i18n::s("In held-out testing on simulated players with known biases, Robust had the lowest error on mixed players and by far the fewest false corrections, so it is the default.")).size(12.0).color(FAINT()));
            });
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if primary(ui, "Use this profile", acc).clicked() {
                let name = format!("Calibration {}", &store::now_stamp()[..16]);
                let preset = Preset { name: name.clone(), profile: rec, notes: format!("{} clean flicks, {} game.", r.n_valid, self.game().name), game_id: self.settings.game_id.clone(), created: store::now_stamp(), source: "calibration".into(), measured_on: self.session_base, curve: self.recommended_curve(), flick: self.active.flick, angle_snap: self.active.angle_snap };
                match store::save_preset(&self.dir, &preset) {
                    Ok(_) => {
                        self.reload_presets();
                        self.set_active(preset);
                        self.toast(format!("Saved as \"{name}\" and set active. Next: Verify or Apply."), GOOD);
                    }
                    Err(e) => self.toast(e, BAD),
                }
            }
            if secondary(ui, "Blind check this profile").clicked() {
                self.start_trainer(Kind::Verify, rec);
            }
            if secondary(ui, "Add a round").clicked() {
                self.start_trainer(Kind::Calibration, Profile::IDENTITY);
            }
            if secondary(ui, "Re-analyse").clicked() {
                self.analyze();
            }
        });
        if !r.warnings.is_empty() || !r.rejects.is_empty() {
            ui.add_space(12.0);
            card(ui, "Notes", |ui| {
                for w in &r.warnings {
                    ui.label(RichText::new(format!("•  {w}")).color(WARN));
                }
                if r.distance_slope.abs() > 0.03 {
                    ui.label(RichText::new(format!("•  Distance effect: {:+.1}% overshoot change per doubling of distance.", ((2f64).powf(r.distance_slope) - 1.0) * 100.0)).color(DIM()));
                }
                self.rejects_list(ui, &r);
            });
        }
        ui.add_space(12.0);
        self.sessions_card(ui);
    }

    fn rejects_list(&self, ui: &mut egui::Ui, r: &aimjuster::core::calibrate::CalibrationResult) {
        for (why, n) in &r.rejects {
            ui.label(RichText::new(format!("•  {n} flick(s) skipped: {why}")).size(12.5).color(DIM()));
        }
    }

    fn sessions_card(&mut self, ui: &mut egui::Ui) {
        if self.sessions.is_empty() {
            return;
        }
        card(ui, "Calibration history", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("Every calibration is saved on this PC with all raw flicks, so it can be re-analysed later.")).size(12.5).color(DIM()));
            let mut load: Option<PathBuf> = None;
            let mut delete: Option<PathBuf> = None;
            for (path, line) in self.session_summaries.iter().take(12) {
                ui.horizontal(|ui| {
                    if ui.small_button(crate::app::i18n::s("Load")).clicked() {
                        load = Some(path.clone());
                    }
                    if ui.small_button(RichText::new(crate::app::i18n::s("Delete")).color(BAD)).clicked() {
                        delete = Some(path.clone());
                    }
                    ui.label(RichText::new(line).size(12.5).color(DIM()));
                });
            }
            if let Some(p) = load {
                match store::load_session(&p) {
                    Some(s) => {
                        self.session_trials = s.trials;
                        self.result = s.result;
                        self.session_base = s.measured_on;
                        self.refresh_coach();
                        self.toast(crate::app::i18n::s("Session loaded."), self.acc());
                    }
                    None => self.toast(crate::app::i18n::s("That session file couldn't be read."), BAD),
                }
            }
            if let Some(p) = delete {
                match store::delete_session(&p) {
                    Ok(()) => {
                        self.refresh_sessions();
                        self.toast(crate::app::i18n::s("Session deleted."), DIM());
                    }
                    Err(e) => self.toast(e, BAD),
                }
            }
            if ui.link(crate::app::i18n::s("Open the sessions folder")).clicked() {
                let _ = std::fs::create_dir_all(store::sessions_dir(&self.dir));
                open_in_explorer(&store::sessions_dir(&self.dir));
            }
        });
    }

    // ------------------------------------------------------------------ Verify

    pub fn page_verify(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Verify", "A blind A/B round: 40 flicks, half with your profile and half without, in random order. You won't know which is which.");
        let p = self.active.profile;
        card(ui, "Profile under test", |ui| {
            ui.label(RichText::new(&self.active.name).font(strong_font(16.0)).color(acc));
            ui.label(RichText::new(p.summary()).size(12.5).color(DIM()));
            ui.add_space(6.0);
            if p == Profile::IDENTITY && self.active.curve.is_none() {
                ui.label(RichText::new(crate::app::i18n::s("The active profile is Neutral — pick or create one first (Results or Presets).")).color(WARN));
            } else if primary(ui, "Start blind check", acc).clicked() {
                self.start_trainer(Kind::Verify, p);
            }
            ui.label(RichText::new(crate::app::i18n::s("The first flicks with a new profile feel different; the check measures that first-day effect honestly.")).size(12.0).color(FAINT()));
        });
        if let Some(rep) = self.verify.clone() {
            ui.add_space(12.0);
            card(ui, "Result", |ui| {
                let col = match rep.better {
                    Some(true) => GOOD,
                    Some(false) => BAD,
                    None => WARN,
                };
                pill(ui, &rep.verdict, col);
                ui.add_space(8.0);
                let show = |ui: &mut egui::Ui, title: &str, s: &aimjuster::core::verify::Side| {
                    ui.label(RichText::new(title).font(strong_font(15.0)));
                    ui.label(format!("First-flick error  {:.1}%", s.primary_error * 100.0));
                    ui.label(format!("Corrections per flick  {:.2}", s.corrections));
                    ui.label(format!("Time to click  {:.0} ms", s.time_to_click * 1000.0));
                    ui.label(format!("Hit rate  {:.0}%   ({} flicks)", s.hit_rate * 100.0, s.n));
                };
                ui.columns(2, |c| {
                    show(&mut c[0], "Without profile", &rep.baseline);
                    show(&mut c[1], "With profile", &rep.profile);
                });
                ui.add_space(6.0);
                ui.label(RichText::new(format!("Difference {:+.1} points (90% range {:+.1} … {:+.1}).", rep.diff * 100.0, rep.diff_lo * 100.0, rep.diff_hi * 100.0)).size(12.5).color(DIM()));
            });
        }
    }

    // ------------------------------------------------------------------ Apply

    pub fn page_apply(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Apply", "Put the profile where it works in every game without AimJuster running.");
        let prof = self.active.profile;
        let axes = self.active_axes();
        ui.horizontal(|ui| {
            ui.label(RichText::new(crate::app::i18n::s("Applying")).color(DIM()));
            ui.label(RichText::new(&self.active.name).font(strong_font(15.0)).color(acc));
            ui.label(RichText::new(prof.summary()).size(12.5).color(FAINT()));
            if self.active.curve.is_some() {
                ui.label(RichText::new(crate::app::i18n::s("+ automatic distance correction")).size(12.5).color(acc));
            }
        });
        if self.active.curve.is_some() {
            ui.label(RichText::new(crate::app::i18n::s("The distance correction goes in with the profile through AimJuster Driver or Raw Accel. Mouse onboard memory and in-game settings can't carry it.")).size(12.0).color(DIM()));
        }
        ui.add_space(8.0);
        if cfg!(windows) {
            self.ajdriver_card(ui, prof);
            ui.add_space(12.0);
            self.rawaccel_card(ui, prof);
        } else {
            card(ui, "On this system", |ui| {
                ui.label(RichText::new(crate::app::i18n::s("The mouse drivers AimJuster writes to (Raw Accel and AimJuster Driver) are Windows-only, and Linux and macOS have no driver that corrects each direction separately. Use your mouse's X/Y DPI (works in every game, on every PC) or your game's vertical setting below: together they cover overall speed and the vertical difference.")).size(12.5).color(DIM()));
            });
        }
        ui.add_space(12.0);
        ui.columns(2, |cols| {
            card(&mut cols[0], "Mouse software (onboard memory)", |ui| {
                ui.label(RichText::new(crate::app::i18n::s("Most gaming mice can store separate X and Y DPI. Set these in your mouse's software and save to the mouse.")).size(12.5).color(DIM()));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::app::i18n::s("DPI step")).color(DIM()));
                    for s in [1.0, 10.0, 50.0, 100.0] {
                        if ui.selectable_label(self.settings.dpi_step == s, format!("{s:.0}")).clicked() {
                            self.settings.dpi_step = s;
                            self.save_settings();
                        }
                    }
                });
                let (x, y, ratio) = games::mouse_dpi(self.settings.dpi, &axes, self.settings.dpi_step, self.settings.include_overall);
                copy_row(ui, "X DPI", &format!("{x:.0}"));
                copy_row(ui, "Y DPI", &format!("{y:.0}"));
                let err = (ratio / axes.yx - 1.0) * 100.0;
                ui.label(RichText::new(format!("Vertical {} (target {}), rounding error {:+.2}%.", pct(ratio), pct(axes.yx), err)).size(12.0).color(FAINT()));
                if err.abs() > 1.0 {
                    ui.label(RichText::new(crate::app::i18n::s("This DPI step is too coarse for your ratio. Pick a smaller step if your mouse software allows it, or use Raw Accel.")).size(12.0).color(WARN));
                }
                if (prof.left - 1.0).abs() > 0.005 || (prof.up - 1.0).abs() > 0.005 || prof.rotation.abs() > 0.2 {
                    ui.label(RichText::new(crate::app::i18n::s("Mouse DPI only covers the vertical part. Left/up differences and rotation need Raw Accel.")).size(12.0).color(WARN));
                }
            });
            card(&mut cols[1], "In-game settings", |ui| {
                let g = self.game();
                ui.label(RichText::new(&g.name).font(strong_font(15.0)));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Current {}", g.sens_label)).color(DIM()));
                    if ui.add(egui::DragValue::new(&mut self.settings.game_sens).range(0.001..=1000.0).speed(0.005).max_decimals(4)).changed() {
                        self.save_settings();
                    }
                });
                if !matches!(g.vertical, Vertical::None) {
                    ui.horizontal(|ui| {
                        let label = match &g.vertical {
                            Vertical::Multiplier { .. } => "Current vertical multiplier",
                            Vertical::SeparateY { .. } => "Current Y value",
                            Vertical::PitchYaw { .. } => "Current pitch",
                            Vertical::None => "",
                        };
                        ui.label(RichText::new(label).color(DIM()));
                        if ui.add(egui::DragValue::new(&mut self.settings.vertical_now).range(0.0..=1000.0).speed(0.005).max_decimals(4)).changed() {
                            self.save_settings();
                        }
                    });
                }
                if matches!(g.vertical, Vertical::None) {
                    ui.label(RichText::new(crate::app::i18n::s("This game has no vertical setting. Use Raw Accel (every direction) or your mouse's X/Y DPI.")).color(WARN));
                }
                for (k, v) in games::game_values(&g, &axes, self.settings.game_sens, self.settings.vertical_now, self.settings.include_overall) {
                    if k != "Vertical" {
                        copy_row(ui, &k, &v);
                    }
                }
                ui.label(RichText::new(&g.note).size(12.0).color(FAINT()));
                if ui.link(crate::app::i18n::s("Pick a different game")).clicked() {
                    self.page = Page::Settings;
                }
            });
        });
        ui.add_space(12.0);
        card(ui, "Where each option works", |ui| {
            egui::Grid::new("coverage").num_columns(3).spacing([20.0, 6.0]).show(ui, |ui| {
                for h in ["Option", "Covers", "Works in"] {
                    ui.label(RichText::new(h).size(12.0).color(FAINT()));
                }
                ui.end_row();
                let rows = [
                    ("AimJuster Driver", "overall, vertical, left, up, rotation", "every game and the desktop (raw input and normal cursor), no app running"),
                    ("Raw Accel driver", "overall, vertical, left, up, rotation", "every game and the desktop (raw input and normal cursor), no app running"),
                    ("Mouse X/Y DPI", "overall and vertical", "every game, every PC the mouse is plugged into"),
                    ("In-game setting", "overall and vertical (if the game has it)", "only that game"),
                ];
                for (a, b, c) in rows.into_iter().skip(if cfg!(windows) { 0 } else { 2 }) {
                    ui.label(RichText::new(a).font(strong_font(14.0)));
                    ui.label(RichText::new(b).color(DIM()));
                    ui.label(RichText::new(c).color(DIM()));
                    ui.end_row();
                }
            });
            if self.ra.status == DriverStatus::Running {
                pill(ui, "Raw Accel driver is running: a written profile is active in all games right now", GOOD);
            }
            ui.label(RichText::new(crate::app::i18n::s("Pick one place per setting: stacking the same correction in the driver and the mouse doubles it.")).size(12.0).color(WARN));
        });
        ui.add_space(12.0);
        card(ui, "Share", |ui| {
            let code = store::share_code(&self.active);
            ui.label(RichText::new(crate::app::i18n::s("Send this code to a friend or keep it as a backup. Import it on the Presets page.")).size(12.5).color(DIM()));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut code.clone()).desired_width(640.0).font(egui::TextStyle::Monospace));
                if ui.button(crate::app::i18n::s("Copy")).clicked() {
                    ui.ctx().copy_text(code.clone());
                    self.toast(crate::app::i18n::s("Share code copied."), acc);
                }
            });
        });
    }

    fn ajdriver_card(&mut self, ui: &mut egui::Ui, prof: Profile) {
        use aimjuster::core::ajdriver::{self, Status};
        let acc = self.acc();
        card(ui, "AimJuster Driver (our own driver, beta)", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("AimJuster's own mouse filter driver (ajdrv.sys). It applies your full profile — overall, vertical, left, up, rotation and the distance correction — below Windows Raw Input, so the desktop cursor and every game get it with nothing running.")).size(12.5).color(DIM()));
            ui.horizontal(|ui| {
                let (t, c) = match self.aj_status {
                    Status::Running => ("Driver loaded", GOOD),
                    Status::Installed => ("Installed, loads after a restart", WARN),
                    Status::Missing => ("Not installed", DIM()),
                    Status::Unknown => ("Status unknown", DIM()),
                };
                pill(ui, t, c);
                if ui.small_button(crate::app::i18n::s("Refresh")).clicked() {
                    self.aj_status = ajdriver::status();
                }
            });
            match self.aj_status {
                Status::Running | Status::Installed => {
                    ui.horizontal(|ui| {
                        if primary(ui, "Send profile to driver", acc).clicked() {
                            let base = self.active.measured_on.unwrap_or(Profile::IDENTITY);
                            let p = aimjuster::core::profile::compose(&prof, &base).0.clamped(&Limits::default());
                            let mut args: Vec<String> = vec!["--driver-apply-values".into(), format!("{}", p.sens), format!("{}", p.yx), format!("{}", p.left), format!("{}", p.up), format!("{}", p.rotation)];
                            if let Some(c) = self.active.curve {
                                args.extend(["--curve".to_string(), format!("{}", c.exponent), format!("{}", c.scale), format!("{}", c.floor), format!("{}", c.cap)]);
                            }
                            if self.active.angle_snap > 0.0 {
                                args.extend(["--snap".to_string(), format!("{}", self.active.angle_snap)]);
                            }
                            if let Some(fl) = self.active.gain().flick {
                                args.extend(["--flick".to_string(), format!("{}", fl.slow), format!("{}", fl.fast), format!("{}", fl.low), format!("{}", fl.high)]);
                            }
                            self.aj_msg = Some(match run_elevated(&args) {
                                Ok(m) => {
                                    self.settings.ajdrv_last = Some(p);
                                    self.save_settings();
                                    (m, GOOD)
                                }
                                Err(e) => (e, BAD),
                            });
                        }
                        if secondary(ui, "Set driver neutral").clicked() {
                            self.aj_msg = Some(match run_elevated(&["--driver-off".to_string()]) {
                                Ok(m) => {
                                    self.settings.ajdrv_last = None;
                                    self.save_settings();
                                    (m, GOOD)
                                }
                                Err(e) => (e, BAD),
                            });
                        }
                    });
                    ui.label(RichText::new(crate::app::i18n::s("Windows asks for administrator permission once per change. Don't stack it with Raw Accel: use one driver.")).size(12.0).color(FAINT()));
                    if self.active.curve.is_some() {
                        ui.label(RichText::new(crate::app::i18n::s("Includes your automatic distance correction (speed curve), applied per mouse report like Raw Accel.")).size(12.0).color(acc));
                    }
                }
                _ => {
                    ui.label(RichText::new(crate::app::i18n::s("Comes with AimJuster: the one-click install puts it in the driver folder beside the program (and it's in the Windows .zip). It isn't Microsoft-signed yet, so Windows only loads it in test-signing mode, which kernel anti-cheat games refuse. For everyday play, Raw Accel below gives the same result.")).size(12.5).color(DIM()));
                }
            }
            #[cfg(windows)]
            {
                let folder = super::driver_files::folder();
                let have = folder.join("ajdrv.sys").is_file();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if have { format!("Driver files: {}", show_path(&folder)) } else { "Driver files: install AimJuster to get the driver folder.".into() }).size(12.0).color(FAINT()));
                    if have && ui.small_button(crate::app::i18n::s("Open folder")).clicked() {
                        open_in_explorer(&folder);
                    }
                });
                if have {
                    ui.horizontal(|ui| {
                        if self.aj_status == Status::Missing && secondary(ui, "Install driver…").on_hover_text(crate::app::i18n::s("Runs install.ps1 as administrator in a window you can read. It refuses unsigned drivers and a test signature without test-signing mode, so your mouse can't end up dead.")).clicked() {
                            self.aj_msg = Some(match super::driver_files::run_script("install.ps1") {
                                Ok(()) => ("The installer runs in its own window: read what it says, then press Refresh.".into(), acc),
                                Err(e) => (e, BAD),
                            });
                        }
                        if self.aj_status != Status::Missing && ui.small_button(crate::app::i18n::s("Remove driver…")).clicked() {
                            self.aj_msg = Some(match super::driver_files::run_script("uninstall.ps1") {
                                Ok(()) => ("The removal runs in its own window. Restart Windows afterwards.".into(), acc),
                                Err(e) => (e, BAD),
                            });
                        }
                    });
                }
            }
            if let Some((m, c)) = &self.aj_msg {
                ui.label(RichText::new(m).color(*c));
            }
        });
    }

    fn rawaccel_card(&mut self, ui: &mut egui::Ui, prof: Profile) {
        let acc = self.acc();
        card(ui, "Raw Accel driver (recommended: covers every direction)", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("Raw Accel is a free, Microsoft-signed mouse driver used by many players. Once AimJuster writes your profile and the driver loads it, it works in every game. Install it and test that it really changes your mouse on the Extra tools page.")).size(12.5).color(DIM()));
            ui.horizontal(|ui| {
                let (t, c) = status_text(self.ra.status);
                pill(ui, t, c);
                if ui.small_button(crate::app::i18n::s("Refresh")).clicked() {
                    self.ra.status = rawaccel::driver_status();
                    self.reload_rawaccel();
                }
                if ui.link(crate::app::i18n::s("Install or test Raw Accel (Extra tools)")).clicked() {
                    self.page = Page::Tools;
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::app::i18n::s("Raw Accel folder")).color(DIM()));
                // The screenshot tour shows the folder without the account name.
                let mut shown = show_path(std::path::Path::new(&self.ra.dir));
                let field = if self.tour.is_some() { &mut shown } else { &mut self.ra.dir };
                let r = ui.add(egui::TextEdit::singleline(field).desired_width(420.0).hint_text("folder that contains writer.exe"));
                if r.lost_focus() {
                    self.settings.rawaccel_dir = self.ra.dir.clone();
                    self.save_settings();
                    self.reload_rawaccel();
                }
                if ui.button(crate::app::i18n::s("Browse…")).clicked() {
                    if let Some(p) = dialog("folder", "", "") {
                        self.ra.dir = p.display().to_string();
                        self.settings.rawaccel_dir = self.ra.dir.clone();
                        self.save_settings();
                        self.reload_rawaccel();
                    }
                }
                if ui.button(crate::app::i18n::s("Find it")).clicked() {
                    self.ra.installs = rawaccel::find_installs();
                    self.ra.searched = true;
                    if let Some(first) = self.ra.installs.first() {
                        self.ra.dir = first.display().to_string();
                        self.settings.rawaccel_dir = self.ra.dir.clone();
                        self.save_settings();
                        self.reload_rawaccel();
                    }
                }
            });
            if self.ra.searched && self.ra.installs.is_empty() {
                ui.label(RichText::new(crate::app::i18n::s("No Raw Accel folder found. Install it on the Extra tools page, or use Browse….")).size(12.0).color(WARN));
            }
            let dir = PathBuf::from(self.ra.dir.trim());
            let has_writer = !self.ra.dir.trim().is_empty() && dir.join("writer.exe").is_file();
            if !self.ra.dir.trim().is_empty() && !has_writer {
                ui.label(RichText::new(crate::app::i18n::s("That folder has no writer.exe. Pick the folder you unzipped Raw Accel into.")).size(12.0).color(WARN));
            }
            if has_writer && self.ra.file.is_none() {
                ui.label(RichText::new(crate::app::i18n::s("No settings.json yet. Open Raw Accel once (rawaccel.exe) so it creates one, or let AimJuster create a neutral file.")).size(12.5).color(DIM()));
                if secondary(ui, "Create settings.json").clicked() {
                    let f = rawaccel::RaFile { path: dir.join("settings.json"), json: rawaccel::default_settings("1.7.1") };
                    match rawaccel::save_with_backup(&f, &store::now_stamp().replace([':', ' '], "-")) {
                        Ok(_) => {
                            self.reload_rawaccel();
                            self.toast(crate::app::i18n::s("Created a neutral settings.json."), acc);
                        }
                        Err(e) => self.toast(e, BAD),
                    }
                }
            }
            if self.ra.file.is_some() && !self.ra.profiles.is_empty() {
                let idx = self.settings.rawaccel_profile.min(self.ra.profiles.len() - 1);
                let current = self.ra.profiles[idx].current;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::app::i18n::s("Raw Accel profile")).color(DIM()));
                    egui::ComboBox::from_id_salt("ra-prof").selected_text(&self.ra.profiles[idx].name).show_ui(ui, |ui| {
                        for p in &self.ra.profiles {
                            if ui.selectable_label(p.index == idx, &p.name).clicked() {
                                self.settings.rawaccel_profile = p.index;
                            }
                        }
                    });
                    ui.label(RichText::new(format!("Raw Accel {}", rawaccel::version(self.ra.file.as_ref().unwrap()))).size(12.0).color(FAINT()));
                });
                // Combine with what was active while the flicks were recorded (not with what the
                // file holds now), so writing twice gives the same values as writing once.
                let base = self.active.measured_on;
                match base {
                    Some(b) => {
                        ui.label(RichText::new(format!("This calibration was recorded with a driver profile active ({}). AimJuster writes your correction combined with it.", b.summary())).size(12.0).color(FAINT()));
                        ui.checkbox(&mut self.ra.ignore_base, crate::app::i18n::s("Ignore that and write the correction on its own"));
                    }
                    None => {
                        ui.label(RichText::new(crate::app::i18n::s("No driver profile was active when this was measured, so AimJuster writes it as is. Writing again gives the same values.")).size(12.0).color(FAINT()));
                    }
                }
                let merge = if base.is_some() && !self.ra.ignore_base { Merge::Combine } else { Merge::Replace };
                let (planned, worst) = rawaccel::planned(&base.unwrap_or(Profile::IDENTITY), &prof, merge);
                let planned = planned.clamped(&Limits::default());
                egui::Grid::new("ra-diff").num_columns(3).spacing([24.0, 4.0]).show(ui, |ui| {
                    for h in ["", "Now", "After"] {
                        ui.label(RichText::new(h).size(12.0).color(FAINT()));
                    }
                    ui.end_row();
                    let rows = [
                        (rawaccel::K_OUTPUT_DPI, format!("{:.1}", current.sens * 1000.0), format!("{:.1}", planned.sens * 1000.0)),
                        ("Y/X ratio (vertical)", format!("{:.4}", current.yx), format!("{:.4}", planned.yx)),
                        ("L/R ratio (left)", format!("{:.4}", current.left), format!("{:.4}", planned.left)),
                        ("U/D ratio (up)", format!("{:.4}", current.up), format!("{:.4}", planned.up)),
                        ("Rotation", format!("{:+.2}°", current.rotation), format!("{:+.2}°", planned.rotation)),
                    ];
                    for (k, a, b) in rows {
                        ui.label(RichText::new(k).color(DIM()));
                        let same = a == b;
                        ui.label(a);
                        ui.label(RichText::new(b).color(if same { TEXT() } else { acc }));
                        ui.end_row();
                    }
                });
                match self.active.curve {
                    Some(c) => {
                        ui.label(RichText::new(format!("Also writes your distance correction as Raw Accel's own acceleration: power curve, exponent {:.3}, floor {:.2}x, cap {:.2}x (currently: {}).", c.exponent, c.floor, c.cap, rawaccel::accel_mode(self.ra.file.as_ref().unwrap(), idx))).size(12.0).color(acc));
                    }
                    None => {
                        let mode = rawaccel::accel_mode(self.ra.file.as_ref().unwrap(), idx);
                        if mode != "noaccel" {
                            ui.label(RichText::new(format!("Raw Accel's acceleration now: {mode}. This preset has no speed curve, so writing puts back the acceleration you had before AimJuster's first write.")).size(12.0).color(FAINT()));
                        }
                    }
                }
                if worst > 0.002 {
                    ui.label(RichText::new(format!("Stacking with rotation isn't exactly representable; closest fit is within {:.2}%.", worst * 100.0)).size(12.0).color(FAINT()));
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let write = |activate: bool, app: &mut App| {
                        let Some(mut f) = app.ra.file.clone() else { return };
                        // Same writer as game mode: direction values, straight lines, and the speed
                        // curve (flick curve as a table, distance correction as power mode, or the
                        // player's own acceleration back when the preset has neither).
                        let g = app.active.gain();
                        let v = aimjuster::core::switcher::DriverValues { profile: planned, curve: g.curve, flick: g.flick, angle_snap: app.active.angle_snap.clamp(0.0, 30.0) };
                        let own = app.own_accel_for(&f, idx);
                        if let Err(e) = aimjuster::core::switcher::write_rawaccel(&mut f, idx, &v, own.as_ref()) {
                            app.ra.msg = Some((e, BAD));
                            return;
                        }
                        match rawaccel::save_with_backup(&f, &store::now_stamp().replace([':', ' '], "-")) {
                            Ok(backup) => {
                                let mut msg = format!("Saved. Backup: {}", backup.file_name().and_then(|n| n.to_str()).unwrap_or("?"));
                                let mut col = GOOD;
                                if activate {
                                    match rawaccel::activate(&dir) {
                                        Ok(()) => msg = "Written and activated in the driver. You can close AimJuster.".into(),
                                        Err(e) => {
                                            msg = e;
                                            col = BAD;
                                        }
                                    }
                                }
                                app.ra.msg = Some((msg, col));
                                app.reload_rawaccel();
                            }
                            Err(e) => app.ra.msg = Some((e, BAD)),
                        }
                    };
                    if primary(ui, "Write and activate", acc).clicked() {
                        write(true, self);
                    }
                    if secondary(ui, "Write settings only").clicked() {
                        write(false, self);
                    }
                });
                let backups = rawaccel::backups(&dir);
                if !backups.is_empty() {
                    ui.collapsing(format!("Backups ({})", backups.len()), |ui| {
                        for b in backups.iter().take(10) {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(b.file_name().and_then(|n| n.to_str()).unwrap_or("?")).size(12.5).color(DIM()));
                                if ui.small_button(crate::app::i18n::s("Restore")).clicked() {
                                    let target = dir.join("settings.json");
                                    match std::fs::copy(b, &target) {
                                        Ok(_) => {
                                            self.ra.msg = Some(("Restored. Press Write and activate on Raw Accel's own app (or here) to load it.".into(), acc));
                                            self.reload_rawaccel();
                                        }
                                        Err(e) => self.ra.msg = Some((e.to_string(), BAD)),
                                    }
                                }
                            });
                        }
                    });
                }
            }
            if let Some((m, c)) = &self.ra.msg {
                ui.label(RichText::new(m).color(*c));
            }
        });
    }

    // ------------------------------------------------------------------ Presets

    pub fn page_presets(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Presets", "Your saved profiles. Tune by hand, test drive, share or import.");
        let all = self.all_presets();
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            card(ui, "Library", |ui| {
                for p in &all {
                    let sel = self.selected_preset.as_deref() == Some(p.name.as_str());
                    let active = self.active.name == p.name;
                    ui.horizontal(|ui| {
                        let text = RichText::new(&p.name).size(14.5).color(if sel { acc } else { TEXT() });
                        if ui.selectable_label(sel, text).clicked() {
                            self.selected_preset = Some(p.name.clone());
                            self.edit = p.profile;
                            self.edit_name = p.name.clone();
                            self.edit_notes = p.notes.clone();
                        }
                        if active {
                            pill(ui, "active", GOOD);
                        }
                        if p.source == "built-in" {
                            pill(ui, "built-in", FAINT());
                        }
                    });
                }
            });
            ui.add_space(10.0);
            card(ui, "Import", |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.share_input).hint_text("paste an AJ1-… share code").desired_width(300.0));
                    if ui.button(crate::app::i18n::s("Import code")).clicked() {
                        match store::parse_share_code(&self.share_input) {
                            Ok(mut p) => {
                                while self.all_presets().iter().any(|x| x.name == p.name) {
                                    p.name.push_str(" (imported)");
                                }
                                if let Err(e) = store::save_preset(&self.dir, &p) {
                                    self.toast(e, BAD);
                                } else {
                                    self.reload_presets();
                                    self.selected_preset = Some(p.name.clone());
                                    self.edit = p.profile;
                                    self.edit_name = p.name.clone();
                                    self.share_input.clear();
                                    self.toast("Imported.", GOOD);
                                }
                            }
                            Err(e) => self.toast(e, BAD),
                        }
                    }
                });
                if ui.button(crate::app::i18n::s("Import a preset file…")).clicked() {
                    if let Some(path) = dialog("open", "AimJuster preset (*.json)|*.json", "") {
                        match std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Preset>(&t).ok()).filter(|p| p.profile.is_finite()) {
                            Some(mut p) => {
                                p.profile = p.profile.clamped(&Limits::default());
                                p.source = "imported".into();
                                let _ = store::save_preset(&self.dir, &p);
                                self.reload_presets();
                                self.toast(format!("Imported \"{}\".", p.name), GOOD);
                            }
                            None => self.toast(crate::app::i18n::s("That file isn't an AimJuster preset."), BAD),
                        }
                    }
                }
            });
            let ui = &mut cols[1];
            card(ui, "Edit", |ui| {
                let selected = all.iter().find(|p| Some(p.name.as_str()) == self.selected_preset.as_deref()).cloned();
                let builtin = selected.as_ref().map(|p| p.source == "built-in").unwrap_or(false);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::app::i18n::s("Name")).color(DIM()));
                    ui.add(egui::TextEdit::singleline(&mut self.edit_name).desired_width(280.0));
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::app::i18n::s("Notes")).color(DIM()));
                    ui.add(egui::TextEdit::singleline(&mut self.edit_notes).desired_width(280.0));
                });
                ui.add_space(4.0);
                let lim = Limits::default();
                pct_slider(ui, "Overall", &mut self.edit.sens, 0.5);
                pct_slider(ui, "Vertical", &mut self.edit.yx, lim.ratio_max - 1.0);
                pct_slider(ui, "Left", &mut self.edit.left, lim.ratio_max - 1.0);
                pct_slider(ui, "Up", &mut self.edit.up, lim.ratio_max - 1.0);
                ui.horizontal(|ui| {
                    ui.add_sized([96.0, 20.0], egui::Label::new(RichText::new(crate::app::i18n::s("Rotation")).color(DIM())));
                    ui.add(egui::Slider::new(&mut self.edit.rotation, -lim.rotation_max..=lim.rotation_max).step_by(0.1).suffix("°"));
                });
                self.edit = self.edit.clamped(&lim);
                let e = self.edit;
                profile_chart(ui, 300.0, &e, "Gain by direction", acc);
                ui.horizontal_wrapped(|ui| {
                    let name = self.edit_name.trim().to_string();
                    let (notes, game_id) = (self.edit_notes.clone(), self.settings.game_id.clone());
                    let make = |src: &str| Preset { name: name.clone(), profile: e, notes: notes.clone(), game_id: game_id.clone(), created: store::now_stamp(), source: src.into(), measured_on: None, curve: None, flick: None, angle_snap: 0.0 };
                    if primary(ui, "Set active", acc).clicked() {
                        let p = selected.clone().filter(|s| s.name == name && s.profile == e).unwrap_or_else(|| make("manual"));
                        if p.source != "built-in" {
                            let _ = store::save_preset(&self.dir, &p);
                            self.reload_presets();
                        }
                        self.set_active(p);
                        self.toast(crate::app::i18n::s("Active profile changed. Apply it on the Apply page."), GOOD);
                    }
                    let can_save = !name.is_empty() && store::builtin_presets().iter().all(|b| b.name != name);
                    if ui.add_enabled(can_save, egui::Button::new("Save")).on_disabled_hover_text("Built-in names can't be overwritten; pick a new name.").clicked() {
                        let src = selected.as_ref().filter(|s| s.name == name).map(|s| s.source.clone()).unwrap_or_else(|| "manual".into());
                        match store::save_preset(&self.dir, &make(if src == "built-in" { "manual" } else { &src })) {
                            Ok(_) => {
                                self.reload_presets();
                                self.selected_preset = Some(name.clone());
                                if self.active.name == name {
                                    self.active.profile = e;
                                }
                                self.toast("Saved.", GOOD);
                            }
                            Err(err) => self.toast(err, BAD),
                        }
                    }
                    if ui.button(crate::app::i18n::s("Practice with it")).clicked() {
                        self.start_trainer(Kind::Practice, e);
                    }
                    if ui.button(crate::app::i18n::s("Export file…")).clicked() {
                        if let Some(path) = dialog("save", "AimJuster preset (*.json)|*.json", &format!("{name}.json")) {
                            match store::write_json(&path, &make("manual")) {
                                Ok(()) => self.toast("Exported.", GOOD),
                                Err(err) => self.toast(err, BAD),
                            }
                        }
                    }
                    if ui.button(crate::app::i18n::s("Copy share code")).clicked() {
                        ui.ctx().copy_text(store::share_code(&make("manual")));
                        self.toast(crate::app::i18n::s("Share code copied."), acc);
                    }
                    if !builtin && selected.is_some() && ui.button(RichText::new(crate::app::i18n::s("Delete")).color(BAD)).clicked() {
                        if let Some(s) = &selected {
                            let _ = store::delete_preset(&self.dir, &s.name);
                            self.reload_presets();
                            self.selected_preset = None;
                            self.toast("Deleted.", DIM());
                        }
                    }
                });
            });
        });
    }

    // ------------------------------------------------------------------ Coach

    pub fn page_coach(&mut self, ui: &mut egui::Ui) {
        use aimjuster::core::coach::{FixKind, Focus};
        let acc = self.acc();
        heading(ui, "Coach", "Finds the patterns behind your misses and turns each one into a fix: your profile, a personal drill, or a habit. It learns only from flicks in AimJuster's trainer and never touches a game.");
        let Some(report) = self.coach.clone() else {
            card(ui, "No calibration to coach yet", |ui| {
                ui.label(RichText::new(crate::app::i18n::s("Run a calibration first. The Coach studies every flick of it.")).color(DIM()));
                if primary(ui, "Go to Calibrate", acc).clicked() {
                    self.page = Page::Calibrate;
                }
            });
            return;
        };
        let v = report.vitals;
        ui.horizontal_wrapped(|ui| {
            stat(ui, "First-flick error", &format!("{:.1}%", v.first_flick_error * 100.0), "distance from target after flick 1", TEXT());
            stat(ui, "Consistency", &format!("{:.1}%", v.consistency * 100.0), "spread, under 9% is steady", TEXT());
            stat(ui, "Corrections", &format!("{:.2}", v.corrections), "extra movements per flick", TEXT());
            stat(ui, "Hit rate", &format!("{:.0}%", v.hit_rate * 100.0), "clicks on target", TEXT());
            stat(ui, "Reaction", &format!("{:.0} ms", v.reaction_ms), "target to first move", TEXT());
        });
        ui.add_space(12.0);
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            card(ui, "What holds your aim back", |ui| {
                if report.findings.is_empty() {
                    ui.label(RichText::new(crate::app::i18n::s("Nothing stands out: your flicks are steady and on target. Keep warming up and recalibrate every few weeks.")).color(GOOD));
                }
                for f in &report.findings {
                    egui::Frame::none().fill(CARD_HI()).rounding(10.0).inner_margin(egui::Margin::same(12.0)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&f.title).font(strong_font(15.0)));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let col = match f.fix {
                                    FixKind::Profile => acc,
                                    FixKind::Drill => VIOLET,
                                    FixKind::Habit => WARN,
                                };
                                pill(ui, f.fix.label(), col);
                            });
                        });
                        // Severity bar.
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 5.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 2.0, LINE());
                        let mut fill = rect;
                        fill.set_width(rect.width() * f.severity.clamp(0.05, 1.0) as f32);
                        ui.painter().rect_filled(fill, 2.0, if f.severity > 0.6 { BAD } else if f.severity > 0.3 { WARN } else { GOOD });
                        ui.label(RichText::new(&f.evidence).size(13.0).color(TEXT()));
                        ui.label(RichText::new(&f.advice).size(12.5).color(DIM()));
                        if let Some(focus) = f.focus {
                            if ui.button(format!("Start drill: {}", focus.label())).clicked() {
                                self.start_drill(focus);
                            }
                        }
                        if f.fix == FixKind::Profile && ui.link(crate::app::i18n::s("Open Apply")).clicked() {
                            self.page = Page::Apply;
                        }
                    });
                    ui.add_space(6.0);
                }
            });
            let ui = &mut cols[1];
            card(ui, "Drills", |ui| {
                ui.label(RichText::new(crate::app::i18n::s("40 targets, built from your weak spots, with your active profile applied. Afterwards the Coach compares the same measure with your calibration.")).size(12.5).color(DIM()));
                if let Some(plan) = &report.drill {
                    if primary(ui, &format!("Recommended: {}", plan.title), acc).clicked() {
                        self.start_drill(plan.focus);
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    for focus in [Focus::Distance, Focus::Directions, Focus::Consistency, Focus::Precision] {
                        if ui.button(focus.label()).clicked() {
                            self.start_drill(focus);
                        }
                    }
                });
                ui.add_space(6.0);
                ui.label(RichText::new(format!("Short / medium / long flicks land at {:+.0}% / {:+.0}% / {:+.0}% of the distance.", (report.distance_ratios[0] - 1.0) * 100.0, (report.distance_ratios[1] - 1.0) * 100.0, (report.distance_ratios[2] - 1.0) * 100.0)).size(12.5).color(FAINT()));
            });
            if let Some(d) = self.drill_report.clone() {
                ui.add_space(10.0);
                card(ui, &format!("Last drill: {}", d.focus.label()), |ui| {
                    let col = match d.improved {
                        Some(true) => GOOD,
                        Some(false) => WARN,
                        None => DIM(),
                    };
                    pill(ui, &d.verdict, col);
                    egui::Grid::new("drill-cmp").num_columns(3).spacing([20.0, 4.0]).show(ui, |ui| {
                        for h in ["", "Calibration", "Drill"] {
                            ui.label(RichText::new(h).size(12.0).color(FAINT()));
                        }
                        ui.end_row();
                        for (k, a, b) in &d.lines {
                            ui.label(RichText::new(k).color(DIM()));
                            ui.label(a);
                            ui.label(RichText::new(b).font(strong_font(14.0)).color(TEXT()));
                            ui.end_row();
                        }
                    });
                });
            }
            if self.history.len() >= 2 {
                ui.add_space(10.0);
                card(ui, "Progress across calibrations", |ui| {
                    let pts: Vec<f64> = self.history.iter().map(|h| h.1.first_flick_error * 100.0).collect();
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 120.0), egui::Sense::hover());
                    let p = ui.painter_at(rect);
                    let (lo, hi) = pts.iter().fold((f64::MAX, f64::MIN), |a, v| (a.0.min(*v), a.1.max(*v)));
                    let span = (hi - lo).max(1.0);
                    let line: Vec<egui::Pos2> = pts
                        .iter()
                        .enumerate()
                        .map(|(i, v)| egui::pos2(rect.left() + 10.0 + (rect.width() - 20.0) * i as f32 / (pts.len() - 1) as f32, rect.bottom() - 12.0 - (rect.height() - 24.0) * ((v - lo) / span) as f32))
                        .collect();
                    p.add(egui::Shape::line(line.clone(), egui::Stroke::new(2.0, acc)));
                    for q in &line {
                        p.circle_filled(*q, 3.5, acc);
                    }
                    ui.label(RichText::new(format!("First-flick error: {:.1}% → {:.1}% over {} calibrations (lower is better).", pts[0], pts[pts.len() - 1], pts.len())).size(12.5).color(DIM()));
                });
            }
        });
    }

    // ------------------------------------------------------------------ Settings

    pub fn page_settings(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Settings", "");
        self.account_card(ui);
        ui.add_space(12.0);
        self.share_card(ui);
        ui.add_space(12.0);
        self.devices_card(ui);
        ui.add_space(12.0);
        self.low_delay_card(ui);
        ui.add_space(12.0);
        self.layout_card(ui);
        ui.add_space(12.0);
        self.feedback_card(ui);
        ui.add_space(12.0);
        self.shortcuts_card(ui);
        ui.add_space(12.0);
        self.mousepad_card(ui);
        ui.add_space(12.0);
        card(ui, "Look and feel", |ui| {
            let mut changed = false;
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::app::i18n::s("Interface size")).color(DIM()));
                let mut pct = (self.settings.ui_zoom * 100.0).round();
                if ui.add(egui::Slider::new(&mut pct, 80.0..=150.0).step_by(5.0).suffix("%")).changed() {
                    self.settings.ui_zoom = pct / 100.0;
                    changed = true;
                }
            });
            changed |= ui.checkbox(&mut self.settings.performance, crate::app::i18n::s("Performance mode")).changed();
            ui.label(RichText::new(crate::app::i18n::s("For slower PCs: no moving background, no animations, no 3D hover and no hit effects. Your choices below come back when you turn it off.")).size(12.0).color(FAINT()));
            changed |= ui.checkbox(&mut self.settings.reduce_motion, crate::app::i18n::s("Fewer animations (pages and cards appear at once)")).changed();
            changed |= ui.checkbox(&mut self.settings.layout.tilt, crate::app::i18n::s("3D hover: cards lift, charts and the banner lean toward your mouse")).changed();
            if changed {
                self.save_settings();
            }
        });
        ui.add_space(12.0);
        card(ui, "Check everything", |ui| {
            ui.label(RichText::new(if cfg!(windows) { "Runs every end-to-end check on this PC: calibration maths, real mouse input, the keyboard hook, game mode, setup and uninstall, Windows settings and the mouse driver. Takes about 15 seconds; your mouse pointer twitches once (the input test) and nothing of yours is changed: game mode and setup run in scratch folders, the keyboard check uses F13-F24." } else { "Checks the calibration maths and how AimJuster reads your mouse on this system (exact counts, or the window fallback and why)." }).size(12.5).color(DIM()));
            ui.horizontal(|ui| {
                let running = self.checks_rx.is_some();
                if primary(ui, if running { "Checking…" } else { "Check everything" }, acc).clicked() && !running {
                    let kb = self.keyboard.is_some();
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(super::checks::run_all(kb));
                    });
                    self.checks_rx = Some(rx);
                    self.check_results.clear();
                }
                if running {
                    ui.spinner();
                }
            });
            if !self.check_results.is_empty() {
                use super::checks::Status;
                let fails = self.check_results.iter().filter(|c| c.status == Status::Fail).count();
                ui.add_space(4.0);
                ui.label(RichText::new(if fails == 0 { format!("All checks passed ({}).", self.checks_at) } else { format!("{fails} check(s) failed ({}).", self.checks_at) }).font(strong_font(15.0)).color(if fails == 0 { GOOD } else { BAD }));
                for c in self.check_results.clone() {
                    let (mark, col) = match c.status {
                        Status::Pass => ("✔", GOOD),
                        Status::Fail => ("✖", BAD),
                        Status::Skip => ("–", FAINT()),
                        Status::Note => ("●", WARN),
                    };
                    egui::CollapsingHeader::new(RichText::new(format!("{mark}  {}", c.name)).color(col)).id_salt(format!("check-{}", c.name)).show(ui, |ui| {
                        ui.label(RichText::new(&c.detail).size(12.0).color(DIM()));
                    });
                }
            }
        });
        ui.add_space(12.0);
        ui.columns(2, |cols| {
            card(&mut cols[0], "Mouse and game", |ui| {
                self.setup_fields(ui);
            });
            card(&mut cols[1], "Profile options", |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::app::i18n::s("Correction strength")).color(DIM()));
                    if ui.add(egui::Slider::new(&mut self.settings.strength, 0.0..=1.0).step_by(0.05).custom_formatter(|v, _| format!("{:.0}%", v * 100.0))).changed() {
                        self.save_settings();
                    }
                });
                ui.label(RichText::new(crate::app::i18n::s("100% applies the full measured correction. Lower values are gentler while you get used to it.")).size(12.0).color(FAINT()));
                if ui.checkbox(&mut self.settings.include_overall, crate::app::i18n::s("Also change overall sensitivity")).changed() {
                    self.save_settings();
                }
                if ui.checkbox(&mut self.settings.show_trails, crate::app::i18n::s("Show the flick path after each target")).changed() {
                    self.save_settings();
                }
                ui.add_space(8.0);
                ui.label(RichText::new(crate::app::i18n::s("Accent")).color(DIM()));
                ui.horizontal(|ui| {
                    for (rgb, name) in theme_accents() {
                        let col = accent(rgb);
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::click());
                        ui.painter().circle_filled(rect.center(), 11.0, col);
                        if self.settings.accent == rgb {
                            ui.painter().circle_stroke(rect.center(), 13.5, egui::Stroke::new(2.0, TEXT()));
                        }
                        if resp.on_hover_text(name).clicked() {
                            self.settings.accent = rgb;
                            let _ = col;
                            self.restyle(ui.ctx());
                            self.save_settings();
                        }
                    }
                    if ui.link(crate::app::i18n::s("Own colour, background and designs →")).clicked() {
                        self.page = Page::Design;
                    }
                });
            });
        });
        ui.add_space(12.0);
        ui.columns(2, |cols| {
            card(&mut cols[0], "Add a game", |ui| {
                ui.label(RichText::new(crate::app::i18n::s("For games that aren't listed. Saved in games.json in your data folder.")).size(12.5).color(DIM()));
                egui::Grid::new("newgame").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                    ui.label(RichText::new(crate::app::i18n::s("Name")).color(DIM()));
                    ui.add(egui::TextEdit::singleline(&mut self.new_game.name).desired_width(240.0));
                    ui.end_row();
                    ui.label(RichText::new(crate::app::i18n::s("Yaw (deg/count at sens 1)")).color(DIM()));
                    let mut yaw = self.new_game.yaw.unwrap_or(0.0);
                    if ui.add(egui::DragValue::new(&mut yaw).range(0.0..=10.0).speed(0.0005).max_decimals(5)).changed() {
                        self.new_game.yaw = if yaw > 0.0 { Some(yaw) } else { None };
                    }
                    ui.end_row();
                    ui.label(RichText::new(crate::app::i18n::s("Vertical setting")).color(DIM()));
                    let kinds = ["None", "Multiplier", "Separate X/Y"];
                    let cur = match self.new_game.vertical {
                        Vertical::None | Vertical::PitchYaw { .. } => 0,
                        Vertical::Multiplier { .. } => 1,
                        Vertical::SeparateY { .. } => 2,
                    };
                    egui::ComboBox::from_id_salt("vkind").selected_text(kinds[cur]).show_ui(ui, |ui| {
                        if ui.selectable_label(cur == 0, kinds[0]).clicked() {
                            self.new_game.vertical = Vertical::None;
                        }
                        if ui.selectable_label(cur == 1, kinds[1]).clicked() {
                            self.new_game.vertical = Vertical::Multiplier { label: "Vertical multiplier".into() };
                        }
                        if ui.selectable_label(cur == 2, kinds[2]).clicked() {
                            self.new_game.vertical = Vertical::SeparateY { x_label: "X sensitivity".into(), y_label: "Y sensitivity".into() };
                        }
                    });
                    ui.end_row();
                });
                let ok = !self.new_game.name.trim().is_empty();
                if ui.add_enabled(ok, egui::Button::new("Add game")).clicked() {
                    let mut g = self.new_game.clone();
                    g.id = format!("custom-{}", g.name.trim().to_lowercase().replace(' ', "-"));
                    g.note = "Added by you.".into();
                    g.custom = true;
                    self.custom_games.retain(|x| x.id != g.id);
                    self.custom_games.push(g.clone());
                    match store::save_custom_games(&self.dir, &self.custom_games) {
                        Ok(()) => {
                            self.settings.game_id = g.id;
                            self.save_settings();
                            self.new_game.name.clear();
                            self.toast(crate::app::i18n::s("Game added and selected."), GOOD);
                        }
                        Err(e) => self.toast(e, BAD),
                    }
                }
                let customs = self.custom_games.clone();
                for g in customs {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&g.name).color(DIM()));
                        if ui.small_button(crate::app::i18n::s("Remove")).clicked() {
                            self.custom_games.retain(|x| x.id != g.id);
                            let _ = store::save_custom_games(&self.dir, &self.custom_games);
                        }
                    });
                }
            });
            card(&mut cols[1], "Data", |ui| {
                ui.label(RichText::new(format!("Everything is stored locally in {}", show_path(&self.dir))).size(12.5).color(DIM()));
                ui.horizontal(|ui| {
                    if ui.button(crate::app::i18n::s("Open data folder")).clicked() {
                        let _ = std::fs::create_dir_all(&self.dir);
                        open_in_explorer(&self.dir);
                    }
                    if !self.confirm_reset {
                        if ui.button(RichText::new(crate::app::i18n::s("Reset settings…")).color(WARN)).clicked() {
                            self.confirm_reset = true;
                        }
                    } else {
                        ui.label(RichText::new(crate::app::i18n::s("Reset all settings? Presets and sessions stay.")).color(WARN));
                        if ui.button(crate::app::i18n::s("Yes, reset")).clicked() {
                            self.settings = store::Settings::default();
                            self.settings.seen_intro = true;
                            self.restyle(ui.ctx());
                            self.save_settings();
                            self.confirm_reset = false;
                            self.toast(crate::app::i18n::s("Settings reset."), acc);
                        }
                        if ui.button(crate::app::i18n::s("Cancel")).clicked() {
                            self.confirm_reset = false;
                        }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button(crate::app::i18n::s("Export full backup…")).clicked() {
                        let name = format!("aimjuster-backup-{}.json", store::now_stamp().replace([':', ' '], "-"));
                        if let Some(path) = dialog("save", "AimJuster backup (*.json)|*.json", &name) {
                            match store::write_json(&path, &store::make_backup(&self.dir)) {
                                Ok(()) => self.toast(crate::app::i18n::s("Backup saved: settings, presets, games and every session."), GOOD),
                                Err(e) => self.toast(e, BAD),
                            }
                        }
                    }
                    if ui.button(crate::app::i18n::s("Restore a backup…")).clicked() {
                        if let Some(path) = dialog("open", "AimJuster backup (*.json)|*.json", "") {
                            match store::load_backup(&path).and_then(|b| store::restore_backup(&self.dir, &b, true)) {
                                Ok(report) => {
                                    self.settings = store::Settings::load(&self.dir);
                                    self.restyle(ui.ctx());
                                    self.custom_games = store::load_custom_games(&self.dir);
                                    self.reload_presets();
                                    self.refresh_sessions();
                                    self.toast(report, GOOD);
                                }
                                Err(e) => self.toast(e, BAD),
                            }
                        }
                    }
                });
                ui.label(RichText::new(crate::app::i18n::s("Settings save the moment you change them. Every calibration is saved automatically.")).size(12.0).color(FAINT()));
                ui.label(RichText::new(crate::app::i18n::s("Put an empty file named portable.txt next to AimJuster.exe to keep data in a data folder beside it instead.")).size(12.0).color(FAINT()));
            });
        });
    }

    // ------------------------------------------------------------------ About

    pub fn page_flick(&mut self, ui: &mut egui::Ui) {
        use aimjuster::core::flick::{presets, Gain};
        let acc = self.acc();
        heading(ui, "Flick curve", "Your own acceleration, like Raw Accel's: slow movements get calmer, normal speed stays normal, fast flicks turn further. It goes into the mouse driver, so it works in every game.");
        let mut f = self.flick_edit;
        let on = self.active.flick.is_some();

        // Master switches: what is on for the active preset right now.
        card(ui, &format!("On \"{}\"", self.active.name), |ui| {
            ui.horizontal(|ui| {
                let mut fl = on;
                if ui.checkbox(&mut fl, RichText::new(crate::app::i18n::s("Flick curve")).size(15.0)).changed() {
                    self.save_flick(if fl { Some(f) } else { None });
                }
                ui.add_space(24.0);
                let mut sn = self.active.angle_snap > 0.0;
                if ui.checkbox(&mut sn, RichText::new(crate::app::i18n::s("Straight lines")).size(15.0)).changed() {
                    let v = if sn { self.snap_edit.max(1.0) } else { 0.0 };
                    self.save_snap(v);
                }
                ui.add_space(24.0);
                let mut dc = self.settings.distance_correction;
                if ui.checkbox(&mut dc, RichText::new(crate::app::i18n::s("Automatic distance correction")).size(15.0)).changed() {
                    self.settings.distance_correction = dc;
                    self.save_settings();
                }
            });
            ui.label(RichText::new(crate::app::i18n::s("Each switch is saved on the preset and sent to Raw Accel right away (when it runs), so it works in every game and on the desktop.")).size(12.0).color(FAINT()));
        });
        ui.add_space(12.0);

        card(ui, "Test & set up automatically", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("A 48-target round without any correction. AimJuster measures how your error changes with flick speed and distance and calculates the flick curve that fits you, checked on flicks it never saw.")).size(12.5).color(DIM()));
            ui.horizontal(|ui| {
                if primary(ui, "Run the flick test", acc).clicked() {
                    self.flick_test = true;
                    self.start_trainer(Kind::Calibration, Profile::IDENTITY);
                    if self.trainer.is_none() {
                        self.flick_test = false;
                    }
                }
            });
            if let Some(s) = self.flick_suggestion.clone() {
                ui.add_space(6.0);
                ui.label(RichText::new(&s.text).color(TEXT()));
                match s.curve {
                    Some(c) => {
                        ui.label(RichText::new(format!("Suggested: slow {:.2}x up to {:.2} counts/ms, fast {:.2}x from {:.1} counts/ms.", c.slow, c.low, c.fast, c.high)).color(acc));
                        ui.horizontal(|ui| {
                            if primary(ui, "Use these settings", acc).clicked() {
                                f = c;
                                self.flick_edit = c;
                                self.save_flick(Some(c));
                            }
                            if secondary(ui, "Just show them on the graph").clicked() {
                                f = c;
                            }
                        });
                    }
                    None => {
                        if on && secondary(ui, "Turn the flick curve off").clicked() {
                            self.save_flick(None);
                        }
                    }
                }
            }
        });
        ui.add_space(12.0);

        let editing = f.points.is_some();
        card(ui, if editing { "AimJuster Curve: drag the points (move your mouse to see where you land)" } else { "Live curve (move your mouse)" }, |ui| {
            let w = ui.available_width();
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, if editing { 300.0 } else { 260.0 }), if editing { egui::Sense::click_and_drag() } else { egui::Sense::hover() });
            let p = ui.painter_at(rect);
            let plot = rect.shrink2(egui::vec2(44.0, 22.0));
            let (vmin, vmax) = (0.05f64, 200.0f64);
            let (gmin, gmax) = if editing { (0.25f64, 3.0f64) } else { (0.4f64, 2.0f64) };
            let xs = |v: f64| plot.left() + ((v.max(vmin).ln() - vmin.ln()) / (vmax.ln() - vmin.ln())) as f32 * plot.width();
            let ys = |g: f64| plot.bottom() - ((g.clamp(gmin, gmax) - gmin) / (gmax - gmin)) as f32 * plot.height();
            p.rect_filled(plot, 8.0, cl(14, 18, 26, WELL()));
            // Zones: slow / normal / fast.
            let zone = |a: f64, b: f64, c: Color32, label: &str| {
                let r = egui::Rect::from_min_max(egui::pos2(xs(a), plot.top()), egui::pos2(xs(b), plot.bottom()));
                p.rect_filled(r, 0.0, c);
                p.text(egui::pos2(r.center().x, plot.top() + 10.0), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(11.5), FAINT());
            };
            // Solid tints (translucent fills blend much stronger than they look in this renderer).
            if !editing {
                zone(vmin, f.low, cl(16, 23, 38, tint(WELL(), [60, 110, 220], 0.12)), "slow · precise");
                zone(f.low, f.high, cl(17, 21, 29, WELL()), "normal");
                zone(f.high, vmax, cl(33, 21, 24, tint(WELL(), [240, 80, 80], 0.12)), "fast · flick");
            }
            // AimJuster Curve: drag a point, double-click to add one, right-click a point to remove it.
            if let Some(cp) = f.points {
                let pts = cp.points();
                let inv_x = |x: f32| (vmin.ln() + ((x - plot.left()) / plot.width()) as f64 * (vmax.ln() - vmin.ln())).exp();
                let inv_y = |y: f32| gmin + ((plot.bottom() - y) / plot.height()) as f64 * (gmax - gmin);
                let near = |pos: egui::Pos2| pts.iter().position(|&(x, y)| egui::pos2(xs(x), ys(y)).distance(pos) < 12.0);
                let mut next = pts.clone();
                if resp.drag_started() {
                    self.curve_drag = resp.interact_pointer_pos().and_then(near);
                }
                if resp.dragged() {
                    if let (Some(i), Some(pos)) = (self.curve_drag, resp.interact_pointer_pos()) {
                        if i < next.len() {
                            let lo = if i > 0 { next[i - 1].0 * 1.1 } else { vmin };
                            let hi = if i + 1 < next.len() { next[i + 1].0 / 1.1 } else { vmax };
                            let x = inv_x(pos.x).clamp(lo, hi.max(lo));
                            let y = (inv_y(pos.y).clamp(aimjuster::core::flick::CurvePoints::MIN_Y, gmin.max(gmax)) * 100.0).round() / 100.0;
                            next[i] = ((x * 1000.0).round() / 1000.0, y);
                        }
                    }
                }
                if resp.drag_stopped() {
                    self.curve_drag = None;
                }
                if resp.double_clicked() && next.len() < aimjuster::core::flick::MAX_POINTS {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        if near(pos).is_none() {
                            next.push((inv_x(pos.x), (inv_y(pos.y) * 100.0).round() / 100.0));
                        }
                    }
                }
                if resp.secondary_clicked() && next.len() > 2 {
                    if let Some(i) = resp.interact_pointer_pos().and_then(near) {
                        next.remove(i);
                    }
                }
                if next != pts {
                    if let Some(c) = aimjuster::core::flick::CurvePoints::from_slice(&next) {
                        f.points = Some(c);
                    }
                }
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(if self.curve_drag.is_some() { egui::CursorIcon::Grabbing } else if resp.hover_pos().and_then(near).is_some() { egui::CursorIcon::Grab } else { egui::CursorIcon::Crosshair });
                }
            }
            // Grid and axes.
            let grid: &[f64] = if editing { &[0.5, 1.0, 1.5, 2.0, 2.5, 3.0] } else { &[0.5, 1.0, 1.5, 2.0] };
            for &g in grid {
                let y = ys(g);
                p.line_segment([egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)], egui::Stroke::new(if g == 1.0 { 1.2 } else { 0.6 }, Color32::from_gray(if g == 1.0 { 70 } else { 40 })));
                p.text(egui::pos2(plot.left() - 6.0, y), egui::Align2::RIGHT_CENTER, format!("{g:.1}x"), egui::FontId::proportional(11.0), FAINT());
            }
            for v in [0.1, 1.0, 10.0, 100.0] {
                let x = xs(v);
                p.line_segment([egui::pos2(x, plot.top()), egui::pos2(x, plot.bottom())], egui::Stroke::new(0.6, Color32::from_gray(40)));
                p.text(egui::pos2(x, plot.bottom() + 11.0), egui::Align2::CENTER_CENTER, format!("{v}"), egui::FontId::proportional(11.0), FAINT());
            }
            p.text(egui::pos2(plot.right(), plot.bottom() + 11.0), egui::Align2::RIGHT_CENTER, "counts/ms", egui::FontId::proportional(11.0), FAINT());
            let curve_pts = |gain: &dyn Fn(f64) -> f64| -> Vec<egui::Pos2> {
                (0..=160).map(|i| {
                    let v = vmin * (vmax / vmin).powf(i as f64 / 160.0);
                    egui::pos2(xs(v), ys(gain(v)))
                }).collect()
            };
            // The full curve your driver gets (with the automatic distance correction), then yours.
            let mix = |t: f32| Color32::from_rgb((14.0 + (acc.r() as f32 - 14.0) * t) as u8, (18.0 + (acc.g() as f32 - 18.0) * t) as u8, (26.0 + (acc.b() as f32 - 26.0) * t) as u8);
            if let Some(c) = self.active.curve {
                let combined = Gain::new(Some(c), Some(f));
                p.add(egui::Shape::line(curve_pts(&|v| combined.at(v)), egui::Stroke::new(1.5, mix(0.35))));
                p.text(egui::pos2(plot.right() - 6.0, ys(combined.at(vmax)) - 10.0), egui::Align2::RIGHT_CENTER, "with distance correction", egui::FontId::proportional(11.0), mix(0.6));
            }
            p.add(egui::Shape::line(curve_pts(&|v| f.gain(v)), egui::Stroke::new(2.6, acc)));
            // The points you drag.
            if let Some(cp) = f.points {
                for (i, (x, y)) in cp.points().into_iter().enumerate() {
                    let c = egui::pos2(xs(x), ys(y));
                    let active = self.curve_drag == Some(i);
                    p.circle_filled(c, if active { 9.0 } else { 7.0 }, cl(14, 18, 26, WELL()));
                    p.circle_stroke(c, if active { 9.0 } else { 7.0 }, egui::Stroke::new(2.4, acc));
                    if active {
                        p.text(c + egui::vec2(0.0, -18.0), egui::Align2::CENTER_CENTER, format!("{:.2} counts/ms → {:.2}x", x, y), egui::FontId::proportional(11.5), TEXT());
                    }
                }
            }
            // Live dot (eased) and peak marker.
            if self.flick_peak > vmin {
                let x = xs(self.flick_peak);
                p.line_segment([egui::pos2(x, plot.top()), egui::pos2(x, plot.bottom())], egui::Stroke::new(1.0, Color32::from_rgb(140, 112, 52)));
            }
            let v = self.flick_speed.max(vmin);
            let dot = egui::pos2(xs(v), ys(f.gain(v)));
            // Halo pulses with speed: bigger and brighter the faster you move.
            let pulse = (self.flick_speed / 20.0).min(1.0) as f32;
            p.circle_filled(dot, 9.0 + 7.0 * pulse, mix(0.18 + 0.2 * pulse));
            p.circle_filled(dot, 5.5, acc);
            ui.add_space(4.0);
            let cms = |v: f64| v * 1000.0 / self.settings.dpi.max(1.0) * 2.54;
            ui.label(RichText::new(format!("Now: {:.1} counts/ms ({:.0} cm/s) → {:.2}x   ·   recent peak {:.1} counts/ms ({:.0} cm/s)", self.flick_speed, cms(self.flick_speed), f.gain(self.flick_speed.max(1e-6)), self.flick_peak, cms(self.flick_peak))).size(12.5).color(DIM()));
            if self.flick_probe.is_none() && self.tour.is_none() {
                ui.label(RichText::new(crate::app::i18n::s("Live mouse reading isn't available right now.")).size(12.0).color(WARN));
            }
        });
        ui.add_space(12.0);

        card(ui, "Presets", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (name, desc, c) in presets() {
                    let sel = (c.slow - f.slow).abs() < 1e-9 && (c.fast - f.fast).abs() < 1e-9 && (c.low - f.low).abs() < 1e-9 && (c.high - f.high).abs() < 1e-9;
                    if ui.selectable_label(sel, RichText::new(name).size(14.0)).on_hover_text(desc).clicked() {
                        f = c;
                    }
                }
            });
            if let Some((_, desc, _)) = presets().into_iter().find(|(_, _, c)| *c == f) {
                ui.label(RichText::new(desc).size(12.5).color(DIM()));
            }
        });
        ui.add_space(12.0);

        card(ui, "Tune it", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::app::i18n::s("Shape")).color(DIM()));
                if ui.selectable_label(f.points.is_none(), crate::app::i18n::s("Four sliders")).clicked() {
                    f.points = None;
                }
                if ui.selectable_label(f.points.is_some(), crate::app::i18n::s("AimJuster Curve (drag points)")).clicked() && f.points.is_none() {
                    f.points = Some(aimjuster::core::flick::CurvePoints::from_curve(&f, 7));
                }
            });
            if let Some(cp) = f.points {
                ui.label(RichText::new(format!("AimJuster Curve: {} points. Drag them on the graph above; double-click to add one (up to {}), right-click a point to remove it. The line through them is smooth and never swings past your points, and it goes to the driver exactly as drawn.", cp.n, aimjuster::core::flick::MAX_POINTS)).size(12.5).color(DIM()));
                ui.horizontal(|ui| {
                    if secondary(ui, "Start from the sliders").clicked() {
                        f.points = Some(aimjuster::core::flick::CurvePoints::from_curve(&aimjuster::core::flick::FlickCurve { points: None, ..f }, 7));
                    }
                    if secondary(ui, "Flat (1.0x everywhere)").clicked() {
                        f.points = Some(aimjuster::core::flick::CurvePoints::flat());
                    }
                });
                let cms = |v: f64| v * 1000.0 / self.settings.dpi.max(1.0) * 2.54;
                let pts: Vec<String> = cp.points().iter().map(|(x, y)| format!("{:.0} cm/s → {:.2}x", cms(*x), y)).collect();
                ui.label(RichText::new(format!("At {:.0} DPI: {}", self.settings.dpi, pts.join("  ·  "))).size(12.0).color(FAINT()));
                self.flick_edit = f;
                return;
            }
            egui::Grid::new("flick-sliders").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label(RichText::new(crate::app::i18n::s("Slow movements")).color(DIM()));
                ui.add(egui::Slider::new(&mut f.slow, 0.4..=1.2).fixed_decimals(2).suffix("x"));
                ui.end_row();
                ui.label(RichText::new(crate::app::i18n::s("Fast flicks")).color(DIM()));
                ui.add(egui::Slider::new(&mut f.fast, 0.8..=3.0).fixed_decimals(2).suffix("x"));
                ui.end_row();
                ui.label(RichText::new(crate::app::i18n::s("Slow up to")).color(DIM()));
                ui.add(egui::Slider::new(&mut f.low, 0.1..=20.0).logarithmic(true).fixed_decimals(2).suffix(" counts/ms"));
                ui.end_row();
                ui.label(RichText::new(crate::app::i18n::s("Fast from")).color(DIM()));
                ui.add(egui::Slider::new(&mut f.high, 0.5..=200.0).logarithmic(true).fixed_decimals(1).suffix(" counts/ms"));
                ui.end_row();
            });
            if f.high <= f.low * 1.5 {
                f.high = f.low * 1.6;
            }
            // Hand speed in cm/s at the player's DPI: counts/ms × 1000 / DPI inches/s × 2.54.
            let cms = |v: f64| v * 1000.0 / self.settings.dpi.max(1.0) * 2.54;
            ui.label(RichText::new(format!("At {:.0} DPI: slow below about {:.0} cm/s of hand speed, fast above about {:.0} cm/s. A calm adjustment is roughly 2-10 cm/s, a big flick 50-150 cm/s.", self.settings.dpi, cms(f.low), cms(f.high))).size(12.0).color(DIM()));
            if f.high < f.low * 4.0 {
                ui.label(RichText::new(format!("Slow and fast speeds are very close (fast starts at only x{:.1} the slow speed): almost every movement lands at one end, so it feels like a plain sensitivity change, not a curve. Spread them apart (Balanced uses 1 → 16).", f.high / f.low)).size(12.5).color(WARN));
            }
            if f.fast >= 2.2 || f.slow <= 0.55 {
                ui.label(RichText::new(format!("Strong values: x{:.2} on fast and x{:.2} on slow movement change your aim a lot. Most players start around x1.2-1.6 fast and x0.8-0.9 slow.", f.fast, f.slow)).size(12.5).color(WARN));
            }
            ui.label(RichText::new(crate::app::i18n::s("Tip: move the way you aim in your game and watch the dot. Your micro-adjustments should sit in the blue zone, your flicks in the orange one.")).size(12.0).color(FAINT()));
        });
        self.flick_edit = f;
        self.keep_flick_drafts();
        ui.add_space(12.0);

        card(ui, "Straight lines", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("When your hand wobbles on a straight horizontal or vertical sweep, movements within this angle of the axis are put exactly on it (Raw Accel's angle snapping). Diagonal movement is untouched. Small values (2–6°) feel natural; big ones make diagonals feel sticky.")).size(12.5).color(DIM()));
            ui.label(RichText::new(crate::app::i18n::s("Smoothing (averaging your movement over time) is left out on purpose: it always adds delay between hand and crosshair. This snap acts on each report alone, so it adds none.")).size(12.0).color(FAINT()));
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::app::i18n::s("Snap within")).color(DIM()));
                ui.add(egui::Slider::new(&mut self.snap_edit, 1.0..=15.0).fixed_decimals(1).suffix("°"));
                let saved = (self.active.angle_snap - self.snap_edit).abs() < 1e-9;
                if primary(ui, if self.active.angle_snap > 0.0 && saved { "Saved" } else { "Use on this preset" }, acc).clicked() && !saved {
                    let v = self.snap_edit;
                    self.save_snap(v);
                }
            });
            ui.label(RichText::new(crate::app::i18n::s("Goes to Raw Accel or AimJuster Driver (and the practice preview here).")).size(12.0).color(FAINT()));
        });
        ui.add_space(12.0);

        card(ui, &format!("Use it on \"{}\"", self.active.name), |ui| {
            // Strength: the same shape, stronger or gentler (every multiplier k times as far from 1.0x).
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::app::i18n::s("Strength")).color(DIM()));
                ui.add(egui::Slider::new(&mut self.flick_strength, 0.25..=3.0).fixed_decimals(2).suffix("x"));
                if (self.flick_strength - 1.0).abs() > 1e-3 {
                    let preview = f.scaled(self.flick_strength);
                    let cms = |v: f64| v * 1000.0 / self.settings.dpi.max(1.0) * 2.54;
                    ui.label(RichText::new(if preview.points.is_some() { "points scaled".to_string() } else { format!("→ x{:.2} slow, x{:.2} fast (below {:.0} / above {:.0} cm/s)", preview.slow, preview.fast, cms(preview.low), cms(preview.high)) }).size(12.0).color(acc));
                    if ui.small_button(crate::app::i18n::s("Apply to the curve")).clicked() {
                        f = preview;
                        self.flick_strength = 1.0;
                    }
                }
            });
            ui.label(RichText::new(crate::app::i18n::s("Can't feel your curve? Make it stronger: a gentle curve (within ±20%) feels like a small sensitivity change in games.")).size(12.0).color(FAINT()));
            let changed = self.active.flick.map(|a| a != f).unwrap_or(true);
            ui.horizontal(|ui| {
                if primary(ui, if on && changed { "Save changes" } else if on { "Saved" } else { "Turn on for this preset" }, acc).clicked() && (changed || !on) {
                    self.save_flick(Some(f));
                }
                if on && secondary(ui, "Turn off").clicked() {
                    self.save_flick(None);
                }
                if let Some(prev) = self.flick_undo {
                    if ui.small_button(crate::app::i18n::s("Undo last change")).clicked() {
                        self.flick_undo = None;
                        if let Some(p) = prev {
                            f = p;
                        }
                        self.save_flick(prev);
                        self.flick_undo = None;
                    }
                }
            });
            ui.label(RichText::new(if self.live.is_some() { "Game mode is on: saving puts it into the driver right away." } else { "Saving sends it to Raw Accel at once when Raw Accel runs (see Extra tools), so your mouse uses it on the desktop and in games. Game mode can switch it per game." }).size(12.0).color(DIM()));
            ui.label(RichText::new(crate::app::i18n::s("Practice and Coach drills use it too, so they feel like your game. Calibration always measures without it.")).size(12.0).color(FAINT()));
            if secondary(ui, "Test it on your hand (Extra tools)").clicked() {
                self.page = Page::Tools;
            }
        });
    }

    pub fn page_keys(&mut self, ui: &mut egui::Ui) {
        use aimjuster::core::keys::{key_name, pickable_keys, Macro, Remap};
        let acc = self.acc();
        heading(ui, "Keyboard & mouse", "Checks and features for any keyboard and mouse, on the desktop and in games, with each game's rules built in.");
        let mut changed = false;
        if self.win_checks.is_none() {
            self.win_checks = Some(super::winsettings::check());
        }
        let wc = self.win_checks.unwrap_or_default();

        card(ui, "Windows checks", |ui| {
            let row = |ui: &mut egui::Ui, bad: bool, good: &str, badtxt: &str| {
                ui.label(RichText::new(format!("{}  {}", if bad { "●" } else { "✔" }, if bad { badtxt } else { good })).color(if bad { WARN } else { GOOD }));
            };
            row(ui, wc.pointer_precision, "\"Enhance pointer precision\" is off (no hidden Windows acceleration).", "\"Enhance pointer precision\" is on: Windows adds its own acceleration on the desktop and in games that don't use raw input, on top of any curve.");
            if wc.pointer_precision && secondary(ui, "Turn it off").clicked() {
                if !super::winsettings::fix_pointer_precision() {
                    self.toast(crate::app::i18n::s("Windows refused the change."), BAD);
                }
                self.win_checks = None;
            }
            let acc_bad = wc.sticky_shortcut || wc.filter_shortcut || wc.toggle_shortcut || wc.sticky_on || wc.filter_on;
            row(ui, acc_bad, "Sticky Keys, Filter Keys and Toggle Keys can't pop up mid-game.", "Sticky / Filter / Toggle Keys shortcuts are on: pressing Shift five times or holding right Shift in a game opens a dialog and steals focus.");
            if acc_bad && secondary(ui, "Turn the shortcuts off").clicked() {
                if !super::winsettings::fix_accessibility_shortcuts() {
                    self.toast(crate::app::i18n::s("Windows refused some of the changes."), BAD);
                }
                self.win_checks = None;
            }
            if ui.small_button(crate::app::i18n::s("Check again")).clicked() {
                self.win_checks = None;
            }
        });
        ui.add_space(12.0);

        card(ui, "Mouse check (move your mouse)", |ui| {
            let mut v: Vec<f64> = self.poll_dts.iter().copied().collect();
            if v.len() >= 30 {
                v.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let med = v[v.len() / 2];
                let p10 = v[v.len() / 10];
                let p90 = v[v.len() * 9 / 10];
                let hz = 1000.0 / med;
                let nominal = [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0].into_iter().min_by(|a: &f64, b: &f64| (a - hz).abs().partial_cmp(&(b - hz).abs()).unwrap()).unwrap();
                ui.label(RichText::new(format!("Polling rate: about {:.0} Hz (looks like a {:.0} Hz mouse)", hz, nominal)).font(strong_font(16.0)).color(acc));
                ui.label(RichText::new(format!("Report spacing: median {:.2} ms, steadiest 10% {:.2} ms, slowest 10% {:.2} ms.", med, p10, p90)).size(12.5).color(DIM()));
                if nominal < 500.0 {
                    ui.label(RichText::new(crate::app::i18n::s("Under 500 Hz: if your mouse supports 1000 Hz, set it in the mouse's own software for smoother tracking.")).size(12.5).color(WARN));
                }
            } else {
                ui.label(RichText::new(crate::app::i18n::s("Move your mouse in circles for a second to measure its real report rate.")).color(DIM()));
            }
            ui.label(RichText::new(format!("DPI set in AimJuster: {:.0} (the real value lives in your mouse; set it there and keep this the same). cm per 360°: {:.1}", self.settings.dpi, self.cm360())).size(12.0).color(FAINT()));
        });
        ui.add_space(12.0);

        let keys_all = pickable_keys();
        let mut sources = vec![0x05u32, 0x06, 0x04];
        sources.extend(keys_all.iter().copied());
        let combo = |ui: &mut egui::Ui, id: &str, value: &mut u32, list: &[u32]| {
            egui::ComboBox::from_id_salt(id).width(170.0).selected_text(key_name(*value)).show_ui(ui, |ui| {
                for &k in list {
                    ui.selectable_value(value, k, key_name(k));
                }
            });
        };

        // Games with known .exe names, for game binds: (all its exes, name). Kernel anti-cheat
        // games are left out: keyboard changes are never applied there.
        let bind_games: Vec<(Vec<String>, String)> = self
            .games()
            .into_iter()
            .filter(|g| !g.exes.is_empty() && !g.exes.iter().any(|e| aimjuster::core::keys::PROTECTED.contains(&e.to_ascii_lowercase().as_str())))
            .map(|g| (g.exes.iter().map(|e| e.to_ascii_lowercase()).collect(), g.name.clone()))
            .collect();
        let place = |only: &[String]| -> String {
            match only.first() {
                None => "everywhere".into(),
                Some(o) => format!("only in {}", bind_games.iter().find(|(es, _)| es.iter().any(|e| e.eq_ignore_ascii_case(o))).map(|(_, n)| n.clone()).unwrap_or_else(|| o.clone())),
            }
        };

        card(ui, "Key and mouse-button remap, game binds", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("Make a key or a mouse side button act as another key: e.g. Caps Lock as Ctrl, Mouse 4 as F. Pick a game to make it a game bind: it works only while that game is in front, and wins over an everywhere-remap of the same key (jump or crouch on a side button in one game, something else on the desktop). One input gives one output, which games tolerate. Not applied in games with kernel anti-cheat (VALORANT), where software-sent keys are an unknown risk.")).size(12.5).color(DIM()));
            if ui.checkbox(&mut self.settings.keys.remap_enabled, crate::app::i18n::s("Remapping on")).changed() {
                changed = true;
            }
            let mut remove = None;
            for (i, r) in self.settings.keys.remaps.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{}  →  {}", key_name(r.from), key_name(r.to))).color(TEXT()));
                    ui.label(RichText::new(place(&r.only)).size(12.0).color(if r.only.is_empty() { FAINT() } else { acc }));
                    if ui.small_button(crate::app::i18n::s("Remove")).clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                self.settings.keys.remaps.remove(i);
                changed = true;
            }
            ui.horizontal(|ui| {
                combo(ui, "remap-from", &mut self.key_from, &sources);
                ui.label(crate::app::i18n::s("acts as"));
                combo(ui, "remap-to", &mut self.key_to, &keys_all);
                egui::ComboBox::from_id_salt("remap-where").width(150.0).selected_text(place(&self.key_only)).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.key_only, Vec::new(), crate::app::i18n::s("everywhere"));
                    for (es, n) in &bind_games {
                        ui.selectable_value(&mut self.key_only, es.clone(), format!("only in {n}"));
                    }
                });
                if secondary(ui, "Add").clicked() && self.key_from != self.key_to && !self.settings.keys.remaps.iter().any(|r| r.from == self.key_from && r.only == self.key_only) {
                    self.settings.keys.remaps.push(Remap { from: self.key_from, to: self.key_to, only: self.key_only.clone() });
                    changed = true;
                }
            });
            if bind_games.is_empty() {
                ui.label(RichText::new(crate::app::i18n::s("Game binds list the games on the Game mode page; add yours there to bind keys for it.")).size(12.0).color(FAINT()));
            }
        });
        ui.add_space(12.0);

        card(ui, "Last input wins (A/D, W/S)", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("Holding A and pressing D makes you move right at once (A is released for the game); letting go of D gives A back. Like Razer Snap Tap / Wooting Snappy Tappy, for any keyboard.")).size(12.5).color(DIM()));
            ui.label(RichText::new(crate::app::i18n::s("Always off in CS2 (Valve kicks players for it on official servers) and off in kernel anti-cheat games. ESL tournaments restrict it too; check the rules of your league.")).size(12.5).color(WARN));
            if ui.checkbox(&mut self.settings.keys.socd_enabled, crate::app::i18n::s("Last input wins on")).changed() {
                changed = true;
            }
            let pairs: Vec<String> = self.settings.keys.socd_pairs.iter().map(|(a, b)| format!("{} / {}", key_name(*a), key_name(*b))).collect();
            ui.label(RichText::new(format!("Pairs: {}", pairs.join(", "))).size(12.5).color(FAINT()));
        });
        ui.add_space(12.0);

        card(ui, "Text macros (desktop only)", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("A key types a saved text (an e-mail, a greeting, a command). Never inside games: macros that automate gameplay are banned in almost every game.")).size(12.5).color(DIM()));
            if ui.checkbox(&mut self.settings.keys.macros_enabled, crate::app::i18n::s("Macros on")).changed() {
                changed = true;
            }
            let mut remove = None;
            for (i, m) in self.settings.keys.macros.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{}  types  \"{}\"", key_name(m.trigger), m.text)).color(TEXT()));
                    if ui.small_button(crate::app::i18n::s("Remove")).clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                self.settings.keys.macros.remove(i);
                changed = true;
            }
            ui.horizontal(|ui| {
                combo(ui, "macro-key", &mut self.macro_key, &keys_all);
                ui.add(egui::TextEdit::singleline(&mut self.macro_text).desired_width(280.0).hint_text("text to type"));
                if secondary(ui, "Add").clicked() && !self.macro_text.is_empty() && !self.settings.keys.macros.iter().any(|m| m.trigger == self.macro_key) {
                    self.settings.keys.macros.push(Macro { trigger: self.macro_key, text: std::mem::take(&mut self.macro_text), combo: vec![] });
                    changed = true;
                }
            });
        });
        ui.add_space(12.0);

        card(ui, "Sound and lighting", |ui| {
            let (mark, text, colour) = match wc.system_sounds {
                Some(true) => ("●", "Windows sound effects are on: notification dings can play over footsteps.", WARN),
                Some(false) => ("✔", "Windows sound effects are off (\"No Sounds\").", GOOD),
                None => ("?", "Couldn't read the Windows sound scheme; check it with the button below.", DIM()),
            };
            ui.label(RichText::new(format!("{mark}  {text}")).color(colour));
            ui.horizontal_wrapped(|ui| {
                if secondary(ui, "Sound effects: pick \"No Sounds\"").clicked() {
                    super::winsettings::open(super::winsettings::SettingsPage::SoundEffects);
                    self.win_checks = None;
                }
                if secondary(ui, "Do not disturb while gaming").clicked() {
                    super::winsettings::open(super::winsettings::SettingsPage::DoNotDisturb);
                }
                if secondary(ui, "Lighting: static colour or off").clicked() {
                    super::winsettings::open(super::winsettings::SettingsPage::Lighting);
                }
            });
            ui.label(RichText::new(crate::app::i18n::s("Lighting opens Windows 11 Dynamic Lighting, which sets one static colour (or off) on compatible RGB keyboards and mice of any brand. Devices it doesn't list keep their lighting in their own software. Do not disturb: turn on \"when playing a game\" so pop-ups stay away mid-round.")).size(12.0).color(FAINT()));
        });
        ui.add_space(12.0);

        card(ui, "Only in your device's own software", |ui| {
            for t in [
                "Hardware DPI and polling rate: stored in the mouse; set them in its software and save to onboard memory.",
                "Keyboard polling rate: a keyboard only reports when a key changes, so Windows can't measure it reliably. Pick 1000 Hz in its software if offered; higher mostly costs battery on wireless boards.",
                "Rapid Trigger, its reset distance and adjustable actuation (per key, e.g. WASD a little more sensitive): need magnetic / analog switches; set in the keyboard's software.",
                "Lift-off distance, debounce, onboard lighting effects: firmware features of the device.",
            ] {
                ui.label(RichText::new(format!("•  {t}")).color(DIM()));
            }
            ui.label(RichText::new(crate::app::i18n::s("AimJuster can't change these from Windows for every brand, so it doesn't pretend to. The mouse check above tells you what your mouse really reports.")).size(12.0).color(FAINT()));
            if secondary(ui, "Extra tools: Raw Accel, driver test, DPI").clicked() {
                self.page = Page::Tools;
            }
        });

        if changed {
            self.save_settings();
            self.sync_keyboard();
        }
    }

    /// Keep unsaved flick curve and straight-lines edits on disk (they come back after a
    /// restart, update or crash); a saved edit clears its draft.
    pub fn keep_flick_drafts(&mut self) {
        let flick = if self.active.flick == Some(self.flick_edit) { None } else { Some(self.flick_edit) };
        let snap = if (self.active.angle_snap - self.snap_edit).abs() < 1e-9 { None } else { Some(self.snap_edit) };
        if self.settings.drafts.flick != flick || self.settings.drafts.snap != snap {
            self.settings.drafts.flick = flick;
            self.settings.drafts.snap = snap;
            self.save_settings();
        }
    }

    /// Store the straight-lines angle on the active preset.
    pub fn save_snap(&mut self, degrees: f64) {
        let mut p = self.active.clone();
        p.angle_snap = degrees.clamp(0.0, 30.0);
        if p.source == "built-in" {
            p.name = "My mouse settings".into();
            p.source = "manual".into();
            p.created = store::now_stamp();
        }
        if let Err(e) = store::save_preset(&self.dir, &p) {
            self.toast(e, BAD);
            return;
        }
        self.reload_presets();
        self.set_active(p);
        if self.live.is_some() {
            self.sync_live();
            if let Some(l) = &self.live {
                l.refresh();
            }
        }
        let what = if degrees > 0.0 { "Straight lines on" } else { "Straight lines off" };
        self.report_push(what);
    }

    /// After a change on the active preset: send it to Raw Accel and say where it went.
    fn report_push(&mut self, what: &str) {
        let acc = self.acc();
        match self.push_active_to_rawaccel() {
            Some(Ok(())) => self.toast(format!("{what}: sent to Raw Accel, your mouse uses it now (desktop and games)."), GOOD),
            Some(Err(e)) => self.toast(format!("{what}, but Raw Accel didn't take it: {e}"), BAD),
            None if self.live.is_some() => self.toast(format!("{what}: Game mode puts it into the driver."), acc),
            None => self.toast(format!("{what} on the preset. It reaches your mouse once Raw Accel runs: see Extra tools."), WARN),
        }
    }

    /// Store a flick curve on the active preset (a built-in preset gets a copy of its own).
    pub fn save_flick(&mut self, flick: Option<aimjuster::core::flick::FlickCurve>) {
        // Remember what it was, for "Undo last change".
        self.flick_undo = Some(self.active.flick);
        let mut p = self.active.clone();
        p.flick = flick;
        if p.source == "built-in" {
            p.name = if flick.is_some() { "My flick curve".into() } else { p.name };
            p.source = "manual".into();
            p.created = store::now_stamp();
        }
        if let Err(e) = store::save_preset(&self.dir, &p) {
            self.toast(e, BAD);
            return;
        }
        self.reload_presets();
        self.set_active(p);
        if self.live.is_some() {
            self.sync_live();
            if let Some(l) = &self.live {
                l.refresh();
            }
        }
        let what = if flick.is_some() { "Flick curve saved" } else { "Flick curve off" };
        self.report_push(what);
    }

    pub fn page_game_mode(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Game mode", "While AimJuster is open, your mouse driver always holds the right preset for the game in front. Close AimJuster and the driver goes back to exactly how it was.");
        let names: Vec<String> = self.all_presets().iter().map(|p| p.name.clone()).collect();
        let game_names: Vec<String> = self.games().iter().map(|g| g.name.clone()).collect();
        let mut changed = false;

        card(ui, "Automatic switching", |ui| {
            if ui.checkbox(&mut self.settings.live_enabled, crate::app::i18n::s("Switch presets per game while AimJuster is open")).changed() {
                changed = true;
            }
            let backend = self.live_backend();
            match &backend {
                Some(super::live::Backend::Driver) => {
                    ui.label(RichText::new(crate::app::i18n::s("Driver: AimJuster Driver (instant switching; needs AimJuster started as administrator).")).size(12.5).color(DIM()));
                    if !super::tray::elevated() {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(crate::app::i18n::s("AimJuster isn't running as administrator, so it can't talk to the driver.")).color(WARN));
                            if secondary(ui, "Restart as administrator").clicked() && super::tray::restart_elevated() {
                                self.force_quit = true;
                                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        });
                    }
                }
                Some(super::live::Backend::RawAccel { dir, index }) => {
                    ui.label(RichText::new(format!("Driver: Raw Accel profile {} in {} (about 0.2 s per switch). One backup of your settings.json is made per run.", index + 1, show_path(&dir))).size(12.5).color(DIM()));
                }
                None => {
                    ui.label(RichText::new(crate::app::i18n::s("No driver to switch yet: set your Raw Accel folder on the Apply page (or install AimJuster Driver).")).color(WARN));
                    if secondary(ui, "Open Apply").clicked() {
                        self.page = Page::Apply;
                    }
                }
            }
            if let Some(l) = &self.live {
                let s = l.snapshot();
                ui.add_space(4.0);
                egui::Grid::new("live-status").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                    ui.label(RichText::new(crate::app::i18n::s("In front")).color(FAINT()));
                    ui.label(if s.foreground.is_empty() { "—".to_string() } else { s.foreground.clone() });
                    ui.end_row();
                    ui.label(RichText::new(crate::app::i18n::s("In the driver")).color(FAINT()));
                    ui.label(RichText::new(if s.current.is_empty() { "—".to_string() } else { s.current.clone() }).color(if s.off { WARN } else { acc }));
                    ui.end_row();
                    ui.label(RichText::new(crate::app::i18n::s("Switches")).color(FAINT()));
                    ui.label(format!("{}", s.switches));
                    ui.end_row();
                    if !s.last.is_empty() {
                        ui.label(RichText::new(crate::app::i18n::s("Last hotkey")).color(FAINT()));
                        ui.label(&s.last);
                        ui.end_row();
                    }
                });
                if let Some(e) = &s.error {
                    ui.label(RichText::new(e).color(BAD));
                }
            }
        });
        ui.add_space(12.0);

        card(ui, "Games", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("Pick a preset for each game. Calibrate in a game's setup and save it as a preset first for the best result.")).size(12.5).color(DIM()));
            ui.add_space(4.0);
            let mut rules = self.live_rules();
            let combo = |ui: &mut egui::Ui, id: String, value: &mut String, none: &str| -> bool {
                let mut ch = false;
                let shown = if value.is_empty() { none.to_string() } else { value.clone() };
                egui::ComboBox::from_id_salt(id).width(240.0).selected_text(shown).show_ui(ui, |ui| {
                    if ui.selectable_label(value.is_empty(), crate::app::i18n::s(none)).clicked() {
                        value.clear();
                        ch = true;
                    }
                    for n in &names {
                        if ui.selectable_label(value == n, n).clicked() {
                            *value = n.clone();
                            ch = true;
                        }
                    }
                });
                ch
            };
            let mut rules_changed = false;
            let mut remove: Option<usize> = None;
            // Only the games you gave a preset (and your own programs) show; the rest wait behind
            // "Show all games" or the "Add a game" list, so the page stays short.
            let all_id = egui::Id::new("game-mode-all");
            let show_all = ui.ctx().data(|d| d.get_temp::<bool>(all_id)).unwrap_or(false);
            let hidden: Vec<usize> = rules.iter().enumerate().filter(|(_, r)| r.preset.is_empty() && game_names.contains(&r.label)).map(|(i, _)| i).collect();
            if rules.iter().all(|r| r.preset.is_empty()) && !show_all {
                ui.label(RichText::new(crate::app::i18n::s("No game has a preset yet: add your game below.")).color(DIM()));
            }
            egui::Grid::new("live-rules").num_columns(4).spacing([16.0, 6.0]).show(ui, |ui| {
                for h in ["Game", "Program", "Preset", ""] {
                    ui.label(RichText::new(h).size(12.0).color(FAINT()));
                }
                ui.end_row();
                for (i, r) in rules.iter_mut().enumerate() {
                    if !show_all && hidden.contains(&i) {
                        continue;
                    }
                    ui.label(if r.label.is_empty() { "Custom" } else { r.label.as_str() });
                    ui.label(RichText::new(r.exes.join(", ")).size(12.0).color(DIM()));
                    if combo(ui, format!("rule-{i}"), &mut r.preset, "Don't switch") {
                        rules_changed = true;
                    }
                    let builtin = game_names.contains(&r.label);
                    if !builtin && ui.small_button(crate::app::i18n::s("Remove")).clicked() {
                        remove = Some(i);
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
                ui.label(RichText::new(crate::app::i18n::s("Desktop and other programs")).color(TEXT()));
                ui.label("");
                if combo(ui, "rule-desktop".into(), &mut self.settings.live_desktop_preset, "Leave the driver alone") {
                    changed = true;
                }
                ui.end_row();
            });
            if let Some(i) = remove {
                rules.remove(i);
                rules_changed = true;
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if !hidden.is_empty() && !show_all {
                    let mut pick: Option<usize> = None;
                    egui::ComboBox::from_id_salt("game-mode-add").width(240.0).selected_text(crate::app::i18n::s("+ Add a game")).show_ui(ui, |ui| {
                        for &i in &hidden {
                            if ui.selectable_label(false, &rules[i].label).clicked() {
                                pick = Some(i);
                            }
                        }
                    });
                    if let Some(i) = pick {
                        rules[i].preset = self.active.name.clone();
                        rules_changed = true;
                    }
                }
                if !hidden.is_empty() {
                    let label = if show_all { crate::app::i18n::s("Show only my games") } else { format!("{} ({})", crate::app::i18n::t("Show all games"), hidden.len()) };
                    if ui.link(label).clicked() {
                        ui.ctx().data_mut(|d| d.insert_temp(all_id, !show_all));
                    }
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::app::i18n::s("Add a program")).color(DIM()));
                let r = ui.add(egui::TextEdit::singleline(&mut self.live_new_exe).desired_width(220.0).hint_text("e.g. TheFinals.exe"));
                let add = secondary(ui, "Add").clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                let exe = aimjuster::core::switcher::exe_name(&self.live_new_exe);
                if add && exe.ends_with(".exe") {
                    rules.push(aimjuster::core::switcher::Rule { exes: vec![exe.clone()], preset: self.active.name.clone(), label: exe });
                    self.live_new_exe.clear();
                    rules_changed = true;
                }
            });
            ui.label(RichText::new(crate::app::i18n::s("The program name is the game's own .exe (Task Manager → Details shows it), not its launcher.")).size(12.0).color(FAINT()));
            if rules_changed {
                self.settings.live_rules = rules;
                changed = true;
            }
        });
        ui.add_space(12.0);

        card(ui, "Hotkeys (work inside games)", |ui| {
            if ui.checkbox(&mut self.settings.live_hotkeys, crate::app::i18n::s("Global hotkeys while AimJuster is open")).changed() {
                changed = true;
                // Hotkeys are registered when the worker starts.
                if let Some(l) = self.live.take() {
                    l.stop();
                }
            }
            egui::Grid::new("hotkeys").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                ui.label(RichText::new(crate::app::i18n::s("Ctrl + Alt + F9")).font(strong_font(13.5)));
                ui.label(crate::app::i18n::s("Correction off / on (off = neutral driver, like no AimJuster at all)"));
                ui.end_row();
                ui.label(RichText::new(crate::app::i18n::s("Ctrl + Alt + F10")).font(strong_font(13.5)));
                ui.label(crate::app::i18n::s("Next preset from the list below (holds until another program comes to the front)"));
                ui.end_row();
            });
            if let Some(l) = &self.live {
                if self.settings.live_hotkeys && !l.snapshot().hotkeys_ok {
                    ui.label(RichText::new(crate::app::i18n::s("Windows refused the hotkeys: another program already uses Ctrl+Alt+F9 or F10.")).color(WARN));
                }
            }
            ui.add_space(4.0);
            ui.label(RichText::new(crate::app::i18n::s("Presets for Ctrl+Alt+F10")).size(12.5).color(DIM()));
            ui.horizontal_wrapped(|ui| {
                for n in &names {
                    let mut on = self.settings.live_cycle.contains(n);
                    if ui.checkbox(&mut on, n).changed() {
                        if on {
                            self.settings.live_cycle.push(n.clone());
                        } else {
                            self.settings.live_cycle.retain(|x| x != n);
                        }
                        changed = true;
                    }
                }
            });
        });
        ui.add_space(12.0);

        let mut background_changed = false;
        card(ui, "Background", |ui| {
            if ui.checkbox(&mut self.settings.run_in_background, crate::app::i18n::s("Keep running in the tray when I close the window (game mode and learning keep working)")).changed() {
                background_changed = true;
            }
            if ui.checkbox(&mut self.settings.start_with_windows, crate::app::i18n::s("Start with Windows, hidden in the tray")).changed() {
                background_changed = true;
            }
            ui.label(RichText::new(crate::app::i18n::s("The tray icon's menu has Open, Correction off / on and Quit. AimJuster uses almost no CPU in the background: one check of the window in front every quarter second, and the mouse reports only while a game from your list is in front.")).size(12.0).color(FAINT()));
        });
        if background_changed {
            self.save_settings();
            let ctx = ui.ctx().clone();
            self.sync_background(&ctx);
        }
        ui.add_space(12.0);

        card(ui, "Learn while you play (real-time error repair)", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("While a game from the list above is in front, AimJuster watches your own mouse: a flick, a small correction, a moment of stillness, a click. Where you clicked is where you meant to go, so each of those tells it how far your hand over- or undershot, per direction and distance. When enough of them prove a better correction (same strict check as calibration), it improves that game's preset and puts it into the driver right away. It never looks at the game: only your mouse reports and clicks, and they stay on this PC.")).size(12.5).color(DIM()));
            if ui.checkbox(&mut self.settings.learn_in_game, crate::app::i18n::s("Learn from my games and improve their presets")).changed() {
                changed = true;
            }
            if let Some(l) = &self.live {
                let s = l.snapshot();
                egui::Grid::new("learn-status").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                    ui.label(RichText::new(crate::app::i18n::s("Learning for")).color(FAINT()));
                    ui.label(RichText::new(if s.learning.is_empty() { "— (no game from the list in front)".to_string() } else { s.learning.clone() }).color(if s.learning.is_empty() { FAINT() } else { acc }));
                    ui.end_row();
                    ui.label(RichText::new(crate::app::i18n::s("Flicks collected")).color(FAINT()));
                    ui.label(format!("{} (checks from {}, then every 40)", s.learn_pool, aimjuster::core::tune::MIN_FLICKS));
                    ui.end_row();
                    ui.label(RichText::new(crate::app::i18n::s("This session")).color(FAINT()));
                    ui.label(format!("{} clicks after a flick, {} clean aim flicks kept", s.learn_seen, s.learn_kept));
                    ui.end_row();
                });
                if !s.learn_msg.is_empty() {
                    ui.label(RichText::new(&s.learn_msg).size(12.5).color(DIM()));
                }
            } else {
                ui.label(RichText::new(crate::app::i18n::s("Turn on automatic switching above: learning runs inside game mode.")).size(12.5).color(FAINT()));
            }
            ui.label(RichText::new(crate::app::i18n::s("Each game needs its own preset (not a built-in one) to be improved. Every improvement keeps the old version as \"<name> (before learning)\".")).size(12.0).color(FAINT()));
        });
        ui.add_space(12.0);

        card(ui, "Auto-tune (automatic correction)", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("Every practice and Coach drill round runs with your active preset. Auto-tune measures what is still off in those flicks and, when the change helps on flicks it never saw, updates the preset. Steady aim leaves it alone; Undo puts the old one back.")).size(12.5).color(DIM()));
            if ui.checkbox(&mut self.settings.auto_tune, crate::app::i18n::s("Auto-tune the active preset from practice and drills")).changed() {
                changed = true;
            }
            if ui.checkbox(&mut self.settings.auto_tune_apply, crate::app::i18n::s("Put the improved preset straight into the driver (when game mode is on)")).changed() {
                changed = true;
            }
            let n = if self.tune_pool_for == self.active.name { self.tune_pool.len() } else { 0 };
            ui.label(RichText::new(format!("{} flicks collected for \"{}\" (checks from {}).", n, self.active.name, aimjuster::core::tune::MIN_FLICKS)).size(12.5).color(FAINT()));
            if self.tuning.is_some() {
                ui.label(RichText::new(crate::app::i18n::s("Checking…")).color(WARN));
            }
            if let Some((m, c)) = &self.tune_msg {
                ui.label(RichText::new(m).color(*c));
            }
            ui.horizontal(|ui| {
                if primary(ui, "Practice 60 targets", acc).clicked() {
                    let p = self.active.profile;
                    self.start_trainer(Kind::Practice, p);
                    if let Some(t) = &mut self.trainer {
                        t.limit = Some(60);
                        t.tip = Some("Auto-tune practice: flick naturally, AimJuster learns from it.".into());
                    }
                }
                if self.tune_undo.is_some() && secondary(ui, "Undo last auto-tune").clicked() {
                    self.undo_auto_tune();
                }
            });
        });
        ui.add_space(12.0);

        card(ui, "Fair play", |ui| {
            for t in [
                "Game mode reads only which program's window is in front (its .exe name), the same thing Discord shows as \"now playing\".",
                "It changes nothing but your mouse driver's settings, exactly like changing them by hand in Raw Accel. It never reads a game's memory or screen, never sends input and never aims for you.",
                "The hotkeys use Windows' standard RegisterHotKey, like Discord and OBS.",
                "No aim assist, triggerbot, recoil control or macros: those are cheats and get accounts banned.",
            ] {
                ui.label(RichText::new(format!("•  {t}")).color(DIM()));
            }
        });

        if changed {
            self.save_settings();
            self.sync_live();
        }
    }

    pub fn page_about(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "About AimJuster", &format!("Version {} · made by {} · open source under the MIT licence", aimjuster::APP_VERSION, aimjuster::AUTHOR));
        // Updates and the update log first: they're what people open this page for.
        self.updates_card(ui);
        ui.add_space(12.0);
        self.changelog_card(ui);
        ui.add_space(12.0);
        ui.columns(2, |cols| {
            card(&mut cols[0], "How it measures", |ui| {
                for t in [
                    if cfg!(windows) { "Raw mouse counts come straight from Windows Raw Input with microsecond timestamps — no pointer acceleration, no frame-rate effects." } else if cfg!(target_os = "macos") { "Raw mouse counts come from IOKit (with Input Monitoring allowed) with their own timestamps — before macOS pointer acceleration, no frame-rate effects." } else { "Raw mouse counts come from the kernel (/dev/input) with its timestamps, or from the window's unaccelerated movement — no pointer acceleration." },
                    "Each flick is split into submovements. Only the first, ballistic one counts: it shows what your hand does before your eyes correct it.",
                    "A robust fit (Huber, then Tukey weights) finds the profile that cancels your steady error, regressing in the direction that avoids shrinking it.",
                    "Five candidate models are compared on flicks they never saw (5-fold cross-validation). The simplest one that predicts as well as the best wins.",
                    "A bootstrap gives a 90% range for every number. Anything whose range includes \"no change\" is dropped.",
                ] {
                    ui.label(RichText::new(format!("•  {t}")).color(DIM()));
                }
            });
            card(&mut cols[1], "Fair play and privacy", |ui| {
                for t in [
                    "AimJuster never reads or changes a game: no injection, no memory or screen reading, no aim assist that looks at targets, no triggerbot, no recoil control.",
                    "Your corrections, flick curve and straight lines go into the mouse driver (Raw Accel), which applies the same fixed formulas everywhere, like any mouse setting.",
                    "Keys are only sent for what you set yourself (remaps, shortcuts, texts). Texts and shortcuts never run in games or anything full-screen, last-input-wins is always off in CS2, and nothing at all runs in kernel anti-cheat games like VALORANT. Ctrl+Alt+End pauses every key feature.",
                    "Input is read only where you asked for it: the trainer, the Key layout page, the overlay, and learning while you play if you turn it on. The overlay is its own window; it never draws into a game.",
                    "Network: an update check with GitHub at start and every 12 hours (turn it off under Updates), Raw Accel and update downloads when you press their buttons, and ping in the stats overlay if you turn it on. No telemetry, no account. Your data stays in your data folder.",
                    "Check your game or league rules about mouse drivers and key remaps; Raw Accel is widely used, but rules differ.",
                ] {
                    ui.label(RichText::new(format!("•  {t}")).color(DIM()));
                }
            });
        });
        ui.add_space(12.0);
        card(ui, "Honest limits", |ui| {
            for t in [
                "The distance correction helps when your short and long flicks differ in a steady way; it stays off when it doesn't beat \"no change\" on flicks it never saw. It can't fix flick-to-flick randomness; drills are for that.",
                "Your brain adapts to any change. The profile helps most when your errors are steady; recalibrate after a few weeks.",
                "Writing directly into a mouse's onboard memory needs each brand's private protocol, so AimJuster gives you the X/Y DPI values to set in your mouse's own software.",
                "AimJuster Driver needs a Microsoft signature to load on a normal Windows setup; until then it runs only in Windows test mode. Raw Accel gives the same result today.",
                "Hardware settings (sensor DPI, polling rate, Rapid Trigger, actuation, onboard lighting) live in your devices' own software; AimJuster measures them where it can and says so where it can't.",
                "Controllers are read and measured, not changed: what games receive from a controller stays as it is.",
            ] {
                ui.label(RichText::new(format!("•  {t}")).color(DIM()));
            }
        });
        ui.add_space(12.0);
        card(ui, "Credits and licence", |ui| {
            ui.label(RichText::new(format!("Made by {}.", aimjuster::AUTHOR)).font(strong_font(17.0)).color(acc));
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(crate::app::i18n::s("AimJuster is free. If it helps your aim, you can support it:")).color(DIM()));
                if ui.link(crate::app::i18n::s("Support on 4Fund")).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(aimjuster::DONATE_URL));
                }
                ui.label(RichText::new("·").color(FAINT()));
                if ui.link(crate::app::i18n::s("Socials (Linktree)")).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(aimjuster::SOCIALS_URL));
                }
                ui.label(RichText::new("·").color(FAINT()));
                if ui.link(crate::app::i18n::s("Discord server")).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(aimjuster::DISCORD_URL));
                }
            });
            ui.add_space(2.0);
            ui.label(RichText::new(format!("AimJuster, AimJuster Curve and AimJuster Driver are open source under the MIT licence: free to use, change and share, as long as the copyright line \"Copyright (c) 2026 {}\" and the licence stay with it.", aimjuster::AUTHOR)).color(DIM()));
            ui.add_space(4.0);
            for t in [
                "Raw Accel by a1xd and contributors (MIT): the signed mouse driver AimJuster writes your settings into. AimJuster follows its order of operations so values behave the same.",
                "egui / eframe by Emil Ernerfeldt and contributors (MIT or Apache-2.0): the interface.",
                "serde, serde_json and dirs (MIT or Apache-2.0).",
                "Custom Curve is a separate paid product; AimJuster Curve is an independent point-based curve and contains none of its code.",
            ] {
                ui.label(RichText::new(format!("•  {t}")).size(13.0).color(DIM()));
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui.link(crate::app::i18n::s("Project page")).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(aimjuster::REPO_URL));
                }
                if ui.link(crate::app::i18n::s("Licence")).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(format!("{}/blob/main/LICENSE", aimjuster::REPO_URL)));
                }
                if ui.link(crate::app::i18n::s("Third-party notices")).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(format!("{}/blob/main/THIRD_PARTY_NOTICES.md", aimjuster::REPO_URL)));
                }
                if ui.link(crate::app::i18n::s("Start the tutorial again")).clicked() {
                    super::tutorial::start(self);
                }
            });
        });
    }
}

fn theme_accents() -> Vec<([u8; 3], &'static str)> {
    ACCENTS.to_vec()
}
