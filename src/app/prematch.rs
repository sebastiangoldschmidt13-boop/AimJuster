// SPDX-License-Identifier: MIT
//! The pre-match button: when a game from your list starts while AimJuster is running (also in the
//! tray), it offers the 3-minute warm-up once, as a Windows notification and a small bar in the
//! window. It only looks at which programs run: it never touches the game, never takes its focus
//! and starts nothing by itself.

use super::theme::*;
use super::App;
use egui::RichText;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// A game has to be gone this many looks (about 2 minutes) before starting it counts again, so a
/// launcher or a crash that restarts it doesn't ask twice.
const GONE_LOOKS: u32 = 30;
const LOOK_EVERY: std::time::Duration = std::time::Duration::from_secs(4);
/// The offer goes away by itself.
const OFFER_SECONDS: f64 = 180.0;

/// Which of your games just started. The first look only notes what already runs.
#[derive(Default)]
pub struct Launches {
    looked: bool,
    /// Looks since each game was last seen running.
    gone: std::collections::HashMap<String, u32>,
}

impl Launches {
    /// `running`: lower-case program names; `games`: (name, its program names).
    pub fn look(&mut self, running: &std::collections::HashSet<String>, games: &[(String, Vec<String>)]) -> Option<String> {
        let mut started = None;
        for (name, exes) in games {
            let here = exes.iter().any(|e| running.contains(&e.to_lowercase()));
            let gone = self.gone.entry(name.clone()).or_insert(GONE_LOOKS);
            if here {
                if self.looked && *gone >= GONE_LOOKS && started.is_none() {
                    started = Some(name.clone());
                }
                *gone = 0;
            } else {
                *gone = gone.saturating_add(1);
            }
        }
        self.looked = true;
        started
    }
}

type Games = Arc<Mutex<Vec<(String, Vec<String>)>>>;

#[derive(Default)]
pub struct Prematch {
    stop: Option<Arc<AtomicBool>>,
    games: Games,
    started: Arc<Mutex<Option<String>>>,
    games_at: f64,
    /// The game that started and when.
    pub offer: Option<(String, f64)>,
}

impl App {
    /// Every frame: run the watcher while the setting is on, and pick up a game start.
    pub fn prematch_tick(&mut self, ctx: &egui::Context) {
        if self.tour.is_some() || self.save_check || !cfg!(windows) {
            return;
        }
        match (self.settings.offer_warmup, self.prematch.stop.is_some()) {
            (true, false) => {
                let stop = Arc::new(AtomicBool::new(false));
                let (s, games, out, ctx) = (stop.clone(), self.prematch.games.clone(), self.prematch.started.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let mut seen = Launches::default();
                    while !s.load(Ordering::SeqCst) {
                        let list = games.lock().map(|g| g.clone()).unwrap_or_default();
                        if !list.is_empty() {
                            if let Some(name) = seen.look(&running_programs(), &list) {
                                super::tray::balloon_warmup(&format!("{name}: {}", super::i18n::t("warm up first?")), &super::i18n::s("Five short rounds, about 3 minutes. Click here to start."));
                                if let Ok(mut o) = out.lock() {
                                    *o = Some(name);
                                }
                                ctx.request_repaint();
                            }
                        }
                        std::thread::sleep(LOOK_EVERY);
                    }
                });
                self.prematch.stop = Some(stop);
            }
            (false, true) => {
                if let Some(s) = self.prematch.stop.take() {
                    s.store(true, Ordering::SeqCst);
                }
                self.prematch.offer = None;
            }
            _ => {}
        }
        // Keep the watcher's list current (games can be added on the Game mode page).
        if self.prematch.games_at == 0.0 || self.time - self.prematch.games_at > 20.0 {
            self.prematch.games_at = self.time.max(0.001);
            let list = self.live_rules().into_iter().filter(|r| !r.exes.is_empty()).map(|r| (r.label, r.exes)).collect();
            if let Ok(mut g) = self.prematch.games.lock() {
                *g = list;
            }
        }
        if let Some(name) = self.prematch.started.lock().ok().and_then(|mut o| o.take()) {
            self.prematch.offer = Some((name, self.time));
        }
        if super::tray::take_warmup() && self.arena.is_none() && self.trainer.is_none() {
            self.prematch.offer = None;
            self.page = super::Page::Training;
            self.start_warmup();
        }
    }

    /// The offer inside the window: one line and two buttons.
    pub fn prematch_bar(&mut self, ctx: &egui::Context) {
        let Some((name, at)) = self.prematch.offer.clone() else { return };
        if self.time - at > OFFER_SECONDS {
            self.prematch.offer = None;
            return;
        }
        let acc = self.acc();
        let mut done = false;
        egui::Area::new(egui::Id::new("prematch")).anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 16.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::none().fill(CARD_HI()).stroke(egui::Stroke::new(1.0, LINE())).rounding(12.0).inner_margin(egui::Margin::symmetric(16.0, 12.0)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{name} {}", super::i18n::t("is starting. Warm up first? About 3 minutes."))).color(TEXT()));
                    ui.add_space(8.0);
                    if primary(ui, "Start the warm-up", acc).clicked() {
                        done = true;
                        self.page = super::Page::Training;
                        self.start_warmup();
                    }
                    if secondary(ui, "Not now").clicked() {
                        done = true;
                    }
                });
            });
        });
        if done {
            self.prematch.offer = None;
        }
    }
}

/// The names of every running program, lower case.
#[cfg(windows)]
pub fn running_programs() -> std::collections::HashSet<String> {
    #[repr(C)]
    struct Entry {
        size: u32,
        usage: u32,
        pid: u32,
        heap: usize,
        module: u32,
        threads: u32,
        parent: u32,
        priority: i32,
        flags: u32,
        exe: [u16; 260],
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> isize;
        fn Process32FirstW(h: isize, e: *mut Entry) -> i32;
        fn Process32NextW(h: isize, e: *mut Entry) -> i32;
        fn CloseHandle(h: isize) -> i32;
    }
    let mut out = std::collections::HashSet::new();
    // SAFETY: a snapshot handle we close again, and an Entry (PROCESSENTRY32W) with its size set.
    unsafe {
        let h = CreateToolhelp32Snapshot(2, 0); // TH32CS_SNAPPROCESS
        if h == -1 {
            return out;
        }
        let mut e: Entry = std::mem::zeroed();
        e.size = std::mem::size_of::<Entry>() as u32;
        let mut more = Process32FirstW(h, &mut e);
        while more != 0 {
            let n = e.exe.iter().position(|c| *c == 0).unwrap_or(e.exe.len());
            out.insert(String::from_utf16_lossy(&e.exe[..n]).to_lowercase());
            more = Process32NextW(h, &mut e);
        }
        CloseHandle(h);
    }
    out
}

#[cfg(not(windows))]
pub fn running_programs() -> std::collections::HashSet<String> {
    Default::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_start_is_offered_once() {
        let games = vec![("CS2".to_string(), vec!["cs2.exe".to_string()]), ("VALORANT".into(), vec!["VALORANT-Win64-Shipping.exe".into()])];
        let set = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<std::collections::HashSet<_>>();
        let mut l = Launches::default();
        assert_eq!(l.look(&set(&["cs2.exe"]), &games), None, "already running when AimJuster started");
        assert_eq!(l.look(&set(&["cs2.exe", "valorant-win64-shipping.exe"]), &games), Some("VALORANT".into()));
        assert_eq!(l.look(&set(&["valorant-win64-shipping.exe"]), &games), None);
        // Crashed and started again within two minutes: no second offer.
        for _ in 0..5 {
            assert_eq!(l.look(&set(&[]), &games), None);
        }
        assert_eq!(l.look(&set(&["valorant-win64-shipping.exe"]), &games), None);
        // Closed for longer: a new session, a new offer.
        for _ in 0..GONE_LOOKS {
            l.look(&set(&[]), &games);
        }
        assert_eq!(l.look(&set(&["valorant-win64-shipping.exe"]), &games), Some("VALORANT".into()));
    }

    #[cfg(windows)]
    #[test]
    fn sees_running_programs() {
        let me = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().to_lowercase();
        assert!(running_programs().contains(&me), "{me}");
    }
}
