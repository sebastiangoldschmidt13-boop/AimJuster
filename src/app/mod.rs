// SPDX-License-Identifier: MIT
//! The AimJuster window.

pub mod account_page;
pub mod aimdna_ui;
#[cfg(windows)]
pub mod audio;
#[cfg(windows)]
pub mod audio_page;
#[cfg(windows)]
pub mod mixer;
pub mod appearance;
pub mod arena3d;
pub mod changelog_ui;
pub mod charts;
pub mod colorwheel;
pub mod design_page;
pub mod devices;
pub mod devices_db;
pub mod icons;
pub mod sens_page;
pub mod training_page;
#[cfg(windows)]
pub mod driver_files;
pub mod feedback;
pub mod filepick;
pub mod chat_media;
pub mod friends;
pub mod league_online;
pub mod gunsprites;
pub mod growth_ui;
pub mod i18n;
pub mod online;
pub mod quicksetup;
pub mod checks;
pub mod inputmon;
pub mod keyboard;
pub mod layout_page;
pub mod home_quick;
pub mod live;
pub mod profile;
pub mod prematch;
pub mod profile_media;
pub mod onboard;
pub mod promo;
pub mod results;
pub mod shortcuts;
#[cfg(windows)]
pub mod soundboard;
pub mod support;
pub mod lowdelay;
pub mod mcbridge;
pub mod mcduel;
pub mod mcrender;
pub mod mcskin;
pub mod mousepad_ui;
pub mod overlay;
pub mod sensfind_ui;
pub mod stats_overlay;
pub mod sysstats;
pub mod pad;
pub mod pad_page;
mod pages;
pub mod rawinput;
pub mod setup;
pub mod theme;
pub mod tools;
pub mod tour;
pub mod trainer;
pub mod tray;
pub mod updates;
pub mod winsettings;
pub mod tutorial;
pub mod tutorials;
pub mod video_tour;

use aimjuster::core::analysis::{AnalysisConfig, TrialRecord};
use aimjuster::core::calibrate::{self, CalibrationResult};
use aimjuster::core::fit::FitConfig;
use aimjuster::core::games::{self, Game};
use aimjuster::core::profile::{Limits, Profile};
use aimjuster::core::rawaccel::{self, DriverStatus, RaFile, RaProfileInfo};
use aimjuster::core::sim::SimPlayer;
use aimjuster::core::store::{self, Preset, Settings};
use aimjuster::core::verify::VerifyReport;
use egui::{Color32, RichText};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use theme::*;
use trainer::{Exit, Kind, Trainer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Training,
    Skills,
    Challenge,
    Rank,
    League,
    Friends,
    Stats,
    Sensitivity,
    Calibrate,
    Results,
    Coach,
    Verify,
    Apply,
    Flick,
    Keys,
    Layout,
    Controller,
    Audio,
    Soundboard,
    Tools,
    GameMode,
    Presets,
    Design,
    Profile,
    Settings,
    Tutorials,
    Support,
    About,
}

impl Page {
    const NAV: [(Page, &'static str); 29] = [
        (Page::Home, "Home"),
        (Page::Training, "Training path"),
        (Page::Skills, "Skills training"),
        (Page::Challenge, "Daily challenges"),
        (Page::Rank, "Ranked"),
        (Page::League, "League"),
        (Page::Friends, "Friends"),
        (Page::Stats, "Stats & progress"),
        (Page::Sensitivity, "Sensitivity"),
        (Page::Calibrate, "Calibrate"),
        (Page::Results, "Results"),
        (Page::Coach, "Coach"),
        (Page::Verify, "Verify"),
        (Page::Apply, "Apply"),
        (Page::Flick, "Flick curve"),
        (Page::Keys, "Keyboard & mouse"),
        (Page::Layout, "Key layout"),
        (Page::Controller, "Controller"),
        (Page::Audio, "Audio & microphone"),
        (Page::Soundboard, "Soundboard"),
        (Page::Tools, "Extra tools"),
        (Page::GameMode, "Game mode"),
        (Page::Presets, "Presets"),
        (Page::Design, "Design"),
        (Page::Settings, "Settings"),
        (Page::Profile, "Profile"),
        (Page::Tutorials, "Tutorials"),
        (Page::Support, "Help & support"),
        (Page::About, "About"),
    ];

    /// Pages that need Windows (the mouse driver, keyboard hooks, controllers, game detection)
    /// are left out of the Linux and macOS builds.
    pub fn available(self) -> bool {
        cfg!(windows) || !matches!(self, Page::Flick | Page::Keys | Page::Layout | Page::Controller | Page::Audio | Page::Soundboard | Page::Tools | Page::GameMode)
    }
}

pub struct RaState {
    pub dir: String,
    pub file: Option<RaFile>,
    pub profiles: Vec<RaProfileInfo>,
    pub status: DriverStatus,
    /// Write the correction without combining it with the calibration-time driver profile.
    pub ignore_base: bool,
    pub msg: Option<(String, Color32)>,
    pub installs: Vec<PathBuf>,
    pub searched: bool,
}

pub struct App {
    /// egui's handle (for loading textures outside a frame).
    ctx: egui::Context,
    pub dir: PathBuf,
    pub settings: Settings,
    pub custom_games: Vec<Game>,
    pub page: Page,
    pub trainer: Option<Trainer>,
    pub trainer_sim: bool,
    pub session_trials: Vec<TrialRecord>,
    pub result: Option<CalibrationResult>,
    pub analyzing: Option<Receiver<CalibrationResult>>,
    pub sessions: Vec<PathBuf>,
    pub active: Preset,
    pub presets: Vec<Preset>,
    pub selected_preset: Option<String>,
    pub edit: Profile,
    pub edit_name: String,
    pub edit_notes: String,
    pub verify: Option<VerifyReport>,
    pub ra: RaState,
    pub toast: Option<(String, Color32, f64)>,
    pub icon: Option<egui::TextureHandle>,
    pub share_input: String,
    pub tour: Option<tour::Tour>,
    pub sim_player: Option<SimPlayer>,
    pub new_game: Game,
    pub confirm_reset: bool,
    pub time: f64,
    /// Current tutorial step, if the tutorial is open.
    pub tutorial: Option<usize>,
    /// One line of stats per saved session, newest first (path, summary).
    pub session_summaries: Vec<(PathBuf, String)>,
    /// Scroll the page to the bottom on the next frame (screenshot tour).
    pub scroll_to_bottom: bool,
    /// Tour only: scroll the page to this share of its height.
    pub scroll_frac: Option<f32>,
    /// AimJuster Driver state and last message.
    pub aj_status: aimjuster::core::ajdriver::Status,
    pub aj_msg: Option<(String, Color32)>,
    /// Driver profile that was active when this session's first round started.
    pub session_base: Option<Profile>,
    /// How far the current page can scroll (measured last frame).
    pub max_scroll: f32,
    /// Coach analysis of the current session, the last drill's result, and per-session vitals.
    pub coach: Option<aimjuster::core::coach::CoachReport>,
    pub drill_report: Option<aimjuster::core::coach::DrillReport>,
    pub history: Vec<(String, aimjuster::core::coach::Vitals)>,
    /// Game mode worker (only while enabled and AimJuster is open).
    pub live: Option<live::Live>,
    /// Auto-tune: practice/drill flicks recorded with the active preset, and the running fit.
    pub tune_pool: Vec<TrialRecord>,
    pub tune_pool_for: String,
    pub tuning: Option<Receiver<aimjuster::core::tune::TuneResult>>,
    pub tune_msg: Option<(String, Color32)>,
    /// The preset as it was before the last auto-tune change (for Undo).
    pub tune_undo: Option<Preset>,
    /// Text field on the Game mode page.
    pub live_new_exe: String,
    /// Flick curve page: the curve being edited, and the live mouse-speed probe (only while the
    /// page is open).
    pub flick_edit: aimjuster::core::flick::FlickCurve,
    pub flick_probe: Option<trainer::LiveSource>,
    pub flick_speed: f64,
    pub flick_peak: f64,
    pub flick_last_t: f64,
    /// Last `presets_version` seen from game mode's learner.
    pub live_presets_seen: u32,
    /// Told the user once that closing keeps AimJuster in the tray.
    pub told_tray: bool,
    /// The setup screen (first start of a downloaded copy).
    pub setup: Option<setup::SetupState>,
    /// Close for real even with "keep running in the tray" on (setup hand-over, tray Quit).
    pub force_quit: bool,
    /// Page transition: when the current page was opened (for the fade/slide-in).
    pub page_since: f64,
    pub last_page: Page,
    /// Flick test running / its result, and the straight-lines value being edited.
    pub flick_test: bool,
    pub flick_suggestion: Option<aimjuster::core::flick::Suggestion>,
    pub snap_edit: f64,
    /// Keyboard hook (only while a keyboard feature is on) and the Keyboard page's pickers.
    pub keyboard: Option<keyboard::Keyboard>,
    pub key_from: u32,
    pub key_to: u32,
    /// Where a new remap applies: empty everywhere, or one game's .exe names (a game bind).
    pub key_only: Vec<String>,
    /// Extra tools page: a running install/uninstall, its last message, the driver test.
    pub tools_job: Option<tools::Job>,
    pub tools_msg: Option<(String, Color32)>,
    pub driver_test: Option<tools::DriverTest>,
    pub driver_result: Option<tools::TestOutcome>,
    /// Flick curve hand test (Extra tools).
    pub curve_test: Option<tools::CurveTest>,
    pub curve_result: Option<tools::CurveOutcome>,
    /// A training round holds the mouse driver neutral (and pauses game mode) until it ends.
    pub driver_held: bool,
    /// AimJuster Curve: the point being dragged.
    pub curve_drag: Option<usize>,
    /// Key layout page: the selected key and its editor.
    pub layout: layout_page::LayoutEdit,
    /// Controller page: readers (only while the page is open), selection, checks.
    pub pad_reader: Option<pad::PadReader>,
    pub pad_sel: usize,
    pub pad_measure: Option<pad_page::PadMeasure>,
    pub pad_results: pad_page::PadResults,
    pub pad_rumble_until: Option<std::time::Instant>,
    /// Controller page: stick trails and the buttons pressed so far (button checklist).
    pub pad_trails: (std::collections::VecDeque<(f32, f32)>, std::collections::VecDeque<(f32, f32)>),
    pub pad_seen: u32,
    /// Key layout page live input (only while the page is open).
    pub key_mon: Option<inputmon::KeyMonitor>,
    pub mouse_mon: Option<rawinput::RawCapture>,
    pub live_keys: inputmon::LiveKeys,
    pub mouse_trail: std::collections::VecDeque<(f32, f32, f64)>,
    pub mouse_pos: (f32, f32),
    /// 0 off, 1 pick the key, 2 pick its target, 3 type a shortcut.
    pub layout_capture: u8,
    pub layout_heatmap: bool,
    pub cps_test: Option<f64>,
    pub cps_clicks: Vec<f64>,
    pub cps_result: Option<f32>,
    /// This frame's key events (from the shared live reader).
    pub live_events: Vec<inputmon::KeyEvent>,
    /// Mousepad sweep (Settings page) and its result; the pad width typed in for the DPI check.
    pub sweep: Option<mousepad_ui::Sweep>,
    pub sweep_result: Option<mousepad_ui::SweepResult>,
    pub pad_known_w: f64,
    /// Overlay live stats: physical key presses / clicks (times).
    pub press_times: std::collections::VecDeque<f64>,
    pub click_times: std::collections::VecDeque<f64>,
    /// Sensitivity finder: the levels of a running round, and the last result.
    pub sens_find: Option<Vec<f64>>,
    pub sens_result: Option<aimjuster::core::sensfind::SensResult>,
    /// The overlay is being dragged into place (not click-through meanwhile).
    pub overlay_move: bool,
    /// Flick page: the strength slider and the curve before the last save (for undo).
    pub flick_strength: f64,
    pub flick_undo: Option<Option<aimjuster::core::flick::FlickCurve>>,
    /// The interface zoom last applied.
    pub zoom_applied: f32,
    /// Stats overlay: its readers (only while on), drag mode, mouse report spacing (ms).
    pub sys_stats: Option<sysstats::SysStats>,
    pub stats_move: bool,
    pub mouse_dts: std::collections::VecDeque<f64>,
    pub last_move_t: f64,
    pub last_mouse_event_t: f64,
    /// Update check: running, and its result.
    pub update_rx: Option<std::sync::mpsc::Receiver<Result<updates::UpdateState, String>>>,
    pub update_result: Option<Result<updates::UpdateState, String>>,
    /// Update download running, its last problem, the update window, when the last check ran
    /// (app seconds, below 0 = not yet) and whether the window already opened by itself.
    pub update_dl: Option<std::sync::mpsc::Receiver<Result<PathBuf, String>>>,
    /// The downloaded version is being started (an antivirus can hold this for a minute).
    pub update_start: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    pub update_msg: Option<String>,
    pub prematch: prematch::Prematch,
    pub update_window: bool,
    pub update_checked_at: f64,
    pub update_popup_shown: bool,
    /// Design page state that isn't saved (tabs, import field, paint tool).
    pub design_ui: design_page::DesignUi,
    /// Training (path, skills, challenge, rank, league, stats): saved progress and page state.
    pub training: training_page::TrainingUi,
    /// Account: the welcome screen, the signed-in player.
    pub account: account_page::AccountUi,
    /// The chosen gun's frames, decoded once.
    gun_cache: Option<std::sync::Arc<gunsprites::GunSprites>>,
    /// Block-game practice (bridging), full window while it runs.
    pub mc: Option<mcbridge::McBridge>,
    /// Block-game 1v1, full window while it runs.
    pub duel: Option<mcduel::McDuel>,
    /// Your devices card: what's plugged in, the search and list.
    pub devices: devices_db::DeviceUi,
    pub promo: promo::PromoState,
    pub results: results::ResultsUi,
    pub aimdna: aimdna_ui::AimDnaUi,
    pub friends: friends::FriendsUi,
    pub league_online: league_online::LeagueOnline,
    pub video_tour: video_tour::VideoTourUi,
    /// The Audio page: microphone engine, game EQ, mixer ducking (Windows).
    #[cfg(windows)]
    pub audio: audio_page::AudioUi,
    #[cfg(windows)]
    pub soundboard: soundboard::SoundboardUi,
    pub profile: profile::ProfileUi,
    /// Settings → Shortcuts: the action waiting for its new keys.
    pub shortcut_capture: Option<String>,
    pub delay: lowdelay::DelayUi,
    /// A settings file waiting for "Import" on the Settings page.
    pub pending_import: Option<PathBuf>,
    /// Quick setup: the step showing (None = not showing).
    pub setup_step: Option<usize>,
    tutorial_offered: bool,
    /// Using the app with a controller, and what it asked for this frame.
    pub padnav: feedback::PadNav,
    pad_actions: feedback::PadActions,
    last_page_sound: Page,
    /// Sensitivity page (converter, new-mouse matcher) state.
    pub sens_ui: sens_page::SensUi,
    /// Settings saving: when the file was last written, whether a write waits (fast slider
    /// drags are bundled), and the last text written (unchanged settings aren't rewritten).
    pub last_save: f64,
    pub save_pending: bool,
    pub last_saved_json: String,
    /// The crosshair the trainer draws, drawn into pixels once (not every frame).
    pub xhair_cache: Option<(aimjuster::core::crosshair::Crosshair, bool)>,
    /// When the mouse or keyboard was last used (moving backgrounds slow down when idle).
    pub last_input: f64,
    /// --save-check: change settings in two quick steps (the second one waits in the bundle),
    /// then close at once; main checks the file afterwards.
    pub save_check: bool,
    /// AIMJUSTER_MEASURE=1: animate as if focused (for measuring CPU use).
    pub measure: bool,
    /// Where the moving background was when it last moved (it rests there while you're idle).
    pub bg_t: f64,
    pub save_check_frames: u32,
    /// Tour only: draw the release banner over the whole window for a picture.
    pub banner_full: bool,
    /// 3D flick test (takes over the window while it runs) and its last result.
    pub arena: Option<arena3d::Arena>,
    pub arena_last: Option<arena3d::ArenaResult>,
    pub live_paused: bool,
    pub macro_key: u32,
    pub macro_text: String,
    /// Mouse report intervals (ms) for the polling-rate meter, and the Windows checks.
    pub poll_dts: std::collections::VecDeque<f64>,
    pub win_checks: Option<winsettings::Checks>,
    /// Check everything: running, results, when.
    pub checks_rx: Option<Receiver<Vec<checks::CheckResult>>>,
    pub check_results: Vec<checks::CheckResult>,
    pub checks_at: String,
    /// Frames left before hiding the window to the tray (0 = nothing pending).
    pub hide_frames: u8,
    /// The window is hidden in the tray (frames, if any, do nothing).
    pub hidden: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, dir: PathBuf, tour_dir: Option<PathBuf>) -> App {
        let settings = Settings::load(&dir);
        i18n::set(&settings.layout.lang);
        theme::install_fonts(&cc.egui_ctx, &settings.layout.font, &dir);
        theme::set_design(&cc.egui_ctx, settings.design.design, settings.design.own_bg, accent(settings.accent));
        let icon = {
            let px = aimjuster::core::icon::render(96);
            let img = egui::ColorImage::from_rgba_unmultiplied([96, 96], &px);
            Some(cc.egui_ctx.load_texture("aimjuster-icon", img, egui::TextureOptions::LINEAR))
        };
        let presets = store::load_presets(&dir);
        let active = presets
            .iter()
            .find(|p| p.name == settings.active_preset)
            .cloned()
            .unwrap_or_else(|| store::builtin_presets()[0].clone());
        let custom_games = store::load_custom_games(&dir);
        let ra_dir = settings.rawaccel_dir.clone();
        let mut app = App {
            ctx: cc.egui_ctx.clone(),
            dir: dir.clone(),
            settings,
            custom_games,
            page: Page::Home,
            trainer: None,
            trainer_sim: false,
            session_trials: Vec::new(),
            result: None,
            analyzing: None,
            sessions: store::list_sessions(&dir),
            edit: active.profile,
            edit_name: active.name.clone(),
            edit_notes: active.notes.clone(),
            selected_preset: Some(active.name.clone()),
            active,
            presets,
            verify: None,
            ra: RaState { dir: ra_dir, file: None, profiles: Vec::new(), status: DriverStatus::Unknown, ignore_base: false, msg: None, installs: Vec::new(), searched: false },
            toast: None,
            icon,
            share_input: String::new(),
            tour: tour_dir.map(tour::Tour::new),
            sim_player: None,
            new_game: Game { id: String::new(), name: String::new(), yaw: None, sens_label: "Sensitivity".into(), vertical: games::Vertical::None, note: String::new(), custom: true, exes: Vec::new() },
            confirm_reset: false,
            time: 0.0,
            tutorial: None,
            session_summaries: Vec::new(),
            scroll_to_bottom: false,
            scroll_frac: None,
            aj_status: aimjuster::core::ajdriver::status(),
            aj_msg: None,
            session_base: None,
            max_scroll: 0.0,
            coach: None,
            drill_report: None,
            history: Vec::new(),
            live: None,
            tune_pool: Vec::new(),
            tune_pool_for: String::new(),
            tuning: None,
            tune_msg: None,
            tune_undo: None,
            live_new_exe: String::new(),
            flick_edit: aimjuster::core::flick::presets()[1].2,
            flick_probe: None,
            flick_speed: 0.0,
            flick_peak: 0.0,
            flick_last_t: 0.0,
            live_presets_seen: 0,
            told_tray: false,
            setup: None,
            force_quit: false,
            page_since: 0.0,
            last_page: Page::Home,
            flick_test: false,
            flick_suggestion: None,
            snap_edit: 4.0,
            keyboard: None,
            key_from: 0x14,
            key_to: 0xA2,
            key_only: Vec::new(),
            tools_job: None,
            tools_msg: None,
            driver_test: None,
            driver_result: None,
            curve_test: None,
            curve_result: None,
            driver_held: false,
            curve_drag: None,
            layout: Default::default(),
            pad_reader: None,
            pad_sel: 0,
            pad_measure: None,
            pad_results: Default::default(),
            pad_rumble_until: None,
            pad_trails: Default::default(),
            pad_seen: 0,
            key_mon: None,
            mouse_mon: None,
            live_keys: Default::default(),
            mouse_trail: Default::default(),
            mouse_pos: (0.0, 0.0),
            layout_capture: 0,
            layout_heatmap: false,
            cps_test: None,
            cps_clicks: Vec::new(),
            cps_result: None,
            live_events: Vec::new(),
            sweep: None,
            sweep_result: None,
            pad_known_w: 0.0,
            press_times: Default::default(),
            click_times: Default::default(),
            sens_find: None,
            sens_result: None,
            overlay_move: false,
            flick_strength: 1.0,
            flick_undo: None,
            zoom_applied: 0.0,
            sys_stats: None,
            stats_move: false,
            mouse_dts: Default::default(),
            last_move_t: 0.0,
            last_mouse_event_t: 0.0,
            update_rx: None,
            update_result: None,
            update_dl: None,
            update_start: None,
            update_msg: None,
            prematch: Default::default(),
            update_window: false,
            update_checked_at: -1.0,
            update_popup_shown: false,
            design_ui: design_page::DesignUi::default(),
            training: training_page::TrainingUi::default(),
            account: account_page::AccountUi::default(),
            gun_cache: None,
            mc: None,
            duel: None,
            devices: devices_db::DeviceUi::default(),
            promo: promo::PromoState::default(),
            results: results::ResultsUi::default(),
            aimdna: Default::default(),
            friends: Default::default(),
            league_online: Default::default(),
            video_tour: Default::default(),
            #[cfg(windows)]
            audio: Default::default(),
            #[cfg(windows)]
            soundboard: Default::default(),
            profile: profile::ProfileUi::default(),
            shortcut_capture: None,
            delay: lowdelay::DelayUi::default(),
            pending_import: None,
            setup_step: None,
            tutorial_offered: false,
            padnav: feedback::PadNav::default(),
            pad_actions: feedback::PadActions::default(),
            last_page_sound: Page::Home,
            sens_ui: sens_page::SensUi::default(),
            last_save: -10.0,
            save_pending: false,
            last_saved_json: String::new(),
            xhair_cache: None,
            last_input: 0.0,
            save_check: false,
            measure: std::env::var("AIMJUSTER_MEASURE").is_ok(),
            bg_t: 0.0,
            save_check_frames: 0,
            banner_full: false,
            arena: None,
            arena_last: None,
            live_paused: false,
            macro_key: 0x77,
            macro_text: String::new(),
            poll_dts: std::collections::VecDeque::new(),
            win_checks: None,
            checks_rx: None,
            check_results: Vec::new(),
            checks_at: String::new(),
            hide_frames: 0,
            hidden: false,
        };
        if app.active.angle_snap > 0.0 {
            app.snap_edit = app.active.angle_snap;
        }
        if setup::wanted(&app) {
            app.setup = Some(setup::SetupState::new(0.0));
            app.tutorial = None; // the tutorial starts after setup
        }
        if let Some(f) = app.active.flick {
            app.flick_edit = f;
        }
        // Unsaved editor changes from last time come back.
        if let Some(f) = app.settings.drafts.flick {
            app.flick_edit = f;
        }
        if let Some(v) = app.settings.drafts.snap {
            app.snap_edit = v;
        }
        app.refresh_sessions();
        // The installed copy keeps its driver folder current (after an install or an update).
        #[cfg(windows)]
        if app.tour.is_none() {
            driver_files::ensure_installed();
        }
        if !app.settings.tutorial_done && app.tour.is_none() {
            app.tutorial = Some(0);
        }
        // Reload the latest session so results survive a restart.
        if let Some(path) = app.sessions.first().cloned() {
            if let Some(s) = store::load_session(&path) {
                app.session_trials = s.trials;
                app.result = s.result;
                app.session_base = s.measured_on;
            }
        }
        app.ra.status = rawaccel::driver_status();
        // A Raw Accel that AimJuster installed: use it when no folder is set yet.
        if app.settings.rawaccel_dir.trim().is_empty() && tools::rawaccel_home().join("writer.exe").is_file() {
            app.settings.rawaccel_dir = tools::rawaccel_home().display().to_string();
            app.ra.dir = app.settings.rawaccel_dir.clone();
            if app.tour.is_none() {
                app.save_settings();
            }
        }
        app.reload_rawaccel();
        // Raw Accel's driver forgets its settings at every Windows start: put them back.
        if app.tour.is_none() {
            tools::reapply_in_background(PathBuf::from(app.settings.rawaccel_dir.trim()));
        }
        app.refresh_coach();
        if app.tour.is_none() {
            app.sync_live();
            app.sync_keyboard();
            if app.settings.run_in_background {
                tray::start(&cc.egui_ctx);
            }
        }
        app
    }

    /// Start, update or stop the keyboard hook to match the settings (no hook when nothing is on).
    pub fn sync_keyboard(&mut self) {
        let games: Vec<String> = self.live_rules().into_iter().flat_map(|r| r.exes).collect();
        let want = self.settings.keys.anything_on();
        match (&self.keyboard, want) {
            (None, true) => self.keyboard = Some(keyboard::Keyboard::start(self.settings.keys.clone(), games)),
            (Some(_), true) => {
                // Restart so the mouse-button hook is added or removed with the remaps.
                if let Some(k) = self.keyboard.take() {
                    k.stop();
                }
                self.keyboard = Some(keyboard::Keyboard::start(self.settings.keys.clone(), games));
            }
            (Some(_), false) => {
                if let Some(k) = self.keyboard.take() {
                    k.stop();
                }
            }
            (None, false) => {}
        }
    }

    /// Apply the background settings (tray icon, start with Windows).
    pub fn sync_background(&mut self, ctx: &egui::Context) {
        if self.settings.run_in_background {
            tray::start(ctx);
        } else {
            tray::stop();
        }
        if let Err(e) = tray::set_autostart(self.settings.start_with_windows) {
            self.toast(e, WARN);
        }
    }

    // ------------------------------------------------------------------ game mode

    /// Game mode rules: the saved ones, plus one empty rule for each known game not yet listed.
    pub fn live_rules(&self) -> Vec<aimjuster::core::switcher::Rule> {
        let mut rules = self.settings.live_rules.clone();
        for g in self.games() {
            if g.exes.is_empty() || rules.iter().any(|r| r.label == g.name) {
                continue;
            }
            rules.push(aimjuster::core::switcher::Rule { exes: g.exes.clone(), preset: String::new(), label: g.name.clone() });
        }
        rules
    }

    /// Which driver game mode talks to: AimJuster Driver when it runs, otherwise Raw Accel.
    pub fn live_backend(&self) -> Option<live::Backend> {
        if self.aj_status == aimjuster::core::ajdriver::Status::Running {
            return Some(live::Backend::Driver);
        }
        let dir = PathBuf::from(self.settings.rawaccel_dir.trim());
        if !self.settings.rawaccel_dir.trim().is_empty() && dir.join("writer.exe").is_file() {
            return Some(live::Backend::RawAccel { dir, index: self.settings.rawaccel_profile });
        }
        None
    }

    fn live_config(&self) -> Option<live::LiveConfig> {
        Some(live::LiveConfig {
            rules: self.live_rules(),
            desktop: self.settings.live_desktop_preset.clone(),
            presets: self.all_presets(),
            backend: self.live_backend()?,
            hotkeys: self.settings.live_hotkeys,
            cycle: self.settings.live_cycle.clone(),
            learn: self.settings.learn_in_game,
            allow_overall: self.settings.include_overall,
            dir: self.dir.clone(),
        })
    }

    /// Start, update or stop game mode to match the settings.
    pub fn sync_live(&mut self) {
        let want = self.settings.live_enabled;
        match (want, self.live.is_some(), self.live_config()) {
            (true, false, Some(cfg)) => self.live = Some(live::Live::start(cfg)),
            (true, true, Some(cfg)) => {
                if let Some(l) = &self.live {
                    l.update(cfg);
                }
            }
            (true, _, None) => {
                if let Some(l) = self.live.take() {
                    l.stop();
                }
                self.toast(crate::app::i18n::s("Game mode needs Raw Accel (set its folder on Apply) or a running AimJuster Driver."), WARN);
            }
            (false, true, _) => {
                if let Some(l) = self.live.take() {
                    l.stop();
                }
            }
            (false, false, _) => {}
        }
    }

    // ------------------------------------------------------------------ auto-tune

    /// Add a finished practice/drill round to the auto-tune pool and re-check the fit.
    fn feed_auto_tune(&mut self, trials: &[TrialRecord]) {
        if !self.settings.auto_tune {
            return;
        }
        if self.tune_pool_for != self.active.name {
            self.tune_pool.clear();
            self.tune_pool_for = self.active.name.clone();
        }
        let active = self.active.profile;
        self.tune_pool.extend(trials.iter().filter(|t| t.applied == active).cloned());
        // Keep the most recent flicks: old ones describe how you aimed weeks ago.
        let keep = 300;
        if self.tune_pool.len() > keep {
            let drop = self.tune_pool.len() - keep;
            self.tune_pool.drain(0..drop);
        }
        let pool = self.tune_pool.clone();
        let allow_overall = self.settings.include_overall;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let metrics: Vec<_> = pool.iter().map(|t| aimjuster::core::analysis::analyze(t, &AnalysisConfig::default())).collect();
            let _ = tx.send(aimjuster::core::tune::tune(&pool, &metrics, &active, &FitConfig::default(), allow_overall));
        });
        self.tuning = Some(rx);
    }

    fn poll_tune(&mut self) {
        let Some(rx) = &self.tuning else { return };
        let Ok(r) = rx.try_recv() else { return };
        self.tuning = None;
        if !r.changes {
            self.tune_msg = Some((r.message, DIM()));
            return;
        }
        let before = self.active.clone();
        let mut next = before.clone();
        next.profile = r.next;
        next.notes = format!("{} Auto-tuned {}.", before.notes.trim(), store::now_stamp()).trim().to_string();
        if before.source == "built-in" {
            next.name = "Auto-tuned".into();
            next.source = "manual".into();
            next.created = store::now_stamp();
        }
        if let Err(e) = store::save_preset(&self.dir, &next) {
            self.tune_msg = Some((e, BAD));
            return;
        }
        self.reload_presets();
        self.set_active(next);
        self.tune_undo = Some(before);
        self.tune_pool.clear();
        self.tune_pool_for = self.active.name.clone();
        let applied = if self.settings.auto_tune_apply {
            if self.live.is_some() {
                self.sync_live();
                if let Some(l) = &self.live {
                    l.refresh();
                }
                " Game mode put it in the driver."
            } else {
                " Apply it on the Apply page (or turn on game mode to apply it automatically)."
            }
        } else {
            ""
        };
        self.tune_msg = Some((format!("{}{}", r.message, applied), GOOD));
        self.toast(crate::app::i18n::s("Auto-tune improved your profile."), GOOD);
    }

    /// Put back the preset as it was before the last auto-tune change.
    pub fn undo_auto_tune(&mut self) {
        let Some(before) = self.tune_undo.take() else { return };
        if before.source != "built-in" {
            if let Err(e) = store::save_preset(&self.dir, &before) {
                self.tune_msg = Some((e, BAD));
                return;
            }
        }
        self.reload_presets();
        self.set_active(before);
        self.sync_live();
        if let Some(l) = &self.live {
            l.refresh();
        }
        self.tune_msg = Some(("Auto-tune change undone.".into(), DIM()));
    }

    /// Re-run the Coach on this session's flicks (cheap: parsing ~100 flicks).
    pub fn refresh_coach(&mut self) {
        self.coach = match &self.result {
            Some(r) if r.ok && !self.session_trials.is_empty() => {
                let metrics: Vec<_> = self.session_trials.iter().map(|t| aimjuster::core::analysis::analyze(t, &AnalysisConfig::default())).collect();
                Some(aimjuster::core::coach::diagnose(&self.session_trials, &metrics, r))
            }
            _ => None,
        };
    }

    /// Start a Coach drill for a focus (built from this session's weak spots).
    pub fn start_drill(&mut self, focus: aimjuster::core::coach::Focus) {
        let (Some(r), Some(c)) = (&self.result, &self.coach) else {
            self.toast(crate::app::i18n::s("Run a calibration first: the Coach builds drills from it."), WARN);
            return;
        };
        let plan = aimjuster::core::coach::plan_drill(focus, r, &c.distance_ratios);
        let active = self.active.profile;
        self.start_trainer(Kind::Drill, active);
        if let Some(t) = &mut self.trainer {
            t.limit = Some(plan.targets);
            t.tip = Some(format!("Coach drill: {}", plan.title));
            t.drill = Some(plan);
        }
    }

    pub fn acc(&self) -> Color32 {
        accent(self.settings.accent)
    }

    /// Apply the chosen design, background and accent to the whole interface.
    pub fn restyle(&self, ctx: &egui::Context) {
        theme::set_design(ctx, self.settings.design.design, self.settings.design.own_bg, self.acc());
    }

    pub fn games(&self) -> Vec<Game> {
        games::merged(&self.custom_games)
    }

    pub fn game(&self) -> Game {
        let all = self.games();
        all.iter().find(|g| g.id == self.settings.game_id).cloned().unwrap_or_else(|| all[0].clone())
    }

    /// Degrees per raw count from the setup (game yaw x sens, or cm/360).
    pub fn deg_per_count(&self) -> f64 {
        let g = self.game();
        match g.yaw {
            Some(yaw) if self.settings.game_sens > 0.0 => yaw * self.settings.game_sens,
            _ => games::deg_per_count(self.settings.cm360, self.settings.dpi),
        }
    }

    pub fn cm360(&self) -> f64 {
        let d = self.deg_per_count();
        if d > 0.0 {
            360.0 / d / self.settings.dpi * 2.54
        } else {
            0.0
        }
    }

    /// The profile AimJuster recommends from the latest calibration, after the user's options.
    /// The automatic distance correction from the latest calibration, if it's on and it helps.
    pub fn recommended_curve(&self) -> Option<aimjuster::core::curve::SpeedCurve> {
        let r = self.result.as_ref().filter(|r| r.ok)?;
        let cf = r.curve.as_ref()?;
        if self.settings.distance_correction && cf.helps {
            cf.curve
        } else {
            None
        }
    }

    pub fn recommended(&self) -> Option<(Profile, Profile)> {
        let r = self.result.as_ref().filter(|r| r.ok)?;
        // With the distance curve on, the curve sets the typical flick's gain, so the direction
        // profile keeps only the balance between directions.
        let curve_on = self.recommended_curve().is_some();
        let finish = |p: &Profile| {
            let mut q = p.strength(self.settings.strength);
            if !self.settings.include_overall || curve_on {
                q = q.balanced();
                // Balance is about direction only: keep overall exactly at 1 when nothing else changes.
                if q.yx == 1.0 && q.left == 1.0 && q.up == 1.0 && q.rotation == 0.0 {
                    q.sens = 1.0;
                }
            }
            q.clamped(&Limits::default())
        };
        let driver = aimjuster::core::methods::pick(&r.methods, self.settings.method).map(|m| m.recommended()).unwrap_or(r.driver.profile);
        Some((finish(&driver), finish(&r.axes.profile)))
    }

    /// Axis-only version of a profile (for mouse DPI and games): geometric means of the gains.
    pub fn axes_of(p: &Profile) -> Profile {
        let [r, d, l, u] = p.cardinal_gains();
        let sx = (r * l).sqrt();
        let sy = (d * u).sqrt();
        Profile { sens: sx, yx: sy / sx, ..Profile::IDENTITY }
    }

    pub fn active_axes(&self) -> Profile {
        App::axes_of(&self.active.profile)
    }

    pub fn toast(&mut self, text: impl Into<String>, color: Color32) {
        self.toast = Some((text.into(), color, self.time + 4.0));
    }

    /// Save the settings. Normally written at once; while a slider is dragged (a save every
    /// frame) writes are bundled to one per 0.4 s, and the last one is written by
    /// `flush_settings` (every frame, before closing, updating or hiding to the tray).
    pub fn save_settings(&mut self) {
        if self.time - self.last_save < 0.4 && self.tour.is_none() {
            self.save_pending = true;
            return;
        }
        self.write_settings();
    }

    /// Write a waiting save now (no-op when nothing waits).
    pub fn flush_settings(&mut self) {
        if self.save_pending {
            self.write_settings();
        }
    }

    fn write_settings(&mut self) {
        self.save_pending = false;
        self.last_save = self.time;
        // Unchanged settings aren't written again (no disk write, no sync).
        let json = serde_json::to_string(&self.settings).unwrap_or_default();
        if !json.is_empty() && json == self.last_saved_json {
            return;
        }
        match self.settings.save(&self.dir) {
            Ok(()) => self.last_saved_json = json,
            Err(e) => self.toast(e, BAD),
        }
    }

    pub fn set_active(&mut self, p: Preset) {
        self.settings.active_preset = p.name.clone();
        self.edit = p.profile;
        self.edit_name = p.name.clone();
        self.edit_notes = p.notes.clone();
        self.selected_preset = Some(p.name.clone());
        self.active = p;
        self.save_settings();
    }

    pub fn reload_presets(&mut self) {
        self.presets = store::load_presets(&self.dir);
    }

    pub fn all_presets(&self) -> Vec<Preset> {
        let mut v = self.presets.clone();
        v.extend(store::builtin_presets());
        v
    }

    pub fn reload_rawaccel(&mut self) {
        self.ra.file = None;
        self.ra.profiles.clear();
        if self.ra.dir.trim().is_empty() {
            return;
        }
        let path = PathBuf::from(self.ra.dir.trim()).join("settings.json");
        if path.exists() {
            match rawaccel::load(&path) {
                Ok(f) => {
                    self.ra.profiles = rawaccel::profiles(&f);
                    if self.settings.rawaccel_profile >= self.ra.profiles.len() {
                        self.settings.rawaccel_profile = 0;
                    }
                    self.ra.file = Some(f);
                }
                Err(e) => self.ra.msg = Some((e, BAD)),
            }
        }
    }

    /// The driver profile active right now, as far as AimJuster can know: what it last sent to
    /// AimJuster Driver, or the values in Raw Accel's settings while that driver runs.
    pub fn active_driver_profile(&self) -> Option<Profile> {
        use aimjuster::core::ajdriver::Status;
        if self.aj_status == Status::Running {
            return self.settings.ajdrv_last;
        }
        if self.ra.status == DriverStatus::Running {
            let idx = self.settings.rawaccel_profile.min(self.ra.profiles.len().saturating_sub(1));
            return self.ra.profiles.get(idx).map(|p| p.current).filter(|p| *p != Profile::IDENTITY);
        }
        None
    }

    // ------------------------------------------------------------------ trainer control

    pub fn start_trainer(&mut self, kind: Kind, profile: Profile) {
        let dpc = self.deg_per_count();
        if !(dpc > 0.0 && dpc.is_finite()) {
            self.toast(crate::app::i18n::s("Set your DPI and sensitivity (or cm/360) first."), WARN);
            self.page = Page::Settings;
            return;
        }
        let seed = (self.time * 1000.0) as u64 ^ self.session_trials.len() as u64 ^ 0x5EED;
        let (src, sim): (Box<dyn trainer::InputSource>, bool) = match &self.sim_player {
            Some(p) => (Box::new(trainer::SimSource::new(p.clone(), 8.0)), true),
            None => match trainer::LiveSource::start() {
                Ok(s) => (Box::new(s), false),
                Err(e) => {
                    self.toast(format!("Raw mouse input failed: {e}"), BAD);
                    return;
                }
            },
        };
        // The round reads your raw hand and applies the preset itself, so the mouse driver goes
        // neutral while it runs (else Raw Accel's curve would come on top, twice in Practice).
        if !sim {
            self.hold_driver_neutral();
        }
        if kind == Kind::Calibration && self.session_trials.is_empty() && !self.flick_test {
            // Remember what the mouse driver was doing while these flicks are recorded.
            self.aj_status = aimjuster::core::ajdriver::status();
            self.ra.status = rawaccel::driver_status();
            self.session_base = if self.driver_held { None } else { self.active_driver_profile() };
        }
        // The flick test is a short (48-target) round without any profile.
        let mode = if self.flick_test { calibrate::Mode::Quick } else { self.settings.mode };
        let mut t = Trainer::new(kind, mode, profile, src, dpc, self.settings.fov_h, self.settings.target_size, seed);
        t.show_trails = self.settings.show_trails;
        // The curve that belongs to this profile: the recommendation's, or the active preset's.
        t.curve = if self.recommended().map(|r| r.0) == Some(profile) && kind == Kind::Verify {
            self.recommended_curve()
        } else if profile == self.active.profile {
            self.active.curve
        } else {
            None
        };
        // The flick curve is part of how your mouse feels in games: practice and drills use it.
        t.flick = if profile == self.active.profile && kind != Kind::Calibration { self.active.flick } else { None };
        t.snap = if profile == self.active.profile && kind != Kind::Calibration { self.active.angle_snap } else { 0.0 };
        self.trainer = Some(t);
        self.trainer_sim = sim;
    }

    fn trainer_done(&mut self, ctx: &egui::Context) {
        let Some(mut t) = self.trainer.take() else { return };
        t.release(ctx);
        self.release_driver();
        if t.exit == Exit::Cancelled {
            self.flick_test = false;
            self.sens_find = None;
            self.toast("Discarded.", DIM());
            return;
        }
        if self.flick_test {
            // Flick test: measure how the error changes with speed and suggest the curve. It
            // doesn't touch the calibration session.
            self.flick_test = false;
            let metrics: Vec<_> = t.trials.iter().map(|tr| aimjuster::core::analysis::analyze(tr, &AnalysisConfig::default())).collect();
            self.flick_suggestion = Some(aimjuster::core::flick::suggest(&t.trials, &metrics));
            self.page = Page::Flick;
            return;
        }
        if self.sens_find.is_some() {
            let trials = t.trials.clone();
            self.finish_sens_finder(&trials);
            self.page = Page::Calibrate;
            return;
        }
        match t.kind {
            Kind::Calibration => {
                self.session_trials.extend(t.trials);
                self.analyze();
                self.page = Page::Results;
            }
            Kind::Verify => {
                let report = aimjuster::core::verify::compare(&t.trials, &AnalysisConfig::default(), 7);
                self.verify = Some(report);
                self.page = Page::Verify;
            }
            Kind::Drill => {
                if let (Some(plan), Some(coach)) = (t.drill.clone(), self.coach.clone()) {
                    let metrics: Vec<_> = t.trials.iter().map(|tr| aimjuster::core::analysis::analyze(tr, &AnalysisConfig::default())).collect();
                    self.drill_report = Some(aimjuster::core::coach::compare_drill(&plan, &coach, &t.trials, &metrics));
                }
                self.feed_auto_tune(&t.trials);
                self.page = Page::Coach;
            }
            Kind::Practice => {
                let n = t.trials.len();
                if n > 0 {
                    self.toast(format!("Practice: {} targets, {:.0}% hits.", n, t.hits as f64 * 100.0 / n as f64), self.acc());
                }
                self.feed_auto_tune(&t.trials);
            }
        }
    }

    /// Analyse all trials of this session on a worker thread.
    pub fn analyze(&mut self) {
        let trials = self.session_trials.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (res, _) = calibrate::calibrate(&trials, &AnalysisConfig::default(), &FitConfig::default());
            let _ = tx.send(res);
        });
        self.analyzing = Some(rx);
    }

    fn poll_analysis(&mut self) {
        let Some(rx) = &self.analyzing else { return };
        if let Ok(res) = rx.try_recv() {
            self.analyzing = None;
            let session = store::Session {
                app_version: aimjuster::APP_VERSION.into(),
                created: store::now_stamp(),
                dpi: self.settings.dpi,
                game_id: self.settings.game_id.clone(),
                deg_per_count: self.deg_per_count(),
                fov_h: self.settings.fov_h,
                trials: self.session_trials.clone(),
                result: Some(res.clone()),
                measured_on: self.session_base,
            };
            if let Err(e) = store::save_session(&self.dir, &session) {
                self.toast(e, BAD);
            }
            self.refresh_sessions();
            self.result = Some(res);
            self.refresh_coach();
        }
    }

    /// Re-read the sessions folder and build one stats line per session.
    pub fn refresh_sessions(&mut self) {
        self.sessions = store::list_sessions(&self.dir);
        self.session_summaries = self
            .sessions
            .iter()
            .take(30)
            .map(|p| {
                let s = store::load_session(p);
                let line = match s.as_ref().and_then(|s| s.result.as_ref().map(|r| (s, r))) {
                    Some((s, r)) if r.ok => format!(
                        "{}  ·  {} flicks  ·  spread {:.1}%  ·  {:.2} corrections  ·  V {} L {} U {}",
                        s.created,
                        r.n_valid,
                        r.sigma_along * 100.0,
                        r.mean_corrections,
                        pct(r.driver.profile.yx),
                        pct(r.driver.profile.left),
                        pct(r.driver.profile.up)
                    ),
                    Some((s, r)) => format!("{}  ·  {} flicks  ·  not enough data", s.created, r.n_valid),
                    None => p.file_stem().and_then(|n| n.to_str()).unwrap_or("?").to_string(),
                };
                (p.clone(), line)
            })
            .collect();
        self.history = self
            .sessions
            .iter()
            .take(30)
            .filter_map(|p| store::load_session(p))
            .filter_map(|s| {
                let r = s.result?;
                if !r.ok {
                    return None;
                }
                Some((s.created.chars().take(16).collect(), aimjuster::core::coach::Vitals { first_flick_error: r.driver.cv_error_before, consistency: r.sigma_along, corrections: r.mean_corrections, hit_rate: r.hit_rate, reaction_ms: r.mean_reaction * 1000.0 }))
            })
            .collect();
        self.history.reverse();
    }

    pub fn new_session(&mut self) {
        self.session_trials.clear();
        self.result = None;
        self.session_base = None;
    }

    // ------------------------------------------------------------------ layout

    /// Page groups in the sidebar (Home sits above them).
    fn nav_sections() -> [(&'static str, &'static [Page]); 6] {
        [
            ("TRAIN", &[Page::Training, Page::Skills, Page::Calibrate]),
            ("COMPETE", &[Page::Rank, Page::Challenge, Page::League, Page::Friends]),
            ("ANALYZE", &[Page::Stats, Page::Results, Page::Coach, Page::Verify]),
            ("MOUSE", &[Page::Apply, Page::Sensitivity, Page::Flick, Page::Presets]),
            ("INPUT DEVICES", &[Page::Keys, Page::Layout, Page::Controller, Page::Audio, Page::Soundboard]),
            ("SETUP", &[Page::GameMode, Page::Tools, Page::Design, Page::Profile, Page::Settings, Page::Tutorials, Page::Support, Page::About]),
        ]
    }

    pub fn page_icon(page: Page) -> icons::Icon {
        use icons::Icon as I;
        match page {
            Page::Home => I::Home,
            Page::Training => I::Path,
            Page::Skills => I::Target,
            Page::Calibrate => I::Crosshair,
            Page::Rank => I::Shield,
            Page::Challenge => I::Calendar,
            Page::League => I::Trophy,
            Page::Stats => I::Chart,
            Page::Results => I::Star,
            Page::Coach => I::Chat,
            Page::Verify => I::Check,
            Page::Apply => I::Play,
            Page::Sensitivity => I::Sliders,
            Page::Flick => I::Curve,
            Page::Presets => I::Bookmark,
            Page::Keys => I::Keyboard,
            Page::Layout => I::Grid,
            Page::Controller => I::Gamepad,
            Page::Audio => I::Mic,
            Page::Soundboard => I::Bolt,
            Page::GameMode => I::Bolt,
            Page::Tools => I::Wrench,
            Page::Design => I::Brush,
            Page::Settings => I::Gear,
            Page::Profile => I::User,
            Page::Support => I::Help,
            Page::Tutorials => I::Path,
            Page::Friends => I::Users,
            Page::About => I::Info,
        }
    }

    fn page_label(page: Page) -> String {
        i18n::t(Page::NAV.iter().find(|(p, _)| *p == page).map(|(_, l)| *l).unwrap_or("")).into_owned()
    }

    /// Pages in sidebar order (for LB / RB on a controller).
    fn page_order() -> Vec<Page> {
        let mut v = vec![Page::Home];
        for (_, pages) in Self::nav_sections() {
            v.extend(pages.iter().copied().filter(|p| p.available()));
        }
        v
    }

    /// Controller page switching, sidebar, Settings; the pointer ring; a soft tick on page change;
    /// and the polling that lets the window notice the controller while idle.
    fn apply_pad_actions(&mut self, ctx: &egui::Context) {
        let a = std::mem::take(&mut self.pad_actions);
        if a.prev_page || a.next_page {
            let order = Self::page_order();
            let i = order.iter().position(|p| *p == self.page).unwrap_or(0) as i64;
            let n = order.len() as i64;
            self.page = order[(i + if a.next_page { 1 } else { -1 }).rem_euclid(n) as usize];
        }
        if a.toggle_sidebar {
            self.toggle_tucked();
        }
        if a.open_settings {
            self.page = Page::Settings;
        }
        if self.page != self.last_page_sound {
            self.last_page_sound = self.page;
            feedback::play(&self.settings.feedback, feedback::Sfx::Tick);
        }
        let focused = ctx.input(|i| i.focused);
        if focused && self.settings.feedback.controller_nav && self.arena.is_none() && self.trainer.is_none() {
            self.padnav.draw(ctx, self.time, self.acc());
            // Read the controller about 30 times a second while one is connected; look for one
            // every 2 s otherwise (a cheap check; the window stays idle in between).
            ctx.request_repaint_after(std::time::Duration::from_millis(if self.padnav.active() { 33 } else { 2000 }));
        }
    }

    pub fn egui_ctx(&self) -> egui::Context {
        self.ctx.clone()
    }

    /// The Blender frames for a gun (appearance::GUNS index, usize::MAX = sword), decoded once.
    pub fn gun_sprites(&mut self, ctx: &egui::Context, gun: usize) -> Option<std::sync::Arc<gunsprites::GunSprites>> {
        if gun == 0 {
            return None;
        }
        if self.gun_cache.as_ref().map(|g| g.gun) != Some(gun) {
            self.gun_cache = gunsprites::GunSprites::load(ctx, gun);
        }
        self.gun_cache.clone()
    }

    pub fn toggle_tucked(&mut self) {
        self.settings.layout.tucked = !self.settings.layout.tucked;
        self.save_settings();
    }

    fn page_badge(&self, page: Page) -> Option<Color32> {
        let ra_running = self.ra.status == DriverStatus::Running;
        match page {
            Page::Results if self.result.as_ref().map(|r| r.ok).unwrap_or(false) => Some(GOOD),
            Page::Results if self.analyzing.is_some() => Some(WARN),
            Page::Tools if !ra_running && self.tour.is_none() => Some(WARN),
            Page::GameMode if self.live.is_some() => Some(GOOD),
            Page::Challenge if self.daily_open() => Some(self.acc()),
            _ => None,
        }
    }

    /// Today's daily challenge has not been played yet (only known once training was opened).
    fn daily_open(&self) -> bool {
        let day = aimjuster::core::training::day_of(&store::now_stamp());
        self.training.progress.as_ref().map(|p| aimjuster::core::training::dailies_done(&p.history, day).iter().any(|d| !*d)).unwrap_or(false)
    }

    /// The sidebar, wide (icons and names, groups that open and close) or `narrow` (slid shut:
    /// icons only, names on hover).
    fn sidebar(&mut self, ui: &mut egui::Ui, narrow: bool) {
        let acc = self.acc();
        let right = self.settings.layout.side == store::NavSide::Right;
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.add_space(if narrow { ((ui.available_width() - 34.0) / 2.0).max(0.0) } else { 6.0 });
            if let Some(tex) = &self.icon {
                ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(34.0, 34.0)));
            }
            if !narrow {
                ui.vertical(|ui| {
                    ui.add_space(1.0);
                    ui.label(RichText::new(crate::app::i18n::s("AimJuster")).font(strong_font(19.0)).color(TEXT()));
                    ui.label(RichText::new(format!("v{}", aimjuster::APP_VERSION)).size(11.0).color(FAINT()));
                });
            }
        });
        ui.add_space(6.0);
        // Slide the bar shut / open (also Ctrl+B).
        {
            let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 26.0), egui::Sense::click());
            let hov = ui.ctx().animate_bool(egui::Id::new("nav-tuck-hover"), resp.hovered());
            let col = if hov > 0.5 { TEXT() } else { FAINT() };
            let c = if narrow {
                r.center()
            } else if right {
                r.left_center() + egui::vec2(24.0, 0.0)
            } else {
                r.right_center() - egui::vec2(24.0, 0.0)
            };
            if hov > 0.0 {
                ui.painter().rect_filled(egui::Rect::from_center_size(c, egui::vec2(30.0, 24.0)), 6.0, theme::see_through(CARD_HI(), hov));
            }
            icons::draw(ui.painter(), egui::Rect::from_center_size(c, egui::vec2(18.0, 18.0)), icons::Icon::Panel, col);
            let tip = if narrow { "Show the sidebar (Ctrl+B)" } else { "Hide the sidebar (Ctrl+B)" };
            if resp.on_hover_text(tip).clicked() {
                self.toggle_tucked();
            }
        }
        ui.add_space(4.0);
        let mut selected_y = None;
        let has_update = self.update_available().is_some();
        let bottom_reserve = match (narrow, has_update) {
            (true, true) => 60.0,
            (true, false) => 16.0,
            (false, true) => 214.0,
            (false, false) => 152.0,
        };
        egui::ScrollArea::vertical().id_salt("nav-scroll").max_height((ui.available_height() - bottom_reserve).max(120.0)).show(ui, |ui| {
            // No gaps between rows: the sections' own spacing does the grouping.
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut groups: Vec<(&str, Vec<Page>, bool)> = vec![("", vec![Page::Home], true)];
            for (title, pages) in Self::nav_sections() {
                let pages: Vec<Page> = pages.iter().copied().filter(|p| p.available()).collect();
                if !pages.is_empty() {
                    groups.push((title, pages, false));
                }
            }
            let mut toggle: Option<String> = None;
            for (title, pages, always_open) in groups {
                let holds_current = pages.contains(&self.page);
                // Slid shut, every group shows (there is no header to open it from).
                let collapsed = !narrow && !always_open && !holds_current && self.settings.nav_collapsed.iter().any(|t| t == title);
                if !title.is_empty() {
                    if narrow {
                        ui.add_space(5.0);
                        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 6.0), egui::Sense::hover());
                        ui.painter().line_segment([r.left_center() + egui::vec2(16.0, 0.0), r.right_center() - egui::vec2(16.0, 0.0)], egui::Stroke::new(1.0, LINE()));
                    } else {
                        ui.add_space(6.0);
                        let (hrect, hresp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 22.0), egui::Sense::click());
                        let hp = ui.painter_at(hrect);
                        let hov = ui.ctx().animate_bool(egui::Id::new(("nav-group-hover", title)), hresp.hovered());
                        let col = if hov > 0.5 { DIM() } else { FAINT() };
                        hp.text(hrect.left_center() + egui::vec2(20.0, 0.0), egui::Align2::LEFT_CENTER, i18n::t(title), egui::FontId::proportional(10.5), col);
                        // Chevron: points down when open, right when closed (turns smoothly).
                        let open_k = ui.ctx().animate_bool_with_time(egui::Id::new(("nav-group-open", title)), !collapsed, 0.15);
                        let c = hrect.right_center() - egui::vec2(20.0, 0.0);
                        let ang = (1.0 - open_k) * -std::f32::consts::FRAC_PI_2;
                        let rot = |x: f32, y: f32| c + egui::vec2(x * ang.cos() - y * ang.sin(), x * ang.sin() + y * ang.cos());
                        hp.add(egui::Shape::line(vec![rot(-4.0, -2.0), rot(0.0, 2.0), rot(4.0, -2.0)], egui::Stroke::new(1.5, col)));
                        if hresp.on_hover_text(if collapsed { "Open this group" } else { "Close this group" }).clicked() && !holds_current {
                            toggle = Some(title.to_string());
                        }
                    }
                }
                if collapsed {
                    continue;
                }
                for page in pages {
                    let selected = self.page == page;
                    let h = if narrow { 36.0 } else { 30.0 };
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::click());
                    let p = ui.painter_at(rect);
                    let hover = ui.ctx().animate_bool(egui::Id::new(("nav-hover", Self::page_label(page))), resp.hovered());
                    let pill = if narrow { egui::Rect::from_center_size(rect.center(), egui::vec2(40.0, 32.0)) } else { rect.shrink2(egui::vec2(4.0, 1.5)) };
                    if selected {
                        p.rect_filled(pill, 8.0, CARD_HI());
                        selected_y = Some((rect.left(), rect.top() + (h - 30.0) / 2.0));
                    } else if hover > 0.0 {
                        p.rect_filled(pill, 8.0, theme::see_through(theme::CARD_HI(), 0.8 * hover));
                    }
                    let col = if selected { TEXT() } else { DIM() };
                    let icol = if selected { acc } else { col };
                    if narrow {
                        icons::draw(&p, egui::Rect::from_center_size(rect.center(), egui::vec2(19.0, 19.0)), Self::page_icon(page), icol);
                    } else {
                        // Hovered entries slide a little to the right.
                        let ic = rect.left_center() + egui::vec2(27.0 + 3.0 * hover, 0.0);
                        icons::draw(&p, egui::Rect::from_center_size(ic, egui::vec2(16.0, 16.0)), Self::page_icon(page), icol);
                        p.text(rect.left_center() + egui::vec2(44.0 + 3.0 * hover, 0.0), egui::Align2::LEFT_CENTER, Self::page_label(page), egui::FontId::proportional(14.5), col);
                    }
                    if let Some(c) = self.page_badge(page) {
                        let at = if narrow { rect.center() + egui::vec2(13.0, -10.0) } else { rect.right_center() - egui::vec2(18.0, 0.0) };
                        p.circle_filled(at, 3.5, c);
                    }
                    tutorial::mark(ui.ctx(), page, rect);
                    let resp = if narrow { resp.on_hover_text(Self::page_label(page)) } else { resp };
                    if resp.clicked() {
                        self.page = page;
                    }
                }
            }
            // Only for admin accounts (the server decides): open the owner's AimJuster Admin.
            if self.account.admin {
                ui.add_space(6.0);
                let h = if narrow { 36.0 } else { 30.0 };
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::click());
                let p = ui.painter_at(rect);
                let hover = ui.ctx().animate_bool(egui::Id::new("nav-hover-admin"), resp.hovered());
                let pill = if narrow { egui::Rect::from_center_size(rect.center(), egui::vec2(40.0, 32.0)) } else { rect.shrink2(egui::vec2(4.0, 1.5)) };
                if hover > 0.0 {
                    p.rect_filled(pill, 8.0, theme::see_through(theme::CARD_HI(), 0.8 * hover));
                }
                let gold = egui::Color32::from_rgb(255, 179, 71);
                if narrow {
                    icons::draw(&p, egui::Rect::from_center_size(rect.center(), egui::vec2(19.0, 19.0)), icons::Icon::User, gold);
                } else {
                    let ic = rect.left_center() + egui::vec2(27.0 + 3.0 * hover, 0.0);
                    icons::draw(&p, egui::Rect::from_center_size(ic, egui::vec2(16.0, 16.0)), icons::Icon::User, gold);
                    p.text(rect.left_center() + egui::vec2(44.0 + 3.0 * hover, 0.0), egui::Align2::LEFT_CENTER, "Admin", egui::FontId::proportional(14.5), gold);
                }
                let resp = resp.on_hover_text("Open AimJuster Admin (only you see this)");
                if resp.clicked() {
                    match online::admin_app() {
                        Some(exe) => {
                            if let Err(e) = std::process::Command::new(&exe).current_dir(exe.parent().unwrap_or(std::path::Path::new("."))).spawn() {
                                self.toast(format!("AimJuster Admin didn't start: {e}"), WARN);
                            }
                        }
                        None => self.toast("AimJuster Admin isn't installed on this PC.".to_string(), WARN),
                    }
                }
            }
            if let Some(t) = toggle {
                if let Some(i) = self.settings.nav_collapsed.iter().position(|x| *x == t) {
                    self.settings.nav_collapsed.remove(i);
                } else {
                    self.settings.nav_collapsed.push(t);
                }
                self.save_settings();
            }
        });
        // The accent bar glides to the selected page.
        if let Some((x, y)) = selected_y {
            let gy = ui.ctx().animate_value_with_time(egui::Id::new("nav-bar-y"), y, if self.tour.is_some() { 0.0 } else { 0.18 });
            let bx = if right { ui.max_rect().right() - 7.0 } else { x + 4.0 };
            ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(bx, gy + 6.0), egui::vec2(3.0, 18.0)), 2.0, acc);
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.add_space(14.0);
            if narrow {
                if let Some(rel) = self.update_available() {
                    ui.horizontal(|ui| {
                        ui.add_space(((ui.available_width() - 36.0) / 2.0).max(0.0));
                        let b = egui::Button::new(RichText::new("⬆").font(strong_font(15.0)).color(cl(10, 14, 20, on_color(acc)))).fill(acc).rounding(9.0);
                        if ui.add_sized([36.0, 34.0], b).on_hover_text(format!("Update to v{}", rel.version)).clicked() {
                            self.update_window = true;
                        }
                    });
                }
                return;
            }
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                let note = if self.settings.run_in_background && tray::running() { "Closing keeps it in the tray." } else { "Nothing runs after you close this." };
                ui.label(RichText::new(note).size(11.0).color(FAINT()));
            });
            ui.add_space(4.0);
            egui::Frame::none().fill(CARD()).rounding(10.0).inner_margin(egui::Margin::same(10.0)).outer_margin(egui::Margin::symmetric(8.0, 0.0)).show(ui, |ui| {
                // Top to bottom inside the card (the area around it stacks upwards).
                ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(crate::app::i18n::s("Active profile")).size(11.0).color(FAINT()));
                    ui.label(RichText::new(&self.active.name).size(13.5).color(TEXT()));
                    let p = self.active.profile;
                    ui.label(RichText::new(format!("V {}  L {}  U {}", pct(p.yx), pct(p.left), pct(p.up))).size(11.5).color(acc));
                });
            });
            ui.add_space(8.0);
            self.update_sidebar_button(ui);
        });
    }

    /// The page list as a bar across the top: one menu per group.
    fn topbar(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        ui.horizontal_centered(|ui| {
            ui.add_space(12.0);
            if let Some(tex) = &self.icon {
                ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(28.0, 28.0)));
            }
            ui.label(RichText::new(crate::app::i18n::s("AimJuster")).font(strong_font(16.0)).color(TEXT()));
            ui.add_space(14.0);
            ui.spacing_mut().item_spacing.x = 4.0;
            let home = self.page == Page::Home;
            if ui.add(egui::Button::new(RichText::new(crate::app::i18n::s("Home")).color(if home { acc } else { DIM() })).frame(home).fill(CARD_HI())).clicked() {
                self.page = Page::Home;
            }
            for (title, pages) in Self::nav_sections() {
                let pages: Vec<Page> = pages.iter().copied().filter(|p| p.available()).collect();
                if pages.is_empty() {
                    continue;
                }
                let here = pages.contains(&self.page);
                let name = title[..1].to_string() + &title[1..].to_lowercase();
                let badge = pages.iter().any(|p| self.page_badge(*p).is_some());
                let col = if here { acc } else { DIM() };
                let menu = ui.menu_button(RichText::new(format!("{name}{}     ", if badge { " •" } else { "" })).color(col), |ui| {
                    ui.set_min_width(200.0);
                    for page in pages {
                        ui.horizontal(|ui| {
                            icons::show(ui, Self::page_icon(page), 16.0, if self.page == page { acc } else { DIM() });
                            if ui.selectable_label(self.page == page, Self::page_label(page)).clicked() {
                                self.page = page;
                                ui.close_menu();
                            }
                        });
                    }
                });
                // A drawn chevron (the font has no arrow character).
                let c = menu.response.rect.right_center() - egui::vec2(14.0, 0.0);
                ui.painter().add(egui::Shape::line(vec![c + egui::vec2(-4.0, -2.0), c + egui::vec2(0.0, 2.0), c + egui::vec2(4.0, -2.0)], egui::Stroke::new(1.5, col)));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(12.0);
                if let Some(rel) = self.update_available() {
                    if ui.add(egui::Button::new(RichText::new(format!("⬆ v{}", rel.version)).color(cl(10, 14, 20, on_color(acc)))).fill(acc).rounding(8.0)).clicked() {
                        self.update_window = true;
                    }
                }
                ui.label(RichText::new(&self.active.name).size(12.5).color(DIM()));
            });
        });
    }
}

impl eframe::App for App {
    /// Transparent, so the input overlay window can be see-through (the main window's panels
    /// paint their own background).
    /// The controller adds its input here, before egui reads the frame's input (not while a
    /// round runs, where the stick and buttons belong to the round, or on the Controller page,
    /// which shows them).
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        // XInput is global: without this, the stick would drive AimJuster behind a game.
        if !raw.focused || !self.settings.feedback.controller_nav || self.arena.is_some() || self.trainer.is_some() || self.page == Page::Controller || self.tour.is_some() || self.hidden {
            return;
        }
        let now = raw.time.unwrap_or(self.time);
        self.pad_actions = self.padnav.feed(raw, now, self.settings.feedback.controller_speed.clamp(0.3, 3.0));
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    /// Closing AimJuster stops game mode and gives the driver back what it had before.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Every change is saved the moment it happens; this writes anything still waiting and
        // one last full save on the way out (also before an update replaces the program).
        self.save_pending = true;
        self.last_saved_json.clear();
        self.flush_settings();
        if let Some(mut t) = self.driver_test.take() {
            t.abort(); // a driver test was running: the player's Raw Accel settings go back now
        }
        if let Some(mut t) = self.curve_test.take() {
            t.abort();
        }
        self.release_driver();
        if let Some(l) = self.live.take() {
            l.stop();
        }
        if let Some(k) = self.keyboard.take() {
            k.stop();
        }
        tray::stop();
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.time = ctx.input(|i| i.time);
        // Linux / macOS fallback mouse reading (only while a capture uses it).
        #[cfg(not(windows))]
        rawinput::feed_window(ctx);
        self.handle_dropped_fonts(ctx);
        theme::font_settled(&self.dir);
        let zoom = self.settings.ui_zoom.clamp(0.8, 1.5);
        if (zoom - self.zoom_applied).abs() > 1e-3 {
            ctx.set_zoom_factor(zoom);
            self.zoom_applied = zoom;
        }
        // Background mode: closing hides to the tray (game mode and learning keep running), the
        // tray's Open brings the window back, its Quit really closes.
        if ctx.input(|i| i.viewport().close_requested()) && self.settings.run_in_background && tray::running() && !tray::quit_requested() && !self.force_quit && self.tour.is_none() && !self.save_check {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            // Hidden with Windows' own call once this frame (and the redraw CancelClose asks
            // for) is done; see tray::hide_main_window.
            self.hide_frames = 2;
            self.told_tray = true;
        }
        if tray::take_open() {
            self.hide_frames = 0;
            self.hidden = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        // Hiding to the tray: the frame that hides draws nothing and asks for no redraw. A hidden
        // window never gets one, so any pending request (a toast, a live graph) would make the UI
        // loop spin a CPU core; with none pending it sleeps until the tray opens the window again.
        if self.save_check {
            self.save_check_frames += 1;
            match self.save_check_frames {
                3 => {
                    self.settings.dpi = 999.0;
                    self.save_settings(); // written at once
                }
                4 => {
                    // Within 0.4 s of the last write: these wait in the bundle until the exit save.
                    self.settings.dpi = 1234.0;
                    self.settings.game_sens = 0.731;
                    self.settings.design.design = aimjuster::core::design::Design::Aurora;
                    self.settings.design.crosshair.color = [1, 2, 3];
                    self.settings.design.crosshair.inner.gap = 7.0;
                    let mut f = self.flick_edit;
                    f.fast = 1.77;
                    self.flick_edit = f;
                    self.keep_flick_drafts();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                _ => {}
            }
            ctx.request_repaint();
        }
        // A waiting settings save goes to disk as soon as the bundling window has passed.
        if self.save_pending {
            if self.time - self.last_save >= 0.4 || self.hide_frames > 0 {
                self.flush_settings();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(420));
            }
        }
        if ctx.input(|i| !i.events.is_empty() || i.pointer.is_moving()) {
            self.last_input = self.time;
        }
        if self.hide_frames > 0 {
            self.hide_frames -= 1;
            if self.hide_frames == 0 {
                tray::hide_main_window();
                self.hidden = true;
                self.flick_probe = None;
                return;
            }
            ctx.request_repaint();
        }
        // Live input (key layout page, overlay) and the overlay window, also while in the tray.
        self.live_events = self.pump_live_input();
        self.show_overlay(ctx);
        self.show_stats_overlay(ctx);
        if self.hidden {
            return;
        }
        self.whats_new_window(ctx);
        self.poll_update_check(ctx);
        self.update_window(ctx);
        self.apply_pad_actions(ctx);
        // The screenshot tour runs first, so a full-window screen (setup) can't starve it.
        if let Some(mut tour) = self.tour.take() {
            tour.step(self, ctx);
            if !tour.done {
                self.tour = Some(tour);
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if self.banner_full {
            // Tour only: the release banner alone, for the post / release picture.
            let acc = self.acc();
            let sec = changelog_ui::latest_section();
            let icon = self.icon.clone();
            egui::CentralPanel::default().frame(egui::Frame::none().fill(theme::BG())).show(ctx, |ui| {
                let h = ui.available_height();
                ui.add_space(((h - 320.0) / 2.0).max(0.0));
                changelog_ui::banner(ui, 320.0, &changelog_ui::section_version(sec), changelog_ui::count_changes(sec), acc, icon.as_ref());
            });
            ctx.request_repaint();
            return;
        }
        if setup::show(self, ctx) {
            return;
        }
        // Accounts: stay signed in; the welcome screen (sign in / create / guest) on first start.
        self.account_tick(ctx);
        // The clean microphone starts with the app if it was on.
        #[cfg(windows)]
        self.audio_autostart();
        self.friends_tick(ctx);
        self.prematch_tick(ctx);
        self.league_tick();
        theme::set_tilt(self.settings.layout.tilt && !self.settings.calm() && self.tour.is_none());
        #[cfg(windows)]
        self.soundboard_tick();
        // The video tour plays over everything (welcome screen and quick setup included).
        if self.video_tour_screen(ctx) {
            return;
        }
        if self.account_screen(ctx) {
            return;
        }
        // The quick setup once, right after the welcome screen.
        if self.settings.account_mode != store::AccountMode::Unset && !self.settings.quick_setup_done && self.setup_step.is_none() && self.tour.is_none() && !self.save_check && self.setup.is_none() {
            self.setup_step = Some(0);
        }
        if self.quick_setup(ctx) {
            return;
        }
        // The results screen right after a round.
        if self.arena.is_none() && self.aim_dna_screen(ctx) {
            return;
        }
        if self.arena.is_none() && self.results_screen(ctx) {
            return;
        }
        // The setup screen's "Also install Raw Accel": start it once, on Extra tools.
        if cfg!(windows) && self.settings.rawaccel_after_setup && self.tour.is_none() && self.setup.is_none() {
            self.settings.rawaccel_after_setup = false;
            self.save_settings();
            self.page = Page::Tools;
            self.start_rawaccel_install();
        }
        // The tutorial once per run, after setup and the welcome screen.
        if !self.tutorial_offered && self.setup.is_none() && self.settings.account_mode != store::AccountMode::Unset && self.settings.quick_setup_done {
            self.tutorial_offered = true;
            if !self.settings.tutorial_done && self.tutorial.is_none() && self.tour.is_none() && self.settings.setup_done {
                self.tutorial = Some(0);
            }
        }
        self.poll_analysis();
        self.poll_tune();
        if let Some(rx) = &self.checks_rx {
            if let Ok(res) = rx.try_recv() {
                self.check_results = res;
                self.checks_at = store::now_stamp();
                self.checks_rx = None;
                self.win_checks = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        }
        if self.tuning.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        // Flick curve page: read the mouse live (raw input) so the graph shows your speed. The probe
        // exists only while the page is open; nothing is read anywhere else.
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if (self.page == Page::Flick || self.page == Page::Keys) && self.trainer.is_none() && focused {
            use trainer::InputSource;
            if self.flick_probe.is_none() && self.tour.is_none() {
                self.flick_probe = trainer::LiveSource::start().ok();
            }
            if let Some(p) = &mut self.flick_probe {
                for e in p.drain() {
                    let dt = ((e.t - self.flick_last_t) * 1000.0).max(0.0);
                    self.flick_last_t = e.t;
                    if e.dx != 0 || e.dy != 0 {
                        let v = aimjuster::core::curve::report_speed(e.dx as f64, e.dy as f64, if dt > 0.0 { dt } else { 1.0 });
                        self.flick_speed = v;
                        if dt > 0.0 && dt < 50.0 {
                            self.poll_dts.push_back(dt);
                            if self.poll_dts.len() > 600 {
                                self.poll_dts.pop_front();
                            }
                        }
                        self.flick_peak = self.flick_peak.max(v);
                    }
                }
            }
            // Ease the dot back down when the mouse rests, and the peak marker slowly.
            self.flick_speed *= 0.86;
            self.flick_peak *= 0.995;
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        } else if self.flick_probe.is_some() {
            self.flick_probe = None;
        }
        // In-game learning saved a better preset: show it (and use it if it's the active one).
        if let Some(l) = &self.live {
            let v = l.snapshot().presets_version;
            if v != self.live_presets_seen {
                self.live_presets_seen = v;
                self.reload_presets();
                if let Some(p) = self.presets.iter().find(|p| p.name == self.active.name).cloned() {
                    self.active = p;
                }
            }
        }
        if self.live.is_some() && self.page == Page::GameMode {
            // Keep the status line fresh (the worker itself never waits on the window).
            ctx.request_repaint_after(std::time::Duration::from_millis(400));
        }
        if self.analyzing.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        // Your crosshair for the trainer and the 3D test (only when they run).
        if self.arena.is_some() || self.trainer.is_some() {
            // Drawn into pixels only when it changes, not on every frame of the trainer.
            let key = (self.settings.design.crosshair.clone(), self.settings.design.crosshair_in_trainer);
            if self.xhair_cache.as_ref() != Some(&key) {
                design_page::share_crosshair(ctx, key.1.then_some(&key.0));
                self.xhair_cache = Some(key);
            }
        } else if self.xhair_cache.is_some() {
            self.xhair_cache = None;
        }
        // A 1v1 takes the whole window.
        if self.duel.is_some() {
            let acc = self.acc();
            let mut done = false;
            let mut events = Vec::new();
            egui::CentralPanel::default().frame(egui::Frame::none().fill(BG())).show(ctx, |ui| {
                if let Some(d) = &mut self.duel {
                    done = d.ui(ui, acc);
                    events = std::mem::take(&mut d.events);
                }
            });
            for e in events {
                self.duel_event(e);
            }
            if done {
                if let Some(mut d) = self.duel.take() {
                    d.release(ctx);
                }
                self.release_driver();
            }
            return;
        }
        // Block-game practice takes the whole window.
        if self.mc.is_some() {
            let acc = self.acc();
            let mut done = false;
            let mut events = Vec::new();
            egui::CentralPanel::default().frame(egui::Frame::none().fill(BG())).show(ctx, |ui| {
                if let Some(m) = &mut self.mc {
                    done = m.ui(ui, acc);
                    events = std::mem::take(&mut m.events);
                }
            });
            for e in events {
                self.bridge_event(e);
            }
            if done {
                if let Some(mut m) = self.mc.take() {
                    m.release(ctx);
                }
                self.release_driver();
            }
            return;
        }
        // Trainer takes the whole window.
        if self.arena.is_some() {
            let acc = self.acc();
            let mut done = false;
            let mut events = Vec::new();
            egui::CentralPanel::default().frame(egui::Frame::none().fill(BG())).show(ctx, |ui| {
                if let Some(a) = &mut self.arena {
                    done = a.ui(ui, acc);
                    events = std::mem::take(&mut a.events);
                }
            });
            let fb = self.settings.feedback.clone();
            for e in events {
                match e {
                    arena3d::ArenaEvent::Hit { combo } => {
                        feedback::play(&fb, feedback::Sfx::Hit { combo });
                        feedback::rumble(&fb, 0.35 + 0.03 * combo.min(10) as f32, 45);
                    }
                    arena3d::ArenaEvent::Miss => feedback::play(&fb, feedback::Sfx::Miss),
                    arena3d::ArenaEvent::Finished => {
                        feedback::play(&fb, feedback::Sfx::Done);
                        feedback::rumble(&fb, 0.7, 140);
                    }
                }
            }
            if done {
                if let Some(mut a) = self.arena.take() {
                    a.release(ctx);
                    match a.scenario.take() {
                        // A training round: scored, saved and shown on the page it came from
                        // (Esc before the end gives no result and no stars).
                        Some(s) => {
                            self.training.run_ghost = a.result.is_some().then(|| std::mem::take(&mut a.run_ghost));
                            self.training_round_finished(s, a.result.clone())
                        }
                        None => {
                            if a.result.is_some() {
                                self.arena_last = a.result.clone();
                            }
                        }
                    }
                }
                self.release_driver();
            }
            return;
        }
        if self.trainer.is_some() {
            let acc = self.acc();
            let sim = self.trainer_sim;
            let mut exit = Exit::Running;
            egui::CentralPanel::default().frame(egui::Frame::none().fill(BG())).show(ctx, |ui| {
                if let Some(t) = &mut self.trainer {
                    exit = t.ui(ui, acc, sim);
                }
            });
            if exit != Exit::Running {
                self.trainer_done(ctx);
            }
            return;
        }
        // The design's background (moving for every design but Classic, unless motion is off or
        // the window is in the background), then the sidebar and the page over it.
        // It moves (20 fps: the drift is slow, so more frames only cost power) while you use the
        // window and rests where it is after 8 s without input, so a window left open costs
        // nothing (it moves on with the next mouse move).
        let idle = self.time - self.last_input > 8.0;
        let animate = self.settings.design.animate_bg && !self.settings.calm() && self.tour.is_none() && (focused || self.measure) && !idle && theme::background_moves();
        if animate {
            self.bg_t = self.time;
        }
        theme::paint_background(ctx, self.acc(), self.bg_t);
        if animate {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        // The page list: left, right or across the top; at the side it slides shut to icons
        // (button at its top, or Ctrl+B) and open again.
        // App shortcuts (rebindable in Settings; Ctrl+B slides the sidebar by default).
        self.handle_shortcuts(ctx);
        let side = self.settings.layout.side;
        let k = ctx.animate_bool_with_time(egui::Id::new("nav-tuck"), self.settings.layout.tucked, if self.settings.calm() || self.tour.is_some() { 0.0 } else { 0.18 });
        let w = 214.0 + (64.0 - 214.0) * k;
        let narrow = w < 140.0;
        let nav_frame = egui::Frame::none().fill(theme::panel_fill()).stroke(egui::Stroke::new(1.0, LINE()));
        match side {
            store::NavSide::Left => {
                egui::SidePanel::left("nav").exact_width(w).resizable(false).frame(nav_frame).show(ctx, |ui| self.sidebar(ui, narrow));
            }
            store::NavSide::Right => {
                egui::SidePanel::right("nav-right").exact_width(w).resizable(false).frame(nav_frame).show(ctx, |ui| self.sidebar(ui, narrow));
            }
            store::NavSide::Top => {
                egui::TopBottomPanel::top("nav-top").exact_height(50.0).resizable(false).frame(nav_frame).show(ctx, |ui| self.topbar(ui));
            }
        }
        egui::CentralPanel::default().frame(egui::Frame::none().inner_margin(egui::Margin { left: 30.0, right: 30.0, top: 26.0, bottom: 20.0 })).show(ctx, |ui| {
            // Fixed content width (leaving room for the scrollbar) so cards never run past the edge.
            let w = (ui.available_width() - 16.0).clamp(600.0, 1080.0);
            // Each page keeps its own scroll position.
            let mut area = egui::ScrollArea::vertical().id_salt(format!("page-{:?}", self.page)).auto_shrink([false, false]);
            let jump_applied = self.scroll_frac.is_some() || self.scroll_to_bottom;
            if self.scroll_to_bottom {
                area = area.vertical_scroll_offset(self.max_scroll);
            } else if let Some(fr) = self.scroll_frac {
                area = area.vertical_scroll_offset(self.max_scroll * fr);
            }
            // Page transition: a quick fade and 14 px slide-in (0.22 s, ease-out). Repaints only
            // while it runs, so an idle window costs nothing.
            if self.page != self.last_page {
                self.last_page = self.page;
                self.page_since = self.time;
            }
            let k = ((self.time - self.page_since) / 0.22).clamp(0.0, 1.0);
            let e = 1.0 - (1.0 - k).powi(3);
            if k < 1.0 && self.tour.is_none() {
                ui.ctx().request_repaint();
            } else if self.tour.is_some() {
                self.page_since = self.time - 1.0; // the screenshot tour skips the animation
            }
            theme::set_page_clock(ui.ctx(), if self.tour.is_some() || self.settings.calm() { self.time - 10.0 } else { self.page_since }, self.acc());
            let out = area.show(ui, |ui| {
                ui.set_width(w);
                if e < 1.0 && self.tour.is_none() {
                    ui.set_opacity(0.25 + 0.75 * e as f32);
                    ui.add_space(14.0 * (1.0 - e as f32));
                }
                if !self.page.available() {
                    theme::card(ui, "Windows only", |ui| {
                        ui.label(RichText::new(crate::app::i18n::s("This page needs Windows: the Raw Accel mouse driver, keyboard hooks, controller reading or game detection. Calibration, results, the coach, the sensitivity finder, the 3D flick test and the game and DPI numbers work on this system.")).size(13.0).color(DIM()));
                    });
                    self.page = Page::Home;
                } else { match self.page {
                    Page::Home => self.page_home(ui),
                    Page::Training => self.page_training(ui),
                    Page::Skills => self.page_skills(ui),
                    Page::Challenge => self.page_challenge(ui),
                    Page::Rank => self.page_ranked(ui),
                    Page::League => self.page_league(ui),
                    Page::Stats => self.page_stats(ui),
                    Page::Sensitivity => self.page_sensitivity(ui),
                    Page::Calibrate => self.page_calibrate(ui),
                    Page::Results => self.page_results(ui),
                    Page::Coach => self.page_coach(ui),
                    Page::Verify => self.page_verify(ui),
                    Page::Apply => self.page_apply(ui),
                    Page::GameMode => self.page_game_mode(ui),
                    Page::Flick => self.page_flick(ui),
                    Page::Keys => self.page_keys(ui),
                    Page::Layout => self.page_layout(ui),
                    Page::Controller => self.page_controller(ui),
                    Page::Tools => self.page_tools(ui),
                    Page::Presets => self.page_presets(ui),
                    Page::Design => self.page_design(ui),
                    Page::Settings => self.page_settings(ui),
                    Page::Profile => self.page_profile(ui),
                    Page::Audio => {
                        #[cfg(windows)]
                        self.page_audio(ui);
                    }
                    Page::Soundboard => {
                        #[cfg(windows)]
                        self.page_soundboard(ui);
                    }
                    Page::Support => self.page_support(ui),
                    Page::Tutorials => self.page_tutorials(ui),
                    Page::Friends => self.page_friends(ui),
                    Page::About => self.page_about(ui),
                } }
                // Controller readers run only while their page is open.
                if self.page != Page::Controller && self.pad_reader.is_some() && !(self.settings.overlay_on && self.settings.overlay_pad) {
                    self.pad_reader = None;
                    self.pad_measure = None;
                }
                // Leaving the key layout page ends its tests; the live readers stay only for the overlay.
                if self.page != Page::Layout {
                    self.layout_capture = 0;
                    self.cps_test = None;
                }
                // Leaving Settings mid-sweep: cancel it and give the driver back.
                if self.page != Page::Settings && self.sweep.is_some() {
                    self.sweep = None;
                    self.release_driver();
                }
                ui.add_space(30.0);
            });
            self.max_scroll = (out.content_size.y - out.inner_rect.height()).max(0.0);
            // A jump to a place on the page (a button that opens a page part-way down) holds only
            // until the page has settled; after that the mouse wheel scrolls again. (It used to
            // hold forever outside the screenshot tour, which locked scrolling.)
            if self.tour.is_none() && jump_applied && self.time - self.page_since > 0.3 {
                self.scroll_frac = None;
                self.scroll_to_bottom = false;
            }
        });
        tutorial::show(self, ctx);
        self.prematch_bar(ctx);
        // Toast.
        if let Some((text, color, until)) = self.toast.clone() {
            if self.time > until {
                self.toast = None;
            } else {
                egui::Area::new(egui::Id::new("toast")).anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(107.0, -26.0)).show(ctx, |ui| {
                    egui::Frame::none().fill(CARD_HI()).stroke(egui::Stroke::new(1.0, color.linear_multiply(0.7))).rounding(10.0).inner_margin(egui::Margin::symmetric(16.0, 10.0)).show(ui, |ui| {
                        ui.label(RichText::new(text).color(TEXT()));
                    });
                });
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        }
    }
}
