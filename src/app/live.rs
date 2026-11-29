// SPDX-License-Identifier: MIT
//! Game mode: a small worker thread that runs only while AimJuster is open.
//!
//! - Every 250 ms it reads which program's window is in front (its .exe name, like Discord's
//!   "now playing") and puts that program's preset into the mouse driver (Raw Accel or
//!   AimJuster Driver), so the correction works in every game and on the desktop.
//! - Global hotkeys (RegisterHotKey, the same API Discord and OBS use): Ctrl+Alt+F9 turns the
//!   correction off/on, Ctrl+Alt+F10 steps to the next preset in your list.
//!
//! It never reads a game's memory or screen and never sends input. When AimJuster closes, the
//! driver gets back exactly what it had before game mode started.

use aimjuster::core::ajdriver;
use aimjuster::core::rawaccel::{self, RaFile};
use aimjuster::core::store::Preset;
use aimjuster::core::switcher::{self, DriverValues, Rule};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub enum Backend {
    RawAccel { dir: PathBuf, index: usize },
    Driver,
}

#[derive(Debug, Clone)]
pub struct LiveConfig {
    pub rules: Vec<Rule>,
    pub desktop: String,
    pub presets: Vec<Preset>,
    pub backend: Backend,
    pub hotkeys: bool,
    pub cycle: Vec<String>,
    /// Learn from your flicks while a game from the rules is in front (mouse reports and clicks
    /// only), and improve that game's preset when the numbers prove it.
    pub learn: bool,
    /// May learning change overall sensitivity (the same switch as calibration)?
    pub allow_overall: bool,
    /// AimJuster's data folder (presets and learned flicks are saved here).
    pub dir: PathBuf,
}

#[derive(Debug, Clone, Default)]
pub struct LiveStatus {
    pub running: bool,
    pub foreground: String,
    /// Preset now in the driver ("Off" when switched off by the hotkey).
    pub current: String,
    pub off: bool,
    pub switches: u32,
    pub hotkeys_ok: bool,
    pub error: Option<String>,
    pub last: String,
    /// In-game learning: the preset being learned for now (empty when not learning), its flicks
    /// collected so far, flicks seen/kept this run, the last result, and a counter that goes up
    /// each time learning saved a better preset (the window reloads presets when it changes).
    pub learning: String,
    pub learn_pool: usize,
    pub learn_seen: u32,
    pub learn_kept: u32,
    pub learn_msg: String,
    pub presets_version: u32,
}

enum Cmd {
    Config(Box<LiveConfig>),
    /// Put this preset in the driver now (e.g. auto-tune updated it).
    Refresh,
    Stop,
}

pub struct Live {
    tx: Sender<Cmd>,
    pub status: Arc<Mutex<LiveStatus>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Live {
    pub fn start(cfg: LiveConfig) -> Live {
        let (tx, rx) = std::sync::mpsc::channel();
        let status = Arc::new(Mutex::new(LiveStatus { running: true, ..Default::default() }));
        let st = status.clone();
        let handle = std::thread::Builder::new().name("aimjuster-live".into()).spawn(move || run(cfg, rx, st)).ok();
        Live { tx, status, handle }
    }
    pub fn update(&self, cfg: LiveConfig) {
        let _ = self.tx.send(Cmd::Config(Box::new(cfg)));
    }
    pub fn refresh(&self) {
        let _ = self.tx.send(Cmd::Refresh);
    }
    pub fn snapshot(&self) -> LiveStatus {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }
    /// Stop and put the driver back the way it was (waits up to 3 s).
    pub fn stop(mut self) {
        let _ = self.tx.send(Cmd::Stop);
        if let Some(h) = self.handle.take() {
            let t = Instant::now();
            while !h.is_finished() && t.elapsed() < Duration::from_secs(3) {
                std::thread::sleep(Duration::from_millis(20));
            }
            if h.is_finished() {
                let _ = h.join();
            }
        }
    }
}

/// Where the driver values go, plus what to restore at the end.
enum Sink {
    RawAccel { dir: PathBuf, index: usize, file: RaFile, original: serde_json::Value, own_accel: Option<serde_json::Value>, backed_up: bool },
    Driver { original: Option<ajdriver::AjProfile> },
}

impl Sink {
    fn open(b: &Backend) -> Result<Sink, String> {
        match b {
            Backend::RawAccel { dir, index } => {
                let file = rawaccel::load(&dir.join("settings.json"))?;
                if !dir.join("writer.exe").is_file() {
                    return Err(format!("writer.exe not found in {}", dir.display()));
                }
                if file.json["profiles"].get(*index).is_none() {
                    return Err("That Raw Accel profile doesn't exist.".into());
                }
                let own_accel = switcher::accel_section(&file, *index);
                Ok(Sink::RawAccel { dir: dir.clone(), index: *index, original: file.json.clone(), file, own_accel, backed_up: false })
            }
            Backend::Driver => {
                // Reading needs the same rights as writing: fail early with a clear message.
                let original = ajdriver::get_live().map_err(|e| format!("{e} Game mode needs AimJuster started as administrator to talk to AimJuster Driver, or use Raw Accel."))?;
                Ok(Sink::Driver { original: Some(original) })
            }
        }
    }

    fn put(&mut self, v: &DriverValues) -> Result<(), String> {
        match self {
            Sink::RawAccel { dir, index, file, own_accel, backed_up, .. } => {
                let mut f = file.clone();
                switcher::write_rawaccel(&mut f, *index, v, own_accel.as_ref())?;
                if !*backed_up {
                    // One backup of the player's file per game-mode run, not one per switch.
                    rawaccel::save_with_backup(&f, &format!("gamemode-{}", aimjuster::core::store::now_stamp().replace([':', ' '], "-")))?;
                    *backed_up = true;
                } else {
                    let text = serde_json::to_string_pretty(&f.json).map_err(|e| e.to_string())?;
                    std::fs::write(&f.path, text).map_err(|e| format!("Couldn't write {}: {e}", f.path.display()))?;
                }
                activate_quiet(dir)
            }
            Sink::Driver { .. } => ajdriver::set_live(&ajdriver::AjProfile::from_profile_gain(&v.profile, &v.gain())),
        }
    }

    fn restore(&mut self) -> Result<(), String> {
        match self {
            Sink::RawAccel { dir, file, original, backed_up, .. } => {
                if !*backed_up {
                    return Ok(()); // never wrote anything
                }
                let text = serde_json::to_string_pretty(original).map_err(|e| e.to_string())?;
                std::fs::write(&file.path, text).map_err(|e| e.to_string())?;
                activate_quiet(dir)
            }
            Sink::Driver { original } => match original {
                Some(o) => ajdriver::set_live(o),
                None => Ok(()),
            },
        }
    }
}

/// Raw Accel's writer.exe (no console window, never hangs on its error box).
fn activate_quiet(dir: &PathBuf) -> Result<(), String> {
    rawaccel::activate(dir)
}

/// In-game learning (see `core::ingame`): reads mouse reports and clicks only while a game from the
/// rules is in front, rebuilds aim flicks, and improves that game's preset when the fit proves it.
struct Learner {
    cap: Option<crate::app::rawinput::RawCapture>,
    det: aimjuster::core::ingame::FlickDetector,
    target: Option<String>,
    pools: std::collections::HashMap<String, Vec<aimjuster::core::analysis::TrialRecord>>,
    since: std::collections::HashMap<String, usize>,
    driver_ok: bool,
    driver_checked: Option<Instant>,
}

/// Check again after this many new flicks (once the pool has enough).
const LEARN_EVERY: usize = 40;
/// Most recent flicks kept per preset.
const LEARN_KEEP: usize = 400;

fn pool_path(dir: &std::path::Path, preset: &str) -> PathBuf {
    let slug: String = preset.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    dir.join("learned").join(format!("{}.json", slug.trim_matches('-')))
}

impl Learner {
    fn new() -> Learner {
        Learner { cap: None, det: aimjuster::core::ingame::FlickDetector::new(), target: None, pools: Default::default(), since: Default::default(), driver_ok: false, driver_checked: None }
    }

    fn pool(&mut self, dir: &std::path::Path, preset: &str) -> &mut Vec<aimjuster::core::analysis::TrialRecord> {
        if !self.pools.contains_key(preset) {
            let loaded = std::fs::read_to_string(pool_path(dir, preset)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            self.pools.insert(preset.to_string(), loaded);
        }
        self.pools.get_mut(preset).unwrap()
    }

    fn save_pool(&self, dir: &std::path::Path, preset: &str) {
        if let Some(p) = self.pools.get(preset) {
            let path = pool_path(dir, preset);
            let _ = aimjuster::core::store::write_json(&path, p);
        }
    }

    /// One loop step. `learning_for`: the game preset in the driver right now (None = not in a
    /// game). Returns the name of a preset it improved (the caller re-applies it).
    fn step(&mut self, cfg: &mut LiveConfig, learning_for: Option<String>, st: &Arc<Mutex<LiveStatus>>) -> Option<String> {
        let set = |f: &dyn Fn(&mut LiveStatus)| {
            if let Ok(mut s) = st.lock() {
                f(&mut s);
            }
        };
        // The fit is only right when the driver really applies the preset (reports are read after it).
        let recheck = self.driver_checked.map(|t| t.elapsed() > Duration::from_secs(10)).unwrap_or(true);
        if recheck {
            self.driver_ok = match cfg.backend {
                Backend::Driver => true,
                Backend::RawAccel { .. } => rawaccel::driver_status() == rawaccel::DriverStatus::Running,
            };
            self.driver_checked = Some(Instant::now());
        }
        let want = if cfg.learn && self.driver_ok { learning_for } else { None };
        if want != self.target {
            if let Some(old) = &self.target {
                self.save_pool(&cfg.dir, old);
            }
            self.cap = None;
            self.det = aimjuster::core::ingame::FlickDetector::new();
            self.target = want.clone();
            if let Some(p) = &want {
                self.cap = crate::app::rawinput::RawCapture::start().ok();
                let n = self.pool(&cfg.dir, p).len();
                let p = p.clone();
                set(&|s| {
                    s.learning = p.clone();
                    s.learn_pool = n;
                });
            } else {
                let why = if !cfg.learn {
                    String::new()
                } else if !self.driver_ok {
                    "Learning waits: Raw Accel's driver isn't running, so the reports wouldn't include your preset.".to_string()
                } else {
                    String::new()
                };
                set(&|s| {
                    s.learning.clear();
                    if !why.is_empty() {
                        s.learn_msg = why.clone();
                    }
                });
            }
        }
        let (Some(name), Some(cap)) = (self.target.clone(), self.cap.as_ref()) else { return None };
        const LEFT_DOWN: u16 = 0x0001;
        const LEFT_UP: u16 = 0x0002;
        let events: Vec<(f64, i32, i32, bool, bool)> = cap.drain().into_iter().map(|e| (e.t, e.dx, e.dy, e.buttons & LEFT_DOWN != 0, e.buttons & LEFT_UP != 0)).collect();
        self.learn_from(cfg, &name, &events, st)
    }

    /// Everything after reading the mouse: rebuild flicks from (time, dx, dy, left down, left up)
    /// reports, pool them for `name`, and every LEARN_EVERY flicks let auto-tune decide whether
    /// the preset improves (saving it, and the version before it). Returns `name` if it improved.
    fn learn_from(&mut self, cfg: &mut LiveConfig, name: &str, events: &[(f64, i32, i32, bool, bool)], st: &Arc<Mutex<LiveStatus>>) -> Option<String> {
        let set = |f: &dyn Fn(&mut LiveStatus)| {
            if let Ok(mut s) = st.lock() {
                f(&mut s);
            }
        };
        let name = name.to_string();
        let mut new_flicks = Vec::new();
        for &(t, dx, dy, down, up) in events {
            if let Some(f) = self.det.feed(t, dx, dy, down, up) {
                new_flicks.push(f);
            }
        }
        let (seen, kept) = (self.det.seen, self.det.kept);
        if new_flicks.is_empty() {
            set(&|s| {
                s.learn_seen = seen;
                s.learn_kept = kept;
            });
            return None;
        }
        let added = new_flicks.len();
        let dir = cfg.dir.clone();
        let pool = self.pool(&dir, &name);
        pool.extend(new_flicks);
        if pool.len() > LEARN_KEEP {
            let drop = pool.len() - LEARN_KEEP;
            pool.drain(0..drop);
        }
        let n = pool.len();
        let since = self.since.entry(name.clone()).or_insert(0);
        *since += added;
        let check = *since >= LEARN_EVERY && n >= aimjuster::core::tune::MIN_FLICKS;
        set(&|s| {
            s.learn_pool = n;
            s.learn_seen = seen;
            s.learn_kept = kept;
        });
        if n % 20 == 0 {
            self.save_pool(&dir, &name);
        }
        if !check {
            return None;
        }
        *self.since.get_mut(&name).unwrap() = 0;
        let preset = cfg.presets.iter().find(|p| p.name == name)?.clone();
        if preset.source == "built-in" {
            set(&|s| s.learn_msg = format!("\"{name}\" is a built-in preset: give the game your own preset to let learning improve it."));
            return None;
        }
        let pool = self.pools.get(&name).cloned().unwrap_or_default();
        let metrics: Vec<_> = pool.iter().map(|t| aimjuster::core::analysis::analyze(t, &aimjuster::core::analysis::AnalysisConfig::default())).collect();
        let r = aimjuster::core::tune::tune(&pool, &metrics, &preset.profile, &aimjuster::core::fit::FitConfig::default(), cfg.allow_overall);
        if !r.changes {
            let m = format!("Checked {} game flicks for \"{name}\": {}", n, r.message);
            set(&|s| s.learn_msg = m.clone());
            return None;
        }
        let mut better = preset.clone();
        better.profile = r.next;
        better.notes = format!("{} Improved from your games {}.", preset.notes.trim(), aimjuster::core::store::now_stamp()).trim().to_string();
        if let Err(e) = aimjuster::core::store::save_preset(&dir, &better) {
            set(&|s| s.learn_msg = format!("Couldn't save the improved preset: {e}"));
            return None;
        }
        // Keep the previous version once, so the player can always go back.
        let mut before = preset.clone();
        before.name = format!("{} (before learning)", preset.name);
        before.source = "manual".into();
        let _ = aimjuster::core::store::save_preset(&dir, &before);
        if let Some(slot) = cfg.presets.iter_mut().find(|p| p.name == name) {
            *slot = better;
        }
        self.pools.insert(name.clone(), Vec::new());
        self.save_pool(&dir, &name);
        let m = format!("Improved \"{name}\" from {} game flicks: {}", n, r.message);
        set(&|s| {
            s.learn_msg = m.clone();
            s.learn_pool = 0;
            s.presets_version += 1;
        });
        Some(name)
    }
}

fn run(mut cfg: LiveConfig, rx: Receiver<Cmd>, st: Arc<Mutex<LiveStatus>>) {
    let set = |f: &dyn Fn(&mut LiveStatus)| {
        if let Ok(mut s) = st.lock() {
            f(&mut s);
        }
    };
    let mut sink = match Sink::open(&cfg.backend) {
        Ok(s) => Some(s),
        Err(e) => {
            set(&|s| s.error = Some(e.clone()));
            None
        }
    };
    let hotkeys_ok = cfg.hotkeys && win::register_hotkeys();
    set(&|s| s.hotkeys_ok = hotkeys_ok);
    let mut applied: Option<String> = None; // preset name in the driver ("Off" = neutral)
    let mut off = false;
    let mut override_preset: Option<(String, String)> = None; // (preset, foreground it was chosen in)
    let mut last_check = Instant::now() - Duration::from_secs(1);
    let mut force = false;
    let mut learner = Learner::new();
    let mut learning_for: Option<String> = None;
    'outer: loop {
        // Commands from the window.
        while let Ok(c) = rx.try_recv() {
            match c {
                Cmd::Stop => break 'outer,
                Cmd::Refresh => force = true,
                Cmd::Config(c) => {
                    if c.backend != cfg.backend {
                        if let Some(s) = sink.as_mut() {
                            let _ = s.restore();
                        }
                        sink = match Sink::open(&c.backend) {
                            Ok(s) => {
                                set(&|s| s.error = None);
                                Some(s)
                            }
                            Err(e) => {
                                set(&|s| s.error = Some(e.clone()));
                                None
                            }
                        };
                    }
                    cfg = *c;
                    force = true;
                }
            }
        }
        // Hotkeys (and the tray menu's "Correction off / on", which works the same way).
        let mut keys = win::poll_hotkeys();
        if crate::app::tray::take_toggle() {
            keys.push(win::HOTKEY_TOGGLE);
        }
        if take_cycle() {
            keys.push(win::HOTKEY_CYCLE);
        }
        if let Some(name) = take_preset() {
            if cfg.presets.iter().any(|p| p.name == name) {
                override_preset = Some((name.clone(), win::foreground_exe()));
                off = false;
                force = true;
                set(&|s| s.last = format!("Key: {name}"));
            }
        }
        for hk in keys {
            match hk {
                win::HOTKEY_TOGGLE => {
                    off = !off;
                    force = true;
                    set(&|s| s.last = if off { "Ctrl+Alt+F9: correction off".into() } else { "Ctrl+Alt+F9: correction on".into() });
                }
                win::HOTKEY_CYCLE => {
                    let cur = override_preset.as_ref().map(|o| o.0.clone()).or_else(|| applied.clone()).unwrap_or_default();
                    if let Some(next) = switcher::cycle_next(&cfg.cycle, &cur) {
                        let fg = win::foreground_exe();
                        override_preset = Some((next.to_string(), fg));
                        off = false;
                        force = true;
                        let n = next.to_string();
                        set(&|s| s.last = format!("Ctrl+Alt+F10: {n}"));
                    }
                }
                _ => {}
            }
        }
        if force || last_check.elapsed() >= Duration::from_millis(250) {
            last_check = Instant::now();
            let fg = win::foreground_exe();
            // A hotkey-chosen preset holds until a different program comes to the front.
            if let Some((_, at)) = &override_preset {
                if !at.eq_ignore_ascii_case(&fg) && switcher::exe_name(&fg) != "aimjuster.exe" {
                    override_preset = None;
                }
            }
            let want: Option<String> = if off {
                Some("Off".into())
            } else if let Some((p, _)) = &override_preset {
                Some(p.clone())
            } else {
                switcher::decide(&fg, &cfg.rules, &cfg.desktop).map(|s| s.to_string())
            };
            let fg_name = switcher::exe_name(&fg);
            set(&|s| {
                s.foreground = fg_name.clone();
                s.off = off;
            });
            // Learn only while a game's own rule (not the desktop preset, not a hotkey choice, not
            // "off") is what the driver holds.
            learning_for = if off || override_preset.is_some() {
                None
            } else {
                cfg.rules.iter().find(|r| !r.preset.is_empty() && switcher::matches(&fg, &r.exes)).map(|r| r.preset.clone())
            };
            if let (Some(w), Some(sink)) = (want, sink.as_mut()) {
                if force || applied.as_deref() != Some(w.as_str()) {
                    let values = if w == "Off" { Some(switcher::OFF) } else { cfg.presets.iter().find(|p| p.name == w).map(switcher::driver_values) };
                    match values {
                        Some(v) => match sink.put(&v) {
                            Ok(()) => {
                                applied = Some(w.clone());
                                set(&|s| {
                                    s.current = w.clone();
                                    s.switches += 1;
                                    s.error = None;
                                });
                            }
                            Err(e) => {
                                applied = Some(w.clone()); // don't retry every 250 ms
                                set(&|s| s.error = Some(e.clone()));
                            }
                        },
                        None => {
                            let msg = format!("Preset \"{w}\" not found.");
                            applied = Some(w.clone());
                            set(&|s| s.error = Some(msg.clone()));
                        }
                    }
                }
            }
            force = false;
        }
        // Only learn once the driver holds that game's preset.
        let lf = learning_for.clone().filter(|p| applied.as_deref() == Some(p.as_str()));
        if learner.step(&mut cfg, lf, &st).is_some() {
            force = true; // put the improved preset into the driver right away
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    if let Some(t) = learner.target.clone() {
        learner.save_pool(&cfg.dir, &t);
    }
    if hotkeys_ok {
        win::unregister_hotkeys();
    }
    if let Some(mut s) = sink {
        if let Err(e) = s.restore() {
            set(&|st| st.error = Some(format!("Couldn't restore the driver: {e}")));
        }
    }
    set(&|s| s.running = false);
}

/// Full path of the program whose window is in front ("" if unknown).
pub fn foreground_exe() -> String {
    win::foreground_exe()
}

/// Keys bound on the layout page to AimJuster functions (read by the game-mode worker).
static CYCLE_REQ: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static PRESET_REQ: Mutex<Option<String>> = Mutex::new(None);
pub fn request_cycle() {
    CYCLE_REQ.store(true, std::sync::atomic::Ordering::SeqCst);
}
pub fn request_preset(name: String) {
    if let Ok(mut p) = PRESET_REQ.lock() {
        *p = Some(name);
    }
}
fn take_cycle() -> bool {
    CYCLE_REQ.swap(false, std::sync::atomic::Ordering::SeqCst)
}
fn take_preset() -> Option<String> {
    PRESET_REQ.lock().ok().and_then(|mut p| p.take())
}

/// End-to-end check of game mode against a scratch Raw Accel folder (`--game-mode-check <dir>`):
/// the real worker, the real foreground detection, the real file write and writer call, and the
/// restore on stop. Refuses a folder with a real Raw Accel install in it.
pub fn game_mode_check(dir: &std::path::Path) -> Result<String, String> {
    use aimjuster::core::curve::SpeedCurve;
    use aimjuster::core::profile::Profile;
    if dir.join("rawaccel.exe").exists() {
        return Err("That folder has a real Raw Accel install; use a scratch folder with a stand-in writer.exe.".into());
    }
    if !dir.join("writer.exe").is_file() {
        return Err(format!("Put a stand-in writer.exe in {} (any program that exits 0 with one argument, e.g. a copy of sort.exe).", dir.display()));
    }
    let settings = dir.join("settings.json");
    let original = serde_json::to_string_pretty(&rawaccel::default_settings("1.7.1")).map_err(|e| e.to_string())?;
    std::fs::write(&settings, &original).map_err(|e| e.to_string())?;
    let mk = |name: &str, p: Profile, curve: Option<SpeedCurve>| Preset { name: name.into(), profile: p, notes: String::new(), game_id: String::new(), created: String::new(), source: "manual".into(), measured_on: None, curve, flick: None, angle_snap: 0.0 };
    let a = mk("Check A", Profile { yx: 0.9, ..Profile::IDENTITY }, Some(SpeedCurve { exponent: 0.3, scale: 0.4, floor: 0.75, cap: 1.5 }));
    let b = mk("Check B", Profile { left: 1.05, ..Profile::IDENTITY }, None);
    let fg = win::foreground_exe();
    let fg_name = switcher::exe_name(&fg);
    let rules = vec![Rule { exes: vec![fg_name.clone()], preset: "Check A".into(), label: "check".into() }];
    let cfg = LiveConfig { rules, desktop: "Check B".into(), presets: vec![a, b], backend: Backend::RawAccel { dir: dir.to_path_buf(), index: 0 }, hotkeys: true, cycle: vec!["Check A".into(), "Check B".into()], learn: false, allow_overall: false, dir: dir.to_path_buf() };
    let wait_for = |live: &Live, name: &str| -> Result<LiveStatus, String> {
        let t = Instant::now();
        loop {
            let s = live.snapshot();
            if s.current == name {
                return Ok(s);
            }
            if let Some(e) = &s.error {
                return Err(e.clone());
            }
            if t.elapsed() > Duration::from_secs(5) {
                return Err(format!("timed out waiting for \"{name}\" (in driver: \"{}\", in front: \"{}\")", s.current, s.foreground));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let read = || -> Result<(Profile, String), String> {
        let f = rawaccel::load(&settings)?;
        Ok((rawaccel::profiles(&f)[0].current, rawaccel::accel_mode(&f, 0)))
    };
    let live = Live::start(cfg.clone());
    let mut lines = Vec::new();
    // 1. The program in front matches the rule -> preset A (profile + distance curve).
    let expect_first = if fg_name.is_empty() { "Check B" } else { "Check A" };
    let s = wait_for(&live, expect_first)?;
    lines.push(format!("in front: {} -> \"{}\" in the driver; hotkeys registered: {}", if fg_name.is_empty() { "(unknown)" } else { &fg_name }, s.current, s.hotkeys_ok));
    if expect_first == "Check A" {
        let (p, mode) = read()?;
        if (p.yx - 0.9).abs() > 1e-4 || mode != "power" {
            return Err(format!("Raw Accel file after A: yx {} mode {mode}", p.yx));
        }
        lines.push(format!("settings.json: vertical {:.4}, accel {mode} (distance correction written)", p.yx));
    }
    // 2. No rule matches any more -> desktop preset B, and the player's own accel comes back.
    let mut cfg2 = cfg.clone();
    cfg2.rules.clear();
    live.update(cfg2);
    let _ = wait_for(&live, "Check B")?;
    let (p, mode) = read()?;
    if (p.left - 1.05).abs() > 1e-4 || (p.yx - 1.0).abs() > 1e-4 || mode != "noaccel" {
        return Err(format!("Raw Accel file after B: left {} yx {} mode {mode}", p.left, p.yx));
    }
    lines.push(format!("switched to desktop preset: left {:.4}, vertical {:.4}, accel back to {mode}", p.left, p.yx));
    // 3. The hotkeys, pressed through Windows like a real keyboard (desktop only: never while a
    //    game with anti-cheat is running).
    if let Some(game) = crate::app::trainer::running_protected_game() {
        lines.push(format!("hotkey presses skipped: {game} is running (no input is sent while an anti-cheat game is open)"));
    } else if live.snapshot().hotkeys_ok {
        win::press_hotkey(0x78); // Ctrl+Alt+F9: off
        let _ = wait_for(&live, "Off")?;
        let (p, mode) = read()?;
        if (p.left - 1.0).abs() > 1e-4 || mode != "noaccel" {
            return Err(format!("after Ctrl+Alt+F9 the driver isn't neutral: left {} mode {mode}", p.left));
        }
        lines.push("Ctrl+Alt+F9 pressed: correction off, driver neutral".into());
        win::press_hotkey(0x78); // on again
        let _ = wait_for(&live, "Check B")?;
        lines.push("Ctrl+Alt+F9 pressed again: back to \"Check B\"".into());
        win::press_hotkey(0x79); // Ctrl+Alt+F10: next in the list after B is A
        let _ = wait_for(&live, "Check A")?;
        let (p, _) = read()?;
        if (p.yx - 0.9).abs() > 1e-4 {
            return Err(format!("after Ctrl+Alt+F10 vertical is {}", p.yx));
        }
        lines.push("Ctrl+Alt+F10 pressed: next preset \"Check A\" in the driver".into());
    } else {
        lines.push("hotkey presses skipped: Windows refused the hotkeys (another program has them)".into());
    }
    // 4. Closing AimJuster puts the file back exactly as it was.
    live.stop();
    let after = std::fs::read_to_string(&settings).map_err(|e| e.to_string())?;
    let same = serde_json::from_str::<serde_json::Value>(&after).ok() == serde_json::from_str::<serde_json::Value>(&original).ok();
    if !same {
        return Err("settings.json was not restored on stop".into());
    }
    lines.push("stopped: settings.json restored exactly; one backup made for the whole run".into());
    let backups = rawaccel::backups(dir).len();
    lines.push(format!("backups in folder: {backups}"));
    Ok(lines.join("\n"))
}

/// End-to-end check of in-game learning without a game (`--learn-check <dir>`): a simulated player
/// with a hidden directional bias "plays" (rest, flick, settle, click), and its raw reports go
/// through the same code the live loop uses: flick detection, the per-game pool, auto-tune, saving
/// the improved preset and the "(before learning)" copy, then the improved values into a scratch
/// Raw Accel folder and back out on stop. No input is sent and no game is needed. What it can't
/// show: that a real game, a real hand and a running driver behave like the simulation.
pub fn learn_check(dir: &std::path::Path) -> Result<String, String> {
    use aimjuster::core::profile::{Profile, V2};
    use aimjuster::core::rng::Rng;
    use aimjuster::core::sim::{self, SimPlayer};
    if dir.join("rawaccel.exe").exists() {
        return Err("That folder has a real Raw Accel install; use a scratch folder with a stand-in writer.exe.".into());
    }
    if !dir.join("writer.exe").is_file() {
        return Err(format!("Put a stand-in writer.exe in {} (any program that exits 0 with one argument, e.g. a copy of sort.exe).", dir.display()));
    }
    let settings = dir.join("settings.json");
    let original = serde_json::to_string_pretty(&rawaccel::default_settings("1.7.1")).map_err(|e| e.to_string())?;
    std::fs::write(&settings, &original).map_err(|e| e.to_string())?;
    const NAME: &str = "Learn check";
    let start = Preset { name: NAME.into(), profile: Profile::IDENTITY, notes: String::new(), game_id: String::new(), created: String::new(), source: "manual".into(), measured_on: None, curve: None, flick: None, angle_snap: 0.0 };
    aimjuster::core::store::save_preset(dir, &start)?;
    let mut cfg = LiveConfig { rules: vec![], desktop: NAME.into(), presets: vec![start.clone()], backend: Backend::RawAccel { dir: dir.to_path_buf(), index: 0 }, hotkeys: false, cycle: vec![], learn: true, allow_overall: false, dir: dir.to_path_buf() };
    let st = Arc::new(Mutex::new(LiveStatus::default()));
    let mut learner = Learner::new();
    // The hidden bias: vertical 10% too fast, leftward 7% too slow.
    let truth = Profile { yx: 0.90, left: 1.07, ..Profile::IDENTITY };
    let mut player = SimPlayer::new(truth, 40);
    player.noise_along = 0.08;
    player.misfire_rate = 0.02;
    let mut rng = Rng::new(100);
    let mut t = 5.0;
    let mut improved_after = None;
    let mut trials = 0;
    while trials < 400 && improved_after.is_none() {
        let target = V2::from_angle_deg(rng.range(0.0, 360.0)).scale(rng.range(250.0, 1000.0));
        let tr = sim::run_trial(&player, &mut rng, trials, target, 25.0, &Profile::IDENTITY, 600.0);
        let events = aimjuster::core::ingame::report_stream(&tr, t);
        trials += 1;
        if learner.learn_from(&mut cfg, NAME, &events, &st).is_some() {
            improved_after = Some(trials);
        }
        t += 2.0 + rng.range(0.0, 2.0);
    }
    let s = st.lock().map(|s| s.clone()).unwrap_or_default();
    let mut lines = vec![format!("{trials} simulated game flicks played; detector kept {} of {} movements it saw", learner.det.kept, learner.det.seen)];
    let Some(n) = improved_after else { return Err(format!("learning never improved the preset ({})", s.learn_msg)) };
    lines.push(format!("auto-tune changed the preset after {n} flicks: {}", s.learn_msg));
    // The saved preset is close to the hidden bias (balanced: overall sensitivity left alone).
    let saved = aimjuster::core::store::load_presets(dir);
    let better = saved.iter().find(|p| p.name == NAME).ok_or("the improved preset was not saved")?.clone();
    let (b, got) = (truth.balanced(), better.profile.balanced());
    let err = (got.yx / b.yx - 1.0).abs().max((got.left / b.left - 1.0).abs());
    if err > 0.035 {
        return Err(format!("learned vertical {:.3} left {:.3}, hidden bias vertical {:.3} left {:.3} ({:.1}% off)", got.yx, got.left, b.yx, b.left, err * 100.0));
    }
    lines.push(format!("saved preset: vertical {:.3}, left {:.3}; hidden bias: vertical {:.3}, left {:.3} ({:.1}% off at most)", got.yx, got.left, b.yx, b.left, err * 100.0));
    let before = saved.iter().find(|p| p.name == format!("{NAME} (before learning)")).ok_or("the \"before learning\" copy was not saved")?;
    if before.profile != Profile::IDENTITY {
        return Err("the \"before learning\" copy doesn't hold the old values".into());
    }
    lines.push("\"Learn check (before learning)\" saved with the old values, so the change can be undone".into());
    if !pool_path(dir, NAME).is_file() {
        return Err("the flick pool was not written".into());
    }
    lines.push("flick pool saved (and emptied after the change, so the next check uses new flicks only)".into());
    // The improved values reach the driver the way game mode puts them there, and come back out.
    let dv = switcher::driver_values(&better);
    let mut sink = Sink::open(&cfg.backend)?;
    sink.put(&dv)?;
    let f = rawaccel::load(&settings)?;
    let in_file = rawaccel::profiles(&f)[0].current;
    if (in_file.yx - dv.profile.yx).abs() > 1e-4 || (in_file.left - dv.profile.left).abs() > 1e-4 {
        return Err(format!("settings.json holds vertical {} left {}, expected {} {}", in_file.yx, in_file.left, dv.profile.yx, dv.profile.left));
    }
    lines.push(format!("improved values written to settings.json (vertical {:.4}, left {:.4}) and activated with writer.exe", in_file.yx, in_file.left));
    sink.restore()?;
    let after = std::fs::read_to_string(&settings).map_err(|e| e.to_string())?;
    if serde_json::from_str::<serde_json::Value>(&after).ok() != serde_json::from_str::<serde_json::Value>(&original).ok() {
        return Err("settings.json was not restored".into());
    }
    lines.push("stopped: settings.json restored exactly".into());
    Ok(lines.join("\n"))
}

#[cfg(windows)]
mod win {
    #![allow(non_snake_case, clippy::upper_case_acronyms)]
    pub const HOTKEY_TOGGLE: i32 = 0xA301;
    pub const HOTKEY_CYCLE: i32 = 0xA302;
    const MOD_ALT: u32 = 0x0001;
    const MOD_CONTROL: u32 = 0x0002;
    const MOD_NOREPEAT: u32 = 0x4000;
    const VK_F9: u32 = 0x78;
    const VK_F10: u32 = 0x79;
    const WM_HOTKEY: u32 = 0x0312;
    const PM_REMOVE: u32 = 0x0001;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

    #[repr(C)]
    struct MSG {
        hwnd: isize,
        message: u32,
        wParam: usize,
        lParam: isize,
        time: u32,
        pt: [i32; 2],
        private: u32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> isize;
        fn GetWindowThreadProcessId(h: isize, pid: *mut u32) -> u32;
        fn RegisterHotKey(h: isize, id: i32, mods: u32, vk: u32) -> i32;
        fn UnregisterHotKey(h: isize, id: i32) -> i32;
        fn PeekMessageW(msg: *mut MSG, h: isize, min: u32, max: u32, remove: u32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn QueryFullProcessImageNameW(h: isize, flags: u32, name: *mut u16, size: *mut u32) -> i32;
        fn CloseHandle(h: isize) -> i32;
    }

    /// Full path of the program whose window is in front ("" if unknown).
    pub fn foreground_exe() -> String {
        // SAFETY: plain Win32 queries; the buffer is ours and its size is passed in.
        unsafe {
            let h = GetForegroundWindow();
            if h == 0 {
                return String::new();
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, &mut pid);
            if pid == 0 {
                return String::new();
            }
            let ph = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if ph == 0 {
                return String::new();
            }
            let mut buf = [0u16; 1024];
            let mut n = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(ph, 0, buf.as_mut_ptr(), &mut n);
            CloseHandle(ph);
            if ok == 0 {
                return String::new();
            }
            String::from_utf16_lossy(&buf[..n as usize])
        }
    }

    /// Hotkeys go to this thread's message queue (no window needed).
    pub fn register_hotkeys() -> bool {
        // SAFETY: registering thread hotkeys with no window.
        unsafe { RegisterHotKey(0, HOTKEY_TOGGLE, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_F9) != 0 && RegisterHotKey(0, HOTKEY_CYCLE, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_F10) != 0 }
    }

    pub fn unregister_hotkeys() {
        // SAFETY: unregistering our own ids.
        unsafe {
            UnregisterHotKey(0, HOTKEY_TOGGLE);
            UnregisterHotKey(0, HOTKEY_CYCLE);
        }
    }

    /// Press Ctrl+Alt+<vk> through Windows (only used by `--game-mode-check`).
    pub fn press_hotkey(vk: u16) {
        #[repr(C)]
        struct KeybdInput {
            vk: u16,
            scan: u16,
            flags: u32,
            time: u32,
            extra: usize,
        }
        #[repr(C)]
        struct Input {
            kind: u32,
            ki: KeybdInput,
            pad: [u8; 8], // INPUT is a union sized by MOUSEINPUT
        }
        #[link(name = "user32")]
        extern "system" {
            fn SendInput(n: u32, inputs: *const core::ffi::c_void, size: i32) -> u32;
        }
        const KEYUP: u32 = 0x0002;
        let k = |vk: u16, up: bool| Input { kind: 1, ki: KeybdInput { vk, scan: 0, flags: if up { KEYUP } else { 0 }, time: 0, extra: 0 }, pad: [0; 8] };
        let seq = [k(0x11, false), k(0x12, false), k(vk, false), k(vk, true), k(0x12, true), k(0x11, true)];
        // SAFETY: valid INPUT array with the struct's real size (40 bytes on x64, like INPUT).
        unsafe { SendInput(seq.len() as u32, seq.as_ptr() as *const core::ffi::c_void, std::mem::size_of::<Input>() as i32) };
    }

    pub fn poll_hotkeys() -> Vec<i32> {
        let mut out = Vec::new();
        let mut msg = MSG { hwnd: 0, message: 0, wParam: 0, lParam: 0, time: 0, pt: [0, 0], private: 0 };
        // SAFETY: MSG is a valid out-buffer; only this thread's hotkey messages are taken.
        while unsafe { PeekMessageW(&mut msg, -1, WM_HOTKEY, WM_HOTKEY, PM_REMOVE) } != 0 {
            out.push(msg.wParam as i32);
        }
        out
    }
}

#[cfg(not(windows))]
mod win {
    pub const HOTKEY_TOGGLE: i32 = 1;
    pub const HOTKEY_CYCLE: i32 = 2;
    pub fn foreground_exe() -> String {
        String::new()
    }
    pub fn register_hotkeys() -> bool {
        false
    }
    pub fn unregister_hotkeys() {}
    pub fn poll_hotkeys() -> Vec<i32> {
        Vec::new()
    }
    pub fn press_hotkey(_vk: u16) {}
}
