// SPDX-License-Identifier: MIT
//! AimJuster — directional mouse-sensitivity calibration.
//!
//!   aimjuster                  open the app
//!   aimjuster --bench          accuracy benchmark with simulated players (--players N --seed S
//!                              --mode quick|standard|precision --noise X --strength X --ci X)
//!   aimjuster --selftest       headless end-to-end run of the trainer + analysis
//!   aimjuster --tour <dir>     drive the window with a simulated player and save screenshots
//!   aimjuster --write-icon <dir>  write aimjuster.ico and icon-256.png

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Linux and macOS builds leave the Windows-only helpers unused.
#![cfg_attr(not(windows), allow(dead_code, unused_imports, unused_mut, unused_variables))]

mod app;

use aimjuster::core::{analysis::AnalysisConfig, bench, calibrate::Mode, fit::FitConfig};
use std::path::PathBuf;

fn arg_value(args: &[String], key: &str) -> Option<String> {
    args.iter().position(|a| a == key).and_then(|i| args.get(i + 1).cloned())
}

/// Console output for the CLI modes (the release exe is a GUI app without a console).
fn attach_console() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn AttachConsole(pid: u32) -> i32;
        }
        // SAFETY: attaches to the parent console if there is one; harmless otherwise.
        unsafe { AttachConsole(u32::MAX) };
    }
}

pub(crate) fn selftest() -> bool {
    use aimjuster::core::profile::Profile;
    use aimjuster::core::sim::SimPlayer;
    let mut ok = true;
    let cases = [
        ("vertical + left", Profile { sens: 0.9, yx: 0.93, left: 1.06, up: 1.0, rotation: 0.0 }),
        ("up + rotation", Profile { sens: 1.05, yx: 1.0, left: 1.0, up: 0.95, rotation: 3.0 }),
        ("balanced player", Profile { sens: 1.0, ..Profile::IDENTITY }),
    ];
    for (i, (name, bias)) in cases.iter().enumerate() {
        let mut p = SimPlayer::new(*bias, 100 + i as u64);
        p.noise_along = 0.08;
        let dpc = aimjuster::core::games::deg_per_count(40.0, 800.0);
        let t0 = std::time::Instant::now();
        let trials = app::trainer::run_headless(p, app::trainer::Kind::Calibration, Mode::Standard, Profile::IDENTITY, dpc, 103.0, 70.5, 9 + i as u64);
        let (res, _) = aimjuster::core::calibrate::calibrate(&trials, &AnalysisConfig::default(), &FitConfig::default());
        let f = res.driver.profile;
        let e = |a: f64, b: f64| (a / b - 1.0).abs() * 100.0;
        let worst = e(f.yx, bias.yx).max(e(f.left, bias.left)).max(e(f.up, bias.up));
        let rot = (f.rotation - bias.rotation).abs();
        let pass = res.ok && worst < 3.5 && rot < 1.5;
        ok &= pass;
        println!(
            "{} {name}: {} trials, {} valid, worst ratio error {:.2}%, rotation error {:.2}° ({:.1} s)\n     truth  {}\n     fitted {}",
            if pass { "PASS" } else { "FAIL" },
            trials.len(),
            res.n_valid,
            worst,
            rot,
            t0.elapsed().as_secs_f64(),
            bias.summary(),
            f.summary()
        );
        if std::env::var("AIMJUSTER_DEBUG").is_ok() {
            println!("     mask {:?}
     candidates {:?}
     ci_low {:?}
     ci_high {:?}", res.driver.mask, res.driver.candidates, res.driver.ci_low, res.driver.ci_high);
            let full = aimjuster::core::fit::fit_mask(&aimjuster::core::fit::observations(&trials, &trials.iter().map(|t| aimjuster::core::analysis::analyze(t, &AnalysisConfig::default())).collect::<Vec<_>>()), aimjuster::core::profile::ParamMask::FULL, &FitConfig::default());
            println!("     full fit {}  sigma {:.3}/{:.3}", full.profile.summary(), full.sigma_along, full.sigma_perp);
        }
    }
    ok
}

const HELP: &str = "AimJuster - directional aim calibration

Usage:
  aimjuster                                   open the app
  aimjuster --help                            this text
  aimjuster --list-presets                    list saved and built-in presets
  aimjuster --show                            show the active profile
  aimjuster --apply <preset> --rawaccel <dir> [--replace]
                                              write a preset into Raw Accel's settings.json
                                              (backup first) and activate it with writer.exe;
                                              combined with the driver profile active during that
                                              calibration (idempotent) unless --replace
  aimjuster --analyze <session.json>          re-analyse a saved calibration session
  aimjuster --driver-status                   AimJuster Driver service state and live profile
  aimjuster --driver-apply-values <overall> <vertical> <left> <up> <rotation>
            [--curve <exponent> <scale> <floor> <cap>] [--flick <slow> <fast> <low> <high>] [--snap <degrees>]
                                              send a profile (and distance curve) to AimJuster
                                              Driver (administrator)
  aimjuster --driver-off                      set AimJuster Driver to neutral (administrator)
  aimjuster --export-backup <file.json>       save settings, presets, games and all sessions
  aimjuster --import-backup <file.json>       restore a backup (merges presets and sessions)
  aimjuster --selftest                        headless end-to-end check
  aimjuster --live-input-test                 real raw-input capture + trainer (moves the cursor
                                              briefly and back; don't touch the mouse)
  aimjuster --bench [options]                 accuracy benchmark with simulated players
  aimjuster --tour <dir>                      screenshot tour with a simulated player
  aimjuster --save-check <dir>                change settings, close at once, check they were saved
  aimjuster --online-check                    account server check (test login from AJ_TEST_EMAIL / AJ_TEST_PASSWORD)
  aimjuster --audio-check                     audio devices, virtual cable loop test, app mixer (Windows)
  aimjuster --update-check                    ask GitHub for a newer version (AIMJUSTER_UPDATE_FEED=<dir> for a test feed)
  aimjuster --soundboard-check <file>        read a sound or a video's sound track like the soundboard (Windows)
  aimjuster --update-now                      download, check and install a newer version (Windows)
  aimjuster --write-icon <dir> [--all-sizes]  write aimjuster.ico and icon-256.png (and 16-1024)
";

/// Command-line commands. Returns the exit code when a command ran.
fn cli(args: &[String]) -> Option<i32> {
    use aimjuster::core::{rawaccel, store};
    let has = |k: &str| args.iter().any(|a| a == k);
    let dir = store::data_dir();
    if has("--help") || has("-h") || has("/?") {
        attach_console();
        println!("{HELP}");
        return Some(0);
    }
    let all_presets = || {
        let mut v = store::load_presets(&dir);
        v.extend(store::builtin_presets());
        v
    };
    if has("--list-presets") {
        attach_console();
        let active = store::Settings::load(&dir).active_preset;
        for p in all_presets() {
            println!("{} {:<34} {}", if p.name == active { "*" } else { " " }, p.name, p.profile.summary());
        }
        return Some(0);
    }
    if has("--show") {
        attach_console();
        let active = store::Settings::load(&dir).active_preset;
        match all_presets().into_iter().find(|p| p.name == active) {
            Some(p) => println!("{}\n{}\nshare code: {}", p.name, p.profile.summary(), store::share_code(&p)),
            None => println!("Neutral (no profile active)"),
        }
        return Some(0);
    }
    if let Some(name) = arg_value(args, "--apply") {
        attach_console();
        let Some(ra_dir) = arg_value(args, "--rawaccel") else {
            println!("--apply needs --rawaccel <folder with writer.exe>");
            return Some(2);
        };
        let Some(preset) = all_presets().into_iter().find(|p| p.name.eq_ignore_ascii_case(&name)) else {
            println!("No preset named \"{name}\". Try --list-presets.");
            return Some(2);
        };
        let ra_dir = PathBuf::from(ra_dir);
        let path = ra_dir.join("settings.json");
        let mut file = match rawaccel::load(&path) {
            Ok(f) => f,
            Err(e) => {
                println!("{e}");
                return Some(1);
            }
        };
        // The same values and writer as game mode: direction profile (combined with the driver
        // profile active during calibration, unless --replace), straight lines, and the speed
        // curve (flick curve as a look-up table, or the distance correction as power mode).
        let mut p = preset.clone();
        if has("--replace") {
            p.measured_on = None;
        }
        let v = aimjuster::core::switcher::driver_values(&p);
        let planned = v.profile;
        if let Err(e) = aimjuster::core::switcher::write_rawaccel(&mut file, 0, &v, None) {
            println!("{e}");
            return Some(1);
        }
        if v.flick.is_some() {
            println!("Flick curve written as Raw Accel's look-up table.");
        } else if let Some(c) = v.curve {
            println!("Distance correction written as Raw Accel power acceleration (exponent {:.3}).", c.exponent);
        }
        match rawaccel::save_with_backup(&file, &store::now_stamp().replace([':', ' '], "-")) {
            Ok(b) => println!("Saved {} (backup {}).", path.display(), b.display()),
            Err(e) => {
                println!("{e}");
                return Some(1);
            }
        }
        return Some(match rawaccel::activate(&ra_dir) {
            Ok(()) => {
                println!("Activated: {}", planned.summary());
                0
            }
            Err(e) => {
                println!("{e}");
                1
            }
        });
    }
    if let Some(file) = arg_value(args, "--analyze") {
        attach_console();
        let Some(s) = store::load_session(&PathBuf::from(&file)) else {
            println!("Couldn't read the session {file}");
            return Some(2);
        };
        let (r, _) = aimjuster::core::calibrate::calibrate(&s.trials, &AnalysisConfig::default(), &FitConfig::default());
        println!("{}\n{} of {} flicks clean, spread {:.1}%, corrections {:.2}, distance slope {:+.3}", r.message, r.n_valid, r.n_trials, r.sigma_along * 100.0, r.mean_corrections, r.distance_slope);
        println!("held-out first-flick error: none {:.2}%  robust {:.2}%", r.driver.cv_error_before * 100.0, r.driver.cv_error_after * 100.0);
        for m in &r.methods {
            println!("  {:<9} {}  unseen {:.2}%  {}", m.method.short(), m.profile.summary(), m.cv_error * 100.0, if m.helps { "helps" } else { "wouldn't help" });
        }
        println!("recommended (Robust): {}", aimjuster::core::methods::pick(&r.methods, aimjuster::core::methods::Method::Robust).map(|m| m.recommended()).unwrap_or_default().summary());
        for w in &r.warnings {
            println!("note: {w}");
        }
        if r.ok {
            let metrics: Vec<_> = s.trials.iter().map(|t| aimjuster::core::analysis::analyze(t, &AnalysisConfig::default())).collect();
            for (label, inc) in [("distance only", false), ("distance + overall", true)] {
            let cf = aimjuster::core::curve::fit_curve(&s.trials, &metrics, inc);
            println!("[{label}]");
            println!(
                "\nDISTANCE CORRECTION\n  distance slope {:+.3}, speed slope {:.3}\n  curve {:?}\n  held-out distance error {:.2}% -> {:.2}%  (a plain sensitivity change: {:.2}%)  ({})",
                cf.distance_slope,
                cf.speed_slope,
                cf.curve,
                cf.cv_before * 100.0,
                cf.cv_after * 100.0,
                cf.cv_constant * 100.0,
                if cf.helps { "helps" } else { "wouldn't help" }
            );
            }
            let c = aimjuster::core::coach::diagnose(&s.trials, &metrics, &r);
            println!("\nCOACH");
            for f in &c.findings {
                println!("- [{}] {} (severity {:.0}%)\n    {}\n    {}", f.fix.label(), f.title, f.severity * 100.0, f.evidence, f.advice);
            }
            if let Some(d) = &c.drill {
                println!("recommended drill: {} ({} targets)", d.title, d.targets);
            }
        }
        return Some(0);
    }
    if has("--driver-status") {
        attach_console();
        use aimjuster::core::ajdriver;
        println!("service: {:?}", ajdriver::status());
        match ajdriver::get_live() {
            Ok(p) => println!("live profile: {} ({})", p.to_profile().summary(), if p.enabled != 0 { "on" } else { "neutral" }),
            Err(e) => println!("{e}"),
        }
        return Some(0);
    }
    if has("--driver-off") || args.iter().any(|a| a == "--driver-apply-values") {
        // Runs elevated (the app starts it with "Run as administrator"). Writes the boot profile and,
        // if the driver is loaded, switches it live. The result goes to a file the app reads.
        use aimjuster::core::ajdriver::{self, AjProfile};
        let result_file = arg_value(args, "--result-file");
        let report = |msg: String, code: i32| -> Option<i32> {
            attach_console();
            println!("{msg}");
            if let Some(f) = &result_file {
                let _ = std::fs::write(f, format!("{code}\n{msg}"));
            }
            Some(code)
        };
        let prof = if has("--driver-off") {
            AjProfile::identity()
        } else {
            let i = args.iter().position(|a| a == "--driver-apply-values").unwrap();
            let v: Vec<f64> = args.iter().skip(i + 1).take(5).filter_map(|s| s.parse().ok()).collect();
            if v.len() != 5 {
                return report("--driver-apply-values needs 5 numbers: overall vertical left up rotation".into(), 2);
            }
            let p = aimjuster::core::profile::Profile { sens: v[0], yx: v[1], left: v[2], up: v[3], rotation: v[4] }.clamped(&aimjuster::core::profile::Limits::default());
            // Optional distance curve: --curve <exponent> <scale> <floor> <cap>
            let curve = args.iter().position(|a| a == "--curve").and_then(|j| {
                let c: Vec<f64> = args.iter().skip(j + 1).take(4).filter_map(|s| s.parse().ok()).collect();
                (c.len() == 4).then(|| aimjuster::core::curve::SpeedCurve { exponent: c[0], scale: c[1], floor: c[2], cap: c[3] })
            });
            if curve.map(|c| !c.valid()).unwrap_or(false) {
                return report("That distance curve has invalid numbers.".into(), 2);
            }
            // Optional flick curve: --flick <slow> <fast> <low speed> <high speed>
            let flick = args.iter().position(|a| a == "--flick").and_then(|j| {
                let c: Vec<f64> = args.iter().skip(j + 1).take(4).filter_map(|s| s.parse().ok()).collect();
                (c.len() == 4).then(|| aimjuster::core::flick::FlickCurve { slow: c[0], fast: c[1], low: c[2], high: c[3], points: None })
            });
            if flick.map(|f| !f.valid()).unwrap_or(false) {
                return report("That flick curve has invalid numbers.".into(), 2);
            }
            // Optional straight lines: --snap <degrees>
            let snap = arg_value(args, "--snap").and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            AjProfile::from_profile_gain(&p, &aimjuster::core::flick::Gain::new(curve, flick).with_snap(snap))
        };
        if !prof.valid() {
            return report("That profile is outside the driver's safety limits.".into(), 2);
        }
        if let Err(e) = ajdriver::save_boot_profile(&prof) {
            return report(e, 1);
        }
        return match ajdriver::set_live(&prof) {
            Ok(()) => report(format!("AimJuster Driver: {} — active now and at every boot.", if prof.enabled != 0 { prof.to_profile().summary() } else { "neutral".into() }), 0),
            Err(e) => report(format!("Saved for the next boot. Not live yet: {e}"), 0),
        };
    }
    if let Some(file) = arg_value(args, "--export-backup") {
        attach_console();
        return Some(match store::write_json(&PathBuf::from(&file), &store::make_backup(&dir)) {
            Ok(()) => {
                println!("Backup written to {file}");
                0
            }
            Err(e) => {
                println!("{e}");
                1
            }
        });
    }
    if let Some(file) = arg_value(args, "--import-backup") {
        attach_console();
        return Some(match store::load_backup(&PathBuf::from(&file)).and_then(|b| store::restore_backup(&dir, &b, true)) {
            Ok(r) => {
                println!("{r}");
                0
            }
            Err(e) => {
                println!("{e}");
                1
            }
        });
    }
    None
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = cli(&args) {
        std::process::exit(code);
    }
    if let Some(i) = args.iter().position(|a| a == "--write-icon") {
        let dir = PathBuf::from(args.get(i + 1).cloned().unwrap_or_else(|| "assets".into()));
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("aimjuster.ico"), aimjuster::core::icon::ico_bytes());
        aimjuster::core::png::save_rgba(&dir.join("icon-256.png"), 256, 256, &aimjuster::core::icon::render(256));
        // Every size a macOS icon set and a Linux desktop entry use.
        if args.iter().any(|a| a == "--all-sizes") {
            for s in [16usize, 32, 64, 128, 512, 1024] {
                aimjuster::core::png::save_rgba(&dir.join(format!("icon-{s}.png")), s, s, &aimjuster::core::icon::render(s));
            }
        }
        return;
    }
    if args.iter().any(|a| a == "--bench") {
        attach_console();
        let players = arg_value(&args, "--players").and_then(|v| v.parse().ok()).unwrap_or(40);
        let seed = arg_value(&args, "--seed").and_then(|v| v.parse().ok()).unwrap_or(1);
        let mode = match arg_value(&args, "--mode").as_deref() {
            Some("quick") => Mode::Quick,
            Some("precision") => Mode::Precision,
            _ => Mode::Standard,
        };
        let noise = arg_value(&args, "--noise").and_then(|v| v.parse().ok()).unwrap_or(1.0);
        let strength = arg_value(&args, "--strength").and_then(|v| v.parse().ok()).unwrap_or(1.0);
        let mut fcfg = FitConfig::default();
        if let Some(ci) = arg_value(&args, "--ci").and_then(|v| v.parse().ok()) {
            fcfg.gate_level = ci;
        }
        if let Some(tau) = arg_value(&args, "--tau").and_then(|v| v.parse::<f64>().ok()) {
            for k in 1..4 {
                fcfg.prior_tau[k] = tau;
            }
        }
        if let Some(me) = arg_value(&args, "--mineff").and_then(|v| v.parse::<f64>().ok()) {
            for k in 1..4 {
                fcfg.min_effect[k] = me;
            }
        }
        if let Some(v) = arg_value(&args, "--select").and_then(|v| v.parse::<f64>().ok()) {
            fcfg.select_se = v;
            fcfg.cv_stage = true;
        }
        if let Some(c) = arg_value(&args, "--biweight").and_then(|v| v.parse::<f64>().ok()) {
            fcfg.biweight_c = c;
        }
        let unbiased = arg_value(&args, "--unbiased").and_then(|v| v.parse().ok()).unwrap_or(0.2);
        let t = std::time::Instant::now();
        let polling_hz = arg_value(&args, "--hz").and_then(|v| v.parse().ok());
        let balanced = args.iter().any(|a| a == "--balanced");
        let method = match arg_value(&args, "--method").as_deref() {
            Some("auto") => aimjuster::core::methods::Method::Auto,
            Some("medians") => aimjuster::core::methods::Method::Medians,
            Some("harmonic") => aimjuster::core::methods::Method::Harmonic,
            Some("matrix") => aimjuster::core::methods::Method::Matrix,
            _ => aimjuster::core::methods::Method::Robust,
        };
        let r = bench::run(&bench::BenchConfig { players, mode, seed, noise_scale: noise, unbiased_share: unbiased, strength, polling_hz, balanced, method, use_curve: args.iter().any(|a| a == "--curve"), range_effect: arg_value(&args, "--range").and_then(|v| v.parse().ok()) }, &AnalysisConfig::default(), &fcfg);
        println!("{}\n({:.1} s)", r.text(), t.elapsed().as_secs_f64());
        return;
    }
    if args.iter().any(|a| a == "--live-input-test") {
        attach_console();
        let r = app::trainer::live_input_test();
        match &r {
            Ok(m) => println!("LIVE INPUT PASS: {m}"),
            Err(e) => println!("LIVE INPUT FAIL: {e}"),
        }
        std::process::exit(if r.is_ok() { 0 } else { 1 });
    }
    if let Some(dir) = arg_value(&args, "--game-mode-check") {
        attach_console();
        let r = app::live::game_mode_check(std::path::Path::new(&dir));
        match &r {
            Ok(m) => println!("{m}\nGAME MODE PASS"),
            Err(e) => println!("GAME MODE FAIL: {e}"),
        }
        std::process::exit(if r.is_ok() { 0 } else { 1 });
    }
    // Accounts against the real server (the test login comes from AJ_TEST_EMAIL / AJ_TEST_PASSWORD,
    // never the command line).
    if args.iter().any(|a| a == "--online-check") {
        attach_console();
        std::process::exit(app::online::self_check());
    }
    // Audio: devices, the virtual cable (and its loop test), the app mixer. Never records the mic.
    #[cfg(windows)]
    if args.iter().any(|a| a == "--audio-check") {
        attach_console();
        let (ins, outs) = app::audio::devices();
        println!("inputs ({}): {}", ins.len(), ins.join(" | "));
        println!("outputs ({}): {}", outs.len(), outs.join(" | "));
        println!("default output: {}", app::mixer::default_output().unwrap_or_else(|| "?".into()));
        match app::mixer::list() {
            Ok(rows) => println!("apps with sound ({}): {}", rows.len(), rows.iter().map(|r| format!("{} {:.0}%{}", r.name, r.volume * 100.0, if r.muted { " muted" } else { "" })).collect::<Vec<_>>().join(" | ")),
            Err(e) => println!("mixer FAIL: {e}"),
        }
        let pairs = app::audio::cables(&ins, &outs);
        if pairs.is_empty() {
            println!("virtual cable: none installed (the Audio page links VB-CABLE's official download)");
        }
        let mut code = 0;
        for (mic, sink) in pairs {
            match app::audio::verify_route(&sink, &mic) {
                Ok(db) => println!("virtual cable: {sink} -> {mic}: loop test PASS ({db:.0} dB)"),
                Err(e) => {
                    println!("virtual cable: {sink} -> {mic}: loop test FAIL: {e}");
                    code = 1;
                }
            }
        }
        println!("{}", if code == 0 { "AUDIO CHECK PASS" } else { "AUDIO CHECK FAIL" });
        std::process::exit(code);
    }
    // Updates without the window: what the app would see, and the whole update in one go.
    if args.iter().any(|a| a == "--update-check" || a == "--update-now") {
        attach_console();
        let now = args.iter().any(|a| a == "--update-now");
        match app::updates::check() {
            Ok(app::updates::UpdateState::Newer(rel)) => {
                println!("newer: {} ({} changes in the update log)", rel.version, app::changelog_ui::count_changes(&rel.notes));
                let os = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "macos" } else { "linux" };
                println!("download for this system: {}", app::updates::pick_asset(&rel.assets, os).map(|a| a.0.as_str()).unwrap_or("none"));
                if now && cfg!(windows) {
                    match app::updates::download_verified(&rel) {
                        Ok(path) => {
                            println!("downloaded and checksum ok: {}", app::theme::show_path(&path));
                            let target = std::env::current_exe().unwrap_or_default();
                            let started = std::process::Command::new(&path).args(["--apply-update", &std::process::id().to_string()]).arg(&target).spawn().is_ok();
                            println!("handed over to the new version: {started}\nUPDATE STARTED");
                            std::process::exit(if started { 0 } else { 1 });
                        }
                        Err(e) => {
                            println!("UPDATE FAIL: {e}");
                            std::process::exit(1);
                        }
                    }
                }
            }
            Ok(app::updates::UpdateState::UpToDate { version }) => println!("up to date (newest release {version}, this is {})", aimjuster::APP_VERSION),
            Ok(app::updates::UpdateState::NoRelease) => println!("no release published yet"),
            Err(e) => {
                println!("UPDATE CHECK FAIL: {e}");
                std::process::exit(1);
            }
        }
        println!("UPDATE CHECK DONE");
        std::process::exit(0);
    }
    if args.iter().any(|a| a == "--stats-check") {
        attach_console();
        println!("{}\nSTATS CHECK DONE", app::sysstats::stats_check(arg_value(&args, "--ping")));
        std::process::exit(0);
    }
    #[cfg(windows)]
    if let Some(file) = arg_value(&args, "--soundboard-check") {
        attach_console();
        // Read a sound (or a video's sound track) the way the soundboard does.
        let code = match app::soundboard::decode(std::path::Path::new(&file)) {
            Ok(x) => {
                let peak = x.iter().fold(0.0f32, |m, s| m.max(s.abs()));
                println!("decoded {:.2} s at 48 kHz mono, peak {:.2}
SOUNDBOARD PASS", x.len() as f32 / 48_000.0, peak);
                0
            }
            Err(e) => {
                println!("SOUNDBOARD FAIL: {e}");
                1
            }
        };
        std::process::exit(code);
    }
    if args.iter().any(|a| a == "--pad-check") {
        attach_console();
        println!("{}\nPAD CHECK DONE", app::pad::pad_check());
        std::process::exit(0);
    }
    if let Some(dir) = arg_value(&args, "--rawaccel-check") {
        attach_console();
        let r = app::tools::rawaccel_format_check(std::path::Path::new(&dir));
        match &r {
            Ok(m) => println!("{m}\nRAWACCEL PASS"),
            Err(e) => println!("RAWACCEL FAIL: {e}"),
        }
        std::process::exit(if r.is_ok() { 0 } else { 1 });
    }
    if let Some(dir) = arg_value(&args, "--learn-check") {
        attach_console();
        let r = app::live::learn_check(std::path::Path::new(&dir));
        match &r {
            Ok(m) => println!("{m}\nLEARN PASS"),
            Err(e) => println!("LEARN FAIL: {e}"),
        }
        std::process::exit(if r.is_ok() { 0 } else { 1 });
    }
    if args.iter().any(|a| a == "--selftest") {
        attach_console();
        let ok = selftest();
        println!("{}", if ok { "SELFTEST PASS" } else { "SELFTEST FAIL" });
        std::process::exit(if ok { 0 } else { 1 });
    }
    let tour = arg_value(&args, "--tour").map(PathBuf::from);
    // --save-check <dir>: open the window on a test data folder, change settings, close at once,
    // then check the file holds the last values (the exit save).
    let save_check = arg_value(&args, "--save-check").map(PathBuf::from);
    let data_dir = match (&tour, &save_check) {
        (Some(t), _) => t.join("data"),
        (None, Some(d)) => d.clone(),
        (None, None) => aimjuster::core::store::data_dir(),
    };
    let _ = std::fs::create_dir_all(&data_dir);
    if args.iter().any(|a| a == "--check-everything") {
        attach_console();
        let res = app::checks::run_all(false);
        let fails = res.iter().filter(|c| c.status == app::checks::Status::Fail).count();
        for c in &res {
            println!("[{:?}] {}: {}", c.status, c.name, c.detail.lines().next().unwrap_or(""));
        }
        println!("{}", if fails == 0 { "CHECK EVERYTHING PASS".to_string() } else { format!("CHECK EVERYTHING: {fails} FAILED") });
        std::process::exit(if fails == 0 { 0 } else { 1 });
    }
    if args.iter().any(|a| a == "--keyboard-check") {
        attach_console();
        let r = app::keyboard::keyboard_check();
        match &r {
            Ok(m) => println!("{m}\nKEYBOARD PASS"),
            Err(e) => println!("KEYBOARD FAIL: {e}"),
        }
        std::process::exit(if r.is_ok() { 0 } else { 1 });
    }
    if let Some(dir) = arg_value(&args, "--setup-check") {
        attach_console();
        let r = app::setup::setup_check(std::path::Path::new(&dir));
        match &r {
            Ok(m) => println!("{m}\nSETUP PASS"),
            Err(e) => println!("SETUP FAIL: {e}"),
        }
        std::process::exit(if r.is_ok() { 0 } else { 1 });
    }
    if args.iter().any(|a| a == "--uninstall") {
        if app::setup::confirm("Uninstall AimJuster", "Remove AimJuster from this PC?\n\nShortcuts, start-with-Windows and the program folder are removed. Your presets and sessions (in %APPDATA%\\AimJuster) are kept.") {
            match app::setup::uninstall() {
                Ok(()) => app::setup::notify("AimJuster", "AimJuster was removed. Your presets and sessions are still in %APPDATA%\\AimJuster."),
                Err(e) => app::setup::notify("AimJuster", &format!("Uninstall didn't finish: {e}")),
            }
        }
        return;
    }
    // Setup hand-over: the installed copy waits for the setup copy to exit first.
    if let Some(pid) = arg_value(&args, "--wait-pid").and_then(|v| v.parse::<u32>().ok()) {
        app::setup::wait_for_pid(pid, 10);
    }
    // In-app update: this (downloaded, checked) exe replaces the copy that started it, then starts it.
    if let Some(i) = args.iter().position(|a| a == "--apply-update") {
        let pid = args.get(i + 1).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        match args.get(i + 2) {
            Some(target) => {
                if let Err(e) = app::updates::apply_update(pid, std::path::Path::new(target)) {
                    app::setup::notify("Update AimJuster", &format!("The update didn't finish: {e}\n\nYou can start this downloaded copy directly instead."));
                }
            }
            None => app::setup::notify("Update AimJuster", "Missing the program to update."),
        }
        return;
    }
    // One AimJuster at a time: a second start (shortcut, Start menu) brings the running one forward.
    // A newer AimJuster started while the installed (older) copy runs: offer to update it.
    // Test runs (tour, save check, AIMJUSTER_SECOND_COPY=1 for measuring) run beside the
    // installed copy instead of handing over to it.
    let test_run = tour.is_some() || save_check.is_some() || std::env::var("AIMJUSTER_SECOND_COPY").is_ok();
    if !test_run && !app::setup::running_installed() && !app::setup::portable() && app::setup::installed_exe().is_file() && app::tray::instance_running() && app::setup::differs_from_installed() {
        if app::setup::confirm("Update AimJuster", "AimJuster is already running (your installed copy), and this one is a different version.\n\nReplace the installed copy with this one and restart it? Your settings and presets stay as they are.") {
            if !app::tray::quit_running_instance() {
                app::setup::notify("Update AimJuster", "The running AimJuster didn't close. Quit it from the tray icon, then start this one again.");
                return;
            }
            match app::setup::update_installed() {
                Ok(exe) => {
                    let _ = std::process::Command::new(&exe).current_dir(exe.parent().unwrap_or(std::path::Path::new("."))).spawn();
                }
                Err(e) => app::setup::notify("Update AimJuster", &e),
            }
            return;
        }
    }
    // A friend invite link (aimjuster://add/NAME) started us: leave the name for the app (this
    // copy, or the one already running, picks it up within a second and opens Friends).
    if let Some(name) = args.iter().find_map(|a| app::friends::invite_name(a)) {
        let _ = std::fs::write(app::friends::pending_file(&data_dir), name);
    }
    if let Some(l) = args.iter().find_map(|a| app::friends::challenge_link(a)) {
        let _ = std::fs::write(app::friends::pending_challenge(&data_dir), l);
    }
    if !test_run {
        std::thread::spawn(app::friends::register_link_protocol);
    }
    if !test_run && app::tray::activate_existing_instance() {
        return;
    }
    // --background (start with Windows): start hidden in the tray.
    let hidden = args.iter().any(|a| a == "--background") && tour.is_none();
    let icon = egui::IconData { rgba: aimjuster::core::icon::render(64), width: 64, height: 64 };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title(app::tray::WINDOW_TITLE).with_app_id("aimjuster").with_inner_size([1320.0, 860.0]).with_min_inner_size([1080.0, 700.0]).with_icon(std::sync::Arc::new(icon)).with_visible(!hidden),
        vsync: true,
        ..Default::default()
    };
    let check_dir = save_check.clone();
    let _ = eframe::run_native("AimJuster", options, Box::new(move |cc| {
        let mut a = app::App::new(cc, data_dir, tour);
        a.save_check = check_dir.is_some();
        Ok(Box::new(a))
    }));
    if let Some(dir) = save_check {
        attach_console();
        let s = aimjuster::core::store::Settings::load(&dir);
        let checks = [
            ("game sensitivity", s.game_sens == 0.731),
            ("DPI", s.dpi == 1234.0),
            ("crosshair", s.design.crosshair.color == [1, 2, 3] && s.design.crosshair.inner.gap == 7.0),
            ("design", s.design.design == aimjuster::core::design::Design::Aurora),
            ("flick curve draft", s.drafts.flick.map(|f| (f.fast - 1.77).abs() < 1e-9).unwrap_or(false)),
        ];
        let mut ok = true;
        for (name, pass) in checks {
            println!("{} {name}", if pass { "ok  " } else { "FAIL" });
            ok &= pass;
        }
        println!("{}", if ok { "SAVE CHECK PASS" } else { "SAVE CHECK FAIL" });
        std::process::exit(if ok { 0 } else { 1 });
    }
}
