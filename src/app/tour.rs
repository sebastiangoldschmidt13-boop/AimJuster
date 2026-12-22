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
    rounds_before: usize,
    round_started: Option<Instant>,
    shot_taken: bool,
}

impl Tour {
    pub fn new(dir: PathBuf) -> Tour {
        let _ = std::fs::create_dir_all(&dir);
        Tour { dir, step: 0, frames: 0, waiting: None, done: false, log: Vec::new(), started: Instant::now(), bias: Profile { sens: 0.91, yx: 0.93, left: 1.05, up: 0.97, rotation: 0.0 }, stay: false, distance_shot: false, rounds_before: 0, round_started: None, shot_taken: false }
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
        if self.started.elapsed().as_secs() > 420 {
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
                    // AIMJUSTER_TOUR_FROM=44: skip to that step (to shoot only the newest pages).
                    if let Some(n) = std::env::var("AIMJUSTER_TOUR_FROM").ok().and_then(|v| v.parse::<usize>().ok()) {
                        self.step = n;
                        self.frames = 0;
                        return;
                    }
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
            32..=42 => {
                // Every design (eleven), on the Home page.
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
            43 => {
                app.settings.design = aimjuster::core::design::DesignSettings::default();
                app.restyle(ctx);
                app.scroll_frac = None;
                self.step += 1;
                self.frames = 0;
                return;
            }
            44 => {
                // 1.2.0 training: a made-up week of rounds so the pages show real numbers
                // (kept in memory only; the tour runs on a scratch data folder).
                if f == 1 {
                    app.page = Page::Training;
                    app.scroll_frac = Some(0.0);
                    app.training.progress = Some(super::training_page::sample_progress());
                }
                if f > 14 {
                    self.shoot(ctx, "40_training_path");
                }
            }
            45 => {
                if f == 1 {
                    app.page = Page::Skills;
                    app.scroll_frac = Some(0.0);
                }
                if f > 12 {
                    self.shoot(ctx, "41_skills");
                }
            }
            46 => {
                if f == 1 {
                    app.training.detail = aimjuster::core::training::Progress::find("skill-flick-2");
                    app.training.show_last = false;
                }
                if f > 45 {
                    self.shoot(ctx, "42_exercise_window");
                }
            }
            47 => {
                if f == 1 {
                    app.training.detail = None;
                app.results.open = false;
                    app.page = Page::Challenge;
                }
                if f > 12 {
                    self.shoot(ctx, "43_daily_challenge");
                }
            }
            48 => {
                if f == 1 {
                    app.page = Page::Rank;
                }
                if f > 12 {
                    self.shoot(ctx, "44_ranked");
                }
            }
            49 => {
                if f == 1 {
                    app.page = Page::League;
                }
                if f > 12 {
                    self.shoot(ctx, "45_league");
                }
            }
            50 => {
                if f == 1 {
                    app.page = Page::Stats;
                    app.scroll_frac = Some(0.0);
                }
                if f > 12 {
                    self.shoot(ctx, "46_stats");
                }
            }
            51 => {
                if f == 1 {
                    app.page = Page::Sensitivity;
                    app.scroll_frac = Some(0.0);
                }
                if f > 12 {
                    self.shoot(ctx, "47_sensitivity");
                }
            }
            52 => {
                if f == 1 {
                    app.page = Page::Settings;
                    app.scroll_frac = Some(0.0);
                }
                if f > 12 {
                    self.shoot(ctx, "48_settings_layout");
                }
            }
            53 => {
                // The gun preview (rifle, left hand), further down Settings.
                if f == 1 {
                    app.page = Page::Settings;
                    app.settings.layout.gun = 2;
                    app.settings.layout.hand = aimjuster::core::store::Hand::Left;
                    app.scroll_frac = Some(0.22);
                }
                if f > 14 {
                    self.shoot(ctx, "52_settings_gun");
                }
            }
            54 => {
                // The sidebar slid shut.
                if f == 1 {
                    app.page = Page::Training;
                    app.settings.layout.tucked = true;
                }
                if f > 14 {
                    self.shoot(ctx, "49_sidebar_tucked");
                }
            }
            55 => {
                // On the right, with another font.
                if f == 1 {
                    app.settings.layout.tucked = false;
                    app.settings.layout.side = aimjuster::core::store::NavSide::Right;
                    super::theme::install_fonts(ctx, "bahnschrift", &app.dir);
                }
                if f > 14 {
                    self.shoot(ctx, "50_sidebar_right_font");
                }
            }
            56 => {
                // Across the top.
                if f == 1 {
                    app.settings.layout.side = aimjuster::core::store::NavSide::Top;
                    super::theme::install_fonts(ctx, "segoe", &app.dir);
                }
                if f > 14 {
                    self.shoot(ctx, "51_sidebar_top");
                }
            }
            58 | 60 | 62 => {
                // Real rounds in the 3D room, played by the simulated player: a path level, a
                // Minecraft round and a short tracking round. Silent and without rumble.
                if f == 1 {
                    app.settings.feedback.sounds = false;
                    app.settings.feedback.rumble = false;
                    app.settings.layout.gun = 2;
                    app.training.detail = None;
                app.results.open = false;
                    if self.step == 58 {
                        app.training.progress = None;
                        self.rounds_before = aimjuster::core::training::Progress::load(&app.dir).history.len();
                    }
                    let s = match self.step {
                        58 => aimjuster::core::training::path_levels()[0].clone(),
                        60 => aimjuster::core::training::Progress::find("skill-mc-1").unwrap(),
                        _ => {
                            let mut t = aimjuster::core::training::Progress::find("skill-track-1").unwrap();
                            t.duration = 5.0;
                            t
                        }
                    };
                    app.page = Page::Training;
                    app.start_scenario_sim(s);
                    self.round_started = Some(Instant::now());
                    if app.arena.is_none() {
                        self.log.push(format!("step {}: the round did not start", self.step));
                        self.step += 1;
                        self.frames = 0;
                        return;
                    }
                }
                if f % 200 == 0 {
                    let st = app.arena.as_ref().map(|a| a.debug_state()).unwrap_or_else(|| "no round".into());
                    self.log.push(format!("step {} frame {f}: {st}", self.step));
                    self.save_log();
                }
                // Mid-round (frames are only a few ms here, so wait by the clock).
                if self.waiting.is_none() && self.round_started.map(|t| t.elapsed().as_secs_f64() > 2.4).unwrap_or(false) {
                    let name = match self.step {
                        58 => "53_round_flick",
                        60 => "55_round_minecraft",
                        _ => "56_round_tracking",
                    };
                    self.shoot(ctx, name);
                    // Only done once the shot is really on its way (a hidden window can't be
                    // photographed; it's retried next frame).
                    if self.waiting.is_some() {
                        self.round_started = None;
                    }
                }
                // The round ended before its picture: go on without it rather than wait forever.
                if app.arena.is_none() && f > 5 && self.waiting.is_none() {
                    self.log.push(format!("step {}: the round ended before its picture", self.step));
                    self.round_started = None;
                    self.step += 1;
                    self.frames = 0;
                }
            }
            59 | 61 | 63 => {
                // Wait for the round to end, then for its result window to fade in.
                if app.arena.is_some() {
                    self.frames = 0;
                    return;
                }
                if f > 50 {
                    if self.step == 59 {
                        self.shoot(ctx, "54_round_result");
                    } else {
                        self.step += 1;
                        self.frames = 0;
                    }
                }
            }
            64 => {
                // The rounds were saved: training.json in the (scratch) data folder has 3 more.
                let after = aimjuster::core::training::Progress::load(&app.dir).history.len();
                let ok = after >= self.rounds_before + 3;
                self.log.push(format!("rounds saved: {} -> {} {}", self.rounds_before, after, if ok { "PASS" } else { "FAIL" }));
                self.save_log();
                app.training.detail = None;
                app.results.open = false;
                app.settings.feedback = aimjuster::core::store::FeedbackPrefs::default();
                self.step += 1;
                self.frames = 0;
                return;
            }
            65 | 66 => {
                // The welcome screen: sign in, then create an account (with a few letters typed).
                if f == 1 {
                    app.open_account_screen(self.step == 66);
                }
                if f > 14 {
                    self.shoot(ctx, if self.step == 65 { "57_welcome_sign_in" } else { "58_welcome_create" });
                }
            }
            67 => {
                app.account.open = false;
                self.step += 1;
                self.frames = 0;
                return;
            }
            68 => {
                // Design: the 3D world card.
                if f == 1 {
                    app.page = Page::Design;
                    app.scroll_frac = Some(0.3);
                }
                if f > 14 {
                    self.shoot(ctx, "59_design_3d_world");
                }
            }
            69 => {
                // A round in another look: daylight with cubes.
                if f == 1 {
                    app.scroll_frac = None;
                    app.settings.room = aimjuster::core::store::RoomLook { shape: aimjuster::core::store::TargetShape::Cube, ..aimjuster::core::store::RoomLook::preset("Daylight") };
                    app.settings.feedback.sounds = false;
                    app.settings.feedback.rumble = false;
                    app.page = Page::Training;
                    app.start_scenario_sim(aimjuster::core::training::path_levels()[0].clone());
                    self.round_started = Some(Instant::now());
                }
                if self.waiting.is_none() && self.round_started.map(|t| t.elapsed().as_secs_f64() > 2.4).unwrap_or(false) {
                    self.shoot(ctx, "60_round_daylight_cubes");
                    if self.waiting.is_some() {
                        self.round_started = None;
                    }
                }
            }
            71 => {
                // Block-game practice: halfway across a bridge, sneaked at the edge.
                if f == 1 {
                    app.start_bridge(super::mcbridge::BridgeMode::Bridge, true);
                }
                if f > 30 {
                    self.shoot(ctx, "61_bridging");
                }
            }
            72 => {
                if let Some(mut m) = app.mc.take() {
                    m.release(ctx);
                }
                self.step += 1;
                self.frames = 0;
                return;
            }
            73 | 75 => {
                // 1v1: the gray dummy, then the Blender character.
                if f == 1 {
                    app.settings.mc.opponent = if self.step == 73 { "dummy".into() } else { "character".into() };
                    app.start_duel(true);
                }
                if f > 30 {
                    self.shoot(ctx, if self.step == 73 { "62_duel_dummy" } else { "63_duel_character" });
                }
            }
            77..=80 => {
                // The four newest designs (Pixel, Hacker, Decomposed, Synthwave) on the Home page.
                let d = aimjuster::core::design::Design::ALL[11 + (self.step - 77)];
                if f == 1 {
                    app.page = Page::Home;
                    app.scroll_frac = Some(0.0);
                    app.settings.design.design = d;
                    app.restyle(ctx);
                }
                if f > 40 {
                    let name = format!("64_look_{}", d.name().to_lowercase());
                    self.shoot(ctx, &name);
                }
            }
            81 => {
                app.settings.design = aimjuster::core::design::DesignSettings::default();
                app.restyle(ctx);
                app.scroll_frac = None;
                self.step += 1;
                self.frames = 0;
                return;
            }
            84 | 85 => {
                // The quick setup: language, then your game.
                if f == 1 {
                    app.setup_step = Some(if self.step == 84 { 0 } else { 2 });
                    self.round_started = Some(Instant::now());
                }
                if self.waiting.is_none() && self.round_started.map(|t| t.elapsed().as_secs_f64() > 0.6).unwrap_or(false) {
                    self.shoot(ctx, if self.step == 84 { "66_setup_language" } else { "67_setup_game" });
                    if self.waiting.is_some() {
                        self.round_started = None;
                    }
                }
            }
            86 => {
                app.setup_step = None;
                self.step += 1;
                self.frames = 0;
                return;
            }
            87 => {
                // Movement training: strafe and shoot, with the speed meter (simulated strafing).
                if f == 1 {
                    app.settings.feedback.sounds = false;
                    app.settings.feedback.rumble = false;
                    app.training.detail = None;
                app.results.open = false;
                    let mut s = aimjuster::core::training::Progress::find("skill-move-1").unwrap();
                    s.duration = 6.0;
                    app.page = Page::Training;
                    app.start_scenario_sim(s);
                    self.round_started = Some(Instant::now());
                    if app.arena.is_none() {
                        self.log.push("step 87: the movement round did not start".into());
                        self.step += 1;
                        self.frames = 0;
                        return;
                    }
                }
                if self.waiting.is_none() && self.round_started.map(|t| t.elapsed().as_secs_f64() > 1.9).unwrap_or(false) {
                    self.shoot(ctx, "72_round_movement");
                    if self.waiting.is_some() {
                        self.round_started = None;
                    }
                }
                if app.arena.is_none() && f > 5 && self.waiting.is_none() {
                    self.log.push("step 87: the round ended before its picture".into());
                    self.round_started = None;
                    self.step += 1;
                    self.frames = 0;
                }
            }
            88 => {
                if let Some(a) = app.arena.as_ref() {
                    if f % 500 == 0 {
                        self.log.push(format!("step 88: {} (moving shots {})", a.debug_state(), a.moving_shots));
                        self.save_log();
                    }
                    if f < 20000 {
                        return;
                    }
                    self.log.push("step 88: FAIL, the movement round did not finish".into());
                    if let Some(mut a) = app.arena.take() {
                        a.release(ctx);
                    }
                }
                app.training.detail = None;
                app.results.open = false;
                self.log.push("movement round finished".into());
                self.save_log();
                self.step += 1;
                self.frames = 0;
                return;
            }
            94..=97 => {
                // Home with the rotating banner (two slides), Help & support, and the profile.
                if f == 1 {
                    app.settings.layout.promo = true;
                    match self.step {
                        94 => {
                            app.page = Page::Home;
                            app.promo.go_to(0, app.time - 5.0, 5);
                            app.promo.prev = None;
                        }
                        95 => {
                            app.promo.go_to(4, app.time - 5.0, 5);
                            app.promo.prev = None;
                        }
                        96 => app.page = Page::Support,
                        _ => {
                            app.page = Page::Profile;
                            app.settings.profile.name = "FrSpeefe".into();
                            app.settings.profile.bio = "Aim trainer dev. Flicks over everything.".into();
                            app.settings.profile.avatar = 1;
                            app.settings.profile.banner = 1;
                            // Own pictures (a made-up animated avatar and a picture banner),
                            // links and favourite games, so the shot shows what a profile can be.
                            if let Some((av, bn)) = super::profile_media::sample_pictures(&app.dir) {
                                app.settings.profile.avatar_file = av;
                                app.settings.profile.banner_file = bn;
                            }
                            app.settings.profile.links = vec![
                                aimjuster::core::store::ProfileLink { label: "Discord".into(), url: aimjuster::DISCORD_URL.into() },
                                aimjuster::core::store::ProfileLink { label: "Linktree".into(), url: "https://linktr.ee/FrSpeefe".into() },
                            ];
                            app.settings.profile.fav_games = vec![
                                aimjuster::core::store::FavGame { game: "VALORANT".into(), hours: 640 },
                                aimjuster::core::store::FavGame { game: "Minecraft".into(), hours: 1200 },
                                aimjuster::core::store::FavGame { game: "Counter-Strike 2".into(), hours: 310 },
                            ];
                        }
                    }
                    app.scroll_frac = Some(0.0);
                    self.round_started = Some(Instant::now());
                }
                if self.waiting.is_none() && self.round_started.map(|t| t.elapsed().as_secs_f64() > 0.7).unwrap_or(false) {
                    self.shoot(ctx, match self.step {
                        94 => "78_home_banner",
                        95 => "79_home_banner_support",
                        96 => "80_help_support",
                        _ => "81_profile",
                    });
                    if self.waiting.is_some() {
                        self.round_started = None;
                    }
                }
            }
            98 => {
                // Settings → Shortcuts and the sound levels.
                if f == 1 {
                    app.settings.profile = Default::default();
                    app.page = Page::Settings;
                    app.scroll_frac = Some(0.78);
                    self.round_started = Some(Instant::now());
                }
                if self.waiting.is_none() && self.round_started.map(|t| t.elapsed().as_secs_f64() > 0.7).unwrap_or(false) {
                    self.shoot(ctx, "82_settings_shortcuts");
                    if self.waiting.is_some() {
                        self.round_started = None;
                    }
                }
            }
            99 | 100 => {
                // The quick setup's Feel step and the animated finish.
                if f == 1 {
                    app.setup_step = Some(if self.step == 99 { 4 } else { 5 });
                    self.round_started = Some(Instant::now());
                }
                if self.waiting.is_none() && self.round_started.map(|t| t.elapsed().as_secs_f64() > if self.step == 100 { 1.8 } else { 0.7 }).unwrap_or(false) {
                    self.shoot(ctx, if self.step == 99 { "83_setup_feel" } else { "84_setup_done" });
                    if self.waiting.is_some() {
                        self.round_started = None;
                    }
                }
            }
            101 => {
                app.setup_step = None;
                app.page = Page::Home;
                self.step += 1;
                self.frames = 0;
                return;
            }
            102 => {
                // Minecraft 1v1: the bot in Minecraft's sneak pose.
                if f == 1 {
                    app.settings.mc.opponent = "dummy".into();
                    app.start_duel(true);
                    if let Some(d) = app.duel.as_mut() {
                        d.force_sneak = true;
                    }
                }
                if f > 40 {
                    self.shoot(ctx, "85_duel_sneak");
                }
            }
            103 => {
                if let Some(mut d) = app.duel.take() {
                    d.release(ctx);
                }
                app.settings.mc = aimjuster::core::store::McPrefs::default();
                self.step += 1;
                self.frames = 0;
                return;
            }
            106 | 107 => {
                // The results screen after a flick round (played by the simulated player).
                if self.step == 106 {
                    if f == 1 {
                        app.settings.feedback.sounds = false;
                        app.results.open = false;
                        let s = aimjuster::core::training::Progress::find("skill-drift-1").unwrap();
                        app.page = Page::Skills;
                        app.start_scenario_sim(s);
                    }
                    if app.arena.is_some() || f < 10 {
                        return;
                    }
                    self.step += 1;
                    self.frames = 0;
                    self.round_started = Some(Instant::now());
                    return;
                }
                if self.waiting.is_none() && self.round_started.map(|t| t.elapsed().as_secs_f64() > 2.0).unwrap_or(false) {
                    self.log.push(format!("results screen open: {}", app.results.open));
                    self.shoot(ctx, "88_results");
                    if self.waiting.is_some() {
                        self.round_started = None;
                    }
                }
            }
            109 | 110 => {
                // The Audio page: the clean microphone and the setup, then the mixer further down.
                if f == 1 {
                    app.page = Page::Audio;
                    app.scroll_frac = Some(if self.step == 109 { 0.0 } else { 0.62 });
                    self.round_started = Some(Instant::now());
                }
                if self.waiting.is_none() && self.round_started.map(|t| t.elapsed().as_secs_f64() > 0.8).unwrap_or(false) {
                    self.shoot(ctx, if self.step == 109 { "89_audio" } else { "90_audio_mixer" });
                    if self.waiting.is_some() {
                        self.round_started = None;
                    }
                }
            }
            #[cfg(windows)]
            111 => {
                // The Soundboard page with a sample board (names, lengths and keys only).
                if f == 1 {
                    use aimjuster::core::soundboard::{Board, Hotkey, Sound};
                    let snd = |id: u64, name: &str, len: f32, vk: u32| Sound { id, name: name.into(), length: len, start: 0.0, end: 0.0, volume: 1.0, key: Hotkey { vk, ctrl: true, alt: false, shift: false } };
                    app.settings.soundboard.boards = vec![
                        Board { name: "Clutch moments".into(), sounds: vec![snd(1, "Airhorn", 1.8, 0x61), snd(2, "Ace!", 2.4, 0x62), snd(3, "Victory theme", 6.0, 0x63), snd(4, "Bruh", 0.9, 0x64)] },
                        Board { name: "Memes".into(), sounds: vec![snd(5, "Vine boom", 1.1, 0)] },
                    ];
                    app.settings.soundboard.active = 0;
                    app.soundboard_select(2);
                    app.page = Page::Soundboard;
                    app.scroll_frac = Some(0.0);
                    self.round_started = Some(Instant::now());
                }
                if self.waiting.is_none() && self.round_started.map(|t| t.elapsed().as_secs_f64() > 0.8).unwrap_or(false) {
                    self.shoot(ctx, "91_soundboard");
                    if self.waiting.is_some() {
                        self.round_started = None;
                    }
                }
            }
            112 => {
                // The Aim DNA card from the sample training.
                if f == 1 {
                    app.training.progress = Some(super::training_page::sample_progress());
                    app.settings.profile.name = "Player".into();
                    app.open_aim_dna();
                    self.round_started = Some(Instant::now());
                }
                if self.waiting.is_none() && self.round_started.map(|t| t.elapsed().as_secs_f64() > 0.8).unwrap_or(false) {
                    self.shoot(ctx, "92_aim_dna");
                    if self.waiting.is_some() {
                        self.round_started = None;
                    }
                }
            }
            113 => {
                // The Tutorials page.
                if f == 1 {
                    app.aimdna.open = false;
                    app.page = Page::Tutorials;
                    app.scroll_frac = Some(0.0);
                    self.round_started = Some(Instant::now());
                }
                if self.waiting.is_none() && self.round_started.map(|t| t.elapsed().as_secs_f64() > 0.8).unwrap_or(false) {
                    self.shoot(ctx, "93_tutorials");
                    if self.waiting.is_some() {
                        self.round_started = None;
                    }
                }
            }
            114 => {
                // The Friends page with sample friends and a chat (nothing goes to the server).
                if f == 1 {
                    app.account.session = Some(super::online::Session { user_id: "00000000-0000-4000-8000-000000000001".into(), username: "Player".into(), email: String::new(), access_token: "tour".into(), refresh_token: String::new(), expires_at: f64::MAX });
                    app.friends.tour_sample("00000000-0000-4000-8000-000000000001");
                    app.page = Page::Friends;
                    app.scroll_frac = Some(0.0);
                    self.round_started = Some(Instant::now());
                }
                if self.waiting.is_none() && self.round_started.map(|t| t.elapsed().as_secs_f64() > 0.8).unwrap_or(false) {
                    self.shoot(ctx, "94_friends");
                    if self.waiting.is_some() {
                        self.round_started = None;
                    }
                }
            }
            115 => {
                // The League page signed in, with sample friends this week (no server).
                if f == 1 {
                    let row = |n: &str, level: u8, points: i64, me: bool| super::league_online::Row { id: String::new(), username: n.into(), avatar: Some(1), level, points, me };
                    app.league_online.rows = vec![row("trackgod", 1, 2140, false), row("Player", 1, 1710, true), row("flickqueen", 0, 1290, false), row("nova_aim", 0, 420, false)];
                    app.league_online.loaded = true;
                    app.page = Page::League;
                    app.scroll_frac = Some(0.0);
                    self.round_started = Some(Instant::now());
                }
                if self.waiting.is_none() && self.round_started.map(|t| t.elapsed().as_secs_f64() > 0.8).unwrap_or(false) {
                    self.shoot(ctx, "95_league_friends");
                    if self.waiting.is_some() {
                        self.round_started = None;
                    }
                }
            }
            116 => {
                self.step += 1;
                self.frames = 0;
                return;
            }
            117 | 118 => {
                // The video tour playing in the app (a scene with a subtitle, then the daily challenges page).
                if f == 1 {
                    if self.step == 117 {
                        app.open_video_tour();
                    } else {
                        app.video_tour.open = false;
                        app.page = Page::Challenge;
                        app.scroll_frac = Some(0.0);
                    }
                    self.round_started = Some(Instant::now());
                }
                let wait = if self.step == 117 { 9.5 } else { 0.8 };
                if self.waiting.is_none() && self.round_started.map(|t| t.elapsed().as_secs_f64() > wait).unwrap_or(false) {
                    self.shoot(ctx, if self.step == 117 { "96_video_player" } else { "97_daily_challenges" });
                    if self.waiting.is_some() {
                        self.round_started = None;
                    }
                }
            }
            119 | 120 => {
                // A round with fixed targets played twice by the simulated player: the first run is
                // recorded and saved as the ghost, and becomes a challenge link from "Nova"; the second
                // accepts that link and races Nova's ghost, with the live coach's tip.
                if f == 1 {
                    app.results.open = false;
                    app.settings.feedback = aimjuster::core::store::FeedbackPrefs::default();
                    let mut s = aimjuster::core::training::path_levels()[0].clone();
                    s.seed = Some(4242);
                    if self.step == 120 {
                        match app.accept_challenge() {
                            Some(sc) => s = sc,
                            None => self.log.push(format!("step 120: FAIL, the challenge link was refused: {:?}", app.training.challenge_msg)),
                        }
                    }
                    app.page = Page::Training;
                    app.start_scenario_sim(s);
                    self.round_started = Some(Instant::now());
                }
                let el = self.round_started.map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0);
                let state = app.arena.as_ref().map(|a| a.tour_coach_ghost());
                if self.step == 119 {
                    if (app.arena.is_none() && f > 5) || el > 60.0 {
                        let n = std::fs::read_dir(app.dir.join("ghosts")).map(|d| d.count()).unwrap_or(0);
                        self.log.push(format!("ghost: first run done in {el:.1}s, {n} ghost file(s) saved"));
                        if let (Some(l), Some(g)) = (&app.training.last, &app.training.run_ghost) {
                            let c = aimjuster::core::challenge::Challenge { scenario: l.scenario.id.clone(), seed: l.seed as u32, score: l.score, name: "Nova".into() };
                            // Nova leads 2 : 1, so the result shows the rematch score too.
                            app.training.challenge_code = aimjuster::core::challenge::link(&c, Some(g)) + "&r=2-1";
                            self.log.push(format!("challenge link: {}", app.training.challenge_code));
                        }
                        self.step += 1;
                        self.frames = 0;
                    }
                    return;
                }
                if self.waiting.is_none() {
                    if let Some((ghost, Some((tip, age)))) = state {
                        if age > 0.6 && age < 3.5 {
                            self.log.push(format!("ghost loaded: {ghost} ({:?}), coach tip: {tip:?}", app.arena.as_ref().and_then(|a| a.ghost_name.clone())));
                            self.shoot(ctx, "98_coach_ghost");
                        }
                    }
                    if self.waiting.is_none() && (el > 40.0 || (app.arena.is_none() && f > 5)) {
                        self.log.push(format!("step 120: FAIL, no coach tip was shown (ghost {:?})", state.map(|s| s.0)));
                        self.step += 1;
                        self.frames = 0;
                    }
                }
                return;
            }
            121 => {
                // That race's result: you against Nova.
                if app.arena.is_some() {
                    self.frames = 0;
                    return;
                }
                if f == 20 {
                    self.log.push(format!("challenge result: against {:?}", app.training.last.as_ref().and_then(|l| l.vs.as_ref().map(|c| c.name.clone()))));
                }
                // First the top of the page, then the challenge card with the rematch score.
                let card = self.log.iter().any(|l| l.starts_with("99_challenge_result"));
                app.scroll_to_bottom = card;
                if app.settings.profile.links.iter().all(|l| !l.url.contains("twitch")) {
                    app.settings.profile.links.push(aimjuster::core::store::ProfileLink { label: "Twitch".into(), url: "https://www.twitch.tv/player".into() });
                }
                if f > 40 {
                    self.stay = !card;
                    self.shoot(ctx, if card { "99b_rematch" } else { "99_challenge_result" });
                }
            }
            122 => {
                app.scroll_to_bottom = false;
                app.training.challenge = None;
                app.training.rival_ghost = None;
                app.results.open = false;
                app.account.session = None;
                app.friends = Default::default();
                app.league_online = Default::default();
                self.step += 1;
                self.frames = 0;
                return;
            }
            123..=130 => {
                // 1.3.1: then and now, the year cards, best time of day, the warm-up offer, deleting
                // an account, performance mode and the colour-blind targets.
                if f == 1 {
                    let mut p = super::training_page::sample_progress();
                    // The same week again a month and a half ago, a little weaker.
                    let mut old = p.history.clone();
                    for r in &mut old {
                        r.day -= 45;
                        r.score *= 0.8;
                        r.first_hit *= 0.85;
                        r.time *= 1.15;
                    }
                    old.append(&mut p.history);
                    p.history = old;
                    app.training.progress = Some(p);
                    app.scroll_frac = Some(0.0);
                    use super::aimdna_ui::View;
                    match self.step {
                        123..=125 => {
                            app.settings.profile.name = "Player".into();
                            app.open_aim_dna();
                            app.aimdna.view = [View::ThenNow, View::Year(0), View::Year(2)][self.step - 123];
                        }
                        126 => {
                            app.aimdna.open = false;
                            app.page = Page::Stats;
                        }
                        127 => {
                            app.page = Page::Training;
                            app.prematch.offer = Some(("VALORANT".into(), app.time));
                        }
                        128 => {
                            app.prematch.offer = None;
                            app.page = Page::Settings;
                            app.account.session = Some(super::online::Session { user_id: "00000000-0000-4000-8000-000000000001".into(), username: "Player".into(), email: "you@example.com".into(), ..Default::default() });
                            app.account.delete_confirm = Some(String::new());
                        }
                        129 => {
                            app.account.session = None;
                            app.account.delete_confirm = None;
                            app.scroll_frac = Some(0.82);
                        }
                        _ => {
                            app.page = Page::Design;
                            app.scroll_frac = Some(0.45);
                        }
                    }
                    self.round_started = Some(Instant::now());
                }
                if self.waiting.is_none() && self.round_started.map(|t| t.elapsed().as_secs_f64() > 0.8).unwrap_or(false) {
                    self.shoot(ctx, ["100_then_and_now", "101_year_rounds", "102_year_improved", "103_best_time", "104_prematch", "105_delete_account", "106_performance", "107_colour_blind"][self.step - 123]);
                    if self.waiting.is_some() {
                        self.round_started = None;
                    }
                }
            }
            // The challenge card with the live duel, then two of the new places in German.
            131..=133 => {
                if f == 1 {
                    super::i18n::set(if self.step == 131 { "en" } else { "de" });
                    app.page = if self.step == 133 { Page::Stats } else { Page::Training };
                    app.scroll_frac = Some(if self.step == 133 { 0.0 } else { 0.6 });
                }
                if f > 40 {
                    self.shoot(ctx, ["108_live_duel", "109_live_duel_de", "110_stats_de"][self.step - 131]);
                }
            }
            134 => {
                super::i18n::set(&app.settings.layout.lang);
                app.training.progress = None;
                app.scroll_frac = None;
                self.step += 1;
                self.frames = 0;
                return;
            }
            108 => {
                app.results.open = false;
                app.settings.feedback = aimjuster::core::store::FeedbackPrefs::default();
                self.step += 1;
                self.frames = 0;
                return;
            }
            93 => {
                // Settings → Low delay (checks read from this PC; the ping test isn't run here).
                if f == 1 {
                    app.page = Page::Settings;
                    app.scroll_frac = Some(0.13);
                }
                if f > 14 {
                    self.shoot(ctx, "77_low_delay");
                }
            }
            89..=92 | 104 | 105 => {
                // The new training modes, played by the simulated player: laser (hold to fire),
                // health targets, quickscope and Apex strafe-tracking. Each is shot mid-round and
                // must then finish on its own.
                let (id, name) = match self.step {
                    89 => ("skill-laser-1", "73_round_laser"),
                    90 => ("skill-hp-1", "74_round_health"),
                    91 => ("skill-qs-1", "75_round_quickscope"),
                    92 => ("game-apex-2", "76_round_apex_strafe"),
                    104 => ("skill-zone-1", "86_round_zone"),
                    _ => ("skill-both-2", "87_round_both_moving"),
                };
                if f == 1 && !self.shot_taken {
                    app.settings.feedback.sounds = false;
                    app.settings.feedback.rumble = false;
                    app.training.detail = None;
                app.results.open = false;
                    let Some(mut s) = aimjuster::core::training::Progress::find(id) else {
                        self.log.push(format!("step {}: FAIL, no level {id}", self.step));
                        self.step += 1;
                        self.frames = 0;
                        return;
                    };
                    s.duration = s.duration.min(6.0);
                    app.page = Page::Training;
                    app.start_scenario_sim(s);
                    self.round_started = Some(Instant::now());
                }
                if !self.shot_taken && self.waiting.is_none() && self.round_started.map(|t| t.elapsed().as_secs_f64() > 2.6).unwrap_or(false) {
                    // Stay on this step after the picture: the round must still finish.
                    self.stay = true;
                    self.shoot(ctx, name);
                    if self.waiting.is_some() {
                        self.shot_taken = true;
                    }
                }
                if f > 5 && self.waiting.is_none() {
                    if let Some(a) = app.arena.as_ref() {
                        if f % 500 == 0 {
                            self.log.push(format!("step {}: {}", self.step, a.debug_state()));
                        }
                        if f < 20000 {
                            return;
                        }
                        self.log.push(format!("step {}: FAIL, {id} did not finish", self.step));
                        if let Some(mut a) = app.arena.take() {
                            a.release(ctx);
                        }
                    } else {
                        let r = aimjuster::core::training::Progress::load(&app.dir).history.last().map(|h| format!("{} score {:.0} stars {} on target {:.0}%", h.scenario, h.score, h.stars, h.on_target * 100.0)).unwrap_or_default();
                        self.log.push(format!("step {}: {id} finished{} (last saved: {r})", self.step, if self.shot_taken { "" } else { " before its picture" }));
                    }
                    self.save_log();
                    app.training.detail = None;
                app.results.open = false;
                    if self.step == 105 {
                        app.settings.feedback = aimjuster::core::store::FeedbackPrefs::default();
                    }
                    self.shot_taken = false;
                    self.stay = false;
                    self.step += 1;
                    self.frames = 0;
                    return;
                }
            }
            82 => {
                // The follow-along tour: the spotlight on Training path (after its zoom-in).
                if f == 1 {
                    app.page = Page::Home;
                    app.tutorial = Some(3);
                    self.round_started = Some(Instant::now());
                }
                if self.waiting.is_none() && self.round_started.map(|t| t.elapsed().as_secs_f64() > 1.0).unwrap_or(false) {
                    self.shoot(ctx, "65_tutorial_spotlight");
                    if self.waiting.is_some() {
                        self.round_started = None;
                    }
                }
            }
            83 => {
                app.tutorial = None;
                self.step += 1;
                self.frames = 0;
                return;
            }
            74 | 76 => {
                if let Some(mut d) = app.duel.take() {
                    d.release(ctx);
                }
                app.settings.mc = aimjuster::core::store::McPrefs::default();
                self.step += 1;
                self.frames = 0;
                return;
            }
            70 => {
                if app.arena.is_some() {
                    self.frames = 0;
                    return;
                }
                app.training.detail = None;
                app.results.open = false;
                app.settings.room = aimjuster::core::store::RoomLook::default();
                app.settings.feedback = aimjuster::core::store::FeedbackPrefs::default();
                self.step += 1;
                self.frames = 0;
                return;
            }
            57 => {
                app.settings.layout = aimjuster::core::store::LayoutPrefs::default();
                app.training.progress = None;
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
