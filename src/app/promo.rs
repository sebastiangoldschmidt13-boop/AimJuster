// SPDX-License-Identifier: MIT
//! The banner at the top of Home: wide slides that rotate on their own (every 7 s, the timer paused while
//! you point at it or the window is in the background), slide in with an eased glide, and take
//! you somewhere when clicked: the Discord server, FrSpeefe's links, the 4Fund page, or a new
//! feature in the app. The art is drawn in code (no image files, no download), so it follows the
//! accent colour and costs nothing while it sits still: it only repaints while it moves.

use super::theme::*;
use super::{App, Page};
use egui::{pos2, vec2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Go {
    Url(&'static str),
    Page(Page),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Art {
    Community,
    Socials,
    Support,
    Games,
    Speed,
}

pub struct Slide {
    pub tag: &'static str,
    pub title: &'static str,
    pub body: &'static str,
    pub cta: &'static str,
    pub go: Go,
    pub art: Art,
    /// Gradient, left to right.
    pub c1: Color32,
    pub c2: Color32,
}

pub fn slides() -> [Slide; 5] {
    [
        Slide {
            tag: "COMMUNITY",
            title: "Join the AimJuster Discord",
            body: "Aim routines, settings help, new features first, and people who play your game.",
            cta: "Join the Discord",
            go: Go::Url(aimjuster::DISCORD_URL),
            art: Art::Community,
            c1: Color32::from_rgb(38, 44, 110),
            c2: Color32::from_rgb(88, 101, 242),
        },
        Slide {
            tag: "NEW IN 1.2",
            title: "Train for your game",
            body: "VALORANT, CS2, Overwatch 2, Apex Legends, Fortnite and Rainbow Six Siege each have their own levels, plus movement, laser and quickscope rounds.",
            cta: "Open Skills training",
            go: Go::Page(Page::Skills),
            art: Art::Games,
            c1: Color32::from_rgb(70, 16, 28),
            c2: Color32::from_rgb(214, 60, 74),
        },
        Slide {
            tag: "FOLLOW",
            title: "Clips, tips and what's next",
            body: "Follow FrSpeefe for short aim tips, behind the scenes and every new feature as it lands.",
            cta: "Open my links",
            go: Go::Url(aimjuster::SOCIALS_URL),
            art: Art::Socials,
            c1: Color32::from_rgb(56, 18, 72),
            c2: Color32::from_rgb(196, 74, 168),
        },
        Slide {
            tag: "LOW DELAY",
            title: "Check your PC in one click",
            body: "Power plan, Game Mode, mouse acceleration, USB sleep and a connection test: only the settings that really matter.",
            cta: "Open Low delay",
            go: Go::Page(Page::Settings),
            art: Art::Speed,
            c1: Color32::from_rgb(10, 50, 52),
            c2: Color32::from_rgb(34, 170, 150),
        },
        Slide {
            tag: "SUPPORT",
            title: "Keep AimJuster free",
            body: "No ads, no account needed, open source. If it helped your aim, a small tip on 4Fund keeps it going.",
            cta: "Support on 4Fund",
            go: Go::Url(aimjuster::DONATE_URL),
            art: Art::Support,
            c1: Color32::from_rgb(70, 40, 10),
            c2: Color32::from_rgb(232, 150, 52),
        },
    ]
}

const SHOW_FOR: f64 = 7.0;
const GLIDE: f64 = 0.55;

#[derive(Default)]
pub struct PromoState {
    pub idx: usize,
    pub prev: Option<usize>,
    /// +1 slides in from the right, -1 from the left.
    pub dir: f32,
    pub changed_at: f64,
    /// When the current slide started showing (counting only time it could be seen).
    pub shown_since: f64,
    pub started: bool,
}

impl PromoState {
    pub fn go_to(&mut self, i: usize, now: f64, n: usize) {
        if i == self.idx {
            return;
        }
        let fwd = (i + n - self.idx) % n <= n / 2;
        self.prev = Some(self.idx);
        self.dir = if fwd { 1.0 } else { -1.0 };
        self.idx = i;
        self.changed_at = now;
        self.shown_since = now;
    }
}

fn ease(k: f32) -> f32 {
    1.0 - (1.0 - k).powi(3)
}

fn gradient(p: &egui::Painter, r: Rect, a: Color32, b: Color32) {
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), a);
    m.colored_vertex(r.right_top(), b);
    m.colored_vertex(r.right_bottom(), b);
    m.colored_vertex(r.left_bottom(), a);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

fn soft(c: Color32, a: f32) -> Color32 {
    see_through(c, a)
}

/// The picture on the right of a slide, inside `r`. `t` (seconds) keeps every picture gently
/// moving: bubbles bob and type, a flick lands on the target again and again, hearts float up,
/// the delay line runs, the heart beats. Calm loops, nothing that flashes.
fn art(p: &egui::Painter, r: Rect, kind: Art, t: f32) {
    let c = r.center();
    let s = r.height() / 180.0;
    let white = Color32::WHITE;
    let tau = std::f32::consts::TAU;
    match kind {
        Art::Community => {
            // Chat bubbles stacked like a channel (they bob), someone typing, and a crosshair
            // badge with a ring that pulses out.
            for (i, (dx, dy, w, a)) in [(-70.0, -40.0, 150.0, 0.95), (-30.0, 6.0, 170.0, 0.75), (-80.0, 52.0, 120.0, 0.55)].into_iter().enumerate() {
                let o = vec2(dx * s, (dy + (t * 1.4 + i as f32 * 1.1).sin() * 5.0) * s);
                let b = Rect::from_min_size(c + o, vec2(w * s, 34.0 * s));
                p.rect_filled(b, 12.0 * s, soft(white, 0.16 * a + 0.06));
                p.circle_filled(b.left_center() + vec2(18.0 * s, 0.0), 9.0 * s, soft(white, a));
                p.rect_filled(Rect::from_min_size(b.left_center() + vec2(34.0 * s, -5.0 * s), vec2((w - 60.0) * s, 4.0 * s)), 2.0, soft(white, 0.7 * a));
                p.rect_filled(Rect::from_min_size(b.left_center() + vec2(34.0 * s, 3.0 * s), vec2((w - 90.0) * s, 3.0 * s)), 2.0, soft(white, 0.4 * a));
            }
            let typing = Rect::from_min_size(c + vec2(60.0 * s, 52.0 * s), vec2(58.0 * s, 28.0 * s));
            p.rect_filled(typing, 12.0 * s, soft(white, 0.18));
            for i in 0..3 {
                let up = ((t * 4.0 - i as f32 * 0.7).sin() * 0.5 + 0.5).powi(2);
                p.circle_filled(typing.left_center() + vec2((16.0 + i as f32 * 13.0) * s, -up * 4.0 * s), 3.5 * s, soft(white, 0.5 + 0.5 * up));
            }
            let badge = c + vec2(95.0 * s, -52.0 * s);
            let k = (t / 2.2).fract();
            p.circle_stroke(badge, (26.0 + 22.0 * k) * s, Stroke::new(2.0 * s, soft(white, 0.5 * (1.0 - k))));
            p.circle_filled(badge, 26.0 * s, white);
            let blurple = Color32::from_rgb(88, 101, 242);
            p.circle_stroke(badge, 13.0 * s, Stroke::new(3.0 * s, blurple));
            for d in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] {
                p.line_segment([badge + d * 6.0 * s, badge + d * 19.0 * s], Stroke::new(3.0 * s, blurple));
            }
        }
        Art::Games => {
            // A flick that lands on the target every 2.4 s: the trail draws in, the target ripples
            // on the hit, the mode chips float.
            let tc = c + vec2(40.0 * s, -4.0 * s);
            let cycle = (t / 2.4).fract();
            let fly = (cycle / 0.45).clamp(0.0, 1.0);
            let after = ((cycle - 0.45) / 0.55).clamp(0.0, 1.0);
            let hit_pop = if fly >= 1.0 { 1.0 - after } else { 0.0 };
            for (i, rr) in [62.0, 44.0, 26.0].into_iter().enumerate() {
                p.circle_stroke(tc, (rr + 3.0 * hit_pop) * s, Stroke::new(3.0 * s, soft(white, 0.35 + i as f32 * 0.25)));
            }
            if fly >= 1.0 {
                p.circle_stroke(tc, (26.0 + 60.0 * after) * s, Stroke::new(2.5 * s, soft(white, 0.6 * (1.0 - after))));
            }
            p.circle_filled(tc, (10.0 + 3.0 * hit_pop) * s, white);
            let start = tc + vec2(-150.0 * s, 60.0 * s);
            let n = 16;
            let head = ease(fly);
            for i in 0..n {
                let k = i as f32 / (n - 1) as f32 * head;
                let q = start + (tc - start) * k + vec2(0.0, -24.0 * s * (k * std::f32::consts::PI).sin());
                let fade = if fly >= 1.0 { 1.0 - after } else { 1.0 };
                p.circle_filled(q, (1.5 + 3.0 * (i as f32 / n as f32)) * s, soft(white, (0.15 + 0.6 * i as f32 / n as f32) * fade));
            }
            for (i, w) in [52.0, 40.0, 64.0].into_iter().enumerate() {
                let o = vec2((-150.0 + i as f32 * 70.0) * s, -70.0 * s + (t * 1.2 + i as f32 * 1.4).sin() * 5.0 * s);
                p.rect_filled(Rect::from_min_size(c + o, vec2(w * s, 16.0 * s)), 8.0 * s, soft(white, 0.22));
            }
        }
        Art::Socials => {
            // A phone whose play button pulses, with hearts floating up and fading.
            let ph = Rect::from_center_size(c + vec2(20.0 * s, 0.0), vec2(92.0 * s, 160.0 * s));
            p.rect_filled(ph, 16.0 * s, soft(Color32::BLACK, 0.35));
            p.rect_stroke(ph, 16.0 * s, Stroke::new(2.5 * s, soft(white, 0.85)));
            let pc = ph.center();
            let beat = 1.0 + 0.06 * (t * tau / 1.6).sin().max(0.0);
            p.circle_filled(pc, 24.0 * s * beat, soft(white, 0.92));
            let tri = vec![pc + vec2(-7.0 * s, -11.0 * s), pc + vec2(12.0 * s, 0.0), pc + vec2(-7.0 * s, 11.0 * s)];
            p.add(Shape::convex_polygon(tri, Color32::from_rgb(196, 74, 168), Stroke::NONE));
            for (i, (dx, sz)) in [(70.0, 1.0), (92.0, 0.7), (-66.0, 0.85), (-88.0, 0.6)].into_iter().enumerate() {
                let k = (t / 3.2 + i as f32 * 0.27).fract();
                let o = vec2((dx + (k * tau + i as f32).sin() * 6.0) * s, (60.0 - k * 130.0) * s);
                let a = (k * 4.0).min(1.0) * (1.0 - k);
                heart(p, c + o, 14.0 * s * sz, soft(white, 0.95 * a));
            }
        }
        Art::Speed => {
            // A gauge whose needle settles low (low delay) and a pulse line that runs.
            let gc = c + vec2(20.0 * s, 26.0 * s);
            let rr = 70.0 * s;
            let arc = |a0: f32, a1: f32, col: Color32, w: f32| {
                let pts: Vec<Pos2> = (0..=24).map(|i| {
                    let a = a0 + (a1 - a0) * i as f32 / 24.0;
                    gc + vec2(a.cos(), -a.sin()) * rr
                }).collect();
                p.add(Shape::line(pts, Stroke::new(w, col)));
            };
            arc(std::f32::consts::PI, 0.0, soft(white, 0.25), 10.0 * s);
            arc(std::f32::consts::PI, std::f32::consts::PI * 0.62, white, 10.0 * s);
            let na = std::f32::consts::PI * (0.80 + 0.05 * (t * 1.7).sin() + 0.015 * (t * 7.0).sin());
            p.line_segment([gc, gc + vec2(na.cos(), -na.sin()) * rr * 0.86], Stroke::new(4.0 * s, white));
            p.circle_filled(gc, 7.0 * s, white);
            let shift = ((t * 22.0) % 260.0) as i32;
            let mut pts = vec![];
            for i in 0..=40 {
                let x = -130.0 + i as f32 * 6.5;
                let phase = ((i as f32 * 6.5 + shift as f32) % 260.0) / 6.5;
                let j = phase as i32;
                let y = if (16..20).contains(&j) { [-14.0, 20.0, -26.0, 8.0][(j - 16) as usize] } else { 0.0 };
                pts.push(c + vec2(x * s, (y + 70.0) * s));
            }
            p.add(Shape::line(pts, Stroke::new(2.5 * s, soft(white, 0.7))));
        }
        Art::Support => {
            // A heart that beats, with coins floating up around it.
            let beat = 1.0 + 0.07 * ((t * tau / 1.2).sin().max(0.0)).powi(2);
            heart(p, c + vec2(20.0 * s, 4.0 * s), 62.0 * s * beat, soft(white, 0.95));
            for (i, (dx, dy)) in [(-90.0, 40.0), (-60.0, -50.0), (100.0, -40.0), (110.0, 50.0)].into_iter().enumerate() {
                let o = c + vec2((dx + (t * 0.9 + i as f32).cos() * 4.0) * s, (dy + (t * 1.3 + i as f32 * 1.7).sin() * 7.0) * s);
                p.circle_filled(o, 12.0 * s, soft(white, 0.5));
                p.circle_stroke(o, 8.0 * s, Stroke::new(2.0 * s, soft(white, 0.8)));
            }
        }
    }
}

fn heart(p: &egui::Painter, c: Pos2, size: f32, col: Color32) {
    // The classic heart curve, filled as a fan from its middle (it isn't convex).
    let mut m = egui::Mesh::default();
    m.colored_vertex(c + vec2(0.0, -1.0) * (size / 17.0), col);
    for i in 0..=48 {
        let a = i as f32 / 48.0 * std::f32::consts::TAU;
        let x = 16.0 * a.sin().powi(3);
        let y = 13.0 * a.cos() - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos();
        m.colored_vertex(c + vec2(x, -y) * (size / 17.0), col);
        if i > 0 {
            m.add_triangle(0, i, i + 1);
        }
    }
    p.add(m);
}

impl App {
    /// The rotating banner. Returns quietly if it's switched off.
    pub fn promo_banner(&mut self, ui: &mut egui::Ui) {
        if !self.settings.layout.promo {
            return;
        }
        let list = slides();
        let n = list.len();
        let now = self.time;
        let focused = ui.ctx().input(|i| i.focused);
        let reduce = self.settings.reduce_motion;
        if !self.promo.started {
            self.promo.started = true;
            self.promo.shown_since = now;
            self.promo.changed_at = now - GLIDE;
        }
        let w = ui.available_width();
        let h = (w * 0.2).clamp(170.0, 230.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
        let hovered = resp.hovered();
        // Time doesn't count while you point at it, the window is in the background, or nobody
        // has touched the app for 12 s (then it rests and costs nothing; it goes on with the next
        // mouse move).
        let idle = self.time - self.last_input > 12.0;
        let minimized = ui.ctx().input(|i| i.viewport().minimized.unwrap_or(false));
        // The art keeps moving whenever the window can be seen (not only while you point at it).
        let animate = focused && !minimized && !reduce && self.tour.is_none();
        if hovered || !focused || idle || self.tour.is_some() {
            self.promo.shown_since = now - (now - self.promo.shown_since).min(SHOW_FOR - 0.5);
        }
        if now - self.promo.shown_since >= SHOW_FOR {
            let next = (self.promo.idx + 1) % n;
            self.promo.go_to(next, now, n);
        }
        let k = if reduce { 1.0 } else { ((now - self.promo.changed_at) / GLIDE).clamp(0.0, 1.0) as f32 };
        let e = ease(k);
        if k < 1.0 {
            ui.ctx().request_repaint();
        } else if animate {
            // ~30 frames a second for the moving art; nothing at all once the window is hidden.
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        } else if focused && !idle {
            let left = (SHOW_FOR - (now - self.promo.shown_since)).max(0.05);
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
        let painter = ui.painter_at(rect);
        let drift = if animate || (hovered && !reduce) { now as f32 } else { 0.0 };
        // 3D hover: the art moves against the mouse, the text a little with it.
        let tl = tilt(ui.ctx(), ui.id().with("promo-tilt"), rect, 10.0);
        let par = vec2(tl.ry, -tl.rx) / 10f32.to_radians();
        let draw = |idx: usize, offset: f32, alpha: f32| {
            let s = &list[idx];
            let r = rect.translate(vec2(offset, 0.0));
            gradient(&painter, r, s.c1, s.c2);
            // A soft light in the corner and a fine grid, for depth.
            painter.circle_filled(r.right_top() + vec2(-r.width() * 0.18, r.height() * 0.1), r.height() * 0.9, soft(Color32::WHITE, 0.05 * alpha));
            let art_r = Rect::from_min_max(pos2(r.left() + r.width() * 0.56, r.top()), r.right_bottom()).translate(-par * vec2(14.0, 8.0));
            art(&painter, art_r, s.art, drift);
            // Clear of the left arrow.
            let pad = 62.0;
            let text_w = r.width() * 0.52 - pad;
            let mut y = r.top() + pad - 4.0;
            let tag = painter.layout_no_wrap(super::i18n::s(s.tag), FontId::proportional(11.5), Color32::WHITE);
            let tag_r = Rect::from_min_size(pos2(r.left() + pad, y), tag.size() + vec2(16.0, 6.0));
            painter.rect_filled(tag_r, 10.0, soft(Color32::WHITE, 0.18));
            painter.galley(tag_r.min + vec2(8.0, 3.0), tag, Color32::WHITE);
            y = tag_r.bottom() + 10.0;
            let title = painter.layout(super::i18n::s(s.title), strong_font((h * 0.12).clamp(20.0, 26.0)), Color32::WHITE, text_w);
            let th = title.size().y;
            painter.galley(pos2(r.left() + pad, y), title, Color32::WHITE);
            y += th + 6.0;
            let body = painter.layout(super::i18n::s(s.body), FontId::proportional(13.5), soft(Color32::WHITE, 0.82), text_w);
            let bh = body.size().y;
            painter.galley(pos2(r.left() + pad, y), body, Color32::WHITE);
            y += bh + 14.0;
            let cta = painter.layout_no_wrap(format!("{}  →", super::i18n::s(s.cta)), strong_font(14.0), s.c1);
            let cta_r = Rect::from_min_size(pos2(r.left() + pad, y.min(r.bottom() - 46.0)), cta.size() + vec2(28.0, 14.0));
            painter.rect_filled(cta_r, 9.0, Color32::WHITE);
            painter.galley(cta_r.min + vec2(14.0, 7.0), cta, s.c1);
        };
        if let Some(prev) = self.promo.prev.filter(|_| k < 1.0) {
            draw(prev, -self.promo.dir * w * e, 1.0 - e);
            draw(self.promo.idx, self.promo.dir * w * (1.0 - e), e);
        } else {
            draw(self.promo.idx, 0.0, 1.0);
        }
        // Rounded corners: cover the square corners with the page colour.
        let bg = BG();
        let rr = 14.0;
        for (corner, dx, dy) in [(rect.left_top(), 1.0, 1.0), (rect.right_top(), -1.0, 1.0), (rect.left_bottom(), 1.0, -1.0), (rect.right_bottom(), -1.0, -1.0)] {
            let mut pts = vec![corner];
            for i in 0..=8 {
                let a = i as f32 / 8.0 * std::f32::consts::FRAC_PI_2;
                pts.push(corner + vec2(dx * rr * (1.0 - a.cos()), dy * rr * (1.0 - a.sin())));
            }
            painter.add(Shape::convex_polygon(pts, bg, Stroke::NONE));
        }
        // Dots (click to jump) and arrows (always there; brighter while you point at the banner).
        let dots_y = rect.bottom() - 16.0;
        let mut jump = None;
        for i in 0..n {
            let on = i == self.promo.idx;
            let x = rect.right() - 24.0 - (n - 1 - i) as f32 * 18.0;
            let dr = Rect::from_center_size(pos2(x - if on { 6.0 } else { 0.0 }, dots_y), vec2(if on { 22.0 } else { 8.0 }, 8.0));
            let hit = ui.interact(dr.expand(5.0), ui.id().with(("promo-dot", i)), Sense::click());
            painter.rect_filled(dr, 4.0, soft(Color32::WHITE, if on { 0.95 } else if hit.hovered() { 0.7 } else { 0.4 }));
            if hit.clicked() {
                jump = Some(i);
            }
        }
        let mut on_arrow = false;
        for (dir, x) in [(-1i32, rect.left() + 22.0), (1, rect.right() - 22.0)] {
            let c = pos2(x, rect.center().y);
            let hit = ui.interact(Rect::from_center_size(c, vec2(44.0, 56.0)), ui.id().with(("promo-arrow", dir)), Sense::click());
            on_arrow |= hit.hovered();
            let strength = if hit.hovered() { 0.55 } else if hovered { 0.34 } else { 0.18 };
            painter.circle_filled(c, if hit.hovered() { 18.0 } else { 16.0 }, soft(Color32::BLACK, strength));
            let a = dir as f32 * 4.5;
            let line = Stroke::new(2.4, soft(Color32::WHITE, if hovered { 1.0 } else { 0.7 }));
            painter.line_segment([c + vec2(-a, -7.0), c + vec2(a, 0.0)], line);
            painter.line_segment([c + vec2(a, 0.0), c + vec2(-a, 7.0)], line);
            if hit.clicked() {
                jump = Some((self.promo.idx as i32 + dir).rem_euclid(n as i32) as usize);
            }
        }
        // Left / right arrow keys while you point at the banner.
        if hovered || on_arrow {
            let (l, r) = ui.ctx().input(|i| (i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight)));
            if l {
                jump = Some((self.promo.idx + n - 1) % n);
            } else if r {
                jump = Some((self.promo.idx + 1) % n);
            }
        }
        if let Some(i) = jump {
            // An arrow always moves the way it points (go_to otherwise picks the shorter way round).
            let step = (i + n - self.promo.idx) % n;
            self.promo.go_to(i, now, n);
            if step == 1 {
                self.promo.dir = 1.0;
            } else if step == n - 1 {
                self.promo.dir = -1.0;
            }
            super::feedback::play(&self.settings.feedback, super::feedback::Sfx::Tick);
        } else if resp.clicked() {
            match list[self.promo.idx].go {
                Go::Url(u) => ui.ctx().open_url(egui::OpenUrl::new_tab(u)),
                Go::Page(p) => {
                    self.page = p;
                    if p == Page::Settings {
                        self.scroll_frac = Some(0.13);
                    }
                }
            }
        }
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let _ = resp.on_hover_text(match list[self.promo.idx].go {
            Go::Url(u) => u.to_string(),
            Go::Page(_) => super::i18n::s(list[self.promo.idx].cta),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_slide_has_a_destination_and_rotation_wraps() {
        for s in slides() {
            if let Go::Url(u) = s.go {
                assert!(u.starts_with("https://"), "{u}");
            }
            assert!(!s.title.is_empty() && !s.cta.is_empty());
        }
        let mut st = PromoState::default();
        st.go_to(4, 1.0, 5);
        assert_eq!((st.idx, st.prev, st.dir), (4, Some(0), -1.0), "0 -> 4 is one step back");
        st.go_to(0, 2.0, 5);
        assert_eq!(st.dir, 1.0, "4 -> 0 is one step forward");
    }
}
