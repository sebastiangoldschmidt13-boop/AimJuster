// SPDX-License-Identifier: MIT
//! 3D flick tester: a perspective room you look around in with your mouse at your exact game
//! sensitivity (degrees per count from your game settings), with your active preset and flick
//! curve applied like the driver would. Sphere targets appear around you; flick and click. It
//! measures time to hit, accuracy and how far the first click landed from the target.
//! Raw mouse input, the driver held neutral while it runs (the test applies your settings itself).

use super::rawinput::RawCapture;
use super::theme::*;
use super::App;
use aimjuster::core::profile::{Profile, V2};
use aimjuster::core::rng::Rng;
use egui::{pos2, vec2, Color32, Pos2, RichText, Stroke};

const TARGETS: usize = 30;
const DIST: f64 = 10.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct V3 {
    x: f64,
    y: f64,
    z: f64,
}
impl V3 {
    fn new(x: f64, y: f64, z: f64) -> V3 {
        V3 { x, y, z }
    }
    fn dot(self, o: V3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    fn cross(self, o: V3) -> V3 {
        V3::new(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    fn scale(self, k: f64) -> V3 {
        V3::new(self.x * k, self.y * k, self.z * k)
    }
    fn sub(self, o: V3) -> V3 {
        V3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    fn add(self, o: V3) -> V3 {
        V3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
    fn normalized(self) -> V3 {
        let l = self.dot(self).sqrt().max(1e-9);
        self.scale(1.0 / l)
    }
}

/// Movement rounds: top strafe speed and the speed under which shots count (units a second).
const MOVE_MAX: f64 = 4.5;
const MOVE_STILL: f64 = MOVE_MAX * 0.34;
/// Zone rounds: the ring's radius (units; the floor is 12 across).
const ZONE_R: f64 = 1.3;

/// Direction for yaw (right +) and pitch (up +), degrees.
pub fn dir(yaw: f64, pitch: f64) -> V3 {
    let (y, p) = (yaw.to_radians(), pitch.to_radians());
    V3::new(y.sin() * p.cos(), p.sin(), y.cos() * p.cos())
}

/// (yaw, pitch) in degrees of a direction (the inverse of `dir`).
pub fn angles(v: V3) -> (f64, f64) {
    let l = v.dot(v).sqrt().max(1e-9);
    (v.x.atan2(v.z).to_degrees(), (v.y / l).clamp(-1.0, 1.0).asin().to_degrees())
}

/// Angle between two directions, degrees.
pub fn angle_between(a: V3, b: V3) -> f64 {
    (a.dot(b) / (a.dot(a).sqrt() * b.dot(b).sqrt())).clamp(-1.0, 1.0).acos().to_degrees()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArenaResult {
    pub hits: usize,
    pub clicks: usize,
    /// Mean seconds from a target appearing to hitting it.
    pub time: f64,
    /// Mean angle (degrees) between the crosshair and the target centre at the first click.
    pub first_error: f64,
    /// Share of first clicks that hit.
    pub first_hit: f64,
    /// Tracking rounds: share of the round the crosshair was on the target.
    pub on_target: f64,
    /// Where first clicks landed, measured along the flick (positive = past the target, i.e.
    /// overshoot; negative = short of it) and across it, degrees.
    pub offsets: Vec<(f32, f32)>,
}

/// What happened in the room this frame (the app plays sounds and rumble for these).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ArenaEvent {
    /// A target hit; `combo` = targets in a row hit with the first click.
    Hit { combo: u8 },
    /// A click that missed.
    Miss,
    /// The round ended with a result.
    Finished,
}

pub struct Arena {
    cap: RawCapture,
    yaw: f64,
    pitch: f64,
    target: (f64, f64),
    radius_deg: f64,
    shown_at: f64,
    first_click: Option<f64>,
    started: bool,
    rng: Rng,
    times: Vec<f64>,
    first_errors: Vec<f64>,
    first_hits: usize,
    clicks: usize,
    last_t: f64,
    profile: Profile,
    gain: aimjuster::core::flick::Gain,
    deg_per_count: f64,
    fov_h: f64,
    flash: f64,
    pub result: Option<ArenaResult>,
    grabbed: bool,
    /// A training round (None = the classic 30-target flick test).
    pub scenario: Option<aimjuster::core::training::Scenario>,
    offsets: Vec<(f32, f32)>,
    /// Where you looked when the current target appeared (start of the flick).
    spawn_view: (f64, f64),
    /// Tracking: target velocity (degrees per second), time on target, round start, last frame.
    vel: (f64, f64),
    on_time: f64,
    track_start: f64,
    last_frame: f64,
    track_centre: (f64, f64),
    /// The gun drawn in the corner (index into appearance::GUNS, 0 = none) and its hand. Only a
    /// look: it kicks on a click and never changes where a shot goes.
    pub gun: usize,
    pub left_hand: bool,
    last_shot: f64,
    /// Sounds and rumble to play (drained by the app every frame).
    pub events: Vec<ArenaEvent>,
    /// Hit marker, target pops and the combo counter.
    pub effects: bool,
    combo: u8,
    combo_t: f64,
    /// Targets just hit: where (yaw, pitch) and when, for the pop animation.
    pops: Vec<(f64, f64, f64)>,
    /// A simulated player instead of the mouse (screenshot tour and checks): it turns toward the
    /// target, clicks when on it, and misses every sixth click on purpose.
    pub sim: Option<SimAim>,
    /// When a training round's result appeared (it goes back to its page 0.8 s later).
    done_at: Option<f64>,
    /// The Blender-made gun frames (None = the simple drawn stand-in).
    pub sprites: Option<std::sync::Arc<super::gunsprites::GunSprites>>,
    /// How the room looks (Design page).
    pub look: aimjuster::core::store::RoomLook,
    /// Buttons held right now (laser trigger, scope).
    left_down: bool,
    right_down: bool,
    /// Movement rounds: where you stand, your strafe speed, shots taken while moving.
    pos: V3,
    strafe_v: f64,
    /// Zone rounds: forward / back speed (W / S), the ring's centre on the floor (x, z) and hits
    /// since it last moved.
    fwd_v: f64,
    zone: Option<(f64, f64)>,
    zone_hits: u32,
    pub zone_misses: u32,
    /// Moving flick targets: where the target sways around, and which way it went first.
    drift_base: f64,
    drift_sign: f64,
    move_last: f64,
    pub moving_shots: u32,
    /// Health target: health left (seconds of beam) and targets broken.
    hp_left: f64,
    pub broken: u32,
    /// Live coach: on, the first clicks so far, when moving shots happened, the tip showing and
    /// since when, and tracking's on-target time sampled each frame (time, on-target seconds).
    pub live_coach: bool,
    coach_shots: Vec<aimjuster::core::livecoach::Shot>,
    coach_moving: Vec<f64>,
    coach_tip: Option<(aimjuster::core::livecoach::Tip, f64)>,
    coach_track: Vec<(f64, f64)>,
    /// Ghost crosshair: best you on this round (replayed) and this run (recorded), on rounds with
    /// fixed targets only.
    pub ghost: Option<aimjuster::core::ghost::Ghost>,
    pub run_ghost: aimjuster::core::ghost::Ghost,
    pub record_ghost: bool,
    /// Whose ghost it is: a friend's name from their link (None = your own best run).
    pub ghost_name: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SimAim {
    t0: f64,
    last: f64,
    next_click: f64,
    clicks: u32,
}

impl Arena {
    pub fn new(profile: Profile, gain: aimjuster::core::flick::Gain, deg_per_count: f64, fov_h: f64, target_size: f64, seed: u64) -> Result<Arena, String> {
        Arena::with_scenario(profile, gain, deg_per_count, fov_h, target_size, seed, None)
    }

    /// A training round: targets, size, spread and mode come from the scenario.
    pub fn with_scenario(profile: Profile, gain: aimjuster::core::flick::Gain, deg_per_count: f64, fov_h: f64, target_size: f64, seed: u64, scenario: Option<aimjuster::core::training::Scenario>) -> Result<Arena, String> {
        let cap = RawCapture::start()?;
        let seed = scenario.as_ref().and_then(|s| s.seed).unwrap_or(seed);
        let radius = scenario.as_ref().map(|s| s.radius_deg).unwrap_or((1.1 * target_size).clamp(0.4, 4.0));
        let mut a = Arena {
            cap,
            yaw: 0.0,
            pitch: 0.0,
            target: (0.0, 0.0),
            radius_deg: radius,
            shown_at: 0.0,
            first_click: None,
            started: false,
            rng: Rng::new(seed),
            times: Vec::new(),
            first_errors: Vec::new(),
            first_hits: 0,
            clicks: 0,
            last_t: super::rawinput::now(),
            profile,
            gain,
            deg_per_count,
            fov_h: fov_h.clamp(60.0, 130.0),
            flash: 0.0,
            result: None,
            grabbed: false,
            scenario,
            offsets: Vec::new(),
            spawn_view: (0.0, 0.0),
            vel: (0.0, 0.0),
            on_time: 0.0,
            track_start: 0.0,
            last_frame: 0.0,
            track_centre: (0.0, 0.0),
            gun: 1,
            left_hand: false,
            last_shot: -10.0,
            events: Vec::new(),
            effects: true,
            combo: 0,
            combo_t: -10.0,
            pops: Vec::new(),
            sim: None,
            done_at: None,
            sprites: None,
            look: aimjuster::core::store::RoomLook::default(),
            left_down: false,
            right_down: false,
            pos: V3::new(0.0, 0.0, 0.0),
            strafe_v: 0.0,
            fwd_v: 0.0,
            zone: None,
            zone_hits: 0,
            zone_misses: 0,
            drift_base: 0.0,
            drift_sign: 1.0,
            move_last: 0.0,
            moving_shots: 0,
            hp_left: 0.0,
            broken: 0,
            live_coach: true,
            coach_shots: Vec::new(),
            coach_moving: Vec::new(),
            coach_tip: None,
            coach_track: Vec::new(),
            ghost: None,
            run_ghost: Default::default(),
            record_ghost: false,
            ghost_name: None,
        };
        a.spawn(super::rawinput::now());
        Ok(a)
    }

    fn sim_step(&mut self, now: f64) -> Vec<super::rawinput::RawEvent> {
        let Some(mut s) = self.sim.take() else { return vec![] };
        if s.t0 == 0.0 {
            s.t0 = now;
            s.last = now;
        }
        let dt = (now - s.last).clamp(0.0, 0.05);
        s.last = now;
        let click = |t: f64| super::rawinput::RawEvent { t, dx: 0, dy: 0, buttons: 0x0001, device: 1 };
        let mut out = vec![];
        if !self.started {
            if now - s.t0 > 0.4 {
                out.push(click(now));
            }
        } else if self.result.is_none() {
            if self.scenario.as_ref().map(|s| s.scope).unwrap_or(false) && !self.right_down {
                out.push(super::rawinput::RawEvent { t: now, dx: 0, dy: 0, buttons: 0x0004, device: 1 });
            }
            let k = (dt * if self.tracking() { 7.0 } else { 9.0 }).min(1.0);
            // Aim from where you stand (you move in movement rounds).
            let (mut ty, mut tp) = angles(self.target_dir());
            if self.tracking() {
                // Lead a moving target by what the smoothing would lose (speed / rate), like a
                // player following it, instead of trailing just outside it.
                ty += self.vel.0 / 7.0;
                tp += self.vel.1 / 7.0;
            }
            let mut dy = ty - self.yaw;
            while dy > 180.0 {
                dy -= 360.0;
            }
            while dy < -180.0 {
                dy += 360.0;
            }
            self.yaw += dy * k;
            self.pitch += (tp - self.pitch) * k;
            // In movement rounds it shoots only once it has stopped (counter-strafed), like a
            // good player; every 6th click is still a miss on purpose.
            let still = !self.moving_round() || ((self.strafe_v * self.strafe_v + self.fwd_v * self.fwd_v).sqrt() <= MOVE_STILL && self.in_zone());
            if !self.tracking() {
                let err = angle_between(dir(self.yaw, self.pitch), self.target_dir());
                if now >= s.next_click && err < self.radius_deg * 0.7 && still {
                    s.clicks += 1;
                    if s.clicks % 6 == 0 {
                        // A miss on purpose: the click lands past the target (exercises misses
                        // and the streak reset); the next frames come back and hit.
                        self.yaw += self.radius_deg * 2.5;
                    }
                    out.push(click(now));
                    s.next_click = now + 0.12;
                }
            }
        }
        self.sim = Some(s);
        out
    }

    fn targets(&self) -> usize {
        self.scenario.as_ref().map(|s| s.targets.max(1)).unwrap_or(TARGETS)
    }

    /// One line for the screenshot tour's log (where a simulated round is).
    pub fn debug_state(&self) -> String {
        format!("started {} result {} hits {} on {:.2}s target ({:.1},{:.1}) view ({:.1},{:.1})", self.started, self.result.is_some(), self.times.len(), self.on_time, self.target.0, self.target.1, self.yaw, self.pitch)
    }

    /// Direction from where you stand to the target (you move in movement rounds).
    fn target_dir(&self) -> V3 {
        dir(self.target.0, self.target.1).scale(DIST).sub(self.pos).normalized()
    }

    fn zone_round(&self) -> bool {
        self.scenario.as_ref().map(|s| s.zone).unwrap_or(false)
    }

    /// A new place for the ring: on the floor, at least 3 units from where you stand.
    fn move_zone(&mut self) {
        for _ in 0..20 {
            let (x, z) = (self.rng.range(-5.0, 5.0), self.rng.range(-5.0, 5.0));
            if ((x - self.pos.x).powi(2) + (z - self.pos.z).powi(2)).sqrt() >= 3.0 {
                self.zone = Some((x, z));
                return;
            }
        }
        self.zone = Some((-self.pos.x.signum() * 3.5, -self.pos.z.signum() * 3.5));
    }

    fn in_zone(&self) -> bool {
        self.zone.map(|(x, z)| ((x - self.pos.x).powi(2) + (z - self.pos.z).powi(2)).sqrt() <= ZONE_R).unwrap_or(true)
    }

    fn moving_round(&self) -> bool {
        self.scenario.as_ref().map(|s| s.movement).unwrap_or(false)
    }

    fn tracking(&self) -> bool {
        self.scenario.as_ref().map(|s| s.mode == aimjuster::core::training::Mode::Tracking).unwrap_or(false)
    }

    fn spawn(&mut self, t: f64) {
        // Somewhere around where you look: 8° up to 40% of your field of view away, or the
        // scenario's distance and direction spread.
        let (min, max, vertical) = match &self.scenario {
            Some(s) => (s.min_deg, s.max_deg, s.vertical),
            None => (8.0, (self.fov_h * 0.4).max(12.0), 1.0),
        };
        (self.target, self.drift_sign) = aimjuster::core::training::flick_target(&mut self.rng, min, max, vertical, (self.yaw, self.pitch));
        self.drift_base = self.target.0;
        self.spawn_view = (self.yaw, self.pitch);
        self.shown_at = t;
        self.first_click = None;
    }

    /// Screenshot tour: a running test with a target in view.
    pub fn tour_start(&mut self) {
        self.started = true;
        self.yaw = 20.0;
        self.pitch = 4.0;
        self.target = (34.0, 9.0);
        self.times = vec![0.41, 0.38, 0.45, 0.36, 0.40];
    }

    pub fn release(&mut self, ctx: &egui::Context) {
        if self.grabbed {
            self.grabbed = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(egui::CursorGrab::None));
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(true));
        }
    }

    /// One frame. Returns true when the test ends (finished or Esc).
    pub fn ui(&mut self, ui: &mut egui::Ui, acc: Color32) -> bool {
        let ctx = ui.ctx().clone();
        ctx.request_repaint();
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.release(&ctx);
            return true;
        }
        if !self.grabbed && self.result.is_none() && self.sim.is_none() {
            self.grabbed = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(egui::CursorGrab::Confined));
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(false));
        }
        let now = super::rawinput::now();
        // Mouse: your preset and curve, then your game's degrees per count (or the simulated
        // player, which turns the view itself and only sends clicks).
        let mut evs = self.cap.drain();
        if self.sim.is_some() {
            evs = self.sim_step(now);
        }
        for e in evs {
            if e.device == 0 {
                continue;
            }
            let dt_ms = ((e.t - self.last_t) * 1000.0).clamp(0.05, 50.0);
            self.last_t = e.t;
            if e.dx != 0 || e.dy != 0 {
                let d = self.gain.apply(&self.profile, V2::new(e.dx as f64, e.dy as f64), dt_ms);
                self.yaw += d.x * self.deg_per_count;
                self.pitch = (self.pitch - d.y * self.deg_per_count).clamp(-89.0, 89.0);
            }
            if e.buttons & 0x0002 != 0 {
                self.left_down = false;
            }
            if e.buttons & 0x0004 != 0 {
                self.right_down = true;
            }
            if e.buttons & 0x0008 != 0 {
                self.right_down = false;
            }
            if e.buttons & 0x0001 != 0 {
                self.left_down = true;
            }
            if e.buttons & 0x0001 != 0 && self.result.is_none() {
                if !self.started {
                    self.started = true;
                    if self.tracking() {
                        // The target starts a little ahead and wanders around this spot.
                        self.track_centre = (self.yaw, self.pitch.clamp(-20.0, 20.0));
                        self.target = (self.yaw + 6.0, self.pitch);
                        let sp = self.scenario.as_ref().map(|s| s.speed_deg).unwrap_or(20.0);
                        self.vel = (sp, 0.0);
                        self.track_start = e.t;
                        self.last_frame = e.t;
                    } else {
                        self.spawn(e.t);
                    }
                    continue;
                }
                self.last_shot = e.t;
                if self.tracking() {
                    continue; // tracking needs no clicks
                }
                // Movement: a shot while still sliding doesn't count (counter-strafe first).
                let speed = (self.strafe_v * self.strafe_v + self.fwd_v * self.fwd_v).sqrt();
                if self.zone_round() && !self.in_zone() && !self.tracking() {
                    self.clicks += 1;
                    self.zone_misses += 1;
                    self.combo = 0;
                    self.events.push(ArenaEvent::Miss);
                    continue;
                }
                if self.moving_round() && speed > MOVE_STILL && !self.tracking() {
                    self.clicks += 1;
                    self.moving_shots += 1;
                    self.coach_moving.push(e.t);
                    self.combo = 0;
                    self.events.push(ArenaEvent::Miss);
                    continue;
                }
                // Quickscope: a shot without the scope up doesn't count (a miss).
                if self.scenario.as_ref().map(|s| s.scope).unwrap_or(false) && !self.right_down {
                    self.clicks += 1;
                    self.combo = 0;
                    self.events.push(ArenaEvent::Miss);
                    continue;
                }
                self.clicks += 1;
                let err = angle_between(dir(self.yaw, self.pitch), self.target_dir());
                let hit = err <= self.radius_deg;
                // Whether this is the first click on this target (for the streak).
                let first = self.first_click.is_none();
                if self.first_click.is_none() {
                    self.first_click = Some(err);
                    self.first_errors.push(err);
                    // Along / across the flick from where it started to the target.
                    let v = (self.target.0 - self.spawn_view.0, self.target.1 - self.spawn_view.1);
                    let c = (self.yaw - self.spawn_view.0, self.pitch - self.spawn_view.1);
                    let vl = (v.0 * v.0 + v.1 * v.1).sqrt().max(1e-6);
                    let along = (c.0 * v.0 + c.1 * v.1) / vl - vl;
                    let across = (v.0 * c.1 - v.1 * c.0) / vl;
                    self.offsets.push((along as f32, across as f32));
                    let r = self.radius_deg.max(0.05);
                    self.coach_shots.push(aimjuster::core::livecoach::Shot { along: (along / r) as f32, across: (across / r) as f32, hit });
                    if hit {
                        self.first_hits += 1;
                    }
                }
                if hit {
                    // A streak of first-click hits (a hit after a miss starts again at 1).
                    self.combo = if first { self.combo.saturating_add(1) } else { 1 };
                    self.combo_t = e.t;
                    self.events.push(ArenaEvent::Hit { combo: self.combo.saturating_sub(1) });
                    self.pops.push((self.target.0, self.target.1, e.t));
                    if self.record_ghost {
                        self.run_ghost.finish(self.times.len(), (e.t - self.shown_at) as f32, (self.yaw - self.target.0) as f32, (self.pitch - self.target.1) as f32);
                    }
                    self.times.push(e.t - self.shown_at);
                    self.flash = e.t;
                    if self.zone_round() {
                        self.zone_hits += 1;
                        if self.zone_hits % 3 == 0 {
                            self.move_zone();
                        }
                    }
                    if self.times.len() >= self.targets() {
                        let n = self.times.len() as f64;
                        self.result = Some(ArenaResult { hits: self.times.len(), clicks: self.clicks, time: self.times.iter().sum::<f64>() / n, first_error: self.first_errors.iter().sum::<f64>() / self.first_errors.len().max(1) as f64, first_hit: self.first_hits as f64 / self.first_errors.len().max(1) as f64, on_target: 0.0, offsets: std::mem::take(&mut self.offsets) });
                        self.events.push(ArenaEvent::Finished);
                        self.release(&ctx);
                    } else {
                        self.spawn(e.t);
                    }
                } else {
                    self.combo = 0;
                    self.combo_t = e.t;
                    self.events.push(ArenaEvent::Miss);
                }
            }
        }

        // Tracking: move the target (smooth turns, kept near the starting spot) and count the time
        // the crosshair stays on it.
        if self.tracking() && self.started && self.result.is_none() {
            let dt = (now - self.last_frame).clamp(0.0, 0.05);
            self.last_frame = now;
            let sp = self.scenario.as_ref().map(|s| s.speed_deg).unwrap_or(20.0);
            let dur = self.scenario.as_ref().map(|s| s.duration).unwrap_or(20.0);
            let turn = self.rng.range(-2.5, 2.5) * dt * 4.0;
            let ang = self.vel.1.atan2(self.vel.0) + turn;
            self.vel = (ang.cos() * sp, ang.sin() * sp * 0.7);
            self.target.0 += self.vel.0 * dt;
            self.target.1 += self.vel.1 * dt;
            // Bounce back toward the centre when it wanders too far.
            if (self.target.0 - self.track_centre.0).abs() > 40.0 {
                self.vel.0 = -self.vel.0.abs() * (self.target.0 - self.track_centre.0).signum();
            }
            if (self.target.1 - self.track_centre.1).abs() > 22.0 {
                self.vel.1 = -self.vel.1.abs() * (self.target.1 - self.track_centre.1).signum();
            }
            let laser = self.scenario.as_ref().map(|s| s.hold_fire).unwrap_or(false);
            let hp_max = self.scenario.as_ref().map(|s| s.hp_seconds).unwrap_or(0.0);
            if angle_between(dir(self.yaw, self.pitch), self.target_dir()) <= self.radius_deg && (!laser || self.left_down) {
                self.on_time += dt;
                self.flash = now;
                if hp_max > 0.0 {
                    if self.hp_left <= 0.0 {
                        self.hp_left = hp_max;
                    }
                    self.hp_left -= dt;
                    if self.hp_left <= 0.0 {
                        // Broken: a new target appears 25-60 degrees away (flick there).
                        self.broken += 1;
                        self.pops.push((self.target.0, self.target.1, now));
                        self.events.push(ArenaEvent::Hit { combo: (self.broken.min(12) as u8).saturating_sub(1) });
                        let ang = self.rng.range(0.0, std::f64::consts::TAU);
                        let dist = self.rng.range(25.0, 60.0);
                        self.target = (self.yaw + ang.cos() * dist, (self.pitch + ang.sin() * dist * 0.5).clamp(-25.0, 25.0));
                        self.track_centre = self.target;
                        self.hp_left = hp_max;
                    }
                }
            }
            if now - self.track_start >= dur {
                self.result = Some(ArenaResult { on_target: (self.on_time / dur).clamp(0.0, 1.0), ..Default::default() });
                self.events.push(ArenaEvent::Finished);
                self.release(&ctx);
            }
        }

        // Movement rounds: A / D strafe with quick speed-up and slow-down; the opposite key stops
        // you fastest (counter-strafe). Kept inside a small floor.
        if self.moving_round() && self.started && self.result.is_none() {
            let dt = if self.move_last > 0.0 { (now - self.move_last).clamp(0.0, 0.05) } else { 0.0 };
            self.move_last = now;
            // The simulated player (tour, tests) strafes right, stops, strafes left, stops.
            let (a, d) = if self.sim.is_some() {
                let ph = (now / 2.4).fract();
                (ph >= 0.5 && ph < 0.75, ph < 0.25)
            } else {
                ctx.input(|i| (i.key_down(egui::Key::A), i.key_down(egui::Key::D)))
            };
            let right = V3::new(self.yaw.to_radians().cos(), 0.0, -self.yaw.to_radians().sin());
            let fwd = V3::new(self.yaw.to_radians().sin(), 0.0, self.yaw.to_radians().cos());
            if self.zone_round() && self.zone.is_none() {
                self.move_zone();
            }
            let (mut wish, mut wish_f) = ((d as i32 - a as i32) as f64, 0.0);
            if self.zone_round() {
                if self.sim.is_some() {
                    // The simulated player walks to the ring and stops inside it.
                    let (zx, zz) = self.zone.unwrap_or((0.0, 0.0));
                    let to = V3::new(zx - self.pos.x, 0.0, zz - self.pos.z);
                    let dist = (to.x * to.x + to.z * to.z).sqrt();
                    if dist > ZONE_R * 0.4 {
                        let (r, f) = (to.dot(right) / dist, to.dot(fwd) / dist);
                        wish = if r.abs() > 0.35 { r.signum() } else { 0.0 };
                        wish_f = if f.abs() > 0.35 { f.signum() } else { 0.0 };
                    } else {
                        wish = 0.0;
                    }
                } else {
                    wish_f = ctx.input(|i| (i.key_down(egui::Key::W) as i32 - i.key_down(egui::Key::S) as i32) as f64);
                }
            }
            let accel = |v: &mut f64, w: f64| {
                let target_v = w * MOVE_MAX;
                let rate = if w == 0.0 { 22.0 } else if w.signum() != v.signum() && v.abs() > 0.1 { 60.0 } else { 34.0 };
                *v += (target_v - *v).clamp(-rate * dt, rate * dt);
            };
            accel(&mut self.strafe_v, wish);
            accel(&mut self.fwd_v, wish_f);
            self.pos = self.pos.add(right.scale(self.strafe_v * dt)).add(fwd.scale(self.fwd_v * dt));
            self.pos.x = self.pos.x.clamp(-6.0, 6.0);
            self.pos.z = self.pos.z.clamp(-6.0, 6.0);
        }
        // Moving flick targets sway side to side around where they appeared (top speed =
        // the scenario's speed).
        let sway = self.scenario.as_ref().map(|s| s.target_move).unwrap_or(0.0);
        if sway > 0.0 && !self.tracking() && self.started && self.result.is_none() {
            let amp = 7.0;
            self.target.0 = self.drift_base + self.drift_sign * amp * ((now - self.shown_at) * sway / amp).sin();
        }
        let rect = ui.max_rect();
        let p = ui.painter_at(rect);
        let blocky = self.scenario.as_ref().map(|s| s.theme == aimjuster::core::training::Theme::Minecraft).unwrap_or(false);
        // The room's look (Design page); Minecraft rounds always use the meadow.
        let look = if blocky { aimjuster::core::store::RoomLook::preset("Meadow") } else { self.look.clone() };
        let rgb = |c: [u8; 3]| Color32::from_rgb(c[0], c[1], c[2]);
        let (top, bottom) = (rgb(look.sky_top), rgb(look.sky_bottom));
        let mut mesh = egui::Mesh::default();
        for (pos, c) in [(rect.left_top(), top), (rect.right_top(), top), (rect.right_bottom(), bottom), (rect.left_bottom(), bottom)] {
            mesh.colored_vertex(pos, c);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(egui::Shape::mesh(mesh));
        let c = rect.center();
        let scoped = self.right_down && self.scenario.as_ref().map(|s| s.scope).unwrap_or(false);
        let fov_now = if scoped { self.fov_h / 3.5 } else { self.fov_h };
        let f = (rect.width() as f64 / 2.0) / (fov_now.to_radians() / 2.0).tan();
        if let Some(g0) = look.ground {
            // Ground up to the horizon (the horizon sits lower the higher you look).
            let yh = c.y + (self.pitch.to_radians().tan() * f) as f32;
            if yh < rect.bottom() {
                let top = yh.max(rect.top());
                let near = Color32::from_rgb((g0[0] as f32 * 0.72) as u8, (g0[1] as f32 * 0.72) as u8, (g0[2] as f32 * 0.72) as u8);
                let mut g = egui::Mesh::default();
                for (pos, col) in [(pos2(rect.left(), top), rgb(g0)), (pos2(rect.right(), top), rgb(g0)), (rect.right_bottom(), near), (rect.left_bottom(), near)] {
                    g.colored_vertex(pos, col);
                }
                g.add_triangle(0, 1, 2);
                g.add_triangle(0, 2, 3);
                p.add(egui::Shape::mesh(g));
            }
        }
        let fwd = dir(self.yaw, self.pitch);
        let right = V3::new(self.yaw.to_radians().cos(), 0.0, -self.yaw.to_radians().sin());
        let up = fwd.cross(right);
        let campos = self.pos;
        let cam = |pt: V3| {
            let q = pt.sub(campos);
            (q.dot(right), q.dot(up), q.dot(fwd))
        };
        let to_screen = |x: f64, y: f64, z: f64| pos2(c.x + (x / z * f) as f32, c.y - (y / z * f) as f32);
        // A 3D line, clipped at the camera's near plane.
        let line = |a: V3, b: V3, col: Color32, w: f32| {
            let (mut pa, mut pb) = (cam(a), cam(b));
            let near = 0.1;
            if pa.2 < near && pb.2 < near {
                return;
            }
            let lerp = |p: (f64, f64, f64), q: (f64, f64, f64), t: f64| (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t, p.2 + (q.2 - p.2) * t);
            if pa.2 < near {
                pa = lerp(pa, pb, (near - pa.2) / (pb.2 - pa.2));
            } else if pb.2 < near {
                pb = lerp(pb, pa, (near - pb.2) / (pa.2 - pb.2));
            }
            p.line_segment([to_screen(pa.0, pa.1, pa.2), to_screen(pb.0, pb.1, pb.2)], Stroke::new(w, col));
        };
        // Floor grid and a far dome of latitude / longitude lines, for depth and orientation.
        let floor = -2.5;
        let gc = rgb(look.grid);
        for i in if look.show_grid { -20..=20 } else { 1..=0 } {
            let k = i as f64 * 3.0;
            line(V3::new(k, floor, -60.0), V3::new(k, floor, 60.0), gc, 1.0);
            line(V3::new(-60.0, floor, k), V3::new(60.0, floor, k), gc, 1.0);
        }
        if let Some((zx, zz)) = self.zone.filter(|_| self.started && self.result.is_none()) {
            let inside = self.in_zone();
            let zc = if inside { GOOD } else { Color32::from_rgb(255, 196, 70) };
            let pulse = 1.0 + 0.04 * ((now * 4.0).sin());
            for (rr, wdt) in [(ZONE_R * pulse, 3.0), (ZONE_R * 0.97, 1.5)] {
                let n = 40;
                for i in 0..n {
                    let a0 = i as f64 / n as f64 * std::f64::consts::TAU;
                    let a1 = (i + 1) as f64 / n as f64 * std::f64::consts::TAU;
                    line(V3::new(zx + rr * a0.cos(), floor + 0.02, zz + rr * a0.sin()), V3::new(zx + rr * a1.cos(), floor + 0.02, zz + rr * a1.sin()), zc, wdt);
                }
            }
            for k in 0..4 {
                let a = k as f64 * std::f64::consts::FRAC_PI_2 + now;
                line(V3::new(zx + 0.5 * a.cos(), floor + 0.02, zz + 0.5 * a.sin()), V3::new(zx + 0.9 * a.cos(), floor + 0.02, zz + 0.9 * a.sin()), super::theme::see_through(zc, 0.7), 2.0);
            }
        }
        let dome = 80.0;
        let dc = rgb(look.dome);
        // (With a ground, the sky keeps its lines above the horizon, so they never cross it.)
        let solid = look.ground.is_some();
        for lat in [-30.0f64, 0.0, 30.0, 60.0] {
            if !look.show_dome || (solid && lat < 1.0) {
                continue;
            }
            for i in 0..36 {
                line(dir(i as f64 * 10.0, lat).scale(dome), dir((i + 1) as f64 * 10.0, lat).scale(dome), dc, 1.0);
            }
        }
        for lon in (0..360).step_by(30).filter(|_| look.show_dome) {
            for j in if solid { 0..9 } else { -6..9 } {
                line(dir(lon as f64, j as f64 * 10.0).scale(dome), dir(lon as f64, (j + 1) as f64 * 10.0).scale(dome), dc, 1.0);
            }
        }
        // The target: a shaded sphere.
        if self.started && self.result.is_none() {
            let tdir = dir(self.target.0, self.target.1).scale(DIST);
            let (x, y, z) = cam(tdir);
            if z > 0.2 {
                let center = to_screen(x, y, z);
                let r = (DIST * self.radius_deg.to_radians().tan() / z * f) as f32;
                let tc = look.target.map(rgb).unwrap_or(acc);
                draw_target(&p, center, r, look.shape, tc);
                // The ghost: where best you's crosshair was relative to this target at this moment.
                let k = if self.tracking() { 0 } else { self.times.len() };
                let tau = (now - if self.tracking() { self.track_start } else { self.shown_at }) as f32;
                if let Some(((gx, gy), done)) = self.ghost.as_ref().and_then(|g| g.at(k, tau)) {
                    let gdir = dir(self.target.0 + gx as f64, self.target.1 + gy as f64).scale(DIST);
                    let (x2, y2, z2) = cam(gdir);
                    if z2 > 0.2 {
                        let gp = to_screen(x2, y2, z2);
                        let gc = Color32::from_rgba_unmultiplied(170, 200, 255, if done { 110 } else { 150 });
                        p.circle_stroke(gp, 9.0, Stroke::new(2.0, gc));
                        for (dx, dy) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                            p.line_segment([gp + vec2(dx * 12.0, dy * 12.0), gp + vec2(dx * 18.0, dy * 18.0)], Stroke::new(2.0, gc));
                        }
                        if done && !self.tracking() {
                            if let Some(bt) = self.ghost.as_ref().and_then(|g| g.time_on(k)) {
                                p.text(gp + vec2(0.0, -26.0), egui::Align2::CENTER_BOTTOM, format!("{} {:.0} ms", self.ghost_name.clone().unwrap_or_else(|| crate::app::i18n::s("best")), bt * 1000.0), egui::FontId::proportional(12.0), gc);
                            }
                        }
                    }
                }
            } else {
                // Behind or beside you: an arrow at the edge toward it.
                let d = V2::new(x, y);
                let len = (d.x * d.x + d.y * d.y).sqrt().max(1e-6);
                let edge: Pos2 = c + vec2((d.x / len * (rect.width() as f64 * 0.42)) as f32, -(d.y / len * (rect.height() as f64 * 0.42)) as f32);
                p.circle_filled(edge, 7.0, acc);
            }
        }
        if self.effects {
            // Target pops: a ring that grows and fades, with short sparks, at the spot hit.
            self.pops.retain(|p| now - p.2 < 0.35);
            for &(ty, tp, t0) in &self.pops {
                let (x, y, z) = cam(dir(ty, tp).scale(DIST));
                if z <= 0.2 {
                    continue;
                }
                let at = to_screen(x, y, z);
                let r0 = (DIST * self.radius_deg.to_radians().tan() / z * f) as f32;
                let k = ((now - t0) / 0.35) as f32;
                let e = 1.0 - (1.0 - k).powi(3);
                let a = (1.0 - k).powi(2);
                p.circle_stroke(at, r0 * (1.0 + 1.6 * e), Stroke::new(2.5 * (1.0 - k) + 0.5, super::theme::see_through(acc, a)));
                for i in 0..8 {
                    let ang = i as f32 * std::f32::consts::TAU / 8.0 + 0.3;
                    let v = vec2(ang.cos(), ang.sin());
                    let r1 = r0 * (1.1 + 1.8 * e);
                    p.line_segment([at + v * r1, at + v * (r1 + 6.0 * (1.0 - k))], Stroke::new(2.0, super::theme::see_through(Color32::WHITE, a)));
                }
            }
            // Hit marker: four short ticks around the crosshair.
            let since_hit = now - self.flash;
            if !self.tracking() && since_hit < 0.15 {
                let k = (since_hit / 0.15) as f32;
                let col = super::theme::see_through(Color32::WHITE, 1.0 - k);
                for (dx, dy) in [(1.0f32, 1.0f32), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
                    let v = vec2(dx, dy) * std::f32::consts::FRAC_1_SQRT_2;
                    p.line_segment([c + v * (7.0 + 3.0 * k), c + v * (14.0 + 3.0 * k)], Stroke::new(2.0, col));
                }
            }
            // Combo counter from 3 in a row, popping a little bigger on each hit.
            if self.combo >= 3 && self.result.is_none() {
                let bounce = 1.0 + 0.45 * (-(now - self.combo_t) as f32 * 14.0).exp();
                let col = if self.combo >= 10 { Color32::from_rgb(255, 196, 70) } else { acc };
                p.text(c + vec2(34.0, 30.0), egui::Align2::LEFT_CENTER, format!("x{}", self.combo), egui::FontId::proportional(20.0 * bounce), col);
            }
        }
        // Zone rounds: where the ring is, when you're outside it.
        if self.zone_round() && self.started && self.result.is_none() {
            if let Some((zx, zz)) = self.zone {
                let inside = self.in_zone();
                let txt = if inside { "In the zone" } else { "Move into the ring (WASD)" };
                p.text(pos2(c.x, rect.top() + 70.0), egui::Align2::CENTER_CENTER, super::i18n::t(txt), egui::FontId::proportional(16.0), if inside { GOOD } else { Color32::from_rgb(255, 196, 70) });
                if !inside {
                    // An arrow on a circle around the crosshair, pointing the way to walk.
                    let to = V3::new(zx - self.pos.x, 0.0, zz - self.pos.z);
                    let right = V3::new(self.yaw.to_radians().cos(), 0.0, -self.yaw.to_radians().sin());
                    let fwd = V3::new(self.yaw.to_radians().sin(), 0.0, self.yaw.to_radians().cos());
                    let ang = (to.dot(right) as f32).atan2(to.dot(fwd) as f32);
                    // Up on screen = forward, right = right.
                    let d2 = vec2(ang.sin(), -ang.cos());
                    let side = vec2(-d2.y, d2.x);
                    let col = Color32::from_rgb(255, 196, 70);
                    let (from, tip) = (c + d2 * 80.0, c + d2 * 130.0);
                    p.line_segment([from, tip], Stroke::new(4.0, col));
                    p.line_segment([tip, tip - d2 * 16.0 + side * 12.0], Stroke::new(4.0, col));
                    p.line_segment([tip, tip - d2 * 16.0 - side * 12.0], Stroke::new(4.0, col));
                }
            }
        }
        // Movement: a speed meter; green means still enough to shoot.
        if self.moving_round() && self.started && self.result.is_none() {
            let spd = (self.strafe_v * self.strafe_v + self.fwd_v * self.fwd_v).sqrt();
            let k = (spd / MOVE_MAX).clamp(0.0, 1.0) as f32;
            let bar = egui::Rect::from_center_size(pos2(c.x, rect.bottom() - 70.0), vec2(220.0, 8.0));
            p.rect_filled(bar, 4.0, Color32::from_black_alpha(150));
            p.rect_stroke(bar.expand(1.0), 5.0, Stroke::new(1.0, Color32::from_white_alpha(60)));
            let mut fill = bar;
            fill.set_width(220.0 * k);
            let ok = spd <= MOVE_STILL;
            p.rect_filled(fill, 4.0, if self.tracking() { if ok { Color32::from_white_alpha(120) } else { GOOD } } else if ok { GOOD } else { WARN });
            let still_x = bar.left() + 220.0 * (MOVE_STILL / MOVE_MAX) as f32;
            p.line_segment([pos2(still_x, bar.top() - 4.0), pos2(still_x, bar.bottom() + 4.0)], Stroke::new(1.5, Color32::WHITE));
            // Strafe tracking: moving is the point (no "stop to shoot").
            let (txt, col) = if self.tracking() {
                if ok { ("Standing", Color32::from_white_alpha(170)) } else { ("Strafing", GOOD) }
            } else if ok {
                ("Still: shoot", GOOD)
            } else {
                ("Moving: stop to shoot", WARN)
            };
            p.text(bar.center_top() - vec2(0.0, 8.0), egui::Align2::CENTER_BOTTOM, super::i18n::t(txt), egui::FontId::proportional(13.0), col);
        }
        let laser = self.scenario.as_ref().map(|s| s.hold_fire).unwrap_or(false);
        // Health bar over a health target.
        let hp_max = self.scenario.as_ref().map(|s| s.hp_seconds).unwrap_or(0.0);
        if hp_max > 0.0 && self.started && self.result.is_none() {
            let (x, y, z) = cam(dir(self.target.0, self.target.1).scale(DIST));
            if z > 0.2 {
                let at = to_screen(x, y, z);
                let r = (DIST * self.radius_deg.to_radians().tan() / z * f) as f32;
                let bar = egui::Rect::from_center_size(at - vec2(0.0, r + 14.0), vec2(60.0, 6.0));
                p.rect_filled(bar, 3.0, Color32::from_black_alpha(150));
                let mut fill = bar;
                let left = if self.hp_left > 0.0 { self.hp_left / hp_max } else { 1.0 };
                fill.set_width(60.0 * left.clamp(0.0, 1.0) as f32);
                p.rect_filled(fill, 3.0, Color32::from_rgb(255, 160, 60));
            }
        }
        // Scope ring and dark edges while scoped.
        if scoped {
            let rr = rect.height() * 0.46;
            let dark = Color32::from_black_alpha(235);
            let mut m = egui::Mesh::default();
            let n = 48u32;
            for i in 0..=n {
                let a = i as f32 / n as f32 * std::f32::consts::TAU;
                let inner = c + vec2(a.cos(), a.sin()) * rr;
                let outer = c + vec2(a.cos(), a.sin()) * rect.width();
                m.colored_vertex(inner, dark);
                m.colored_vertex(outer, dark);
                if i > 0 {
                    let b = (i - 1) * 2;
                    m.add_triangle(b, b + 1, b + 2);
                    m.add_triangle(b + 1, b + 3, b + 2);
                }
            }
            p.add(egui::Shape::mesh(m));
            p.circle_stroke(c, rr, Stroke::new(3.0, Color32::BLACK));
            p.line_segment([c - vec2(rr, 0.0), c + vec2(rr, 0.0)], Stroke::new(1.0, Color32::from_black_alpha(200)));
            p.line_segment([c - vec2(0.0, rr), c + vec2(0.0, rr)], Stroke::new(1.0, Color32::from_black_alpha(200)));
        }
        // The gun (or a blocky sword in Minecraft rounds), kicking back on each click.
        match &self.sprites {
            Some(sp) if self.gun != 0 && !scoped => sp.draw(&p, rect, (now - self.last_shot) as f32, self.left_hand),
            _ if scoped => {}
            _ => draw_gun(&p, rect, if blocky && self.gun != 0 { usize::MAX } else { self.gun }, self.left_hand, (now - self.last_shot) as f32, acc),
        }
        // Laser beam while the trigger is held: from the barrel's tip (the gun's own measured
        // muzzle point, mirrored for the left hand) to the crosshair, drawn over the gun.
        if laser && self.left_down && self.started && self.result.is_none() && !scoped {
            let fallback = if self.left_hand { pos2(rect.left() + rect.width() * 0.17, rect.bottom() - rect.height() * 0.3) } else { pos2(rect.right() - rect.width() * 0.17, rect.bottom() - rect.height() * 0.3) };
            let from = self.sprites.as_ref().filter(|_| self.gun != 0).and_then(|sp| sp.muzzle_point(rect, (now - self.last_shot) as f32, self.left_hand)).unwrap_or(fallback);
            let beam = Color32::from_rgb(64, 214, 200);
            let on = (now - self.flash) < 0.12;
            let flick = 1.0 + 0.12 * ((now * 40.0).sin() as f32);
            p.line_segment([from, c], Stroke::new(7.0 * flick, super::theme::see_through(beam, 0.16)));
            p.line_segment([from, c], Stroke::new(3.0, super::theme::see_through(beam, 0.55)));
            p.line_segment([from, c], Stroke::new(1.3, Color32::WHITE));
            p.circle_filled(from, 6.0 * flick, super::theme::see_through(beam, 0.5));
            p.circle_filled(from, 2.5, Color32::WHITE);
            p.circle_filled(c, if on { 7.0 } else { 4.0 }, super::theme::see_through(if on { GOOD } else { beam }, 0.45));
        }
        // Crosshair (flashes on a hit).
        let hit_flash = ((now - self.flash) < 0.12) as u8 as f32;
        let cc = if hit_flash > 0.0 { GOOD } else { Color32::WHITE };
        if super::design_page::draw_user_crosshair(ui.ctx(), &p, c) {
            if hit_flash > 0.0 {
                p.circle_stroke(c, 16.0, Stroke::new(2.0, GOOD));
            }
        } else {
            for (a, b) in [(vec2(-9.0, 0.0), vec2(-3.0, 0.0)), (vec2(3.0, 0.0), vec2(9.0, 0.0)), (vec2(0.0, -9.0), vec2(0.0, -3.0)), (vec2(0.0, 3.0), vec2(0.0, 9.0))] {
                p.line_segment([c + a, c + b], Stroke::new(2.0, cc));
            }
            p.circle_filled(c, 1.5, cc);
        }
        // HUD.
        let hud = |pos: Pos2, align: egui::Align2, t: String, size: f32, col: Color32| {
            p.text(pos, align, t, egui::FontId::proportional(size), col);
        };
        if self.started && self.result.is_none() && self.scenario.is_some() {
            if self.record_ghost {
                let k = if self.tracking() { 0 } else { self.times.len() };
                let tau = (now - if self.tracking() { self.track_start } else { self.shown_at }) as f32;
                self.run_ghost.record(k, tau, (self.yaw - self.target.0) as f32, (self.pitch - self.target.1) as f32);
            }
            self.coach_step(now);
            if let Some((tip, at)) = self.coach_tip {
                let age = (now - at) as f32;
                if age < 4.5 {
                    let a = (age / 0.25).min(1.0).min((4.5 - age) / 0.5).clamp(0.0, 1.0);
                    let text = coach_text(tip);
                    let font = egui::FontId::proportional(16.0);
                    let g = p.layout_no_wrap(text, font, Color32::WHITE);
                    let who = p.layout_no_wrap(crate::app::i18n::s("Coach"), egui::FontId::proportional(12.0), Color32::WHITE);
                    let w = 18.0 + who.size().x + 8.0 + g.size().x + 18.0;
                    let r = egui::Rect::from_center_size(pos2(rect.center().x, rect.top() + 70.0 - (1.0 - a) * 10.0), vec2(w, 36.0));
                    let col = if tip.is_fix() { acc } else { Color32::from_rgb(110, 220, 140) };
                    p.rect_filled(r, 18.0, Color32::from_black_alpha((170.0 * a) as u8));
                    p.rect_stroke(r, 18.0, Stroke::new(1.5, col.gamma_multiply(a)));
                    let tx = 18.0 + who.size().x + 8.0;
                    p.galley_with_override_text_color(r.left_center() + vec2(18.0, 1.0 - who.size().y / 2.0), who, col.gamma_multiply(a));
                    p.galley_with_override_text_color(r.left_center() + vec2(tx, -g.size().y / 2.0), g, Color32::WHITE.gamma_multiply(a));
                }
            }
        }
        let title = self.scenario.as_ref().map(|s| s.name.clone()).unwrap_or_else(|| "3D flick test".into());
        if !self.started {
            p.rect_filled(egui::Rect::from_center_size(c + vec2(0.0, -46.0), vec2(760.0, 92.0)), 14.0, Color32::from_black_alpha(150));
            hud(c + vec2(0.0, -60.0), egui::Align2::CENTER_CENTER, title, 28.0, TEXT());
            let what = match &self.scenario {
                Some(s) if s.mode == aimjuster::core::training::Mode::Tracking => format!("Keep the crosshair on the moving target for {:.0} s", s.duration),
                Some(s) => format!("{} targets", s.targets),
                None => format!("{TARGETS} targets"),
            };
            hud(c + vec2(0.0, -28.0), egui::Align2::CENTER_CENTER, format!("{what} · your game sensitivity and preset · click to start · Esc to leave"), 15.0, DIM());
        } else if self.scenario.is_some() && self.result.is_some() {
            // Training rounds show "Done" briefly, then their score on the page they came from.
            hud(c, egui::Align2::CENTER_CENTER, "Done".into(), 26.0, acc);
            let t = *self.done_at.get_or_insert(now);
            if now - t > 0.8 {
                return true;
            }
            ctx.request_repaint();
        } else if let Some(r) = &self.result {
            let box_ = egui::Rect::from_center_size(c, vec2(460.0, 230.0));
            p.rect_filled(box_, 14.0, Color32::from_rgba_unmultiplied(14, 18, 26, 235));
            p.rect_stroke(box_, 14.0, Stroke::new(1.0, acc));
            hud(box_.center_top() + vec2(0.0, 30.0), egui::Align2::CENTER_CENTER, "Done".into(), 24.0, acc);
            let lines = [
                format!("Time to hit: {:.0} ms on average", r.time * 1000.0),
                format!("First click on target: {:.0}%", r.first_hit * 100.0),
                format!("First click off by {:.2}° on average", r.first_error),
                format!("Accuracy: {:.0}% ({} hits, {} clicks)", r.hits as f64 / r.clicks.max(1) as f64 * 100.0, r.hits, r.clicks),
            ];
            for (i, l) in lines.iter().enumerate() {
                hud(box_.left_top() + vec2(30.0, 72.0 + i as f32 * 28.0), egui::Align2::LEFT_CENTER, l.clone(), 16.0, TEXT());
            }
            hud(box_.center_bottom() - vec2(0.0, 18.0), egui::Align2::CENTER_CENTER, "Esc to go back".into(), 13.0, DIM());
        } else {
            if self.tracking() {
                let dur = self.scenario.as_ref().map(|s| s.duration).unwrap_or(20.0);
                let el = (now - self.track_start).max(0.0);
                hud(rect.left_top() + vec2(20.0, 20.0), egui::Align2::LEFT_TOP, format!("{:.0} s left", (dur - el).max(0.0)), 18.0, TEXT());
                hud(rect.right_top() + vec2(-20.0, 20.0), egui::Align2::RIGHT_TOP, format!("on target {:.0}%", self.on_time / el.max(0.01) * 100.0), 16.0, DIM());
                return false;
            }
            hud(rect.left_top() + vec2(20.0, 20.0), egui::Align2::LEFT_TOP, format!("{} / {}", self.times.len(), self.targets()), 18.0, TEXT());
            let last = self.times.last().map(|t| format!("last {:.0} ms", t * 1000.0)).unwrap_or_default();
            hud(rect.right_top() + vec2(-20.0, 20.0), egui::Align2::RIGHT_TOP, last, 16.0, DIM());
        }
        false
    }
}

impl Arena {
    /// Screenshot tour: a ghost is loaded, and the coach tip on screen with its age in seconds.
    pub fn tour_coach_ghost(&self) -> (bool, Option<(aimjuster::core::livecoach::Tip, f64)>) {
        (self.ghost.is_some(), self.coach_tip.map(|(t, at)| (t, super::rawinput::now() - at)))
    }

    /// The live coach's tip for now: changes only when the pattern does, at most every 6 s, and
    /// repeats an unchanged tip after 20 s.
    fn coach_step(&mut self, now: f64) {
        use aimjuster::core::livecoach::{flick_tip, tracking_tip};
        if !self.live_coach {
            return;
        }
        let tip = if self.tracking() {
            self.coach_track.push((now, self.on_time));
            self.coach_track.retain(|(t, _)| now - t <= 4.0);
            let (t0, on0) = self.coach_track.first().copied().unwrap_or((now, self.on_time));
            let share = if now - t0 > 0.5 { (self.on_time - on0) / (now - t0) } else { 0.5 };
            tracking_tip(share, now - self.track_start)
        } else {
            let moving = self.coach_moving.iter().filter(|t| now - **t < 8.0).count() as u32;
            flick_tip(&self.coach_shots, moving)
        };
        let Some(tip) = tip else { return };
        match self.coach_tip {
            Some((cur, at)) if cur == tip && now - at < 20.0 => {}
            Some((_, at)) if now - at < 6.0 => {}
            _ => self.coach_tip = Some((tip, now)),
        }
    }
}

/// The coach tip's text in the app's language.
fn coach_text(tip: aimjuster::core::livecoach::Tip) -> String {
    use aimjuster::core::livecoach::Tip;
    match tip {
        Tip::StopFirst => crate::app::i18n::t("Stop moving, then shoot: shots while sliding don't count."),
        Tip::Overshoot => crate::app::i18n::t("You flick past the target: slow down near the end."),
        Tip::Undershoot => crate::app::i18n::t("You stop short: carry the flick all the way."),
        Tip::Sideways => crate::app::i18n::t("Your flicks drift to the side: keep the line straight."),
        Tip::SettleFirst => crate::app::i18n::t("Clicking too early: let the crosshair land, then click."),
        Tip::GoFaster => crate::app::i18n::t("Clean first clicks: now go a bit faster."),
        Tip::MatchSpeed => crate::app::i18n::t("Match the target's speed: smooth, small corrections."),
        Tip::LockedOn => crate::app::i18n::t("Locked on: keep that smooth follow."),
    }
    .to_string()
}

impl App {
    pub fn start_arena(&mut self) {
        let dpc = self.deg_per_count();
        if !(dpc > 0.0 && dpc.is_finite()) {
            self.toast(crate::app::i18n::s("Set your DPI and game sensitivity (or cm/360) first."), WARN);
            self.page = super::Page::Settings;
            return;
        }
        let gain = self.active.gain().with_snap(self.active.angle_snap);
        match Arena::new(self.active.profile, gain, dpc, self.settings.fov_h, self.settings.target_size, (self.time * 1000.0) as u64 ^ 0x3D) {
            Ok(mut a) => {
                a.gun = self.settings.layout.gun;
                a.effects = self.settings.feedback.effects && !self.settings.performance;
                a.sprites = self.gun_sprites(&self.egui_ctx(), a.gun);
                a.look = self.settings.room.clone();
                a.left_hand = self.settings.layout.hand == aimjuster::core::store::Hand::Left;
                self.hold_driver_neutral();
                self.arena = Some(a);
            }
            Err(e) => self.toast(format!("Raw mouse input failed: {e}"), BAD),
        }
    }

    pub fn arena_card(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        card(ui, "3D flick test", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("A 3D room you look around in with your mouse, at your exact game sensitivity, with your active preset and flick curve applied the way your driver applies them. Flick to the spheres and click: AimJuster measures time to hit, how often the first click lands and how far it's off. 30 targets.")).size(12.5).color(DIM()));
            ui.horizontal(|ui| {
                if primary(ui, "Start the 3D flick test", acc).clicked() {
                    self.start_arena();
                }
                if let Some(r) = &self.arena_last {
                    ui.label(RichText::new(format!("Last run: {:.0} ms to hit, {:.0}% first clicks on target, off by {:.2}°", r.time * 1000.0, r.first_hit * 100.0, r.first_error)).size(12.5).color(acc));
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions_and_angles() {
        assert!(angle_between(dir(0.0, 0.0), dir(90.0, 0.0)) - 90.0 < 1e-9);
        assert!((angle_between(dir(10.0, 0.0), dir(10.0, 5.0)) - 5.0).abs() < 1e-9);
        // Looking right is +x, up is +y, ahead is +z.
        let r = dir(90.0, 0.0);
        assert!((r.x - 1.0).abs() < 1e-9 && r.z.abs() < 1e-9);
        assert!((dir(0.0, 90.0).y - 1.0).abs() < 1e-9);
        // The camera basis is right-handed as used for projection.
        let f = dir(30.0, 10.0);
        let right = V3::new(30f64.to_radians().cos(), 0.0, -30f64.to_radians().sin());
        let up = f.cross(right);
        assert!(f.dot(right).abs() < 1e-9 && up.y > 0.9);
        let _ = right.sub(up);
    }
}

/// A target of the chosen shape (only a look: hits are judged by the same angle for every shape).
pub fn draw_target(p: &egui::Painter, center: Pos2, r: f32, shape: aimjuster::core::store::TargetShape, col: Color32) {
    use aimjuster::core::store::TargetShape as S;
    let shade = |k: f32| Color32::from_rgb((col.r() as f32 * k).min(255.0) as u8, (col.g() as f32 * k).min(255.0) as u8, (col.b() as f32 * k).min(255.0) as u8);
    match shape {
        S::Orb => {
            for (i, k) in [1.0f32, 0.8, 0.6, 0.4, 0.22].iter().enumerate() {
                p.circle_filled(center - vec2(r * (1.0 - k) * 0.35, r * (1.0 - k) * 0.35), r * k, shade(0.45 + 0.13 * i as f32));
            }
            p.circle_stroke(center, r, Stroke::new(1.0, col.linear_multiply(0.6)));
        }
        S::Cube => {
            // A cube seen a little from above: front face, lit top, darker side.
            let h = r * 0.85;
            let d = r * 0.35;
            let front = egui::Rect::from_center_size(center + vec2(-d * 0.5, d * 0.5), vec2(h * 2.0, h * 2.0));
            p.add(egui::Shape::convex_polygon(vec![front.left_top(), front.left_top() + vec2(d, -d), front.right_top() + vec2(d, -d), front.right_top()], shade(1.15), Stroke::NONE));
            p.add(egui::Shape::convex_polygon(vec![front.right_top(), front.right_top() + vec2(d, -d), front.right_bottom() + vec2(d, -d), front.right_bottom()], shade(0.55), Stroke::NONE));
            p.rect_filled(front, 1.0, shade(0.85));
        }
        S::Voxel => {
            // A 4x4 block of pixels with slight shade changes (a fixed pattern, so it doesn't flicker).
            let side = r * 1.8;
            let cell = side / 4.0;
            let o = center - vec2(side / 2.0, side / 2.0);
            for y in 0..4 {
                for x in 0..4 {
                    let k = 0.75 + 0.08 * (((x * 7 + y * 13) % 5) as f32) + if y == 0 { 0.2 } else { 0.0 };
                    p.rect_filled(egui::Rect::from_min_size(o + vec2(x as f32 * cell, y as f32 * cell), vec2(cell + 0.5, cell + 0.5)), 0.0, shade(k));
                }
            }
            p.rect_stroke(egui::Rect::from_min_size(o, vec2(side, side)), 0.0, Stroke::new(1.5, shade(0.45)));
        }
        S::Ring => {
            p.circle_stroke(center, r * 0.82, Stroke::new((r * 0.32).max(2.0), col));
            p.circle_filled(center, (r * 0.16).max(1.5), col);
        }
    }
}

/// A gun in the lower corner, drawn from flat shapes (no model files). `gun` indexes
/// appearance::GUNS (0 = none, usize::MAX = a blocky sword); `since` is seconds since the last
/// click (the kick fades in about 0.15 s).
pub fn draw_gun(p: &egui::Painter, rect: egui::Rect, gun: usize, left: bool, since: f32, acc: Color32) {
    if gun == 0 {
        return;
    }
    let s = rect.height() * 0.42;
    let kick = (-since.max(0.0) * 16.0).exp();
    let side = if left { -1.0 } else { 1.0 };
    // Anchor at the bottom corner; the barrel points up toward the middle of the screen.
    let anchor = pos2(rect.center().x + side * rect.width() * 0.30, rect.bottom() + s * 0.02) + vec2(side * kick * s * 0.04, kick * s * 0.07);
    let ang = (-0.62 - kick * 0.12) as f32;
    let d = vec2(-side * ang.cos().abs(), ang.sin());
    let d = d / d.length();
    // Perpendicular pointing down-screen (grip and magazine hang below the barrel).
    let n = vec2(d.y, -d.x) * side;
    // Thickness drawn 1.6x so the shapes read as solid parts, not lines.
    let at = |u: f32, v: f32| anchor + d * (u * s) + n * (v * s * 1.6);
    let quad = |u0: f32, u1: f32, v0: f32, v1: f32| vec![at(u0, v0), at(u1, v0), at(u1, v1), at(u0, v1)];
    let metal = Color32::from_rgb(46, 52, 62);
    let dark = Color32::from_rgb(28, 32, 40);
    let edge = Stroke::new(1.0, Color32::from_rgb(90, 100, 116));
    let mut parts: Vec<(Vec<Pos2>, Color32)> = Vec::new();
    let muzzle: f32;
    match gun {
        1 => {
            // Pistol
            parts.push((quad(0.30, 0.62, -0.03, 0.10), dark));
            parts.push((vec![at(0.30, 0.10), at(0.42, 0.10), at(0.38, 0.36), at(0.26, 0.36)], dark));
            parts.push((quad(0.28, 0.66, -0.09, -0.02), metal));
            muzzle = 0.66;
        }
        2 => {
            // Rifle
            parts.push((quad(0.0, 0.62, -0.06, 0.07), dark));
            parts.push((vec![at(0.36, 0.07), at(0.46, 0.07), at(0.50, 0.30), at(0.40, 0.31)], metal));
            parts.push((quad(0.55, 1.0, -0.03, 0.02), metal));
            parts.push((quad(0.20, 0.50, -0.11, -0.06), metal));
            muzzle = 1.0;
        }
        3 => {
            // SMG
            parts.push((quad(0.10, 0.62, -0.06, 0.07), dark));
            parts.push((quad(0.42, 0.50, 0.07, 0.40), metal));
            parts.push((quad(0.62, 0.80, -0.03, 0.03), metal));
            muzzle = 0.80;
        }
        4 => {
            // Sniper
            parts.push((quad(0.0, 0.60, -0.05, 0.06), dark));
            parts.push((quad(0.58, 1.18, -0.02, 0.02), metal));
            parts.push((quad(0.22, 0.52, -0.17, -0.09), metal));
            parts.push((quad(0.30, 0.44, -0.09, -0.05), dark));
            muzzle = 1.18;
        }
        5 => {
            // Shotgun
            parts.push((quad(0.0, 0.50, -0.06, 0.07), dark));
            parts.push((quad(0.45, 0.98, -0.05, 0.02), metal));
            parts.push((quad(0.58, 0.82, 0.02, 0.08), dark));
            muzzle = 0.98;
        }
        _ => {
            // Blocky sword for the Minecraft rounds.
            parts.push((quad(0.10, 0.30, -0.04, 0.04), Color32::from_rgb(120, 80, 40)));
            parts.push((quad(0.28, 0.33, -0.12, 0.12), Color32::from_rgb(70, 60, 50)));
            parts.push((quad(0.33, 0.95, -0.05, 0.05), Color32::from_rgb(120, 220, 230)));
            muzzle = -1.0;
        }
    }
    for (pts, col) in parts {
        p.add(egui::Shape::convex_polygon(pts, col, edge));
    }
    // A thin accent stripe and the hand holding it.
    if muzzle > 0.0 {
        p.add(egui::Shape::line(vec![at(0.12, -0.065), at(muzzle * 0.6, -0.065)], Stroke::new(2.0, acc.linear_multiply(0.8))));
        if kick > 0.55 {
            p.circle_filled(at(muzzle + 0.03, -0.01), s * 0.035 * kick, Color32::from_rgb(255, 214, 120));
        }
    }
    p.circle_filled(at(0.36, 0.20), s * 0.075, Color32::from_rgb(34, 38, 46));
}
