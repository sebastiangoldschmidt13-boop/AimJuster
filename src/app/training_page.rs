// SPDX-License-Identifier: MIT
//! Training pages: the training path (chapters of levels with stars), skills training, the daily
//! challenge, aim rank, the weekly league and stats & progress, plus the exercise window. Rounds
//! run in the 3D room (`arena3d`) and are scored by `core::training`. Everything is saved on this
//! PC in training.json.

use super::arena3d::{Arena, ArenaResult};
use super::icons::{self, Icon};
use super::theme::*;
use super::App;
use aimjuster::core::store;
use aimjuster::core::training::{self as tr, Mode, Progress, RoundResult, Scenario};
use egui::{Color32, Pos2, Rect, RichText, Sense, Shape, Stroke, Vec2};

pub struct LastRound {
    pub scenario: Scenario,
    pub score: f64,
    pub stars: u8,
    pub best: bool,
    pub result: RoundResult,
    /// XP, level, ranked, streak, quests and badges this round earned.
    pub reward: Option<aimjuster::core::progression::Reward>,
    /// The targets' seed (a friend's challenge replays exactly these targets).
    pub seed: u64,
    /// The friend's challenge this round answered, if any.
    pub vs: Option<aimjuster::core::challenge::Challenge>,
    /// Rematches with a friend: their name, their wins and yours.
    pub tally: Option<(String, (u32, u32))>,
}

#[derive(Default)]
pub struct TrainingUi {
    pub progress: Option<Progress>,
    /// The ghost path of the round that just ended (kept if it beats best you, and sent along in
    /// a challenge link).
    pub run_ghost: Option<aimjuster::core::ghost::Ghost>,
    /// The warm-up being played: the round you're on and those still to come, and how many in all.
    pub warmup: Option<(Vec<Scenario>, usize)>,
    /// Rounds finished since AimJuster started; when the break signal last showed; and its answer
    /// for the results on screen (worked out once per round).
    pub session_rounds: usize,
    pub break_told: Option<f64>,
    pub break_checked: Option<(f64, Option<u32>)>,
    /// This round's ghost is worth keeping (fixed targets, ghosts on).
    keep_ghost: bool,
    /// A challenge link opened AimJuster: "Challenge from NAME · SCORE to beat", until it's played.
    pub link_from: Option<String>,
    /// The ghost a friend's challenge link brought.
    pub rival_ghost: Option<aimjuster::core::ghost::Ghost>,
    pub last: Option<LastRound>,
    /// The exercise window (None = closed).
    pub detail: Option<Scenario>,
    /// Exercise window: show my last play instead of my best.
    pub show_last: bool,
    /// Path: the open chapter (None = the current one).
    pub open_chapter: Option<usize>,
    /// Skills: category filter (None = all).
    pub skill_filter: Option<usize>,
    /// Stats: exercise filter ("" = all).
    pub stats_filter: String,
    /// The seed of the round being played.
    pub round_seed: u64,
    /// A friend's challenge being played now.
    pub challenge: Option<aimjuster::core::challenge::Challenge>,
    /// The score between you two that its link carried (their wins, yours).
    pub challenge_tally: (u32, u32),
    pub challenge_code: String,
    pub challenge_msg: Option<String>,
}

fn today() -> i64 {
    tr::day_of(&store::now_stamp())
}

/// Colour per exercise category.
pub fn category_color(cat: &str) -> Color32 {
    match cat {
        "FLICKING" => Color32::from_rgb(160, 130, 255),
        "CLICKING" => Color32::from_rgb(110, 210, 120),
        "SWITCHING" => Color32::from_rgb(255, 135, 90),
        "TRACKING" => Color32::from_rgb(64, 214, 200),
        "PRECISION" => Color32::from_rgb(100, 170, 255),
        "WIDE FLICKS" => Color32::from_rgb(235, 195, 80),
        "VERTICAL" => Color32::from_rgb(245, 120, 180),
        "REFLEX" => Color32::from_rgb(240, 100, 100),
        "MINECRAFT" => Color32::from_rgb(120, 190, 80),
        "MICRO-ADJUST" => Color32::from_rgb(130, 200, 255),
        "SWITCH FLOW" => Color32::from_rgb(255, 150, 110),
        "SMOOTHNESS" => Color32::from_rgb(110, 225, 200),
        "MARVEL RIVALS" => Color32::from_rgb(235, 80, 80),
        "CALL OF DUTY" => Color32::from_rgb(150, 190, 110),
        "PUBG" => Color32::from_rgb(240, 190, 90),
        "THE FINALS" => Color32::from_rgb(250, 120, 170),
        "LASER" => Color32::from_rgb(64, 214, 200),
        "TARGET SWITCH" => Color32::from_rgb(255, 160, 60),
        "QUICKSCOPE" => Color32::from_rgb(190, 150, 255),
        "MOVEMENT" => Color32::from_rgb(120, 200, 255),
        "MOVING TARGETS" => Color32::from_rgb(160, 230, 120),
        "VALORANT" => Color32::from_rgb(255, 90, 100),
        "CS2" => Color32::from_rgb(240, 180, 80),
        "OVERWATCH 2" => Color32::from_rgb(250, 160, 60),
        "APEX LEGENDS" => Color32::from_rgb(220, 70, 70),
        "FORTNITE" => Color32::from_rgb(110, 170, 255),
        "RAINBOW SIX" => Color32::from_rgb(170, 190, 210),
        _ => Color32::from_rgb(150, 160, 175),
    }
}

/// The category of an exercise id (skills), or a sensible one for path / rank / daily rounds.
fn category_of(s: &Scenario) -> &'static str {
    for sk in tr::skills() {
        if sk.levels.iter().any(|l| l.id == s.id) {
            return sk.category;
        }
    }
    match s.mode {
        Mode::Tracking => "TRACKING",
        Mode::Flick if s.radius_deg < 0.8 => "PRECISION",
        Mode::Flick if s.min_deg >= 30.0 => "WIDE FLICKS",
        Mode::Flick => "FLICKING",
    }
}

fn star_color(n: u8) -> Color32 {
    match n {
        0 => FAINT(),
        1 => Color32::from_rgb(205, 135, 85),
        2 => Color32::from_rgb(196, 206, 220),
        _ => Color32::from_rgb(242, 196, 70),
    }
}

/// A five-pointed star, filled (a fan of triangles) or outlined.
fn star(p: &egui::Painter, c: Pos2, r: f32, filled: bool, col: Color32) {
    let pts: Vec<Pos2> = (0..10)
        .map(|i| {
            let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
            let k = if i % 2 == 0 { r } else { r * 0.45 };
            c + Vec2::new(a.cos() * k, a.sin() * k)
        })
        .collect();
    if filled {
        let mut m = egui::Mesh::default();
        m.colored_vertex(c, col);
        for v in &pts {
            m.colored_vertex(*v, col);
        }
        for i in 0..10u32 {
            m.add_triangle(0, 1 + i, 1 + (i + 1) % 10);
        }
        p.add(m);
    } else {
        p.add(Shape::closed_line(pts, Stroke::new(1.2, col)));
    }
}

/// A filled star (the results screen's stars).
pub(super) fn star_shape(p: &egui::Painter, c: Pos2, r: f32, col: Color32) {
    star(p, c, r, true, col);
}

fn stars_row(p: &egui::Painter, centre: Pos2, n: u8, r: f32) {
    for i in 0..3 {
        let x = centre.x + (i as f32 - 1.0) * r * 2.3;
        star(p, Pos2::new(x, centre.y), r, i < n, if i < n { star_color(3) } else { FAINT() });
    }
}

fn hexagon(c: Pos2, r: f32) -> Vec<Pos2> {
    (0..6)
        .map(|i| {
            let a = std::f32::consts::FRAC_PI_6 + i as f32 * std::f32::consts::FRAC_PI_3;
            c + Vec2::new(a.cos() * r, a.sin() * r)
        })
        .collect()
}

fn progress_bar(ui: &mut egui::Ui, frac: f32, label: &str, col: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 16.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 8.0, WELL());
    let mut f = rect;
    f.set_width((rect.width() * frac.clamp(0.0, 1.0)).max(if frac > 0.0 { 8.0 } else { 0.0 }));
    p.rect_filled(f, 8.0, col);
    p.text(rect.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(11.0), if frac > 0.5 { on_color(col) } else { TEXT() });
}

/// A row of stat tiles that shares the width evenly (never wider than the page).
fn stat_row(ui: &mut egui::Ui, items: &[(&str, String, String, Color32)]) {
    if items.is_empty() {
        return;
    }
    ui.columns(items.len(), |cols| {
        for (c, (cap, val, hint, col)) in cols.iter_mut().zip(items) {
            stat_tile(c, cap, val, hint, *col);
        }
    });
}

fn stat_tile(ui: &mut egui::Ui, caption: &str, value: &str, hint: &str, color: Color32) {
    egui::Frame::none().fill(CARD_HI()).rounding(design().rounding().min(10.0) * 0.83).inner_margin(egui::Margin::symmetric(12.0, 10.0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(caption).size(12.0).color(DIM()));
        ui.label(RichText::new(value).font(strong_font(21.0)).color(color));
        if !hint.is_empty() {
            ui.label(RichText::new(hint).size(11.5).color(FAINT()));
        }
    });
}

/// An opaque version of a (possibly see-through) colour, laid over black.
fn opaque(c: Color32) -> Color32 {
    Color32::from_rgb(c.r(), c.g(), c.b())
}

/// A small line chart of values (oldest first).
fn line_chart(ui: &mut egui::Ui, values: &[f64], height: f32, col: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 8.0, WELL());
    for i in 1..4 {
        let y = rect.top() + rect.height() * i as f32 / 4.0;
        p.line_segment([Pos2::new(rect.left() + 8.0, y), Pos2::new(rect.right() - 8.0, y)], Stroke::new(1.0, see_through(LINE(), 0.6)));
    }
    if values.len() < 2 {
        return;
    }
    let (lo, hi) = values.iter().fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    let span = (hi - lo).max(1.0);
    let inner = rect.shrink2(Vec2::new(14.0, 12.0));
    let pts: Vec<Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, v)| Pos2::new(inner.left() + inner.width() * i as f32 / (values.len() - 1) as f32, inner.bottom() - inner.height() * ((v - lo) / span) as f32))
        .collect();
    p.add(Shape::line(pts.clone(), Stroke::new(2.0, col)));
    for q in pts {
        p.circle_filled(q, 2.5, col);
    }
    p.text(rect.right_top() + Vec2::new(-8.0, 6.0), egui::Align2::RIGHT_TOP, format!("{hi:.0}"), egui::FontId::proportional(10.5), FAINT());
    p.text(rect.right_bottom() + Vec2::new(-8.0, -6.0), egui::Align2::RIGHT_BOTTOM, format!("{lo:.0}"), egui::FontId::proportional(10.5), FAINT());
}

/// The animated preview of an exercise (a tiny version of the round). Moves only while hovered,
/// so a page of cards costs nothing at rest.
fn preview(p: &egui::Painter, rect: Rect, s: &Scenario, t: f64, col: Color32) {
    p.rect_filled(rect, 8.0, if s.theme == tr::Theme::Minecraft { Color32::from_rgb(92, 140, 200) } else { WELL() });
    if s.theme == tr::Theme::Minecraft {
        let ground = Rect::from_min_max(Pos2::new(rect.left(), rect.top() + rect.height() * 0.68), rect.max);
        p.rect_filled(ground, egui::Rounding { nw: 0.0, ne: 0.0, sw: 8.0, se: 8.0 }, Color32::from_rgb(86, 150, 60));
    }
    let c = rect.center();
    let scale = rect.height() / 60.0;
    let size = (s.radius_deg as f32 * 2.2 * scale).clamp(3.0, 18.0);
    let draw_target = |q: Pos2| {
        if s.theme == tr::Theme::Minecraft {
            p.rect_filled(Rect::from_center_size(q, Vec2::splat(size * 1.6)), 1.0, Color32::from_rgb(70, 120, 50));
            p.rect_stroke(Rect::from_center_size(q, Vec2::splat(size * 1.6)), 1.0, Stroke::new(1.0, Color32::from_rgb(40, 70, 30)));
        } else {
            p.circle_filled(q, size, col);
        }
    };
    match s.mode {
        Mode::Tracking => {
            let a = t * s.speed_deg / 40.0;
            let q = c + Vec2::new((a.sin() * 0.38) as f32 * rect.width(), ((a * 1.7).cos() * 0.22) as f32 * rect.height());
            // The path the target follows, faded.
            let path: Vec<Pos2> = (0..48)
                .map(|i| {
                    let b = a + i as f64 * 0.09;
                    c + Vec2::new((b.sin() * 0.38) as f32 * rect.width(), ((b * 1.7).cos() * 0.22) as f32 * rect.height())
                })
                .collect();
            p.add(Shape::line(path, Stroke::new(1.0, see_through(col, 0.3))));
            draw_target(q);
            let lag = c + Vec2::new(((a - 0.25).sin() * 0.38) as f32 * rect.width(), (((a - 0.25) * 1.7).cos() * 0.22) as f32 * rect.height());
            p.circle_stroke(lag, 4.0, Stroke::new(1.5, Color32::WHITE));
        }
        Mode::Flick => {
            // Targets appear one after another; the crosshair flicks to each.
            let cycle = 0.9;
            let k = (t / cycle).floor() as u64;
            let f = ((t / cycle).fract() / 0.55).clamp(0.0, 1.0) as f32;
            let spot = |n: u64| {
                let h = (n.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as f32 / u32::MAX as f32;
                let h2 = (n.wrapping_mul(0xC2B2_AE3D_27D4_EB4F) >> 32) as f32 / u32::MAX as f32;
                let spread = ((s.min_deg + s.max_deg) / 2.0 / 50.0).clamp(0.2, 1.0) as f32;
                c + Vec2::new((h - 0.5) * rect.width() * 0.8 * spread * 1.4, (h2 - 0.5) * rect.height() * 0.7 * s.vertical.max(0.2) as f32)
            };
            let (from, to) = (spot(k), spot(k + 1));
            // The next two targets, faded, and the line the flick takes.
            let next = spot(k + 2);
            p.circle_filled(next, size * 0.8, see_through(col, 0.25));
            let dash = Stroke::new(1.0, see_through(Color32::WHITE, 0.25));
            p.add(Shape::dashed_line(&[from, to], dash, 4.0, 4.0));
            draw_target(to);
            let e = 1.0 - (1.0 - f).powi(3);
            let cur = from + (to - from) * e;
            p.circle_stroke(cur, 4.0, Stroke::new(1.5, Color32::WHITE));
        }
    }
}

type Shared = (aimjuster::core::challenge::Challenge, Option<aimjuster::core::ghost::Ghost>);

/// A pasted or opened challenge: its round, and the ghost if it's a link with one.
fn read_challenge(text: &str) -> Result<Shared, String> {
    let ids: Vec<String> = tr::path_levels().into_iter().chain(tr::skills().into_iter().flat_map(|s| s.levels)).chain(tr::rank_rounds()).map(|s| s.id).collect();
    let (code, ghost) = aimjuster::core::challenge::read_shared(text);
    Ok((aimjuster::core::challenge::decode(&code, &ids)?, ghost))
}

fn challenge_line(ch: &aimjuster::core::challenge::Challenge) -> String {
    format!("{} {} · {:.0} {}", crate::app::i18n::t("Challenge from"), ch.name, ch.score, crate::app::i18n::t("to beat"))
}

impl App {
    pub(super) fn progress(&mut self) -> &mut Progress {
        if self.training.progress.is_none() {
            self.training.progress = Some(Progress::load(&self.dir));
        }
        self.training.progress.as_mut().unwrap()
    }

    /// A challenge link opened AimJuster: the Training page with it on top, ready to play.
    pub fn open_challenge_link(&mut self, link: String) {
        self.page = super::Page::Training;
        self.scroll_frac = Some(0.0);
        match read_challenge(&link) {
            Ok((ch, _)) => {
                self.training.challenge_msg = None;
                self.training.link_from = Some(challenge_line(&ch));
            }
            Err(e) => {
                self.training.link_from = None;
                self.toast(e.clone(), BAD);
                self.training.challenge_msg = Some(e);
            }
        }
        self.training.challenge_code = link;
    }

    /// Read the pasted challenge (a code or a link) and give its round, ready to start; None with a
    /// message on the card if it isn't one.
    pub fn accept_challenge(&mut self) -> Option<Scenario> {
        self.training.link_from = None;
        let (ch, ghost) = match read_challenge(&self.training.challenge_code) {
            Ok(c) => c,
            Err(e) => {
                self.training.challenge_msg = Some(e);
                return None;
            }
        };
        let Some(mut sc) = Progress::find(&ch.scenario) else {
            self.training.challenge_msg = Some(crate::app::i18n::s("That exercise isn't in this version."));
            return None;
        };
        sc.seed = Some(ch.seed as u64);
        self.training.challenge_msg = None;
        self.training.challenge_tally = aimjuster::core::challenge::read_tally(&self.training.challenge_code);
        self.training.challenge_code.clear();
        self.toast(challenge_line(&ch), self.acc());
        self.training.challenge = Some(ch);
        self.training.rival_ghost = ghost.filter(|g| sc.mode == tr::Mode::Flick && g.targets.len() == sc.targets);
        Some(sc)
    }

    /// Open a new live duel in the browser and give the link for the friend.
    pub fn open_live_duel(&mut self, ctx: &egui::Context) -> String {
        use aimjuster::core::challenge as ch;
        let mut random = [0u8; 12];
        // Seeded by the system for every new RandomState.
        for part in random.chunks_mut(4) {
            use std::hash::{BuildHasher, Hasher};
            part.copy_from_slice(&std::collections::hash_map::RandomState::new().build_hasher().finish().to_le_bytes()[..4]);
        }
        let room = ch::duel_room(random);
        let name = self.account.session.as_ref().map(|s| s.username.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| self.settings.profile.name.clone());
        ctx.open_url(egui::OpenUrl::new_tab(ch::duel_link(&room, Some((&name, &self.game().id, self.settings.game_sens)))));
        ch::duel_link(&room, None)
    }

    /// The warm-up: five short rounds one after another (the results screen offers the next).
    pub fn start_warmup(&mut self) {
        let game = self.game().id.clone();
        let rounds = aimjuster::core::session::warmup(self.progress(), &game);
        let Some(first) = rounds.first().cloned() else { return };
        let all = rounds.len();
        self.training.warmup = Some((rounds, all));
        self.start_scenario(first);
    }

    /// Start a training round in the 3D room.
    pub fn start_scenario(&mut self, s: Scenario) {
        let dpc = self.deg_per_count();
        if !(dpc > 0.0 && dpc.is_finite()) {
            self.toast(crate::app::i18n::s("Set your DPI and game sensitivity (Calibrate) first."), WARN);
            self.page = super::Page::Calibrate;
            return;
        }
        let gain = self.active.gain().with_snap(self.active.angle_snap);
        let blocky = s.theme == tr::Theme::Minecraft;
        let round_gun = s.gun();
        let fov = if s.theme == tr::Theme::Minecraft && self.game().id != "minecraft" { 70.0 } else { self.settings.fov_h };
        // Seeds fit in 32 bits so a challenge code can carry them exactly.
        let seed = s.seed.unwrap_or(((self.time * 1000.0) as u64 ^ 0x7A) & 0xFFFF_FFFF);
        self.training.round_seed = seed;
        // Playing something else ends the warm-up.
        if self.training.warmup.as_ref().map(|(left, _)| left.first().map(|w| w.id != s.id).unwrap_or(true)).unwrap_or(false) {
            self.training.warmup = None;
        }
        if self.training.challenge.as_ref().map(|c| c.scenario != s.id || c.seed as u64 != seed).unwrap_or(false) {
            self.training.challenge = None;
            self.training.rival_ghost = None;
        }
        // Ghost crosshair: only rounds with the same targets every try (dailies, rank rounds,
        // challenge codes). A friend's link brings their ghost; otherwise you race your own best.
        let show_ghost = self.settings.feedback.ghost && aimjuster::core::ghost::fixed_targets(&s.id, s.seed.is_some());
        self.training.keep_ghost = show_ghost;
        let rival = self.training.challenge.as_ref().zip(self.training.rival_ghost.clone()).map(|(c, g)| (c.name.clone(), g));
        let (ghost_name, ghost) = match rival {
            Some((n, g)) if show_ghost => (Some(n), Some(g)),
            _ if show_ghost => (None, aimjuster::core::ghost::load(&self.dir, &aimjuster::core::ghost::key(&s.id, seed))),
            _ => (None, None),
        };
        match Arena::with_scenario(self.active.profile, gain, dpc, fov, self.settings.target_size, seed, Some(s)) {
            Ok(mut a) => {
                a.gun = if round_gun != 0 && self.settings.layout.gun != 0 { round_gun } else { self.settings.layout.gun };
                a.effects = self.settings.feedback.effects && !self.settings.performance;
                a.live_coach = self.settings.feedback.live_coach;
                // Every round is recorded: the results screen can put your ghost in a challenge link.
                a.record_ghost = true;
                a.ghost = ghost;
                a.ghost_name = ghost_name;
                // Minecraft rounds hold the block sword.
                let held = if blocky && a.gun != 0 { usize::MAX } else { a.gun };
                a.sprites = self.gun_sprites(&self.egui_ctx(), held);
                a.look = self.settings.room.clone();
                a.left_hand = self.settings.layout.hand == aimjuster::core::store::Hand::Left;
                self.training.detail = None;
                self.hold_driver_neutral();
                self.arena = Some(a);
            }
            Err(e) => self.toast(format!("Raw mouse input failed: {e}"), BAD),
        }
    }

    /// Start block-game practice (bridging). `demo` = the screenshot tour's half-built bridge.
    pub fn start_bridge(&mut self, mode: super::mcbridge::BridgeMode, demo: bool) {
        let dpc = self.deg_per_count();
        if !(dpc > 0.0 && dpc.is_finite()) {
            self.toast(crate::app::i18n::s("Set your DPI and game sensitivity (Calibrate) first."), WARN);
            self.page = super::Page::Calibrate;
            return;
        }
        let gain = self.active.gain().with_snap(self.active.angle_snap);
        let block = self.settings.room.target.map(|c| Color32::from_rgb(c[0], c[1], c[2])).unwrap_or_else(|| self.acc());
        match super::mcbridge::McBridge::new(mode, self.active.profile, gain, dpc, block, demo) {
            Ok(mut m) => {
                m.best = self.progress().bridge_best.get(mode.id()).copied();
                m.held = self.gun_sprites(&self.egui_ctx(), usize::MAX - 1);
                if !demo {
                    self.hold_driver_neutral();
                }
                self.mc = Some(m);
            }
            Err(e) => self.toast(format!("Raw mouse input failed: {e}"), BAD),
        }
    }

    /// Your skin file (in the data folder), if you added one.
    pub fn skin_path(&self) -> std::path::PathBuf {
        self.dir.join("skins").join("skin.png")
    }

    /// A 64x64 (or 64x32) Minecraft skin: checked, kept, and used for the bot.
    pub fn add_skin(&mut self, bytes: &[u8]) {
        match super::mcskin::Skin::from_png(bytes) {
            Ok(_) => {
                let path = self.skin_path();
                let saved = std::fs::create_dir_all(path.parent().unwrap_or(&self.dir)).and_then(|_| std::fs::write(&path, bytes));
                match saved {
                    Ok(()) => {
                        self.settings.mc.opponent = "skin".into();
                        self.save_settings();
                        self.toast(crate::app::i18n::s("Skin added: the 1v1 bot wears it now."), GOOD);
                    }
                    Err(e) => self.toast(format!("Couldn't keep the skin: {e}"), BAD),
                }
            }
            Err(e) => self.toast(e, WARN),
        }
    }

    /// Start a 1v1 against the bot. `demo` = the screenshot tour's still scene.
    pub fn start_duel(&mut self, demo: bool) {
        let dpc = self.deg_per_count();
        if !(dpc > 0.0 && dpc.is_finite()) {
            self.toast(crate::app::i18n::s("Set your DPI and game sensitivity (Calibrate) first."), WARN);
            self.page = super::Page::Calibrate;
            return;
        }
        let gain = self.active.gain().with_snap(self.active.angle_snap);
        let look = match self.settings.mc.opponent.as_str() {
            // Sebastian's character (CHR-005): its own skin from the Blender file, as a 3D model.
            "character" => super::mcskin::Skin::from_png(include_bytes!("../../assets/opponent/chr005_skin.png")).ok().map(|s| super::mcduel::Look::Skin(std::sync::Arc::new(s))),
            "skin" => std::fs::read(self.skin_path()).ok().and_then(|b| super::mcskin::Skin::from_png(&b).ok()).map(|s| super::mcduel::Look::Skin(std::sync::Arc::new(s))),
            _ => None,
        }
        .unwrap_or_else(|| super::mcduel::Look::Skin(std::sync::Arc::new(super::mcskin::Skin::dummy())));
        match super::mcduel::McDuel::new(self.active.profile, gain, dpc, look, self.settings.mc.difficulty, demo) {
            Ok(d) => {
                if !demo {
                    self.hold_driver_neutral();
                }
                self.duel = Some(d);
            }
            Err(e) => self.toast(format!("Raw mouse input failed: {e}"), BAD),
        }
    }

    pub fn duel_event(&mut self, e: super::mcduel::DuelEvent) {
        use super::feedback::{play, rumble, Sfx};
        use super::mcduel::DuelEvent as E;
        let fb = self.settings.feedback.clone();
        match e {
            E::Hit { combo } => {
                play(&fb, Sfx::Hit { combo: combo.min(12) as u8 });
                rumble(&fb, 0.4, 40);
            }
            E::Taken => rumble(&fb, 0.6, 60),
            E::Kill => play(&fb, Sfx::Stars(2)),
            E::Died => play(&fb, Sfx::Miss),
            E::Finished => play(&fb, Sfx::Done),
        }
    }

    pub fn bridge_event(&mut self, e: super::mcbridge::BridgeEvent) {
        use super::feedback::{play, rumble, Sfx};
        use super::mcbridge::BridgeEvent as E;
        let fb = self.settings.feedback.clone();
        match e {
            E::Placed => play(&fb, Sfx::Tick),
            E::Fell => play(&fb, Sfx::Miss),
            E::Finished(secs) => {
                let Some(mode) = self.mc.as_ref().map(|m| m.mode) else { return };
                let dir = self.dir.clone();
                let p = self.progress();
                let best = p.bridge_best.get(mode.id()).copied();
                let new_best = best.map(|b| secs < b).unwrap_or(true);
                if new_best {
                    p.bridge_best.insert(mode.id().into(), secs);
                    let _ = p.save(&dir);
                }
                play(&fb, if new_best { Sfx::Best } else { Sfx::Done });
                rumble(&fb, 0.7, 140);
            }
        }
    }

    /// A round played by the simulated player (screenshot tour): same path as a real round,
    /// recorded and scored the same way.
    pub fn start_scenario_sim(&mut self, s: Scenario) {
        self.start_scenario(s);
        if let Some(a) = &mut self.arena {
            a.sim = Some(super::arena3d::SimAim::default());
        }
    }

    /// A training round ended (None = left early with Esc: nothing is recorded).
    pub fn training_round_finished(&mut self, s: Scenario, r: Option<ArenaResult>) {
        let Some(a) = r else {
            self.toast(crate::app::i18n::s("Round left early: no score."), DIM());
            return;
        };
        let rr = RoundResult { hits: a.hits, clicks: a.clicks, time: a.time, first_error: a.first_error, first_hit: a.first_hit, on_target: a.on_target, offsets: a.offsets };
        let day = today();
        let dir = self.dir.clone();
        self.training.session_rounds += 1;
        let p = self.progress();
        let (score, stars, best) = p.record(&s, &rr, day);
        if let Some(r) = p.history.last_mut() {
            r.hour = store::now_stamp().get(11..13).and_then(|h| h.parse().ok());
        }
        if let Some(g) = &mut self.training.run_ghost {
            g.score = score;
            if self.training.keep_ghost {
                let _ = aimjuster::core::ghost::save_if_better(&dir, &aimjuster::core::ghost::key(&s.id, self.training.round_seed), g);
            }
        }
        let p = self.progress();
        let reward = p.growth.on_round(&aimjuster::core::progression::RoundInfo {
            id: &s.id,
            name: &s.name,
            mode: s.mode,
            laser: s.hold_fire,
            score,
            stars,
            new_best: best,
            seconds: s.est_seconds(&rr),
            day,
        });
        let saved = p.save(&dir);
        if let Err(e) = saved {
            self.toast(e, BAD);
        } else {
            let st = "★".repeat(stars as usize);
            self.toast(format!("{}: {:.0} points {}{}", s.name, score, st, if best { " · new best" } else { "" }), if stars >= 2 { GOOD } else { self.acc() });
        }
        // A moment later than the round's own end sound, so the two don't cut each other.
        let fb = self.settings.feedback.clone();
        let level_up = reward.level_after > reward.level_before;
        let rank_sound = reward.rank.as_ref().map(|r| (r.promoted || r.placed_now, r.demoted));
        let unlock = !reward.badges.is_empty() || !reward.quests.is_empty();
        std::thread::spawn(move || {
            use super::feedback::{play, rumble, Sfx};
            std::thread::sleep(std::time::Duration::from_millis(280));
            if best {
                play(&fb, Sfx::Best);
            } else if stars > 0 {
                play(&fb, Sfx::Stars(stars));
            }
            // The results screen reveals the rest in turn; each sound lands with its moment.
            std::thread::sleep(std::time::Duration::from_millis(1300));
            match rank_sound {
                Some((true, _)) => {
                    play(&fb, Sfx::Promote);
                    rumble(&fb, 0.8, 220);
                    std::thread::sleep(std::time::Duration::from_millis(900));
                }
                Some((_, true)) => {
                    play(&fb, Sfx::Demote);
                    std::thread::sleep(std::time::Duration::from_millis(700));
                }
                _ => {}
            }
            if level_up {
                play(&fb, Sfx::LevelUp);
                rumble(&fb, 0.6, 160);
                std::thread::sleep(std::time::Duration::from_millis(800));
            }
            if unlock {
                play(&fb, Sfx::Unlock);
            }
        });
        let vs = self.training.challenge.take().filter(|c| c.scenario == s.id);
        // Only the first try at a challenge counts; playing on keeps the score for your answer.
        let tally = match &vs {
            Some(c) => Some((c.name.clone(), aimjuster::core::challenge::tally_after(self.training.challenge_tally, c.score, score))),
            None => self.training.last.take().filter(|l| l.scenario.id == s.id).and_then(|l| l.tally),
        };
        self.training.last = Some(LastRound { scenario: s.clone(), score, stars, best, result: rr, reward: Some(reward), seed: self.training.round_seed, vs, tally });
        self.training.show_last = true;
        self.training.detail = None;
        self.open_results();
    }

    /// "I train for": the game, sensitivity and field of view every round uses.
    fn train_for_line(&mut self, ui: &mut egui::Ui) {
        let g = self.game();
        ui.horizontal(|ui| {
            icons::show(ui, Icon::Target, 16.0, DIM());
            ui.label(RichText::new(format!("I train for {} · sensitivity {} · {:.0}° FOV · {:.1} cm/360", g.name, self.settings.game_sens, self.settings.fov_h, self.cm360())).size(12.5).color(DIM()));
            if ui.link(crate::app::i18n::s("Change")).clicked() {
                self.page = super::Page::Calibrate;
            }
        });
        ui.add_space(6.0);
    }

    // ------------------------------------------------------------------ training path

    pub fn page_training(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Training path", "Six chapters, seven levels each. Earn stars to open the next level; three stars means you beat par.");
        self.train_for_line(ui);
        let chapters = tr::chapters();
        let total_levels = chapters.len() * tr::LEVELS_PER_CHAPTER;
        let p = self.progress().clone();
        // The current chapter: the first with a level that has no star yet.
        let levels = tr::path_levels();
        let current_idx = levels.iter().position(|l| p.stars.get(&l.id).copied().unwrap_or(0) == 0).unwrap_or(levels.len() - 1);
        let current_ch = current_idx / tr::LEVELS_PER_CHAPTER;
        let open = self.training.open_chapter.unwrap_or(current_ch);
        let mut pick: Option<Scenario> = None;
        let mut toggle: Option<usize> = None;
        let w = ui.available_width();
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width((w * 0.63).max(420.0));
                for (ci, ch) in chapters.iter().enumerate() {
                    let ch_stars: u32 = ch.levels.iter().map(|l| p.stars.get(&l.id).copied().unwrap_or(0) as u32).sum();
                    let unlocked = p.unlocked(ci * tr::LEVELS_PER_CHAPTER);
                    // Chapter banner.
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 74.0), Sense::click());
                    let pa = ui.painter();
                    let round = design().rounding().min(12.0);
                    pa.rect_filled(rect, round, card_fill());
                    pa.rect_stroke(rect, round, Stroke::new(1.0, if ci == open { acc.linear_multiply(0.6) } else { LINE() }));
                    let band = Rect::from_min_size(rect.right_top() - Vec2::new(rect.width() * 0.35, 0.0), Vec2::new(rect.width() * 0.35, rect.height()));
                    let mut m = egui::Mesh::default();
                    let a0 = see_through(acc, 0.0);
                    let a1 = see_through(acc, 0.22);
                    m.colored_vertex(band.left_top(), a0);
                    m.colored_vertex(band.right_top(), a1);
                    m.colored_vertex(band.right_bottom(), a1);
                    m.colored_vertex(band.left_bottom(), a0);
                    m.add_triangle(0, 1, 2);
                    m.add_triangle(0, 2, 3);
                    pa.add(m);
                    pa.text(rect.left_top() + Vec2::new(16.0, 12.0), egui::Align2::LEFT_TOP, format!("CHAPTER {}", ci + 1), egui::FontId::proportional(10.5), FAINT());
                    pa.text(rect.left_top() + Vec2::new(16.0, 26.0), egui::Align2::LEFT_TOP, ch.name, strong_font(17.0), if unlocked { TEXT() } else { FAINT() });
                    let bar = Rect::from_min_size(rect.left_top() + Vec2::new(36.0, 52.0), Vec2::new(150.0, 10.0));
                    pa.rect_filled(bar, 5.0, WELL());
                    let mut fill = bar;
                    fill.set_width(bar.width() * ch_stars as f32 / 21.0);
                    pa.rect_filled(fill, 5.0, acc);
                    star(pa, bar.left_center() - Vec2::new(12.0, 0.0), 6.0, true, star_color(3));
                    pa.text(bar.right_center() + Vec2::new(8.0, 0.0), egui::Align2::LEFT_CENTER, format!("{ch_stars}/21"), egui::FontId::proportional(11.0), DIM());
                    pa.text(rect.right_center() - Vec2::new(16.0, 0.0), egui::Align2::RIGHT_CENTER, super::i18n::t(if unlocked { ch.about } else { "Earn a star on the chapter before" }), egui::FontId::proportional(11.5), DIM());
                    if resp.clicked() {
                        toggle = Some(ci);
                    }
                    ui.add_space(6.0);
                    if ci != open {
                        continue;
                    }
                    // The level path: hexagons on a winding line.
                    let n = ch.levels.len();
                    let step = 84.0;
                    let (area, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), step * n as f32 + 20.0), Sense::hover());
                    let pa = ui.painter_at(area);
                    let xs = [0.5, 0.64, 0.38, 0.6, 0.42, 0.62, 0.4];
                    let pos = |i: usize| Pos2::new(area.left() + area.width() * xs[i % xs.len()], area.top() + 46.0 + i as f32 * step);
                    for i in 1..n {
                        let done = p.stars.get(&ch.levels[i - 1].id).copied().unwrap_or(0) > 0;
                        pa.line_segment([pos(i - 1), pos(i)], Stroke::new(2.0, if done { acc.linear_multiply(0.7) } else { LINE() }));
                    }
                    for (li, lvl) in ch.levels.iter().enumerate() {
                        let gi = ci * tr::LEVELS_PER_CHAPTER + li;
                        let c = pos(li);
                        let st = p.stars.get(&lvl.id).copied().unwrap_or(0);
                        let open_lvl = p.unlocked(gi);
                        let r = 28.0;
                        let hit = Rect::from_center_size(c, Vec2::splat(r * 2.0));
                        let resp = ui.interact(hit, egui::Id::new(("path-node", gi)), Sense::click());
                        let hov = ui.ctx().animate_bool(egui::Id::new(("path-node-h", gi)), resp.hovered() && open_lvl);
                        let fill = if !open_lvl { WELL() } else if st > 0 { tint(CARD_HI(), [star_color(st).r(), star_color(st).g(), star_color(st).b()], 0.35) } else { CARD_HI() };
                        pa.add(Shape::convex_polygon(hexagon(c, r + hov * 3.0), fill, Stroke::new(if gi == current_idx { 2.0 } else { 1.0 }, if gi == current_idx { acc } else { LINE() })));
                        if open_lvl {
                            pa.text(c, egui::Align2::CENTER_CENTER, format!("{}", li + 1), strong_font(16.0), TEXT());
                            stars_row(&pa, c - Vec2::new(0.0, r + 10.0), st, 6.0);
                        } else {
                            // A small padlock.
                            pa.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, 3.0), Vec2::new(14.0, 10.0)), 2.0, Stroke::new(1.5, FAINT()));
                            pa.circle_stroke(c - Vec2::new(0.0, 4.0), 4.0, Stroke::new(1.5, FAINT()));
                        }
                        let lcol = if open_lvl { DIM() } else { FAINT() };
                        if c.x > area.center().x {
                            pa.text(c - Vec2::new(r + 14.0, 0.0), egui::Align2::RIGHT_CENTER, lvl.summary(), egui::FontId::proportional(11.0), lcol);
                        } else {
                            pa.text(c + Vec2::new(r + 14.0, 0.0), egui::Align2::LEFT_CENTER, lvl.summary(), egui::FontId::proportional(11.0), lcol);
                        }
                        if resp.clicked() && open_lvl {
                            pick = Some(lvl.clone());
                        }
                    }
                    ui.add_space(8.0);
                }
            });
            ui.add_space(14.0);
            ui.vertical(|ui| {
                if self.training.link_from.is_some() {
                    self.challenge_card(ui);
                }
                let done_chapters = chapters.iter().filter(|c| c.levels.iter().all(|l| p.stars.get(&l.id).copied().unwrap_or(0) > 0)).count();
                card(ui, "My overall progress", |ui| {
                    let ts = p.total_stars();
                    ui.label(RichText::new(format!("Stars  {ts} / {}", total_levels * 3)).color(DIM()));
                    progress_bar(ui, ts as f32 / (total_levels * 3) as f32, &format!("{:.0}%", ts as f32 / (total_levels * 3) as f32 * 100.0), star_color(3));
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("Chapters  {done_chapters} / {}", chapters.len())).color(DIM()));
                    progress_bar(ui, done_chapters as f32 / chapters.len() as f32, &format!("{done_chapters}/{}", chapters.len()), acc);
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("Training time {:.0} min · {} rounds", p.training_seconds() / 60.0, p.history.len())).size(12.0).color(FAINT()));
                });
                ui.add_space(10.0);
                self.side_cards(ui, &p);
            });
        });
        if let Some(t) = toggle {
            self.training.open_chapter = Some(t);
        }
        if let Some(s) = pick {
            self.training.show_last = false;
            self.training.detail = Some(s);
        }
        self.exercise_window(ui.ctx());
    }

    /// Paste a friend's code or link, or play the one that opened AimJuster.
    fn challenge_card(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        card(ui, "Challenge a friend", |ui| {
            // A link opened AimJuster: who sent it, and one button.
            if let Some(from) = self.training.link_from.clone() {
                ui.label(RichText::new(from).font(strong_font(17.0)));
                ui.add_space(4.0);
                if primary(ui, "Play", acc).clicked() {
                    if let Some(sc) = self.accept_challenge() {
                        self.start_scenario(sc);
                    }
                }
                return;
            }
            ui.label(RichText::new(crate::app::i18n::s("Got a link or a code (AJ1-…) from a friend? Paste it and play exactly their round; a link brings their ghost to race.")).size(12.5).color(DIM()));
            ui.horizontal(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut self.training.challenge_code).hint_text("AJ1-…").desired_width(170.0));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui.button(crate::app::i18n::s("Play")).clicked() || enter) && !self.training.challenge_code.trim().is_empty() {
                    if let Some(sc) = self.accept_challenge() {
                        self.start_scenario(sc);
                    }
                }
            });
            if let Some(m) = &self.training.challenge_msg {
                ui.label(RichText::new(m).size(12.0).color(BAD));
            }
            ui.add_space(4.0);
            ui.label(RichText::new(crate::app::i18n::s("Or play at the same moment: the same targets for both, and you see each other's crosshair.")).size(12.5).color(DIM()));
            if secondary(ui, "Live duel").on_hover_text(crate::app::i18n::t("Opens in your browser and copies the link for your friend. They don't need AimJuster.")).clicked() {
                let link = self.open_live_duel(ui.ctx());
                ui.ctx().copy_text(format!("{} {link}", crate::app::i18n::t("Duel me live on AimJuster:")));
                self.toast(crate::app::i18n::s("Link copied: paste it in Discord or a chat."), GOOD);
            }
        });
        ui.add_space(10.0);
    }

    /// Your progress (level, streak, quests), daily challenge, ranked and league in short (right
    /// side of the path).
    fn side_cards(&mut self, ui: &mut egui::Ui, p: &Progress) {
        let acc = self.acc();
        let day = today();
        self.growth_card(ui);
        ui.add_space(10.0);
        card(ui, "Warm up before you play", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("Five short rounds, about 3 minutes: easy flicks, your two weakest skills, your game and a fast finish.")).size(12.5).color(DIM()));
            if secondary(ui, "Start the warm-up").clicked() {
                self.start_warmup();
            }
            if cfg!(windows) && ui.checkbox(&mut self.settings.offer_warmup, crate::app::i18n::s("Offer it when my game starts")).changed() {
                self.save_settings();
            }
        });
        ui.add_space(10.0);
        if self.training.link_from.is_none() {
            self.challenge_card(ui);
        }
        card(ui, "Daily challenges", |ui| {
            let done = tr::dailies_done(&p.history, day);
            let n = done.iter().filter(|d| **d).count();
            ui.horizontal(|ui| {
                for d in done {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::hover());
                    if d {
                        ui.painter().circle_filled(r.center(), 7.0, acc);
                    } else {
                        ui.painter().circle_stroke(r.center(), 6.5, Stroke::new(1.5, FAINT()));
                    }
                }
                ui.label(RichText::new(format!("{n} / {} {}", tr::DAILY_COUNT, crate::app::i18n::t("done today"))).strong());
            });
            ui.label(RichText::new(crate::app::i18n::s("Five new rounds every day: +50 XP each, +100 for all five")).size(12.5).color(DIM()));
            if ui.link(crate::app::i18n::s("Open daily challenge →")).clicked() {
                self.page = super::Page::Challenge;
            }
        });
        ui.add_space(10.0);
        card(ui, "League", |ui| {
            let week = tr::week_of(day);
            let mut lg = p.league.clone();
            if lg.week != week {
                lg.points = 0.0;
            }
            let (_, up) = tr::league_goals(lg.level);
            ui.horizontal(|ui| {
                icons::show(ui, Icon::Shield, 28.0, acc);
                ui.vertical(|ui| {
                    ui.label(RichText::new(tr::LEAGUES[lg.level.min(tr::LEAGUES.len() - 1)]).color(DIM()).size(12.0));
                    ui.label(RichText::new(format!("{:.0} / {up:.0}", lg.points)).font(strong_font(18.0)));
                });
            });
            if ui.link(crate::app::i18n::s("Open league →")).clicked() {
                self.page = super::Page::League;
            }
        });
        ui.add_space(10.0);
        card(ui, "Ranked", |ui| {
            let rk = &p.growth.ranked;
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::new(44.0, 50.0), Sense::hover());
                super::growth_ui::emblem(ui.painter(), r.center() - Vec2::new(0.0, 5.0), 15.0, rk.placed().then_some(rk.step), ui.input(|i| i.time));
                ui.vertical(|ui| {
                    if rk.placed() {
                        ui.label(RichText::new(aimjuster::core::progression::rank_name(rk.step)).font(strong_font(17.0)).color(super::growth_ui::tier_color(aimjuster::core::progression::tier_of(rk.step))));
                        progress_bar(ui, rk.rp as f32 / 100.0, &format!("{} RP", rk.rp), acc);
                    } else {
                        ui.label(RichText::new(format!("{} {}/{}", crate::app::i18n::t("Placements"), rk.placements.len(), aimjuster::core::progression::PLACEMENTS)).size(12.5).color(DIM()));
                    }
                });
            });
            if ui.link(crate::app::i18n::s("Open ranked →")).clicked() {
                self.page = super::Page::Rank;
            }
        });
    }

    // ------------------------------------------------------------------ exercise window

    /// The exercise window: what it is, my best / my last, stats, progress, play.
    pub fn exercise_window(&mut self, ctx: &egui::Context) {
        let Some(s) = self.training.detail.clone() else { return };
        let acc = self.acc();
        modal_backdrop(ctx);
        let p = self.progress().clone();
        let cat = category_of(&s);
        let skill = tr::skills().into_iter().find(|sk| sk.levels.iter().any(|l| l.id == s.id));
        let runs: Vec<&tr::Record> = p.history.iter().filter(|h| h.scenario == s.id).collect();
        let best = runs.iter().copied().max_by(|a, b| a.score.partial_cmp(&b.score).unwrap_or(std::cmp::Ordering::Equal));
        let last = runs.last().copied();
        let mut open = true;
        let mut play = false;
        let frame = egui::Frame::window(&ctx.style()).fill(opaque(super::theme::panel_fill())).inner_margin(egui::Margin::same(20.0));
        egui::Window::new("exercise")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .frame(frame)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .min_width(720.0)
            .max_width(720.0)
            .show(ctx, |ui| {
                ui.set_width(720.0);
                let t = ctx.input(|i| i.time);
                let (prect, _) = ui.allocate_exact_size(Vec2::new(720.0, 170.0), Sense::hover());
                preview(ui.painter(), prect, &s, t, category_color(cat));
                // Moves only while this window is open (30 fps); motion off shows a still.
                if !self.settings.calm() {
                    ctx.request_repaint_after(std::time::Duration::from_millis(33));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(cat).size(11.0).strong().color(category_color(cat)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.selectable_label(self.training.show_last, crate::app::i18n::s("My last play")).clicked() {
                            self.training.show_last = true;
                        }
                        if ui.selectable_label(!self.training.show_last, crate::app::i18n::s("My best play")).clicked() {
                            self.training.show_last = false;
                        }
                    });
                });
                ui.label(RichText::new(&s.name).font(strong_font(22.0)));
                // What the exercise trains: the skill's text, or the path chapter's.
                let about = skill.as_ref().map(|k| k.about).or_else(|| tr::chapters().into_iter().find(|c| c.levels.iter().any(|l| l.id == s.id)).map(|c| c.about)).unwrap_or("");
                if !about.is_empty() {
                    ui.label(RichText::new(about).size(13.0).color(DIM()));
                }
                ui.label(RichText::new(s.summary()).size(12.5).color(FAINT()));
                ui.add_space(8.0);
                // A fresh result from the round just played.
                if let Some(l) = self.training.last.as_ref().filter(|l| l.scenario.id == s.id && self.training.show_last) {
                    egui::Frame::none().fill(CARD_HI()).rounding(10.0).inner_margin(12.0).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{:.0}", l.score)).font(strong_font(34.0)).color(acc));
                            ui.label(RichText::new(crate::app::i18n::s("points")).color(DIM()));
                            let (r, _) = ui.allocate_exact_size(Vec2::new(70.0, 30.0), Sense::hover());
                            stars_row(ui.painter(), r.center(), l.stars, 9.0);
                            if l.best {
                                pill(ui, "New best", GOOD);
                            }
                        });
                    });
                    ui.add_space(6.0);
                }
                let shown = if self.training.show_last { last } else { best };
                match shown {
                    Some(r) => {
                        let mut items = vec![("Score", format!("{:.0}", r.score), format!("{} star(s)", r.stars), acc)];
                        if r.mode == Mode::Flick {
                            items.push(("Time to hit", format!("{:.2} s", r.time), "per target".into(), TEXT()));
                            items.push(("Accuracy", format!("{:.0}%", r.first_hit * 100.0), "first-click hits".into(), TEXT()));
                            items.push(("Overshoot", format!("{:.0}%", r.overshoot * 100.0), "past the target".into(), WARN));
                            items.push(("Undershoot", format!("{:.0}%", r.undershoot * 100.0), "short of it".into(), WARN));
                        } else {
                            items.push(("On target", format!("{:.0}%", r.on_target * 100.0), format!("par {:.0}%", s.par_on_target() * 100.0), TEXT()));
                        }
                        stat_row(ui, &items);
                    }
                    None => {
                        ui.label(RichText::new(crate::app::i18n::s("Not played yet.")).color(DIM()));
                    }
                }
                ui.add_space(8.0);
                ui.label(RichText::new(crate::app::i18n::s("My progress")).font(strong_font(15.0)));
                if runs.len() >= 3 {
                    let vals: Vec<f64> = runs.iter().rev().take(30).rev().map(|r| r.score).collect();
                    line_chart(ui, &vals, 110.0, acc);
                } else {
                    ui.label(RichText::new(format!("Play this exercise {} more time(s) to see your progress.", 3 - runs.len())).size(12.5).color(DIM()));
                }
                if let Some(k) = &skill {
                    ui.add_space(8.0);
                    ui.columns(2, |c| {
                        c[0].label(RichText::new(crate::app::i18n::s("DO THIS")).size(11.0).strong().color(GOOD));
                        c[0].label(RichText::new(super::i18n::t(k.do_this)).size(12.5));
                        c[1].label(RichText::new(crate::app::i18n::s("AVOID THIS")).size(11.0).strong().color(BAD));
                        c[1].label(RichText::new(super::i18n::t(k.avoid)).size(12.5));
                    });
                }
                ui.add_space(6.0);
                ui.label(RichText::new(crate::app::i18n::s("Leaderboards (today, this week, this month, all time) come with accounts. Par is 100 points; 3 stars means you beat it.")).size(11.5).color(FAINT()));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if secondary(ui, "Close").clicked() {
                        open = false;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary(ui, "  Play  ", acc).clicked() {
                            play = true;
                        }
                    });
                });
            });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            open = false;
        }
        if play {
            self.start_scenario(s);
        } else if !open {
            self.training.detail = None;
        }
    }

    // ------------------------------------------------------------------ skills

    pub fn page_skills(&mut self, ui: &mut egui::Ui) {
        heading(ui, "Skills training", "Train one skill at a time, three difficulties each. Point at a card to see how the exercise moves.");
        self.train_for_line(ui);
        let skills = tr::skills();
        let p = self.progress().clone();
        // Block-game practice: bridging with real movement.
        let acc = self.acc();
        let mut bridge: Option<super::mcbridge::BridgeMode> = None;
        card(ui, "Minecraft practice: bridging", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("Bridge over the void with movement that follows Minecraft Java's rules: 20 ticks a second, its walking, sprinting, sneaking and jumping speeds, sneak stops you at the edge, right-click places (holding repeats every 4 ticks). Your mouse feels like your game.")).size(12.5).color(DIM()));
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for mode in [super::mcbridge::BridgeMode::Bridge, super::mcbridge::BridgeMode::Speed, super::mcbridge::BridgeMode::Free] {
                    let best = p.bridge_best.get(mode.id()).map(|b| format!("  ·  best {b:.2} s")).unwrap_or_default();
                    if ui.add(egui::Button::new(RichText::new(format!("{}{best}", mode.name())).size(13.5)).min_size(Vec2::new(0.0, 34.0))).clicked() {
                        bridge = Some(mode);
                    }
                }
            });
            let _ = acc;
        });
        ui.add_space(12.0);
        if let Some(m) = bridge {
            self.start_bridge(m, false);
        }
        let mut duel = false;
        card(ui, "Minecraft practice: 1v1", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("Fight a bot on a platform over the void for 90 seconds, with Minecraft 1.8's combat rules: 3-block reach, knockback, sprint-hits and w-taps, a short invulnerability after each hit. Knock it off the edge for a kill.")).size(12.5).color(DIM()));
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(crate::app::i18n::s("Bot")).color(DIM()));
                let has_skin = self.skin_path().exists();
                for (id, name) in [("dummy", "Gray dummy"), ("character", "My character"), ("skin", "My skin")] {
                    if id == "skin" && !has_skin {
                        continue;
                    }
                    if ui.selectable_label(self.settings.mc.opponent == id, crate::app::i18n::s(name)).clicked() {
                        self.settings.mc.opponent = id.into();
                        self.save_settings();
                    }
                }
                ui.add_space(12.0);
                ui.label(RichText::new(crate::app::i18n::s("Difficulty")).color(DIM()));
                for (d, name) in [(0u8, "Easy"), (1, "Normal"), (2, "Hard")] {
                    if ui.selectable_label(self.settings.mc.difficulty == d, crate::app::i18n::s(name)).clicked() {
                        self.settings.mc.difficulty = d;
                        self.save_settings();
                    }
                }
            });
            ui.horizontal(|ui| {
                if primary(ui, "Start 1v1", acc).clicked() {
                    duel = true;
                }
                if secondary(ui, "Add my skin…").clicked() {
                    if let Some(p) = super::pages::dialog("open", "Minecraft skin (*.png)|*.png", "") {
                        match std::fs::read(&p) {
                            Ok(b) => self.add_skin(&b),
                            Err(e) => self.toast(e.to_string(), BAD),
                        }
                    }
                }
            });
            ui.label(RichText::new(crate::app::i18n::s("Your skin: a 64x64 Minecraft skin PNG. Pick it here or drop it onto the window.")).size(11.5).color(FAINT()));
        });
        ui.add_space(12.0);
        if duel {
            self.start_duel(false);
        }
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(self.training.skill_filter.is_none(), crate::app::i18n::s("All")).clicked() {
                self.training.skill_filter = None;
            }
            for (i, sk) in skills.iter().enumerate() {
                if ui.selectable_label(self.training.skill_filter == Some(i), RichText::new(super::i18n::t(sk.name)).color(category_color(sk.category))).clicked() {
                    self.training.skill_filter = Some(i);
                }
            }
        });
        ui.add_space(8.0);
        let mut pick = None;
        let cols = 3;
        let gap = 14.0;
        let w = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32).max(220.0);
        let shown: Vec<&tr::Skill> = skills.iter().enumerate().filter(|(i, _)| self.training.skill_filter.map(|f| f == *i).unwrap_or(true)).map(|(_, s)| s).collect();
        let t = ui.ctx().input(|i| i.time);
        for row in shown.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for sk in row {
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 120.0), Sense::hover());
                        let moving = resp.hovered();
                        preview(ui.painter(), rect, &sk.levels[1], if moving { t } else { 0.6 }, category_color(sk.category));
                        if moving {
                            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
                        }
                        ui.add_space(6.0);
                        ui.label(RichText::new(sk.category).size(11.0).strong().color(category_color(sk.category)));
                        ui.label(RichText::new(super::i18n::t(sk.name)).font(strong_font(16.0)));
                        ui.label(RichText::new(super::i18n::t(sk.about)).size(12.0).color(DIM()));
                        ui.horizontal(|ui| {
                            for lvl in &sk.levels {
                                let st = p.stars.get(&lvl.id).copied().unwrap_or(0);
                                let label = lvl.name.rsplit(" · ").next().unwrap_or("").to_string();
                                let b = ui.add(egui::Button::new(RichText::new(format!("{label} {}", "★".repeat(st as usize))).size(12.5)).min_size(Vec2::new(0.0, 28.0)));
                                if b.clicked() {
                                    pick = Some(lvl.clone());
                                }
                            }
                        });
                        ui.add_space(14.0);
                    });
                }
            });
        }
        if let Some(s) = pick {
            self.training.show_last = false;
            self.training.detail = Some(s);
        }
        self.exercise_window(ui.ctx());
    }

    // ------------------------------------------------------------------ daily challenge

    pub fn page_challenge(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Daily challenges", "Five new rounds every day, the same targets for everyone all day. Play at least one daily to keep your streak; finish all five for a bonus.");
        let day = today();
        let set = tr::daily_set(day);
        let p = self.progress().clone();
        let done = tr::dailies_done(&p.history, day);
        let n_done = done.iter().filter(|d| **d).count();
        let mut play: Option<tr::Scenario> = None;
        card(ui, &format!("{} {}", crate::app::i18n::t("Today,"), tr::date_of(day)), |ui| {
            ui.horizontal(|ui| {
                let streak = if p.last_daily >= day - 1 { p.streak } else { 0 };
                icons::show(ui, Icon::Flame, 20.0, if streak > 0 { Color32::from_rgb(255, 140, 60) } else { FAINT() });
                ui.label(RichText::new(format!("{streak} {}", crate::app::i18n::t("day streak"))).font(strong_font(16.0)));
                ui.add_space(16.0);
                ui.label(RichText::new(format!("{n_done} / {} {}", tr::DAILY_COUNT, crate::app::i18n::t("done today"))).font(strong_font(16.0)).color(if n_done == tr::DAILY_COUNT { GOOD } else { acc }));
            });
            progress_bar(ui, n_done as f32 / tr::DAILY_COUNT as f32, &if n_done == tr::DAILY_COUNT { crate::app::i18n::t("All five done: +100 XP bonus").to_string() } else { format!("{} {}", tr::DAILY_COUNT - n_done, crate::app::i18n::t("left for the +100 XP bonus")) }, acc);
        });
        ui.add_space(10.0);
        let w = ((ui.available_width() - 2.0 * 12.0) / 3.0 - 1.0).max(220.0);
        for row in set.chunks(3) {
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                for s in row {
                    let k = set.iter().position(|x| x.id == s.id).unwrap_or(0);
                    let runs: Vec<f64> = p.history.iter().filter(|h| h.scenario == s.id).map(|h| h.score).collect();
                    let best = runs.iter().cloned().fold(0.0, f64::max);
                    ui.allocate_ui(Vec2::new(w, 250.0), |ui| {
                        egui::Frame::none().fill(card_fill()).rounding(12.0).stroke(Stroke::new(if done[k] { 1.5 } else { 1.0 }, if done[k] { see_through(GOOD, 0.7) } else { LINE() })).inner_margin(egui::Margin::same(12.0)).show(ui, |ui| {
                            ui.set_width(w - 26.0);
                            // Top to bottom inside the card (the row around it lays out sideways).
                            ui.vertical(|ui| {
                            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w - 26.0, 110.0), Sense::click());
                            preview(ui.painter(), rect, s, 0.6, category_color(category_of(s)));
                            if done[k] {
                                ui.painter().circle_filled(rect.right_top() + Vec2::new(-14.0, 14.0), 10.0, GOOD);
                                ui.painter().text(rect.right_top() + Vec2::new(-14.0, 14.0), egui::Align2::CENTER_CENTER, "✔", egui::FontId::proportional(12.0), Color32::BLACK);
                            }
                            ui.add_space(6.0);
                            ui.label(RichText::new(&s.name).font(strong_font(15.0)));
                            ui.label(RichText::new(s.summary()).size(12.0).color(DIM()));
                            ui.label(RichText::new(if runs.is_empty() { crate::app::i18n::t("Not played yet").to_string() } else { format!("{} {best:.0} · {} {}", crate::app::i18n::t("Best"), runs.len(), crate::app::i18n::t("tries")) }).size(12.0).color(if runs.is_empty() { FAINT() } else { acc }));
                            ui.add_space(4.0);
                            let label = if done[k] { "Play again" } else { "Play" };
                            if primary(ui, label, acc).clicked() || resp.clicked() {
                                play = Some(s.clone());
                            }
                            });
                        });
                    });
                }
            });
            ui.add_space(12.0);
        }
        card(ui, "Last 7 days", |ui| {
            ui.horizontal(|ui| {
                for k in (0..7).rev() {
                    let dd = day - k;
                    let n = tr::dailies_done(&p.history, dd).iter().filter(|d| **d).count();
                    egui::Frame::none().fill(if n > 0 { see_through(acc, 0.08 + 0.04 * n as f32) } else { WELL() }).rounding(8.0).inner_margin(egui::Margin::symmetric(12.0, 8.0)).show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new(&tr::date_of(dd)[5..]).size(11.0).color(DIM()));
                            ui.label(RichText::new(format!("{n}/{}", tr::DAILY_COUNT)).font(strong_font(15.0)));
                        });
                    });
                }
            });
        });
        if let Some(s) = play {
            self.start_scenario(s);
        }
        self.exercise_window(ui.ctx());
    }

    // ------------------------------------------------------------------ league

    pub fn page_league(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "League", "A weekly league: every round you play earns points (score plus a bonus per star). Reach the goal to move up a league; play a little every week to stay.");
        let day = today();
        let week = tr::week_of(day);
        {
            let p = self.progress();
            p.settle_league(week);
        }
        let p = self.progress().clone();
        let level = p.league.level.min(tr::LEAGUES.len() - 1);
        let (stay, up) = tr::league_goals(level);
        let days_left = 7 - (day + 3).rem_euclid(7);
        card(ui, tr::LEAGUES[level], |ui| {
            ui.label(RichText::new(format!("{days_left} {}", crate::app::i18n::t("day(s) left this week"))).size(12.5).color(DIM()));
            if !p.league.last_result.is_empty() {
                ui.label(RichText::new(&p.league.last_result).size(12.5).color(acc));
            }
            ui.add_space(8.0);
            let pts = p.league.points;
            let goal = if level + 1 < tr::LEAGUES.len() { up } else { up.max(pts) };
            progress_bar(ui, (pts / goal).clamp(0.0, 1.0) as f32, &format!("{pts:.0} / {goal:.0}"), acc);
            ui.add_space(4.0);
            let line = if level + 1 >= tr::LEAGUES.len() {
                crate::app::i18n::t("Top league. Keep playing to stay here.").to_string()
            } else if pts >= up {
                format!("{} {}", crate::app::i18n::t("Goal reached: you move up to"), tr::LEAGUES[level + 1])
            } else {
                format!("{:.0} {} {}", up - pts, crate::app::i18n::t("more points to move up to"), tr::LEAGUES[level + 1])
            };
            ui.label(RichText::new(line).strong());
            if level > 0 && pts < stay {
                ui.label(RichText::new(format!("{} {stay:.0} {}", crate::app::i18n::t("Get"), crate::app::i18n::t("points this week to stay in this league."))).size(12.5).color(WARN));
            }
            ui.add_space(8.0);
            // The ladder of leagues, yours marked.
            ui.horizontal_wrapped(|ui| {
                for (i, name) in tr::LEAGUES.iter().enumerate() {
                    let col = if i == level { acc } else if i < level { DIM() } else { FAINT() };
                    ui.label(RichText::new(name.trim_end_matches(" league")).color(col).strong());
                    if i + 1 < tr::LEAGUES.len() {
                        ui.label(RichText::new("›").color(FAINT()));
                    }
                }
            });
        });
        ui.add_space(12.0);
        card(ui, "Friends this week", |ui| {
            if self.account.session.is_none() {
                ui.label(RichText::new(crate::app::i18n::t("Sign in and add friends to see their points this week next to yours. Only real players you're friends with show up here.")).color(DIM()));
                if primary(ui, "Sign in or create an account", acc).clicked() {
                    self.open_account_screen(false);
                }
                return;
            }
            let lo = &self.league_online;
            if !lo.loaded {
                ui.label(RichText::new(crate::app::i18n::t("Loading…")).color(DIM()));
                return;
            }
            if let Some(e) = &lo.error {
                ui.label(RichText::new(format!("{} {e}", crate::app::i18n::t("Couldn't load the friends league:"))).color(WARN));
            }
            let rows = lo.rows.clone();
            egui::Grid::new("league").num_columns(4).spacing([28.0, 6.0]).show(ui, |ui| {
                for h in ["PLACE", "PLAYER", "LEAGUE", "POINTS"] {
                    ui.label(RichText::new(crate::app::i18n::s(h)).size(11.0).color(FAINT()));
                }
                ui.end_row();
                for (i, r) in rows.iter().enumerate() {
                    let col = if r.me { acc } else { TEXT() };
                    ui.label(RichText::new(format!("{}", i + 1)).color(if i < 3 && r.points > 0 { GOOD } else { DIM() }).strong());
                    ui.label(RichText::new(if r.me { format!("{} ({})", r.username, crate::app::i18n::t("you")) } else { r.username.clone() }).color(col).strong());
                    ui.label(RichText::new(tr::LEAGUES[(r.level as usize).min(tr::LEAGUES.len() - 1)].trim_end_matches(" league")).color(DIM()));
                    ui.label(RichText::new(format!("{}", r.points)).color(col));
                    ui.end_row();
                }
            });
            if rows.iter().filter(|r| !r.me).count() == 0 {
                ui.add_space(6.0);
                ui.label(RichText::new(crate::app::i18n::t("No friends yet. Add friends by username and they show up here.")).color(DIM()));
                if secondary(ui, "Find friends").clicked() {
                    self.page = super::Page::Friends;
                }
            }
            ui.add_space(4.0);
            ui.label(RichText::new(crate::app::i18n::t("Points come from each player's own PC: a friendly table, not a ranked one.")).size(11.5).color(FAINT()));
        });
    }

    // ------------------------------------------------------------------ stats & progress

    pub fn page_stats(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Stats & progress", "Every round you played, your bests, and where your first clicks land.");
        let p = self.progress().clone();
        let mut ids: Vec<(String, String)> = Vec::new();
        for h in &p.history {
            if !ids.iter().any(|(i, _)| *i == h.scenario) {
                ids.push((h.scenario.clone(), h.name.clone()));
            }
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(crate::app::i18n::s("Exercise")).color(DIM()));
            let cur = ids.iter().find(|(i, _)| *i == self.training.stats_filter).map(|(_, n)| n.clone()).unwrap_or("All exercises".into());
            egui::ComboBox::from_id_salt("stats-filter").selected_text(cur).width(280.0).show_ui(ui, |ui| {
                if ui.selectable_label(self.training.stats_filter.is_empty(), crate::app::i18n::s("All exercises")).clicked() {
                    self.training.stats_filter.clear();
                }
                for (i, n) in &ids {
                    if ui.selectable_label(self.training.stats_filter == *i, crate::app::i18n::s(n)).clicked() {
                        self.training.stats_filter = i.clone();
                    }
                }
            });
            if !self.training.stats_filter.is_empty() {
                if let Some(s) = Progress::find(&self.training.stats_filter) {
                    if ui.button(crate::app::i18n::s("Open exercise")).clicked() {
                        self.training.show_last = false;
                        self.training.detail = Some(s);
                    }
                }
            }
        });
        ui.add_space(8.0);
        let f = &self.training.stats_filter;
        let runs: Vec<&tr::Record> = p.history.iter().filter(|h| f.is_empty() || h.scenario == *f).collect();
        if runs.is_empty() {
            card(ui, "No rounds yet", |ui| {
                ui.label(RichText::new(crate::app::i18n::s("Play a level on the training path or a skill exercise; your numbers show up here.")).color(DIM()));
            });
            self.exercise_window(ui.ctx());
            return;
        }
        let flicks: Vec<&&tr::Record> = runs.iter().filter(|r| r.mode == Mode::Flick).collect();
        let avg = |v: &dyn Fn(&tr::Record) -> f64, list: &[&&tr::Record]| if list.is_empty() { 0.0 } else { list.iter().map(|r| v(r)).sum::<f64>() / list.len() as f64 };
        let mut items = vec![
            ("Rounds", format!("{}", runs.len()), format!("{:.0} min trained", runs.iter().map(|r| r.seconds).sum::<f64>() / 60.0), TEXT()),
            ("Best score", format!("{:.0}", runs.iter().map(|r| r.score).fold(0.0, f64::max)), "points".to_string(), acc),
            ("Average", format!("{:.0}", runs.iter().map(|r| r.score).sum::<f64>() / runs.len() as f64), "points".to_string(), TEXT()),
        ];
        if !flicks.is_empty() {
            items.push(("Accuracy", format!("{:.0}%", avg(&|r| r.first_hit, &flicks) * 100.0), "first-click hits".into(), TEXT()));
            items.push(("Time to hit", format!("{:.2} s", avg(&|r| r.time, &flicks)), "per target".into(), TEXT()));
            items.push(("Overshoot", format!("{:.0}%", avg(&|r| r.overshoot, &flicks) * 100.0), "past the target".into(), WARN));
            items.push(("Undershoot", format!("{:.0}%", avg(&|r| r.undershoot, &flicks) * 100.0), "short of it".into(), WARN));
        }
        stat_row(ui, &items);
        ui.add_space(10.0);
        best_time_card(ui, &p.history, acc);
        ui.add_space(10.0);
        ui.columns(2, |cols| {
            card(&mut cols[0], "Score over your last rounds", |ui| {
                let vals: Vec<f64> = runs.iter().rev().take(40).rev().map(|r| r.score).collect();
                line_chart(ui, &vals, 160.0, acc);
            });
            card(&mut cols[1], "Where first clicks land (along the flick)", |ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 160.0), Sense::hover());
                let pa = ui.painter();
                pa.rect_filled(rect, 8.0, WELL());
                let c = rect.center();
                // Same scale both ways (degrees), so a round cloud means even errors.
                let scale = ((rect.height() * 0.5 - 12.0) / 3.5).max(4.0);
                for deg in 1..=3 {
                    pa.circle_stroke(c, scale * deg as f32, Stroke::new(1.0, see_through(LINE(), if deg == 1 { 1.0 } else { 0.5 })));
                    pa.text(c + Vec2::new(scale * deg as f32 + 3.0, -2.0), egui::Align2::LEFT_BOTTOM, format!("{deg}°"), egui::FontId::proportional(9.5), FAINT());
                }
                pa.line_segment([Pos2::new(rect.left() + 10.0, c.y), Pos2::new(rect.right() - 10.0, c.y)], Stroke::new(1.0, see_through(LINE(), 0.6)));
                pa.text(Pos2::new(rect.right() - 12.0, rect.top() + 10.0), egui::Align2::RIGHT_TOP, "past the target →", egui::FontId::proportional(10.5), FAINT());
                pa.text(Pos2::new(rect.left() + 12.0, rect.top() + 10.0), egui::Align2::LEFT_TOP, "← short of it", egui::FontId::proportional(10.5), FAINT());
                for (along, across) in p.offsets.iter().rev().take(300) {
                    let q = c + Vec2::new(along.clamp(-6.0, 6.0) * scale, -across.clamp(-3.4, 3.4) * scale);
                    pa.circle_filled(q, 2.2, see_through(acc, 0.55));
                }
            });
        });
        ui.add_space(10.0);
        card(ui, "Recent rounds", |ui| {
            egui::Grid::new("recent").num_columns(4).spacing([28.0, 4.0]).show(ui, |ui| {
                for h in ["DATE", "EXERCISE", "SCORE", "STARS"] {
                    ui.label(RichText::new(h).size(11.0).color(FAINT()));
                }
                ui.end_row();
                for r in runs.iter().rev().take(15) {
                    ui.label(RichText::new(tr::date_of(r.day)).color(DIM()));
                    ui.label(&r.name);
                    ui.label(RichText::new(format!("{:.0}", r.score)).color(acc));
                    ui.label(RichText::new("★".repeat(r.stars as usize)).color(star_color(3)));
                    ui.end_row();
                }
            });
        });
        self.exercise_window(ui.ctx());
    }
}

/// Stats: the time of day you aim best, or how many rounds are still missing to say it.
fn best_time_card(ui: &mut egui::Ui, history: &[tr::Record], acc: Color32) {
    use aimjuster::core::insights::{best_time, BestTime, PARTS, PART_ROUNDS};
    let name = |i: usize| crate::app::i18n::s(["Morning", "Afternoon", "Evening", "Night"][i]);
    let hours = |i: usize| format!("{}:00-{}:00", PARTS[i].1, PARTS[i].2);
    card(ui, "Your best time of day", |ui| match best_time(history) {
        BestTime::Best { part, percent } => {
            ui.label(RichText::new(format!("{} ({}): +{percent}%", name(part), hours(part))).font(strong_font(20.0)).color(acc));
            ui.label(RichText::new(crate::app::i18n::s("Compared with the rest of your day, on the same exercises.")).size(12.5).color(DIM()));
        }
        BestTime::Same => {
            ui.label(RichText::new(crate::app::i18n::s("You aim about equally well all day.")).color(DIM()));
        }
        BestTime::NeedMore(n) => {
            ui.label(RichText::new(format!("{} {PART_ROUNDS} {}", crate::app::i18n::t("Needs"), crate::app::i18n::t("rounds in two parts of the day, on three different days each. So far:"))).size(12.5).color(DIM()));
            ui.horizontal_wrapped(|ui| {
                for (i, k) in n.iter().enumerate() {
                    ui.label(RichText::new(format!("{} {}", name(i), k)).size(13.0).color(if *k >= PART_ROUNDS { GOOD } else { FAINT() }));
                    ui.add_space(10.0);
                }
            });
        }
    });
}

/// A made-up week of rounds for the screenshot tour, so the pages show real numbers (never saved).
pub fn sample_progress() -> Progress {
    let mut p = Progress::default();
    let today = today();
    let mut seed: u64 = 7;
    let mut rnd = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f64) / (1u64 << 31) as f64
    };
    let play = |p: &mut Progress, s: &Scenario, day: i64, skill: f64, rnd: &mut dyn FnMut() -> f64| {
        let par = s.par_time();
        let r = match s.mode {
            Mode::Flick => {
                let offsets: Vec<(f32, f32)> = (0..s.targets.max(1)).map(|_| (((rnd() - 0.42) * 2.0 * s.radius_deg) as f32, ((rnd() - 0.5) * s.radius_deg) as f32)).collect();
                RoundResult { hits: s.targets, clicks: s.targets + 2, time: par / skill * (0.9 + 0.2 * rnd()), first_error: s.radius_deg * (0.5 + 0.6 * rnd()), first_hit: (0.7 + 0.25 * rnd()).min(1.0), on_target: 0.0, offsets }
            }
            Mode::Tracking => RoundResult { hits: 0, clicks: 0, time: 0.0, first_error: 0.0, first_hit: 0.0, on_target: (s.par_on_target() * skill * (0.9 + 0.2 * rnd())).min(0.98), offsets: vec![] },
        };
        let (score, stars, new_best) = p.record(s, &r, day);
        p.growth.on_round(&aimjuster::core::progression::RoundInfo { id: &s.id, name: &s.name, mode: s.mode, laser: s.hold_fire, score, stars, new_best, seconds: s.est_seconds(&r), day });
    };
    let levels = tr::path_levels();
    for (i, l) in levels.iter().take(11).enumerate() {
        for k in 0..3 {
            play(&mut p, l, today - 6 + (i as i64 % 7), 0.85 + 0.12 * k as f64 + 0.05 * (i % 3) as f64, &mut rnd);
        }
    }
    for sk in tr::skills().iter().take(5) {
        for k in 0..4 {
            play(&mut p, &sk.levels[1], today - 4 + k, 0.9 + 0.06 * k as f64, &mut rnd);
        }
    }
    for r in tr::rank_rounds() {
        play(&mut p, &r, today - 1, 1.0, &mut rnd);
    }
    for d in (today - 4)..today {
        play(&mut p, &tr::daily(d), d, 1.0, &mut rnd);
    }
    // Placements and a few ranked matches, so the Ranked page and the rewards show real numbers.
    // The hour of each round, evenings a little better, for "Your best time of day".
    for (i, r) in p.history.iter_mut().enumerate() {
        r.hour = Some([9, 15, 20][i % 3]);
        r.score *= [0.97, 0.96, 1.07][i % 3];
    }
    for k in 0..9 {
        let m = aimjuster::core::progression::ranked_match(p.growth.ranked.matches);
        play(&mut p, &m, today, 1.05 + 0.03 * (k % 3) as f64, &mut rnd);
    }
    p
}
