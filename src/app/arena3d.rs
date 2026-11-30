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
}

/// Direction for yaw (right +) and pitch (up +), degrees.
pub fn dir(yaw: f64, pitch: f64) -> V3 {
    let (y, p) = (yaw.to_radians(), pitch.to_radians());
    V3::new(y.sin() * p.cos(), p.sin(), y.cos() * p.cos())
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
}

impl Arena {
    pub fn new(profile: Profile, gain: aimjuster::core::flick::Gain, deg_per_count: f64, fov_h: f64, target_size: f64, seed: u64) -> Result<Arena, String> {
        let cap = RawCapture::start()?;
        let mut a = Arena {
            cap,
            yaw: 0.0,
            pitch: 0.0,
            target: (0.0, 0.0),
            radius_deg: (1.1 * target_size).clamp(0.4, 4.0),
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
        };
        a.spawn(super::rawinput::now());
        Ok(a)
    }

    fn spawn(&mut self, t: f64) {
        // Somewhere around where you look, 8° up to 40% of your field of view away.
        let a = self.rng.range(8.0, (self.fov_h * 0.4).max(12.0));
        let phi = self.rng.range(0.0, std::f64::consts::TAU);
        let pitch = (self.pitch + a * phi.sin()).clamp(-55.0, 55.0);
        self.target = (self.yaw + a * phi.cos(), pitch);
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
        if !self.grabbed && self.result.is_none() {
            self.grabbed = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(egui::CursorGrab::Confined));
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(false));
        }
        let now = super::rawinput::now();
        // Mouse: your preset and curve, then your game's degrees per count.
        for e in self.cap.drain() {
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
            if e.buttons & 0x0001 != 0 && self.result.is_none() {
                if !self.started {
                    self.started = true;
                    self.spawn(e.t);
                    continue;
                }
                self.clicks += 1;
                let err = angle_between(dir(self.yaw, self.pitch), dir(self.target.0, self.target.1));
                let hit = err <= self.radius_deg;
                if self.first_click.is_none() {
                    self.first_click = Some(err);
                    self.first_errors.push(err);
                    if hit {
                        self.first_hits += 1;
                    }
                }
                if hit {
                    self.times.push(e.t - self.shown_at);
                    self.flash = e.t;
                    if self.times.len() >= TARGETS {
                        let n = self.times.len() as f64;
                        self.result = Some(ArenaResult { hits: self.times.len(), clicks: self.clicks, time: self.times.iter().sum::<f64>() / n, first_error: self.first_errors.iter().sum::<f64>() / self.first_errors.len().max(1) as f64, first_hit: self.first_hits as f64 / self.first_errors.len().max(1) as f64 });
                        self.release(&ctx);
                    } else {
                        self.spawn(e.t);
                    }
                }
            }
        }

        let rect = ui.max_rect();
        let p = ui.painter_at(rect);
        // Sky / room gradient.
        let mut mesh = egui::Mesh::default();
        for (pos, c) in [(rect.left_top(), Color32::from_rgb(20, 26, 40)), (rect.right_top(), Color32::from_rgb(20, 26, 40)), (rect.right_bottom(), Color32::from_rgb(9, 11, 16)), (rect.left_bottom(), Color32::from_rgb(9, 11, 16))] {
            mesh.colored_vertex(pos, c);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(egui::Shape::mesh(mesh));
        let c = rect.center();
        let f = (rect.width() as f64 / 2.0) / (self.fov_h.to_radians() / 2.0).tan();
        let fwd = dir(self.yaw, self.pitch);
        let right = V3::new(self.yaw.to_radians().cos(), 0.0, -self.yaw.to_radians().sin());
        let up = fwd.cross(right);
        let cam = |pt: V3| (pt.dot(right), pt.dot(up), pt.dot(fwd));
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
        let gc = Color32::from_rgb(38, 48, 66);
        for i in -20..=20 {
            let k = i as f64 * 3.0;
            line(V3::new(k, floor, -60.0), V3::new(k, floor, 60.0), gc, 1.0);
            line(V3::new(-60.0, floor, k), V3::new(60.0, floor, k), gc, 1.0);
        }
        let dome = 80.0;
        let dc = Color32::from_rgb(30, 38, 54);
        for lat in [-30.0f64, 0.0, 30.0, 60.0] {
            for i in 0..36 {
                line(dir(i as f64 * 10.0, lat).scale(dome), dir((i + 1) as f64 * 10.0, lat).scale(dome), dc, 1.0);
            }
        }
        for lon in (0..360).step_by(30) {
            for j in -6..9 {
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
                for (i, k) in [1.0f32, 0.8, 0.6, 0.4, 0.22].iter().enumerate() {
                    let shade = 0.45 + 0.13 * i as f32;
                    p.circle_filled(center - vec2(r * (1.0 - k) * 0.35, r * (1.0 - k) * 0.35), r * k, Color32::from_rgb((acc.r() as f32 * shade).min(255.0) as u8, (acc.g() as f32 * shade).min(255.0) as u8, (acc.b() as f32 * shade).min(255.0) as u8));
                }
                p.circle_stroke(center, r, Stroke::new(1.0, acc.linear_multiply(0.6)));
            } else {
                // Behind or beside you: an arrow at the edge toward it.
                let d = V2::new(x, y);
                let len = (d.x * d.x + d.y * d.y).sqrt().max(1e-6);
                let edge: Pos2 = c + vec2((d.x / len * (rect.width() as f64 * 0.42)) as f32, -(d.y / len * (rect.height() as f64 * 0.42)) as f32);
                p.circle_filled(edge, 7.0, acc);
            }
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
        if !self.started {
            hud(c + vec2(0.0, -60.0), egui::Align2::CENTER_CENTER, "3D flick test".into(), 28.0, TEXT());
            hud(c + vec2(0.0, -28.0), egui::Align2::CENTER_CENTER, format!("{TARGETS} targets · your game sensitivity and preset · click to start · Esc to leave"), 15.0, DIM());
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
            hud(rect.left_top() + vec2(20.0, 20.0), egui::Align2::LEFT_TOP, format!("{} / {TARGETS}", self.times.len()), 18.0, TEXT());
            let last = self.times.last().map(|t| format!("last {:.0} ms", t * 1000.0)).unwrap_or_default();
            hud(rect.right_top() + vec2(-20.0, 20.0), egui::Align2::RIGHT_TOP, last, 16.0, DIM());
        }
        false
    }
}

impl App {
    pub fn start_arena(&mut self) {
        let dpc = self.deg_per_count();
        if !(dpc > 0.0 && dpc.is_finite()) {
            self.toast("Set your DPI and game sensitivity (or cm/360) first.", WARN);
            self.page = super::Page::Settings;
            return;
        }
        let gain = self.active.gain().with_snap(self.active.angle_snap);
        match Arena::new(self.active.profile, gain, dpc, self.settings.fov_h, self.settings.target_size, (self.time * 1000.0) as u64 ^ 0x3D) {
            Ok(a) => {
                self.hold_driver_neutral();
                self.arena = Some(a);
            }
            Err(e) => self.toast(format!("Raw mouse input failed: {e}"), BAD),
        }
    }

    pub fn arena_card(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        card(ui, "3D flick test", |ui| {
            ui.label(RichText::new("A 3D room you look around in with your mouse, at your exact game sensitivity, with your active preset and flick curve applied the way your driver applies them. Flick to the spheres and click: AimJuster measures time to hit, how often the first click lands and how far it's off. 30 targets.").size(12.5).color(DIM()));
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
