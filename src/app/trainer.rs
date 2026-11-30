// SPDX-License-Identifier: MIT
//! The flick trainer: a crosshair fixed in the middle, a virtual world that turns with your raw
//! mouse counts (like a shooter), and one target at a time. Used for calibration, the blind A/B
//! check, and free practice with a profile applied.
//!
//! Events are processed strictly in timestamp order, never per frame, so a slow or hidden window
//! can't change the measurements.

use crate::app::rawinput::{self, RawCapture, RawEvent, LEFT_DOWN};
use crate::app::theme::*;
use aimjuster::core::analysis::{Sample, TrialRecord};
use aimjuster::core::calibrate::{self, Mode, PlannedTarget};
use aimjuster::core::profile::{Profile, V2};
use aimjuster::core::rng::Rng;
use aimjuster::core::sim::{self, SimPlayer};
use egui::{pos2, vec2, Align2, Color32, FontId, Key, Rect, Stroke};
use std::collections::VecDeque;

/// Where raw input comes from.
pub trait InputSource {
    fn now(&self) -> f64;
    fn drain(&mut self) -> Vec<RawEvent>;
    /// Called when a target appears (the simulated player uses it to plan a flick).
    fn on_target(&mut self, _target: V2, _radius: f64, _applied: &Profile, _onset: f64) {}
}

pub struct LiveSource {
    cap: RawCapture,
    /// Keep only events with no physical device (the live input test's own moves), so a real
    /// mouse moving during the test can't disturb it.
    only_software: bool,
}

impl LiveSource {
    pub fn start() -> Result<LiveSource, String> {
        Ok(LiveSource { cap: RawCapture::start()?, only_software: false })
    }
    pub fn software_only() -> Result<LiveSource, String> {
        Ok(LiveSource { cap: RawCapture::start()?, only_software: true })
    }
}

impl InputSource for LiveSource {
    fn now(&self) -> f64 {
        rawinput::now()
    }
    fn drain(&mut self) -> Vec<RawEvent> {
        let v = self.cap.drain();
        if self.only_software {
            v.into_iter().filter(|e| e.device == 0).collect()
        } else {
            v
        }
    }
}

/// A simulated player on a sped-up clock (for the screenshot tour and the end-to-end self-test).
pub struct SimSource {
    player: SimPlayer,
    rng: Rng,
    queue: VecDeque<RawEvent>,
    real0: f64,
    virt0: f64,
    speed: f64,
    id: u32,
    /// When set, time only moves when the owner advances this clock (headless self-test).
    manual: Option<std::rc::Rc<std::cell::Cell<f64>>>,
    /// Reference distance for the player's range effect.
    ref_dist: Option<f64>,
}

impl SimSource {
    pub fn new(player: SimPlayer, speed: f64) -> SimSource {
        let seed = player.seed;
        SimSource { player, rng: Rng::new(seed ^ 0x51), queue: VecDeque::new(), real0: rawinput::now(), virt0: 1000.0, speed, id: 0, manual: None, ref_dist: None }
    }
    pub fn manual(player: SimPlayer, clock: std::rc::Rc<std::cell::Cell<f64>>) -> SimSource {
        let mut s = SimSource::new(player, 1.0);
        s.manual = Some(clock);
        s
    }
}

impl InputSource for SimSource {
    fn now(&self) -> f64 {
        if let Some(c) = &self.manual {
            return c.get();
        }
        self.virt0 + (rawinput::now() - self.real0) * self.speed
    }
    fn drain(&mut self) -> Vec<RawEvent> {
        let now = self.now();
        let mut out = Vec::new();
        while self.queue.front().map(|e| e.t <= now).unwrap_or(false) {
            out.push(self.queue.pop_front().unwrap());
        }
        out
    }
    fn on_target(&mut self, target: V2, radius: f64, applied: &Profile, onset: f64) {
        self.id += 1;
        // Day-one player: the hand still does what it always did (motor plan without the profile);
        // the trainer applies `applied` to the raw reports, exactly as the driver would.
        let _ = applied;
        // The range effect is relative to one fixed distance (the first target's), so short and
        // long flicks really differ. (Using each target's own distance cancelled it out.)
        let ref_dist = *self.ref_dist.get_or_insert(target.len().max(1.0));
        let tr = sim::run_trial(&self.player, &mut self.rng, self.id, target, radius, &Profile::IDENTITY, ref_dist);
        let mut evs: Vec<RawEvent> = tr.samples.iter().map(|s| RawEvent { t: onset + s.t, dx: s.dx as i32, dy: s.dy as i32, buttons: 0, device: 0 }).collect();
        if let Some(c) = tr.click_t {
            evs.push(RawEvent { t: onset + c, dx: 0, dy: 0, buttons: LEFT_DOWN, device: 0 });
        }
        evs.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap());
        self.queue.extend(evs);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Calibration,
    Verify,
    Practice,
    /// A Coach drill: targets placed by a `DrillPlan`, with the active profile applied.
    Drill,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Ready,
    Target,
    Feedback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Running,
    Finished,
    Cancelled,
}

pub struct Trainer {
    pub kind: Kind,
    pub profile: Profile,
    plan: Vec<PlannedTarget>,
    conds: Vec<bool>,
    idx: usize,
    phase: Phase,
    src: Box<dyn InputSource>,
    rng: Rng,
    pub deg_per_count: f64,
    fov_h: f64,
    fov_v: Option<f64>,
    target_size: f64,
    view: V2,
    target_deg: V2,
    radius_deg: f64,
    applied: Profile,
    onset: f64,
    ready_until: f64,
    feedback_until: f64,
    samples: Vec<Sample>,
    path: Vec<V2>,
    last_path: Vec<V2>,
    last_target: V2,
    last_hit: bool,
    pub trials: Vec<TrialRecord>,
    pub hits: usize,
    pub paused: bool,
    pub exit: Exit,
    grabbed: bool,
    pub show_trails: bool,
    pub notice: String,
    /// Practice only: stop after this many targets (the tutorial uses 10).
    pub limit: Option<usize>,
    /// Extra coaching line shown in the arena (tutorial).
    pub tip: Option<String>,
    /// Coach drill plan (Kind::Drill).
    pub drill: Option<aimjuster::core::coach::DrillPlan>,
    /// Distance-correction curve that goes with `profile` (applied where the profile is).
    pub curve: Option<aimjuster::core::curve::SpeedCurve>,
    /// Flick curve that goes with profile (applied wherever the profile is).
    pub flick: Option<aimjuster::core::flick::FlickCurve>,
    /// Curve active for the current target, and the time of the previous raw report.
    applied_curve: Option<aimjuster::core::curve::SpeedCurve>,
    applied_flick: Option<aimjuster::core::flick::FlickCurve>,
    /// Straight lines (angle snapping) that go with the profile, and the one active now.
    pub snap: f64,
    applied_snap: f64,
    last_event_t: f64,
    /// Sensitivity finder (a practice round): the multipliers tried and which one each target uses.
    pub sens_levels: Vec<f64>,
    pub sens_plan: Vec<usize>,
}

const TIMEOUT: f64 = 4.0;

impl Trainer {
    pub fn new(kind: Kind, mode: Mode, profile: Profile, src: Box<dyn InputSource>, deg_per_count: f64, fov_h: f64, target_size: f64, seed: u64) -> Trainer {
        let plan = match kind {
            Kind::Calibration => calibrate::plan(mode, seed),
            Kind::Verify => calibrate::plan(Mode::Quick, seed ^ 0x77).into_iter().take(40).collect(),
            Kind::Practice | Kind::Drill => Vec::new(),
        };
        let conds = aimjuster::core::verify::conditions(plan.len().max(1), seed ^ 0xAB);
        let now = src.now();
        Trainer {
            kind,
            profile,
            plan,
            conds,
            idx: 0,
            phase: Phase::Ready,
            src,
            rng: Rng::new(seed),
            deg_per_count,
            fov_h,
            fov_v: None,
            target_size,
            view: V2::ZERO,
            target_deg: V2::ZERO,
            radius_deg: 1.0,
            applied: Profile::IDENTITY,
            onset: 0.0,
            ready_until: now + 1.2,
            feedback_until: 0.0,
            samples: Vec::new(),
            path: Vec::new(),
            last_path: Vec::new(),
            last_target: V2::ZERO,
            last_hit: false,
            trials: Vec::new(),
            hits: 0,
            paused: false,
            exit: Exit::Running,
            grabbed: false,
            show_trails: true,
            notice: String::new(),
            limit: None,
            tip: None,
            drill: None,
            curve: None,
            flick: None,
            applied_curve: None,
            applied_flick: None,
            snap: 0.0,
            applied_snap: 0.0,
            last_event_t: now,
            sens_levels: Vec::new(),
            sens_plan: Vec::new(),
        }
    }

    /// True while a target is on screen (used by the screenshot tour).
    pub fn showing_target(&self) -> bool {
        self.phase == Phase::Target && !self.samples.is_empty() && self.samples.len() < 40
    }

    pub fn total(&self) -> usize {
        self.plan.len()
    }
    pub fn done(&self) -> usize {
        self.trials.len()
    }

    fn hold_time(&mut self) -> f64 {
        self.rng.range(0.45, 0.85)
    }

    fn max_dist(&self) -> f64 {
        0.86 * self.fov_v.unwrap_or(60.0) / 2.0
    }

    fn show_target(&mut self, t: f64) {
        let (angle, frac) = match self.kind {
            Kind::Practice => (self.rng.range(0.0, 360.0), self.rng.range(0.25, 0.95)),
            Kind::Drill => match &self.drill {
                Some(plan) => aimjuster::core::coach::next_drill_target(plan, &mut self.rng),
                None => (self.rng.range(0.0, 360.0), self.rng.range(0.25, 0.95)),
            },
            _ => {
                let p = self.plan[self.idx];
                (p.angle_deg, p.distance_frac)
            }
        };
        self.applied = match self.kind {
            Kind::Calibration => Profile::IDENTITY,
            Kind::Practice if !self.sens_levels.is_empty() && !self.sens_plan.is_empty() => {
                let k = self.sens_levels[self.sens_plan[self.trials.len() % self.sens_plan.len()].min(self.sens_levels.len() - 1)];
                Profile { sens: self.profile.sens * k, ..self.profile }
            }
            Kind::Practice | Kind::Drill => self.profile,
            Kind::Verify => {
                if self.conds[self.idx % self.conds.len()] {
                    self.profile
                } else {
                    Profile::IDENTITY
                }
            }
        };
        // The curve goes wherever the profile goes (never during calibration; only in the
        // "with profile" half of the blind check).
        let with_profile = match self.kind {
            Kind::Calibration => false,
            Kind::Practice | Kind::Drill => true,
            Kind::Verify => self.conds[self.idx % self.conds.len()],
        };
        self.applied_curve = if with_profile { self.curve } else { None };
        self.applied_flick = if with_profile { self.flick } else { None };
        self.applied_snap = if with_profile { self.snap } else { 0.0 };
        let fov_v = self.fov_v.unwrap_or(60.0);
        let scale = if self.kind == Kind::Drill { self.drill.as_ref().map(|d| d.target_scale).unwrap_or(1.0) } else { 1.0 };
        self.radius_deg = (0.0125 * fov_v * self.target_size * scale).max(0.15);
        self.target_deg = V2::from_angle_deg(angle).scale(frac * self.max_dist());
        self.view = V2::ZERO;
        self.onset = t;
        self.samples.clear();
        self.path.clear();
        self.path.push(V2::ZERO);
        self.phase = Phase::Target;
        let target_counts = self.target_deg.scale(1.0 / self.deg_per_count);
        let radius_counts = self.radius_deg / self.deg_per_count;
        let applied = self.applied;
        self.src.on_target(target_counts, radius_counts, &applied, t);
    }

    fn finish_trial(&mut self, t: f64, click: Option<f64>) {
        let hit = self.view.sub(self.target_deg).len() <= self.radius_deg && click.is_some();
        if hit {
            self.hits += 1;
        }
        self.trials.push(TrialRecord {
            id: self.trials.len() as u32,
            target: self.target_deg.scale(1.0 / self.deg_per_count),
            radius: self.radius_deg / self.deg_per_count,
            distance_deg: self.target_deg.len(),
            applied: self.applied,
            samples: std::mem::take(&mut self.samples),
            click_t: click,
            curve: self.applied_curve,
            flick: self.applied_flick,
            angle_snap: self.applied_snap,
        });
        self.last_hit = hit;
        self.last_path = std::mem::take(&mut self.path);
        self.last_target = self.target_deg;
        self.phase = Phase::Feedback;
        self.feedback_until = t + 0.32;
        self.idx += 1;
        if !matches!(self.kind, Kind::Practice | Kind::Drill) && self.idx >= self.plan.len() {
            self.exit = Exit::Finished;
        }
        if let Some(limit) = self.limit {
            if self.trials.len() >= limit {
                self.exit = Exit::Finished;
            }
        }
    }

    /// Process every pending event in time order.
    pub fn update(&mut self) {
        let mut events = self.src.drain();
        if self.paused || self.exit != Exit::Running || self.fov_v.is_none() {
            return;
        }
        events.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal));
        let now = self.src.now();
        let mut i = 0;
        loop {
            if self.exit != Exit::Running {
                break;
            }
            let next_t = events.get(i).map(|e| e.t).unwrap_or(f64::INFINITY);
            let horizon = next_t.min(now);
            match self.phase {
                Phase::Ready if self.ready_until <= horizon => {
                    let t = self.ready_until;
                    self.show_target(t);
                    continue;
                }
                Phase::Feedback if self.feedback_until <= horizon => {
                    self.phase = Phase::Ready;
                    self.ready_until = self.feedback_until + self.hold_time();
                    continue;
                }
                Phase::Target if self.onset + TIMEOUT <= horizon => {
                    let t = self.onset + TIMEOUT;
                    self.finish_trial(t, None);
                    continue;
                }
                _ => {}
            }
            if i >= events.len() {
                break;
            }
            let e = events[i];
            i += 1;
            let dt_ms = ((e.t - self.last_event_t) * 1000.0).max(0.0);
            if e.dx != 0 || e.dy != 0 {
                self.last_event_t = e.t;
            }
            match self.phase {
                Phase::Ready => {
                    if e.dx.abs() + e.dy.abs() > 1 {
                        // Must start from rest: any real movement restarts the hold.
                        self.ready_until = self.ready_until.max(e.t + self.rng.range(0.30, 0.55));
                    }
                }
                Phase::Target => {
                    if e.dx != 0 || e.dy != 0 {
                        self.samples.push(Sample { t: e.t - self.onset, dx: e.dx as f64, dy: e.dy as f64 });
                        let d = aimjuster::core::flick::Gain::new(self.applied_curve, self.applied_flick).with_snap(self.applied_snap).apply(&self.applied, V2::new(e.dx as f64, e.dy as f64), dt_ms).scale(self.deg_per_count);
                        self.view = self.view.add(d);
                        if self.path.len() < 20000 {
                            self.path.push(self.view);
                        }
                    }
                    if e.buttons & LEFT_DOWN != 0 {
                        self.finish_trial(e.t, Some(e.t - self.onset));
                    }
                }
                Phase::Feedback => {}
            }
        }
    }

    fn set_grab(&mut self, ctx: &egui::Context, on: bool) {
        if self.grabbed != on {
            self.grabbed = on;
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(if on { egui::CursorGrab::Confined } else { egui::CursorGrab::None }));
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(!on));
        }
    }

    pub fn release(&mut self, ctx: &egui::Context) {
        self.set_grab(ctx, false);
    }

    /// Draw the arena and handle Esc / focus. Returns whether the trainer is still running.
    pub fn ui(&mut self, ui: &mut egui::Ui, acc: Color32, simulated: bool) -> Exit {
        let ctx = ui.ctx().clone();
        let (esc, focused) = ctx.input(|i| (i.key_pressed(Key::Escape), i.viewport().focused.unwrap_or(true)));
        if esc && self.exit == Exit::Running {
            self.paused = !self.paused;
        }
        if !focused && !simulated && !self.paused && self.exit == Exit::Running {
            self.paused = true;
            self.notice = "Paused because AimJuster lost focus.".into();
        }
        let rect = ui.max_rect();
        if self.fov_v.is_none() && rect.width() > 100.0 && rect.height() > 100.0 {
            let h = (self.fov_h.to_radians() / 2.0).tan();
            self.fov_v = Some(2.0 * (h * rect.height() as f64 / rect.width() as f64).atan().to_degrees());
        }
        self.update();
        let running = self.exit == Exit::Running && !self.paused;
        self.set_grab(&ctx, running && !simulated);
        ctx.request_repaint();

        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, BG());
        let fov_v = self.fov_v.unwrap_or(60.0);
        let ppd = (rect.height() as f64 / fov_v).min(rect.width() as f64 / self.fov_h) as f32;
        let c = rect.center();
        let to_screen = |deg: V2, view: V2| c + vec2(((deg.x - view.x) as f32) * ppd, ((deg.y - view.y) as f32) * ppd);
        // World grid every 5° that moves with the view.
        let grid = 5.0f64;
        let vx = self.view.x.rem_euclid(grid);
        let vy = self.view.y.rem_euclid(grid);
        let step = grid as f32 * ppd;
        if step > 6.0 {
            let mut x = c.x - vx as f32 * ppd - (rect.width() / step).ceil() * step;
            while x < rect.right() {
                if x > rect.left() {
                    p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, Color32::from_rgb(19, 24, 33)));
                }
                x += step;
            }
            let mut y = c.y - vy as f32 * ppd - (rect.height() / step).ceil() * step;
            while y < rect.bottom() {
                if y > rect.top() {
                    p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0, Color32::from_rgb(19, 24, 33)));
                }
                y += step;
            }
        }
        let rpx = (self.radius_deg as f32 * ppd).max(4.0);
        match self.phase {
            Phase::Target => {
                let at = to_screen(self.target_deg, self.view);
                for k in 0..4 {
                    p.circle_filled(at, rpx * (1.9 - k as f32 * 0.22), acc.linear_multiply(0.035));
                }
                p.circle_filled(at, rpx, acc.linear_multiply(0.85));
                p.circle_stroke(at, rpx, Stroke::new(2.0, Color32::WHITE.linear_multiply(0.8)));
                p.circle_filled(at, (rpx * 0.22).max(1.5), Color32::WHITE);
            }
            Phase::Feedback => {
                let at = to_screen(self.last_target, *self.last_path.last().unwrap_or(&V2::ZERO));
                let col = if self.last_hit { GOOD } else { WARN };
                p.circle_stroke(at, rpx * 1.15, Stroke::new(2.5, col));
                if self.show_trails && self.last_path.len() > 1 {
                    let end = *self.last_path.last().unwrap();
                    let pts: Vec<egui::Pos2> = self.last_path.iter().step_by((self.last_path.len() / 400).max(1)).map(|v| to_screen(*v, end)).collect();
                    p.add(egui::Shape::line(pts, Stroke::new(1.5, acc.linear_multiply(0.5))));
                }
            }
            Phase::Ready => {
                p.text(c + vec2(0.0, 46.0), Align2::CENTER_CENTER, "hold still", FontId::proportional(13.0), FAINT());
            }
        }
        // Crosshair: yours from the Design page, or the built-in one.
        if !super::design_page::draw_user_crosshair(ui.ctx(), &p, c) {
            let cc = Color32::WHITE;
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let d = vec2(dx, dy);
                p.line_segment([c + d * 5.0, c + d * 14.0], Stroke::new(2.0, cc));
            }
            p.circle_filled(c, 1.6, cc);
        }

        // HUD.
        let title = match self.kind {
            Kind::Calibration => "Calibration",
            Kind::Verify => "Blind check",
            Kind::Practice => "Practice",
            Kind::Drill => "Coach drill",
        };
        p.text(rect.left_top() + vec2(24.0, 20.0), Align2::LEFT_TOP, title, strong_font(18.0), TEXT());
        let progress = match (self.total(), self.limit) {
            (0, Some(l)) => format!("{} / {}", self.done(), l),
            (0, None) => format!("{} targets", self.done()),
            (t, _) => format!("{} / {}", self.done(), t),
        };
        p.text(rect.right_top() + vec2(-24.0, 20.0), Align2::RIGHT_TOP, progress, strong_font(18.0), TEXT());
        if self.total() > 0 {
            let bar = Rect::from_min_size(rect.left_top() + vec2(24.0, 50.0), vec2(rect.width() - 48.0, 4.0));
            p.rect_filled(bar, 2.0, CARD_HI());
            let mut fill = bar;
            fill.set_width(bar.width() * self.done() as f32 / self.total() as f32);
            p.rect_filled(fill, 2.0, acc);
        }
        let hint = if matches!(self.kind, Kind::Practice | Kind::Drill) { "Flick and click. Esc to stop." } else { "Flick to each target and click. Don't move until it appears. Esc pauses." };
        p.text(rect.center_bottom() + vec2(0.0, -24.0), Align2::CENTER_BOTTOM, hint, FontId::proportional(13.0), FAINT());
        if let Some(tip) = &self.tip {
            let step = match self.phase {
                Phase::Ready => "1  Hold the mouse still — the target appears by itself.",
                Phase::Target => "2  Flick to it like in a game and click. Fast and natural beats slow and perfect.",
                Phase::Feedback => "3  Green ring = hit, amber = miss. The line shows your path.",
            };
            let box_rect = Rect::from_center_size(rect.center_top() + vec2(0.0, 112.0), vec2(620.0, 70.0));
            p.rect_filled(box_rect, 12.0, CARD().linear_multiply(0.92));
            p.rect_stroke(box_rect, 12.0, Stroke::new(1.0, acc.linear_multiply(0.5)));
            p.text(box_rect.center_top() + vec2(0.0, 18.0), Align2::CENTER_CENTER, tip, strong_font(15.0), acc);
            p.text(box_rect.center_top() + vec2(0.0, 46.0), Align2::CENTER_CENTER, step, FontId::proportional(13.5), TEXT());
        }
        if self.done() > 0 {
            p.text(rect.left_bottom() + vec2(24.0, -24.0), Align2::LEFT_BOTTOM, format!("hits {:.0}%", self.hits as f64 * 100.0 / self.done() as f64), FontId::proportional(13.0), DIM());
        }
        if simulated {
            p.text(rect.right_bottom() + vec2(-24.0, -24.0), Align2::RIGHT_BOTTOM, "simulated player", FontId::proportional(12.0), VIOLET);
        }

        if self.paused && self.exit == Exit::Running {
            p.rect_filled(rect, 0.0, Color32::from_black_alpha(170));
            let mut action = None;
            egui::Area::new(egui::Id::new("trainer-pause")).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(&ctx, |ui| {
                card(ui, "Paused", |ui| {
                    ui.set_width(340.0);
                    if !self.notice.is_empty() {
                        ui.label(egui::RichText::new(&self.notice).color(DIM()));
                    }
                    ui.label(format!("{} of {} flicks recorded.", self.done(), self.total().max(self.done())));
                    ui.add_space(8.0);
                    if primary(ui, "Resume", acc).clicked() {
                        action = Some(0);
                    }
                    let can_finish = match self.kind {
                        Kind::Practice => true,
                        Kind::Drill => self.done() >= 10,
                        Kind::Calibration => self.done() >= calibrate::MIN_VALID,
                        Kind::Verify => self.done() >= 20,
                    };
                    if can_finish && secondary(ui, "Finish with what I have").clicked() {
                        action = Some(1);
                    }
                    if secondary(ui, "Discard and leave").clicked() {
                        action = Some(2);
                    }
                });
            });
            match action {
                Some(0) => {
                    self.paused = false;
                    self.notice.clear();
                    let now = self.src.now();
                    self.src.drain();
                    // Restart the current target from rest.
                    self.samples.clear();
                    self.phase = Phase::Ready;
                    self.ready_until = now + 1.0;
                }
                Some(1) => self.exit = Exit::Finished,
                Some(2) => self.exit = Exit::Cancelled,
                _ => {}
            }
        }
        if self.exit != Exit::Running {
            self.set_grab(&ctx, false);
        }
        self.exit
    }
}

/// Run a whole session with a simulated player and no window, on a manual clock that advances in
/// 4 ms steps. Exercises the exact event logic the live trainer uses.
pub fn run_headless(player: SimPlayer, kind: Kind, mode: Mode, profile: Profile, deg_per_count: f64, fov_h: f64, fov_v: f64, seed: u64) -> Vec<TrialRecord> {
    let clock = std::rc::Rc::new(std::cell::Cell::new(1000.0));
    let src = SimSource::manual(player, clock.clone());
    let mut t = Trainer::new(kind, mode, profile, Box::new(src), deg_per_count, fov_h, 1.0, seed);
    t.fov_v = Some(fov_v);
    let mut guard = 0u64;
    while t.exit == Exit::Running && guard < 5_000_000 {
        clock.set(clock.get() + 0.004);
        t.update();
        guard += 1;
    }
    t.trials
}

#[cfg(test)]
mod tests {
    use super::*;
    use aimjuster::core::analysis::AnalysisConfig;
    use aimjuster::core::fit::FitConfig;

    #[test]
    fn headless_calibration_recovers_the_hidden_bias() {
        let bias = Profile { sens: 0.9, yx: 0.93, left: 1.06, up: 1.0, rotation: 0.0 };
        let mut player = SimPlayer::new(bias, 42);
        player.noise_along = 0.08;
        // 40 cm/360 at 800 DPI, 103° FOV on a 16:9 arena.
        let dpc = aimjuster::core::games::deg_per_count(40.0, 800.0);
        let trials = run_headless(player, Kind::Calibration, Mode::Standard, Profile::IDENTITY, dpc, 103.0, 70.5, 7);
        assert_eq!(trials.len(), Mode::Standard.trials());
        assert!(trials.iter().all(|t| t.click_t.is_some()), "every simulated flick ends in a click");
        let (res, _) = aimjuster::core::calibrate::calibrate(&trials, &AnalysisConfig::default(), &FitConfig { bootstrap: 80, ..FitConfig::default() });
        assert!(res.ok, "{}", res.message);
        let p = res.driver.profile;
        assert!((p.sens / 0.9 - 1.0).abs() < 0.03, "{p:?}");
        assert!((p.yx / 0.93 - 1.0).abs() < 0.035, "{p:?}");
        assert!((p.left / 1.06 - 1.0).abs() < 0.035, "{p:?}");
    }

    #[test]
    fn practice_applies_the_profile_to_every_report() {
        let player = SimPlayer::new(Profile::IDENTITY, 3);
        let clock = std::rc::Rc::new(std::cell::Cell::new(1000.0));
        let src = SimSource::manual(player, clock.clone());
        let prof = Profile { sens: 1.2, ..Profile::IDENTITY };
        let mut t = Trainer::new(Kind::Practice, Mode::Quick, prof, Box::new(src), 0.03, 103.0, 1.0, 1);
        t.fov_v = Some(70.0);
        while t.trials.len() < 5 {
            clock.set(clock.get() + 0.004);
            t.update();
        }
        assert!(t.trials.iter().all(|r| r.applied == prof));
    }
}

/// Live input self-test: the real raw-input capture feeding the real trainer. Injects 40 small
/// movements through Windows (then 40 back, so the cursor ends where it started) and checks that
/// the trainer recorded every count with sane timestamps and applied the profile to its view.
/// No clicks are sent.
pub fn live_input_test() -> Result<String, String> {
    use crate::app::rawinput::inject_move;
    // Never inject input while a game with anti-cheat is running.
    if let Some(game) = running_protected_game() {
        return Err(format!("{game} is running. This test injects mouse movement, so it refuses to run next to a game with anti-cheat. Close the game and try again."));
    }
    let src = LiveSource::software_only()?;
    let prof = Profile { sens: 1.5, ..Profile::IDENTITY };
    let mut t = Trainer::new(Kind::Practice, Mode::Quick, prof, Box::new(src), 0.03, 103.0, 1.0, 1);
    t.fov_v = Some(70.0);
    let start = std::time::Instant::now();
    while t.phase != Phase::Target {
        t.update();
        std::thread::sleep(std::time::Duration::from_millis(5));
        if start.elapsed().as_secs() > 8 {
            return Err("No target appeared: the mouse never held still for half a second.".into());
        }
    }
    let mut sent = 0;
    for _ in 0..40 {
        if inject_move(5, 3) {
            sent += 1;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    if sent == 0 {
        return Err("Windows refused SendInput (another window with higher rights is in front, or the desktop is locked). The capture itself was running; try again with a normal window in front.".into());
    }
    std::thread::sleep(std::time::Duration::from_millis(60));
    t.update();
    let samples = t.samples.clone();
    let view = t.view;
    for _ in 0..40 {
        inject_move(-5, -3);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let (sx, sy) = samples.iter().fold((0.0, 0.0), |a, s| (a.0 + s.dx, a.1 + s.dy));
    let monotonic = samples.windows(2).all(|w| w[1].t >= w[0].t);
    let span_ms = samples.last().map(|s| s.t).unwrap_or(0.0) * 1000.0 - samples.first().map(|s| s.t).unwrap_or(0.0) * 1000.0;
    let expect_view = 200.0 * 1.5 * 0.03;
    // Windows may merge injected moves that land in the same instant into fewer reports, so the
    // check is on the totals (every count must arrive) rather than on the number of reports.
    let ok = !samples.is_empty() && (sx - 200.0).abs() < 1e-9 && (sy - 120.0).abs() < 1e-9 && monotonic && (view.x - expect_view).abs() < 1e-6 && (view.y - 120.0 * 1.5 * 0.03).abs() < 1e-6;
    let report = format!(
        "{} reports, raw sum ({sx}, {sy}) expected (200, 120), timestamps {} over {span_ms:.1} ms, trainer view ({:.4}°, {:.4}°) expected ({expect_view:.4}°, {:.4}°) with the 1.5x test profile",
        samples.len(),
        if monotonic { "in order" } else { "OUT OF ORDER" },
        view.x,
        view.y,
        120.0 * 1.5 * 0.03
    );
    if ok {
        Ok(report)
    } else {
        Err(format!("{report} (if you moved the mouse during the test, run it again)"))
    }
}

/// The first running game (with anti-cheat) from a known list, if any.
pub fn running_protected_game() -> Option<String> {
    const GAMES: [(&str, &str); 12] = [
        ("valorant-win64-shipping.exe", "VALORANT"),
        ("cs2.exe", "Counter-Strike 2"),
        ("r5apex.exe", "Apex Legends"),
        ("r5apex_dx12.exe", "Apex Legends"),
        ("fortniteclient-win64-shipping.exe", "Fortnite"),
        ("overwatch.exe", "Overwatch 2"),
        ("tslgame.exe", "PUBG"),
        ("rainbowsix.exe", "Rainbow Six Siege"),
        ("rainbowsix_be.exe", "Rainbow Six Siege"),
        ("cod.exe", "Call of Duty"),
        ("league of legends.exe", "League of Legends"),
        ("faceit.exe", "FACEIT"),
    ];
    let mut cmd = std::process::Command::new("tasklist");
    cmd.args(["/fo", "csv", "/nh"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().ok()?;
    let list = String::from_utf8_lossy(&out.stdout).to_lowercase();
    GAMES.iter().find(|(exe, _)| list.contains(&format!("\"{exe}\""))).map(|(_, name)| name.to_string())
}
