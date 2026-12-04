// SPDX-License-Identifier: MIT
//! The video tour, played inside AimJuster (Tutorials, the welcome screen and the end of quick
//! setup): 76 seconds, an English voice with English subtitles. The pictures (12 screenshots of the
//! app), the narration and the timing are carried in the exe (about 1.5 MB, made by the video
//! project's app_assets.py from the same script as the MP4); the scenes are drawn here: the
//! window slides in and pushes in slowly, titles, word-by-word subtitles and soft transitions.
//! Play / pause (Space), drag the bar to jump, Esc closes. The voice plays on the Windows default
//! output; with no sound device the video still plays, silently.

use super::onboard;
use super::theme::*;
use super::App;
use egui::{pos2, vec2, Align2, Color32, ColorImage, FontId, Painter, Pos2, Rect, Sense, Stroke, TextureHandle};
use serde::Deserialize;
use std::sync::mpsc::{channel, Receiver};

const SHOTS: [&[u8]; 12] = [
    include_bytes!("../../assets/tour/01.jpg"),
    include_bytes!("../../assets/tour/02.jpg"),
    include_bytes!("../../assets/tour/03.jpg"),
    include_bytes!("../../assets/tour/04.jpg"),
    include_bytes!("../../assets/tour/05.jpg"),
    include_bytes!("../../assets/tour/06.jpg"),
    include_bytes!("../../assets/tour/07.jpg"),
    include_bytes!("../../assets/tour/08.jpg"),
    include_bytes!("../../assets/tour/09.jpg"),
    include_bytes!("../../assets/tour/10.jpg"),
    include_bytes!("../../assets/tour/11.jpg"),
    include_bytes!("../../assets/tour/12.jpg"),
];
const TIMELINE: &str = include_str!("../../assets/tour/timeline.json");
#[cfg(windows)]
const VOICE: &[u8] = include_bytes!("../../assets/tour/voice.ogg");

/// What the video is in (shown on the buttons that open it).
pub const LANGUAGE: &str = "English, with English subtitles";

#[derive(Debug, Clone, Deserialize)]
pub struct Scene {
    pub kind: String,
    pub shot: usize,
    pub title: String,
    pub text: String,
    pub example: bool,
    pub start: f32,
    pub dur: f32,
    pub voice_at: f32,
    pub voice_len: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Timeline {
    pub total: f32,
    pub language: String,
    pub scenes: Vec<Scene>,
}

pub fn timeline() -> Timeline {
    serde_json::from_str(TIMELINE).expect("tour timeline")
}

/// The narration on the default output; the stream's own clock is the video's clock.
#[cfg(windows)]
struct Voice {
    _stream: cpal::Stream,
    /// Where it is, in samples (48 kHz), written by the sound thread.
    pos: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// A jump the window asks for (u64::MAX = none).
    seek: std::sync::Arc<std::sync::atomic::AtomicU64>,
    playing: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

#[cfg(windows)]
impl Voice {
    fn start(data: std::sync::Arc<Vec<f32>>) -> Result<Voice, String> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
        use std::sync::Arc;
        let dev = cpal::default_host().default_output_device().ok_or("no sound output")?;
        let sup = dev.default_output_config().map_err(|e| e.to_string())?;
        let ch = sup.channels() as usize;
        let step = 48_000.0 / sup.sample_rate().0 as f64;
        let fmt = sup.sample_format();
        let cfg: cpal::StreamConfig = sup.into();
        let (pos, seek, playing) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(u64::MAX)), Arc::new(AtomicBool::new(true)));
        let (p2, s2, pl2) = (pos.clone(), seek.clone(), playing.clone());
        let mut at = 0.0f64;
        let mut next = move || -> f32 {
            let j = s2.swap(u64::MAX, Ordering::Relaxed);
            if j != u64::MAX {
                at = j as f64;
            }
            if !pl2.load(Ordering::Relaxed) {
                return 0.0;
            }
            let i = at as usize;
            let v = if i + 1 < data.len() { let f = (at - i as f64) as f32; data[i] + (data[i + 1] - data[i]) * f } else { 0.0 };
            if i < data.len() {
                at += step;
            }
            p2.store(at as u64, Ordering::Relaxed);
            v
        };
        let err = |e| eprintln!("video voice: {e}");
        let stream = match fmt {
            cpal::SampleFormat::F32 => dev.build_output_stream(&cfg, move |out: &mut [f32], _| {
                for f in out.chunks_mut(ch) {
                    let v = next();
                    f.iter_mut().for_each(|o| *o = v);
                }
            }, err, None),
            cpal::SampleFormat::I16 => dev.build_output_stream(&cfg, move |out: &mut [i16], _| {
                for f in out.chunks_mut(ch) {
                    let v = (next().clamp(-1.0, 1.0) * 32767.0) as i16;
                    f.iter_mut().for_each(|o| *o = v);
                }
            }, err, None),
            other => return Err(format!("unsupported sound format {other:?}")),
        }
        .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Voice { _stream: stream, pos, seek, playing })
    }
}

#[derive(Default)]
pub struct VideoTourUi {
    pub open: bool,
    tl: Option<Timeline>,
    tex: Vec<TextureHandle>,
    loading: Option<Receiver<(Vec<ColorImage>, Option<Vec<f32>>)>>,
    #[cfg(windows)]
    voice: Option<Voice>,
    /// The clock when there is no sound device.
    t: f64,
    paused: bool,
    last: f64,
    ended: bool,
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn ease_out(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    1.0 - (1.0 - x).powi(3)
}

fn fade(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a.clamp(0.0, 1.0))
}

fn mmss(t: f32) -> String {
    let t = t.max(0.0) as u32;
    format!("{}:{:02}", t / 60, t % 60)
}

impl App {
    /// Open the video tour (anywhere: Tutorials, the welcome screen, quick setup).
    pub fn open_video_tour(&mut self) {
        let v = &mut self.video_tour;
        v.open = true;
        v.t = 0.0;
        v.paused = false;
        v.ended = false;
        v.last = self.time;
        if v.tl.is_none() {
            v.tl = Some(timeline());
        }
        if v.tex.is_empty() && v.loading.is_none() {
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let pics: Vec<ColorImage> = SHOTS
                    .iter()
                    .filter_map(|b| image::load_from_memory(b).ok())
                    .map(|i| {
                        let r = i.to_rgba8();
                        ColorImage::from_rgba_unmultiplied([r.width() as usize, r.height() as usize], r.as_raw())
                    })
                    .collect();
                #[cfg(windows)]
                let voice = {
                    let tmp = std::env::temp_dir().join(format!("aimjuster-tour-{}.ogg", std::process::id()));
                    let d = std::fs::write(&tmp, VOICE).ok().and_then(|_| super::soundboard::decode(&tmp).ok());
                    let _ = std::fs::remove_file(&tmp);
                    d
                };
                #[cfg(not(windows))]
                let voice = None;
                let _ = tx.send((pics, voice));
            });
            v.loading = Some(rx);
        } else {
            #[cfg(windows)]
            if let Some(vo) = &v.voice {
                vo.seek.store(0, std::sync::atomic::Ordering::Relaxed);
                vo.playing.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
    }

    fn video_close(&mut self) {
        self.video_tour.open = false;
        #[cfg(windows)]
        {
            self.video_tour.voice = None; // stops the sound and frees the device
        }
    }

    /// The video's clock in seconds.
    fn video_time(&self) -> f32 {
        #[cfg(windows)]
        if let Some(v) = &self.video_tour.voice {
            return v.pos.load(std::sync::atomic::Ordering::Relaxed) as f32 / 48_000.0;
        }
        self.video_tour.t as f32
    }

    fn video_seek(&mut self, t: f32) {
        self.video_tour.t = t.max(0.0) as f64;
        self.video_tour.ended = false;
        #[cfg(windows)]
        if let Some(v) = &self.video_tour.voice {
            v.seek.store((t.max(0.0) * 48_000.0) as u64, std::sync::atomic::Ordering::Relaxed);
            v.pos.store((t.max(0.0) * 48_000.0) as u64, std::sync::atomic::Ordering::Relaxed);
        }
    }

    fn video_set_paused(&mut self, p: bool) {
        self.video_tour.paused = p;
        #[cfg(windows)]
        if let Some(v) = &self.video_tour.voice {
            v.playing.store(!p, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// Full window while open (over the welcome screen and quick setup too). True while it shows.
    pub fn video_tour_screen(&mut self, ctx: &egui::Context) -> bool {
        // Buttons that can't reach the app directly (inside other screens) ask through a flag.
        if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("open-video-tour"))).unwrap_or(false) {
            self.open_video_tour();
        }
        if !self.video_tour.open {
            return false;
        }
        let acc = self.acc();
        if let Some(rx) = &self.video_tour.loading {
            if let Ok((pics, voice)) = rx.try_recv() {
                self.video_tour.loading = None;
                self.video_tour.tex = pics.into_iter().enumerate().map(|(i, im)| ctx.load_texture(format!("tour-shot-{i}"), im, egui::TextureOptions::LINEAR)).collect();
                #[cfg(windows)]
                {
                    // (The screenshot tour plays it silently.)
                    self.video_tour.voice = voice.filter(|_| self.tour.is_none()).and_then(|d| Voice::start(std::sync::Arc::new(d)).ok());
                }
                #[cfg(not(windows))]
                let _ = voice;
                self.video_tour.last = self.time;
            }
        }
        let tl = self.video_tour.tl.clone().unwrap_or_else(timeline);
        let ready = self.video_tour.loading.is_none();
        // The clock without sound: advance by real time while playing.
        let dt = (self.time - self.video_tour.last).clamp(0.0, 0.25);
        self.video_tour.last = self.time;
        if ready && !self.video_tour.paused && !self.video_tour.ended {
            self.video_tour.t += dt;
        }
        let mut t = self.video_time();
        if t >= tl.total && !self.video_tour.ended {
            self.video_tour.ended = true;
            self.video_set_paused(true);
        }
        t = t.min(tl.total);
        if !self.video_tour.paused {
            ctx.request_repaint();
        }
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            if self.video_tour.ended {
                self.video_seek(0.0);
                self.video_set_paused(false);
            } else {
                let p = !self.video_tour.paused;
                self.video_set_paused(p);
            }
        }
        let mut seek_to: Option<f32> = None;
        let mut toggle = false;
        egui::CentralPanel::default().frame(egui::Frame::none().fill(Color32::from_rgb(6, 8, 12))).show(ctx, |ui| {
            let area = ui.max_rect();
            // A 16:9 picture as large as fits above the controls.
            let room = vec2(area.width() - 40.0, area.height() - 110.0);
            let w = room.x.min(room.y * 16.0 / 9.0);
            let pic = Rect::from_center_size(pos2(area.center().x, area.top() + 20.0 + room.y / 2.0), vec2(w, w * 9.0 / 16.0));
            let p = ui.painter_at(pic);
            if ready {
                self.draw_video_frame(&p, pic, &tl, t, acc);
            } else {
                p.rect_filled(pic, 0.0, Color32::from_rgb(10, 13, 19));
                onboard::spinner(&p, pic.center(), 18.0, self.time, acc);
            }
            // Controls.
            let bar_y = pic.bottom() + 26.0;
            let row = Rect::from_min_max(pos2(pic.left(), bar_y - 14.0), pos2(pic.right(), bar_y + 14.0));
            let (pr, presp) = (Rect::from_min_size(row.left_top(), vec2(40.0, 28.0)), ui.interact(Rect::from_min_size(row.left_top(), vec2(40.0, 28.0)), egui::Id::new("vt-play"), Sense::click()));
            let pp = ui.painter();
            pp.rect_filled(pr, 8.0, if presp.hovered() { see_through(acc, 0.3) } else { see_through(acc, 0.18) });
            let c = pr.center();
            if self.video_tour.paused || self.video_tour.ended {
                pp.add(egui::Shape::convex_polygon(vec![c + vec2(-5.0, -8.0), c + vec2(8.0, 0.0), c + vec2(-5.0, 8.0)], TEXT(), Stroke::NONE));
            } else {
                pp.rect_filled(Rect::from_center_size(c - vec2(4.0, 0.0), vec2(4.0, 14.0)), 1.0, TEXT());
                pp.rect_filled(Rect::from_center_size(c + vec2(4.0, 0.0), vec2(4.0, 14.0)), 1.0, TEXT());
            }
            if presp.on_hover_text(super::i18n::s("Play / pause (Space)")).clicked() {
                toggle = true;
            }
            // The bar: drag or click to jump.
            let track = Rect::from_min_max(pos2(pr.right() + 14.0, bar_y - 3.0), pos2(row.right() - 200.0, bar_y + 3.0));
            let tresp = ui.interact(track.expand2(vec2(0.0, 10.0)), egui::Id::new("vt-track"), Sense::click_and_drag());
            pp.rect_filled(track, 3.0, see_through(TEXT(), 0.15));
            let k = (t / tl.total).clamp(0.0, 1.0);
            pp.rect_filled(Rect::from_min_size(track.min, vec2(track.width() * k, track.height())), 3.0, acc);
            pp.circle_filled(pos2(track.left() + track.width() * k, bar_y), if tresp.hovered() || tresp.dragged() { 8.0 } else { 6.0 }, TEXT());
            for sc in &tl.scenes {
                let x = track.left() + track.width() * (sc.start / tl.total);
                pp.line_segment([pos2(x, bar_y - 3.0), pos2(x, bar_y + 3.0)], Stroke::new(1.0, Color32::from_black_alpha(140)));
            }
            if tresp.clicked() || tresp.dragged() {
                if let Some(m) = tresp.interact_pointer_pos() {
                    seek_to = Some(((m.x - track.left()) / track.width()).clamp(0.0, 1.0) * tl.total);
                }
            }
            if let Some(m) = tresp.hover_pos() {
                let at = ((m.x - track.left()) / track.width()).clamp(0.0, 1.0) * tl.total;
                if let Some(sc) = tl.scenes.iter().find(|s| at >= s.start && at < s.start + s.dur) {
                    tresp.clone().on_hover_text(format!("{} · {}", mmss(at), sc.title));
                }
            }
            pp.text(pos2(track.right() + 14.0, bar_y), Align2::LEFT_CENTER, format!("{} / {}", mmss(t), mmss(tl.total)), FontId::proportional(13.0), DIM());
            let close_r = Rect::from_min_size(pos2(row.right() - 84.0, row.top()), vec2(84.0, 28.0));
            if ui.put(close_r, egui::Button::new(super::i18n::s("Close (Esc)"))).clicked() {
                close = true;
            }
            // What language it is.
            ui.painter().text(pos2(pic.left(), bar_y + 32.0), Align2::LEFT_CENTER, format!("{} · {}", super::i18n::t("AimJuster video tour"), super::i18n::t(LANGUAGE)), FontId::proportional(12.5), FAINT());
        });
        if toggle {
            if self.video_tour.ended {
                self.video_seek(0.0);
                self.video_set_paused(false);
            } else {
                let p = !self.video_tour.paused;
                self.video_set_paused(p);
            }
        }
        if let Some(s) = seek_to {
            self.video_seek(s);
            if self.video_tour.ended || self.video_tour.paused {
                // Jumping back after the end plays again.
                self.video_set_paused(false);
            }
        }
        if close {
            self.video_close();
        }
        true
    }

    fn draw_video_frame(&self, p: &Painter, r: Rect, tl: &Timeline, t: f32, acc: Color32) {
        let k = r.width() / 1920.0;
        let at = |x: f32, y: f32| pos2(r.left() + x * k, r.top() + y * k);
        // Background: dark with two soft lights drifting.
        p.rect_filled(r, 0.0, Color32::from_rgb(10, 13, 19));
        soft_blob(p, at(560.0 + (t * 0.13).sin() * 160.0, 420.0 + (t * 0.1).cos() * 90.0), 700.0 * k, Color32::from_rgb(40, 150, 150), 0.35);
        soft_blob(p, at(1500.0 - (t * 0.11).cos() * 140.0, 820.0), 760.0 * k, Color32::from_rgb(90, 60, 200), 0.32);
        let idx = tl.scenes.iter().position(|s| t >= s.start && t < s.start + s.dur).unwrap_or(tl.scenes.len() - 1);
        let cur = &tl.scenes[idx];
        let lt = t - cur.start;
        const XF: f32 = 0.5;
        if idx > 0 && lt < XF {
            let prev = &tl.scenes[idx - 1];
            let q = lt / XF;
            let (ko, kn) = (ease(q / 0.5), ease((q - 0.35) / 0.65));
            if ko < 1.0 {
                self.draw_scene(p, r, prev, prev.dur + lt, 1.0 - ko, -120.0 * ko * k, acc);
            }
            if kn > 0.0 {
                self.draw_scene(p, r, cur, lt, kn, 120.0 * (1.0 - kn) * k, acc);
            }
        } else {
            self.draw_scene(p, r, cur, lt, 1.0, 0.0, acc);
        }
        self.draw_subtitle(p, r, cur, t);
        let edge = ease(t / 0.5).min(ease((tl.total - t) / 0.6));
        if edge < 1.0 {
            p.rect_filled(r, 0.0, Color32::from_black_alpha(((1.0 - edge) * 255.0) as u8));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_scene(&self, p: &Painter, r: Rect, sc: &Scene, lt: f32, a: f32, dx: f32, acc: Color32) {
        let k = r.width() / 1920.0;
        let at = |x: f32, y: f32| pos2(r.left() + x * k + dx, r.top() + y * k);
        let teal = Color32::from_rgb(64, 224, 208);
        match sc.kind.as_str() {
            "title" => {
                let e = ease_out(lt / 0.8);
                if let Some(ic) = &self.icon {
                    let s = 220.0 * k * (0.8 + 0.2 * e);
                    p.image(ic.id(), Rect::from_center_size(at(960.0, 360.0), vec2(s, s)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), fade(Color32::WHITE, e * a));
                }
                let b = ease_out((lt - 0.3) / 0.7);
                p.text(at(960.0, 560.0 + (1.0 - b) * 30.0), Align2::CENTER_CENTER, "AimJuster", strong_font(120.0 * k), fade(TEXT(), b * a));
                let c = ease_out((lt - 0.7) / 0.7);
                p.text(at(960.0, 670.0), Align2::CENTER_CENTER, "Aim trainer  ·  mouse tuner  ·  free", FontId::proportional(44.0 * k), fade(DIM(), c * a));
                let l = ease_out((lt - 0.5) / 0.9);
                if l > 0.0 {
                    p.rect_filled(Rect::from_center_size(at(960.0, 621.0), vec2(520.0 * k * l, 6.0 * k)), 3.0, fade(teal, a));
                }
            }
            "end" => {
                let e = ease_out(lt / 0.7);
                if let Some(ic) = &self.icon {
                    p.image(ic.id(), Rect::from_center_size(at(960.0, 255.0), vec2(170.0 * k, 170.0 * k)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), fade(Color32::WHITE, e * a));
                }
                let b = ease_out((lt - 0.25) / 0.6);
                p.text(at(960.0, 420.0 + (1.0 - b) * 24.0), Align2::CENTER_CENTER, "Free and open source", strong_font(84.0 * k), fade(TEXT(), b * a));
                let violet = Color32::from_rgb(150, 120, 255);
                for (i, (name, line, col)) in [("GitHub", "Download AimJuster and leave a star", teal), ("Discord", "Say hi, share your Aim DNA, find friends", violet)].into_iter().enumerate() {
                    let c = ease_out((lt - 0.7 - 0.25 * i as f32) / 0.5) * a;
                    if c <= 0.0 {
                        continue;
                    }
                    let y = 540.0 + i as f32 * 110.0;
                    let x0 = 530.0 + (1.0 - c) * 40.0;
                    let box_ = Rect::from_min_max(at(x0, y), at(x0 + 860.0, y + 86.0));
                    p.rect(box_, 18.0 * k, fade(Color32::from_rgb(21, 26, 37), c), Stroke::new(2.0, fade(col, c)));
                    p.text(at(x0 + 36.0, y + 43.0), Align2::LEFT_CENTER, name, strong_font(40.0 * k), fade(col, c));
                    p.text(at(x0 + 240.0, y + 43.0), Align2::LEFT_CENTER, line, FontId::proportional(34.0 * k), fade(TEXT(), c));
                }
            }
            _ => {
                if let Some(tex) = sc.shot.checked_sub(1).and_then(|i| self.video_tour.tex.get(i)) {
                    let q = lt / sc.dur.max(0.1);
                    let enter = ease_out(lt / 0.6);
                    let scale = 1.0 + 0.045 * ease(q);
                    let ts = tex.size_vec2();
                    let w = 1180.0 * k * scale;
                    let h = w * ts.y / ts.x;
                    let base_h = 1180.0 * k * ts.y / ts.x;
                    let top = r.top() + 116.0 * k + (1.0 - enter) * 40.0 * k - (h - base_h) / 2.0;
                    let x = r.center().x - w / 2.0 + dx + ((1.0 - q) * 18.0 - 9.0) * k;
                    let win = Rect::from_min_size(pos2(x, top), vec2(w, h));
                    let al = enter * a;
                    p.rect_filled(win.translate(vec2(0.0, 18.0 * k)).expand(6.0 * k), 22.0 * k, Color32::from_black_alpha((90.0 * al) as u8));
                    let mut shape = egui::epaint::RectShape::filled(win, 18.0 * k, fade(Color32::WHITE, al));
                    shape.fill_texture_id = tex.id();
                    shape.uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    p.add(shape);
                    p.rect_stroke(win, 18.0 * k, Stroke::new(2.0 * k, fade(Color32::from_rgb(60, 72, 92), al)));
                }
                // Title chip.
                let c = ease_out((lt - 0.15) / 0.5) * a;
                if c > 0.0 {
                    let x = 120.0 - (1.0 - c) * 40.0;
                    p.rect_filled(Rect::from_min_max(at(x, 46.0), at(x + 8.0, 90.0)), 4.0 * k, fade(teal, c));
                    p.text(at(x + 26.0, 68.0), Align2::LEFT_CENTER, &sc.title, strong_font(44.0 * k), fade(TEXT(), c));
                }
                if sc.example {
                    let c = ease_out((lt - 0.3) / 0.5) * a;
                    let f = strong_font(26.0 * k);
                    let gw = p.layout_no_wrap("Example data".into(), f.clone(), DIM()).size().x + 36.0 * k;
                    let br = Rect::from_min_max(pos2(r.right() - 120.0 * k - gw + dx, r.top() + 46.0 * k), pos2(r.right() - 120.0 * k + dx, r.top() + 92.0 * k));
                    p.rect(br, 12.0 * k, fade(Color32::from_rgb(21, 26, 37), c), Stroke::new(2.0 * k, fade(DIM(), c)));
                    p.text(br.center(), Align2::CENTER_CENTER, "Example data", f, fade(DIM(), c));
                }
            }
        }
        let _ = acc;
    }

    /// The spoken line at the bottom; words light up as they are said.
    fn draw_subtitle(&self, p: &Painter, r: Rect, sc: &Scene, t: f32) {
        let vt = t - sc.voice_at;
        if vt < -0.25 || vt > sc.voice_len + 0.95 {
            return;
        }
        let a = ease_out((vt + 0.25) / 0.25).min(1.0 - ease((vt - sc.voice_len - 0.75) / 0.2));
        let k = r.width() / 1920.0;
        let f = strong_font(40.0 * k);
        let space = p.layout_no_wrap(" ".into(), f.clone(), TEXT()).size().x;
        let words: Vec<(&str, f32)> = sc.text.split_whitespace().map(|w| (w, p.layout_no_wrap(w.to_string(), f.clone(), TEXT()).size().x)).collect();
        let mut lines: Vec<Vec<(&str, f32)>> = vec![vec![]];
        let mut lw = 0.0;
        for (w, ww) in &words {
            let add = if lines.last().map(|l| l.is_empty()).unwrap_or(true) { *ww } else { space + *ww };
            if lw + add > 1500.0 * k && !lines.last().unwrap().is_empty() {
                lines.push(vec![]);
                lw = 0.0;
                lines.last_mut().unwrap().push((w, *ww));
                lw += *ww;
            } else {
                lines.last_mut().unwrap().push((w, *ww));
                lw += add;
            }
        }
        let width = |l: &Vec<(&str, f32)>| l.iter().map(|x| x.1).sum::<f32>() + space * (l.len().saturating_sub(1)) as f32;
        let box_w = lines.iter().map(width).fold(0.0, f32::max) + 70.0 * k;
        let lh = 54.0 * k;
        let box_h = lh * lines.len() as f32 + 30.0 * k;
        let y0 = r.bottom() - 60.0 * k - box_h;
        p.rect_filled(Rect::from_min_size(pos2(r.center().x - box_w / 2.0, y0), vec2(box_w, box_h)), 20.0 * k, Color32::from_rgba_unmultiplied(8, 10, 15, (205.0 * a) as u8));
        let total: f32 = words.iter().map(|(w, _)| w.chars().count() as f32 + 2.0).sum();
        let said = (vt / sc.voice_len.max(0.1)).max(0.0) * total;
        let mut acc_w = 0.0;
        for (li, l) in lines.iter().enumerate() {
            let mut x = r.center().x - width(l) / 2.0;
            let y = y0 + 15.0 * k + li as f32 * lh + lh / 2.0;
            for (w, ww) in l {
                let on = acc_w < said;
                acc_w += w.chars().count() as f32 + 2.0;
                let col = if on { TEXT() } else { Color32::from_rgb(120, 132, 150) };
                p.text(Pos2::new(x, y), Align2::LEFT_CENTER, *w, f.clone(), fade(col, a));
                x += ww + space;
            }
        }
    }
}

/// The button that opens the video tour, with its length and language (Tutorials, welcome, setup).
pub fn button_label() -> String {
    format!("▶  {} ({}, {} s)", super::i18n::t("Watch the video tour"), super::i18n::t("English"), timeline().total.round() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_carried_timeline_matches_the_pictures() {
        let tl = timeline();
        assert_eq!(tl.language, "English");
        assert!(tl.total > 30.0 && tl.total < 180.0);
        let shots: Vec<usize> = tl.scenes.iter().filter(|s| s.kind == "shot").map(|s| s.shot).collect();
        assert_eq!(shots.len(), SHOTS.len(), "one picture per scene");
        assert!(shots.iter().all(|&s| s >= 1 && s <= SHOTS.len()));
        // Scenes follow each other without gaps and every line fits its scene.
        for w in tl.scenes.windows(2) {
            assert!((w[0].start + w[0].dur - w[1].start).abs() < 0.01);
        }
        assert!(tl.scenes.iter().all(|s| s.voice_at >= s.start && s.voice_at + s.voice_len <= s.start + s.dur + 0.01));
        for b in SHOTS {
            assert!(image::load_from_memory(b).is_ok());
        }
    }

    #[test]
    fn time_reads_as_minutes() {
        assert_eq!(mmss(75.9), "1:15");
        assert_eq!(mmss(-3.0), "0:00");
    }
}
