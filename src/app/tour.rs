// SPDX-License-Identifier: MIT
//! `--tour <dir>`: drives the real window with a simulated player and saves a screenshot of every
//! page, plus a log that checks the calibration recovered the player's hidden bias.

use super::trainer::Kind;
use super::{App, Page};
use aimjuster::core::profile::Profile;
use aimjuster::core::sim::SimPlayer;
use std::path::PathBuf;
use std::time::Instant;

pub struct Tour {
    dir: PathBuf,
    step: usize,
    frames: u32,
    waiting: Option<String>,
    pub done: bool,
    log: Vec<String>,
    started: Instant,
    pub bias: Profile,
    /// Set before a shot that stays on the same step (a second picture of one page).
    stay: bool,
    distance_shot: bool,
}

impl Tour {
    pub fn new(dir: PathBuf) -> Tour {
        let _ = std::fs::create_dir_all(&dir);
        Tour { dir, step: 0, frames: 0, waiting: None, done: false, log: Vec::new(), started: Instant::now(), bias: Profile { sens: 0.91, yx: 0.93, left: 1.05, up: 0.97, rotation: 0.0 }, stay: false, distance_shot: false }
    }

    fn shoot(&mut self, ctx: &egui::Context, name: &str) {
        // egui_glow panics reading a zero-size framebuffer (minimised or hidden window): wait.
        let visible = ctx.input(|i| {
            let v = i.viewport();
            v.minimized != Some(true) && v.inner_rect.map(|r| r.width() >= 1.0 && r.height() >= 1.0).unwrap_or(true)
        });
        if !visible {
            // Someone (or Windows) minimised the window: bring it back and try next frame.
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
        self.waiting = Some(name.to_string());
    }

    fn save_log(&self) {
        let _ = std::fs::write(self.dir.join("tour_log.txt"), self.log.join("\n"));
    }

    pub fn step(&mut self, app: &mut App, ctx: &egui::Context) {
        ctx.request_repaint();
        if let Some(name) = self.waiting.clone() {
            let img = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = img {
                let path = self.dir.join(format!("{name}.png"));
                let rgba: Vec<u8> = img.pixels.iter().flat_map(|c| [c.r(), c.g(), c.b(), 255]).collect();
                let ok = aimjuster::core::png::save_rgba(&path, img.size[0], img.size[1], &rgba);
                self.log.push(format!("{name}: {}x{} {} at {:.1}s", img.size[0], img.size[1], if ok { "saved" } else { "FAILED" }, self.started.elapsed().as_secs_f64()));
                self.save_log();
                self.waiting = None;
                if !std::mem::take(&mut self.stay) {
                    self.step += 1;
                }
                self.frames = 0;
            }
            return;
        }
        self.frames += 1;
        if self.started.elapsed().as_secs() > 240 {
            self.log.push(format!("TIMEOUT at step {} after {} frames (a hidden or background window draws too few frames)", self.step, self.frames));
            self.save_log();
            self.done = true;
            return;
        }
        let f = self.frames;
        match self.step {
            0 => {
                if f == 1 {
                    // AIMJUSTER_TOUR_DESIGN=Paper (or any design name): shoot every page in that design.
                    if let Ok(name) = std::env::var("AIMJUSTER_TOUR_DESIGN") {
                        if let Some(d) = aimjuster::core::design::Design::ALL.iter().find(|d| d.name().eq_ignore_ascii_case(&name)) {
                            app.settings.design.design = *d;
                            app.restyle(ctx);
                        }
                    }
                    app.settings.seen_intro = false;
                    // A window behind others gets only a few frames a second, too slow to finish.
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    let mut p = SimPlayer::new(self.bias, 2026);
                    p.noise_along = 0.08;
                    // A realistic range effect (short flicks long, long flicks short), so every
                    // tour also exercises the automatic distance correction.
                    p.range_effect = -0.15;
                    app.sim_player = Some(p);
                }
                if f > 20 {
                    self.shoot(ctx, "01_home");
                }
            }
            1 => {
                app.page = Page::Calibrate;
                if f > 6 {
                    self.shoot(ctx, "02_calibrate");
                }
            }
            2 => {
                if f == 1 {
                    app.new_session();
                    app.settings.mode = aimjuster::core::calibrate::Mode::Standard;
                    app.start_trainer(Kind::Calibration, Profile::IDENTITY);
                }
                // Catch the arena while a target is on screen.
                if app.trainer.as_ref().map(|t| t.done() >= 6 && t.showing_target()).unwrap_or(true) {
                    self.shoot(ctx, "03_trainer");
                }
            }
            3 => {
                if app.trainer.is_none() && app.analyzing.is_none() && app.result.is_some() {
                    if f > 10 && self.log.iter().any(|l| l.starts_with("calibration:")) {
                        app.page = Page::Results;
                        self.shoot(ctx, "04_results");
                    } else if f > 10 {
                        let r = app.result.clone().unwrap();
                        let p = r.driver.profile;
                        self.log.push(format!("calibration: ok={} valid {}/{} mask {:?}", r.ok, r.n_valid, r.n_trials, r.driver.mask));
                        self.log.push(format!("hidden bias  {:?}", self.bias));
                        self.log.push(format!("fitted       {:?}", p));
                        if let Some(cf) = &r.curve {
                            self.log.push(format!("distance curve: helps {} ({:.2}% -> {:.2}%)", cf.helps, cf.cv_before * 100.0, cf.cv_after * 100.0));
                        }
                        let err = |a: f64, b: f64| (a / b - 1.0).abs() * 100.0;
                        let pass = r.ok && err(p.yx, self.bias.yx) < 3.5 && err(p.left, self.bias.left) < 3.5 && err(p.up, self.bias.up) < 3.5;
                        self.log.push(format!("RECOVERY {}: vertical {:.2}% left {:.2}% up {:.2}% off", if pass { "PASS" } else { "FAIL" }, err(p.yx, self.bias.yx), err(p.left, self.bias.left), err(p.up, self.bias.up)));
                        app.page = Page::Results;
                        self.shoot(ctx, "04_results");
                    }
                } else {
                    self.frames = 0;
                }
            }
            4 => {
                if f == 1 {
                    if let Some((rec, _)) = app.recommended() {
                        let preset = aimjuster::core::store::Preset { name: "Tour profile".into(), profile: rec, notes: "made by the tour".into(), game_id: String::new(), created: aimjuster::core::store::now_stamp(), source: "calibration".into(), measured_on: None, curve: app.recommended_curve(), flick: app.active.flick, angle_snap: app.active.angle_snap };
                        let _ = aimjuster::core::store::save_preset(&app.dir, &preset);
                        app.reload_presets();
                        app.set_active(preset);
                    }
                    app.start_trainer(Kind::Verify, app.active.profile);
                }
                if app.trainer.is_none() && f > 5 {
                    app.page = Page::Verify;
                    if let Some(v) = &app.verify {
                        self.log.push(format!("verify: {} (diff {:+.2} pts, n {} / {})", v.verdict, v.diff * 100.0, v.baseline.n, v.profile.n));
                    }
                    self.shoot(ctx, "05_verify");
                }
            }
            5 if !self.distance_shot => {
                // The distance-correction card sits between the charts and the methods table.
                app.page = Page::Results;
                app.scroll_frac = if f >= 2 { Some(0.42) } else { None };
                if f > 8 {
                    self.distance_shot = true;
                    self.stay = true;
                    self.shoot(ctx, "04b_results_distance");
                }
            }
            5 => {
                app.page = Page::Results;
                app.scroll_frac = None;
                app.scroll_to_bottom = f >= 2;
                if f > 8 {
                    self.shoot(ctx, "05b_results_methods");
                }
            }
            6 => {
                app.scroll_to_bottom = false;
                app.page = Page::Apply;
                if f > 6 {
                    self.shoot(ctx, "06_apply");
                }
            }
            7 => {
                app.page = Page::Presets;
                if f > 6 {
                    self.shoot(ctx, "07_presets");
                }
            }
            8 => {
                app.page = Page::Settings;
                if f > 6 {
                    self.shoot(ctx, "08_settings");
                }
            }
            9 => {
                app.page = Page::About;
                if f > 6 {
                    self.shoot(ctx, "09_about");
                }
            }
            10 => {
                if f == 1 {
                    super::tutorial::start(app);
                    app.tutorial = Some(2);
                    app.page = Page::Calibrate;
                }
                if f > 8 {
                    self.shoot(ctx, "10_tutorial");
                }
            }
            11 => {
                if f == 1 {
                    app.tutorial = None;
                    app.start_trainer(Kind::Practice, Profile::IDENTITY);
                    if let Some(t) = &mut app.trainer {
                        t.limit = Some(10);
                        t.tip = Some("Tutorial practice — not recorded".into());
                    }
                }
                if app.trainer.as_ref().map(|t| t.showing_target()).unwrap_or(false) {
                    self.shoot(ctx, "11_tutorial_practice");
                }
                if app.trainer.is_none() && f > 5 {
                    self.log.push("tutorial practice ended before a screenshot".into());
                    self.step += 1;
                }
            }
            12 => {
                app.trainer = None;
                app.page = Page::Coach;
                if f > 6 {
                    if let Some(c) = &app.coach {
                        self.log.push(format!("coach: {} findings, drill {:?}", c.findings.len(), c.drill.as_ref().map(|d| d.focus)));
                        for fnd in &c.findings {
                            self.log.push(format!("  - {} [{:?}] {}", fnd.title, fnd.fix, fnd.evidence));
                        }
                    } else {
                        self.log.push("coach: no report".into());
                    }
                    self.shoot(ctx, "12_coach");
                }
            }
            13 => {
                if f == 1 {
                    let focus = app.coach.as_ref().and_then(|c| c.drill.as_ref().map(|d| d.focus)).unwrap_or(aimjuster::core::coach::Focus::Distance);
                    app.start_drill(focus);
                }
                if app.trainer.is_none() && f > 5 {
                    app.page = Page::Coach;
                    if let Some(d) = &app.drill_report {
                        self.log.push(format!("drill {:?}: {}", d.focus, d.verdict));
                    }
                    self.shoot(ctx, "13_coach_drill");
                }
            }
            14 => {
                if f == 1 {
                    // Show game mode with a rule set (it stays off: the tour has no driver to switch).
                    app.settings.live_rules = app.live_rules();
                    if let Some(r) = app.settings.live_rules.iter_mut().find(|r| r.label == "Counter-Strike 2") {
                        r.preset = app.active.name.clone();
                    }
                    app.settings.live_desktop_preset = "Neutral".into();
                    app.settings.live_cycle = vec![app.active.name.clone(), "Neutral".into()];
                }
                app.page = Page::GameMode;
                if app.tuning.is_none() && f > 8 {
                    let n = if app.tune_pool_for == app.active.name { app.tune_pool.len() } else { 0 };
                    self.log.push(format!("auto-tune: pool {} flicks, {}", n, app.tune_msg.as_ref().map(|m| m.0.clone()).unwrap_or_else(|| "no result yet".into())));
                    self.shoot(ctx, "14_game_mode");
                }
            }
            15 => {
                // Run the real flick test with the simulated player, then show its suggestion.
                if f == 1 {
                    app.flick_edit = aimjuster::core::flick::presets()[2].2;
                    app.flick_test = true;
                    app.start_trainer(Kind::Calibration, Profile::IDENTITY);
                }
                if app.trainer.is_some() {
                    self.frames = 1;
                    return;
                }
                app.page = Page::Flick;
                if f == 3 {
                    if let Some(s) = &app.flick_suggestion {
                        self.log.push(format!("flick test: {}", s.text));
                        if let Some(c) = s.curve {
                            self.log.push(format!("  suggested slow {:.2} fast {:.2} low {:.2} high {:.1}", c.slow, c.fast, c.low, c.high));
                            app.flick_edit = c;
                        }
                    }
                    app.flick_peak = 34.0;
                }
                app.flick_speed = app.flick_speed.max(6.0);
                if f > 10 {
                    self.shoot(ctx, "15_flick_curve");
                }
            }
            16 => {
                // The first-start setup screen (shown here only; nothing is installed).
                if f == 1 {
                    app.setup = Some(super::setup::SetupState::new(app.time - 2.0));
                }
                if f > 6 {
                    self.shoot(ctx, "16_setup");
                }
            }
            17 => {
                // AimJuster Curve: the drag-point editor with a hand-shaped curve.
                app.setup = None;
                if f == 1 {
                    let pts = [(0.3, 0.8), (1.5, 0.82), (5.0, 1.0), (14.0, 1.25), (40.0, 1.45), (110.0, 1.5)];
                    app.flick_edit.points = aimjuster::core::flick::CurvePoints::from_slice(&pts);
                    app.curve_drag = Some(3);
                }
                app.page = Page::Flick;
                app.scroll_frac = Some(0.18);
                app.flick_speed = 9.0;
                if f > 8 {
                    self.shoot(ctx, "16b_aimjuster_curve");
                    app.curve_drag = None;
                }
            }
            18 => {
                // Keyboard & mouse page with an example remap (the tour never starts the hook).
                if f == 1 {
                    use aimjuster::core::keys::Remap;
                    let game = app.games().into_iter().find(|g| !g.exes.is_empty()).map(|g| g.exes).unwrap_or_default();
                    app.settings.keys.remaps = vec![Remap { from: 0x05, to: 0x46, only: vec![] }, Remap { from: 0x05, to: 0x20, only: game }, Remap { from: 0x14, to: 0xA2, only: vec![] }];
                    for i in 0..300 {
                        app.poll_dts.push_back(if i % 10 == 0 { 1.4 } else { 1.0 });
                    }
                }
                app.page = Page::Keys;
                app.scroll_frac = if f >= 2 { Some(0.35) } else { None };
                if f > 8 {
                    self.shoot(ctx, "17_keyboard_mouse");
                }
            }
            19 => {
                // The bottom of the same page: sound and lighting, device-only settings.
                app.scroll_frac = None;
                app.scroll_to_bottom = f >= 2;
                if f > 8 {
                    self.shoot(ctx, "18_sound_lighting");
                }
            }
            20 => {
                // Extra tools: drivers, the driver test, DPI.
                app.scroll_to_bottom = false;
                app.page = Page::Tools;
                if f > 8 {
                    self.shoot(ctx, "19_extra_tools");
                }
            }
            21 => {
                // Key layout with a few bindings, keys lit as if pressed, and the editor open.
                use aimjuster::core::keys::{Action, AppAction, Binding};
                if f == 1 {
                    app.settings.keys.bindings = vec![
                        Binding { key: 0x5B, action: Action::Disable, only: vec![] },
                        Binding { key: 0x06, action: Action::App { action: AppAction::NextPreset }, only: vec![] },
                        Binding { key: 0x77, action: Action::Shortcut { keys: vec![0xA2, 0xA0, 0x53] }, only: vec![] },
                    ];
                    let bindings = app.settings.keys.bindings.clone();
                    app.layout = Default::default();
                    app.layout.key = Some(0x77);
                    let _ = bindings;
                    app.layout.kind = 4;
                    app.layout.combo = vec![0xA2, 0xA0, 0x53];
                }
                let now = super::rawinput::now();
                for vk in [0x57u32, 0x41, 0xA0, 0x20] {
                    app.live_keys.held.insert(vk, now);
                }
                app.page = Page::Layout;
                if f > 10 {
                    self.shoot(ctx, "20_key_layout");
                }
            }
            22 => {
                app.live_keys = Default::default();
                app.page = Page::Controller;
                if f > 8 {
                    self.shoot(ctx, "21_controller");
                }
            }
            23 => {
                // The release banner, full window (the picture for posts and the release page).
                app.banner_full = true;
                if f > 6 {
                    self.shoot(ctx, "22_release_banner");
                }
            }
            24 => {
                // The 3D flick test with a target in view.
                app.banner_full = false;
                if f == 1 {
                    app.start_arena();
                    if let Some(a) = app.arena.as_mut() {
                        a.tour_start();
                    }
                }
                if f > 10 {
                    self.shoot(ctx, "23_arena3d");
                }
            }
            25 => {
                if let Some(mut a) = app.arena.take() {
                    a.release(ctx);
                }
                app.page = Page::About;
                if f > 8 {
                    self.shoot(ctx, "24_about_update_log");
                }
            }
            26 => {
                // What everyone sees when a newer version is out: the sidebar button and the window
                // with its numbered update log (a sample release for the picture).
                if f == 1 {
                    app.page = Page::Home;
                    let notes = format!("## v1.1.0 (sample)\n\n### Aim\n- **Example change**: this is how a new version's changes are listed, numbered, with a title and a description.\n- **Another change**: every version newer than yours appears here before you update.\n\n{}", super::changelog_ui::latest_section());
                    app.update_result = Some(Ok(super::updates::UpdateState::Newer(super::updates::Release {
                        version: "1.1.0".into(),
                        page: aimjuster::REPO_URL.into(),
                        assets: vec![("AimJuster-v1.1.0-windows-x64.exe".into(), String::new()), ("SHA256SUMS.txt".into(), String::new())],
                        notes,
                    })));
                    app.update_window = true;
                }
                if f > 45 {
                    self.shoot(ctx, "25_update_available");
                }
            }
            27 => {
                app.update_result = None;
                app.update_window = false;
                self.step += 1;
                self.frames = 0;
                return;
            }
            28 => {
                // The Design page: designs and colours.
                if f == 1 {
                    app.page = Page::Design;
                    app.scroll_frac = Some(0.0);
                }
                if f > 10 {
                    self.shoot(ctx, "26_design");
                }
            }
            29 => {
                // The crosshair editor.
                if f == 1 {
                    app.settings.design.crosshair.dot = true;
                    app.settings.design.crosshair.outer.show = true;
                    app.scroll_frac = Some(0.62);
                }
                if f > 10 {
                    self.shoot(ctx, "27_design_crosshair");
                }
            }
            30 => {
                // Paint your own.
                if f == 1 {
                    let c = &mut app.settings.design.crosshair;
                    c.lines_to_painted(21);
                    for i in 0..4 {
                        c.painted.set_mirrored(3 + i, 3 + i, aimjuster::core::crosshair::rgba([255, 80, 80], 1.0), true, true);
                    }
                    c.mode = aimjuster::core::crosshair::Mode::Painted;
                }
                if f > 10 {
                    self.shoot(ctx, "28_design_paint");
                }
            }
            31 => {
                // Import and export.
                if f == 1 {
                    app.settings.design.crosshair.mode = aimjuster::core::crosshair::Mode::Lines;
                    app.scroll_frac = Some(1.0);
                }
                if f > 10 {
                    self.shoot(ctx, "29_design_export");
                }
            }
            32..=38 => {
                // Every design, on the Home page.
                let d = aimjuster::core::design::Design::ALL[(self.step - 32) as usize];
                if f == 1 {
                    app.scroll_frac = Some(0.0);
                    app.page = Page::Home;
                    app.settings.design.design = d;
                    app.restyle(ctx);
                }
                if f > 12 {
                    let name = format!("30_look_{}", d.name().to_lowercase());
                    self.shoot(ctx, &name);
                }
            }
            39 => {
                app.settings.design = aimjuster::core::design::DesignSettings::default();
                app.restyle(ctx);
                app.scroll_frac = None;
                self.step += 1;
                self.frames = 0;
                return;
            }
            _ => {
                self.log.push(format!("tour finished in {:.1}s", self.started.elapsed().as_secs_f64()));
                self.save_log();
                self.done = true;
            }
        }
    }
}
