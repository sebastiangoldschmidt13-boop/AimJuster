// SPDX-License-Identifier: MIT
//! Your own profile pictures: read a PNG, JPEG, GIF or WebP (animated GIF and WebP play), make
//! it a sensible size, keep a copy in <data>/profile, and draw it cropped to a circle (avatar) or
//! a banner. The copy that is uploaded is at most 3 MB: still pictures are re-saved small (PNG, or
//! JPEG for photos), animated ones are kept as they are if they fit.

use egui::{pos2, vec2, Color32, Pos2, Rect, TextureHandle, TextureOptions};
use std::io::Cursor;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Avatar,
    Banner,
}

impl Kind {
    pub fn prefix(self) -> &'static str {
        match self {
            Kind::Avatar => "avatar",
            Kind::Banner => "banner",
        }
    }
    /// Largest size kept for drawing (pixels).
    fn max_draw(self) -> (u32, u32) {
        match self {
            Kind::Avatar => (320, 320),
            Kind::Banner => (1400, 480),
        }
    }
    /// Largest size saved for a still picture.
    fn max_save(self) -> (u32, u32) {
        match self {
            Kind::Avatar => (512, 512),
            Kind::Banner => (1600, 560),
        }
    }
}

pub const MAX_UPLOAD: usize = 3 * 1024 * 1024;
/// Animation frames kept for drawing: frames x pixels stays under this (about 48 MB).
const FRAME_BUDGET: u64 = 12_000_000;

/// A picture ready to draw (one frame for a still picture).
pub struct Media {
    pub frames: Vec<TextureHandle>,
    /// Seconds each frame shows.
    pub delays: Vec<f32>,
    pub total: f32,
    pub size: [usize; 2],
}

impl Media {
    pub fn tex(&self, t: f64) -> &TextureHandle {
        if self.frames.len() <= 1 || self.total <= 0.0 {
            return &self.frames[0];
        }
        let mut x = (t as f32) % self.total;
        for (i, d) in self.delays.iter().enumerate() {
            if x < *d {
                return &self.frames[i];
            }
            x -= d;
        }
        &self.frames[self.frames.len() - 1]
    }
    pub fn animated(&self) -> bool {
        self.frames.len() > 1
    }
}

fn fit(w: u32, h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    let k = (max_w as f64 / w as f64).min(max_h as f64 / h as f64).min(1.0);
    (((w as f64 * k).round() as u32).max(1), ((h as f64 * k).round() as u32).max(1))
}

/// Decoded frames: (RGBA image, seconds). Animated GIF / WebP give several.
pub fn frames(bytes: &[u8]) -> Result<Vec<(image::RgbaImage, f32)>, String> {
    use image::AnimationDecoder;
    let fmt = image::guess_format(bytes).map_err(|_| "That isn't a picture AimJuster can read (PNG, JPEG, GIF or WebP).".to_string())?;
    let anim = |fr: Vec<image::Frame>| -> Vec<(image::RgbaImage, f32)> {
        fr.into_iter()
            .map(|f| {
                let (n, d) = f.delay().numer_denom_ms();
                let secs = if d == 0 { 0.1 } else { (n as f32 / d as f32 / 1000.0).max(0.02) };
                (f.into_buffer(), secs)
            })
            .collect()
    };
    let out = match fmt {
        image::ImageFormat::Gif => {
            let dec = image::codecs::gif::GifDecoder::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
            anim(dec.into_frames().take(300).collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?)
        }
        image::ImageFormat::WebP => {
            let dec = image::codecs::webp::WebPDecoder::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
            if dec.has_animation() {
                anim(dec.into_frames().take(300).collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?)
            } else {
                vec![(image::load_from_memory(bytes).map_err(|e| e.to_string())?.to_rgba8(), 0.0)]
            }
        }
        image::ImageFormat::Png | image::ImageFormat::Jpeg => vec![(image::load_from_memory(bytes).map_err(|e| e.to_string())?.to_rgba8(), 0.0)],
        _ => return Err("Use a PNG, JPEG, GIF or WebP picture.".into()),
    };
    if out.is_empty() {
        return Err("That picture has no frames.".into());
    }
    Ok(out)
}

/// Is this file an animation (GIF or WebP with more than one frame)?
pub fn is_animated(bytes: &[u8]) -> bool {
    matches!(image::guess_format(bytes), Ok(image::ImageFormat::Gif | image::ImageFormat::WebP)) && frames(bytes).map(|f| f.len() > 1).unwrap_or(false)
}

/// Load a picture for drawing.
pub fn load(ctx: &egui::Context, bytes: &[u8], kind: Kind, name: &str) -> Result<Media, String> {
    let fr = frames(bytes)?;
    let (w0, h0) = fr[0].0.dimensions();
    let (mw, mh) = kind.max_draw();
    let (mut w, mut h) = fit(w0, h0, mw, mh);
    // Keep long animations within the memory budget.
    let n = fr.len() as u64;
    if n * (w as u64) * (h as u64) > FRAME_BUDGET {
        let k = (FRAME_BUDGET as f64 / (n * w as u64 * h as u64) as f64).sqrt();
        w = ((w as f64 * k) as u32).max(32);
        h = ((h as f64 * k) as u32).max(32);
    }
    let mut frames = Vec::with_capacity(fr.len());
    let mut delays = Vec::with_capacity(fr.len());
    for (i, (img, d)) in fr.into_iter().enumerate() {
        let img = if img.dimensions() != (w, h) { image::imageops::resize(&img, w, h, image::imageops::FilterType::Triangle) } else { img };
        let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
        frames.push(ctx.load_texture(format!("{name}-{i}"), ci, TextureOptions::LINEAR));
        delays.push(d);
    }
    let total = delays.iter().sum();
    Ok(Media { frames, delays, total, size: [w as usize, h as usize] })
}

/// The file to keep and upload: (bytes, extension, mime type).
pub fn prepare(bytes: &[u8], kind: Kind) -> Result<(Vec<u8>, &'static str, &'static str), String> {
    if is_animated(bytes) {
        if bytes.len() > MAX_UPLOAD {
            return Err(format!("Animated pictures can be up to 3 MB (this one is {:.1} MB). Make it shorter or smaller.", bytes.len() as f64 / 1_048_576.0));
        }
        return Ok(match image::guess_format(bytes) {
            Ok(image::ImageFormat::WebP) => (bytes.to_vec(), "webp", "image/webp"),
            _ => (bytes.to_vec(), "gif", "image/gif"),
        });
    }
    let img = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let (w0, h0) = (img.width(), img.height());
    let (mw, mh) = kind.max_save();
    let (w, h) = fit(w0, h0, mw, mh);
    let img = if (w, h) != (w0, h0) { img.resize_exact(w, h, image::imageops::FilterType::Lanczos3) } else { img };
    let mut png = Vec::new();
    img.to_rgba8().write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).map_err(|e| e.to_string())?;
    if png.len() <= MAX_UPLOAD / 2 {
        return Ok((png, "png", "image/png"));
    }
    // A photo: JPEG is far smaller.
    let mut jpg = Vec::new();
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 86);
    img.to_rgb8().write_with_encoder(enc).map_err(|e| e.to_string())?;
    if jpg.len() > MAX_UPLOAD {
        return Err("That picture is too big even after shrinking.".into());
    }
    Ok((jpg, "jpg", "image/jpeg"))
}

/// Save the prepared file as <dir>/profile/<kind>-<time>.<ext> (older ones of that kind removed).
pub fn keep(dir: &Path, kind: Kind, data: &[u8], ext: &str) -> Result<String, String> {
    let folder = dir.join("profile");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let name = format!("{}-{stamp}.{ext}", kind.prefix());
    std::fs::write(folder.join(&name), data).map_err(|e| e.to_string())?;
    if let Ok(rd) = std::fs::read_dir(&folder) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with(&format!("{}-", kind.prefix())) && n != name {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    Ok(name)
}

pub fn file_path(dir: &Path, name: &str) -> PathBuf {
    dir.join("profile").join(name)
}

pub fn mime_of(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("") {
        "gif" => "image/gif",
        "webp" => "image/webp",
        "jpg" | "jpeg" => "image/jpeg",
        _ => "image/png",
    }
}

/// The part of a `size` texture that covers `target` (centre crop, like CSS "cover").
fn cover_uv(size: [usize; 2], target: Rect) -> Rect {
    let (tw, th) = (size[0] as f32, size[1] as f32);
    let ta = target.width() / target.height().max(1.0);
    let ia = tw / th.max(1.0);
    if ia > ta {
        let u = ta / ia;
        Rect::from_min_max(pos2(0.5 - u / 2.0, 0.0), pos2(0.5 + u / 2.0, 1.0))
    } else {
        let v = ia / ta;
        Rect::from_min_max(pos2(0.0, 0.5 - v / 2.0), pos2(1.0, 0.5 + v / 2.0))
    }
}

/// Draw a picture covering `r` (cropped, never stretched).
pub fn paint_cover(p: &egui::Painter, r: Rect, m: &Media, t: f64) {
    p.image(m.tex(t).id(), r, cover_uv(m.size, r), Color32::WHITE);
}

/// Draw a picture as a circle (a textured fan), cropped to a square first.
pub fn paint_circle(p: &egui::Painter, c: Pos2, radius: f32, m: &Media, t: f64) {
    let uv = cover_uv(m.size, Rect::from_center_size(c, vec2(radius * 2.0, radius * 2.0)));
    let mut mesh = egui::Mesh::with_texture(m.tex(t).id());
    mesh.vertices.push(egui::epaint::Vertex { pos: c, uv: uv.center(), color: Color32::WHITE });
    let n = 64;
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let (dx, dy) = (a.cos(), a.sin());
        mesh.vertices.push(egui::epaint::Vertex {
            pos: c + vec2(dx, dy) * radius,
            uv: pos2(uv.center().x + dx * uv.width() / 2.0, uv.center().y + dy * uv.height() / 2.0),
            color: Color32::WHITE,
        });
    }
    for i in 0..n as u32 {
        mesh.add_triangle(0, i + 1, i + 2);
    }
    p.add(mesh);
}

/// A made-up animated avatar (a pulsing crosshair, 12 frames) and a picture banner, kept in
/// the profile folder: for the screenshot tour. Returns (avatar file, banner file).
pub fn sample_pictures(dir: &Path) -> Option<(String, String)> {
    let mut gif = Vec::new();
    {
        let mut enc = image::codecs::gif::GifEncoder::new(&mut gif);
        for i in 0..12u32 {
            let k = (i as f32 / 12.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            let img = image::RgbaImage::from_fn(128, 128, |x, y| {
                let (dx, dy) = (x as f32 - 64.0, y as f32 - 64.0);
                let d = (dx * dx + dy * dy).sqrt();
                let ring = (d - (34.0 + 8.0 * k)).abs() < 3.5;
                let cross = (dx.abs() < 2.5 && (10.0..30.0).contains(&dy.abs())) || (dy.abs() < 2.5 && (10.0..30.0).contains(&dx.abs()));
                if ring || cross || d < 4.0 {
                    image::Rgba([255, 255, 255, 255])
                } else {
                    let t = (x + y) as f32 / 256.0;
                    image::Rgba([(255.0 * (1.0 - t) + 255.0 * t) as u8, (61.0 + 118.0 * t) as u8, (127.0 - 56.0 * t) as u8, 255])
                }
            });
            enc.encode_frame(image::Frame::from_parts(img, 0, 0, image::Delay::from_numer_denom_ms(70, 1))).ok()?;
        }
    }
    let banner = image::RgbaImage::from_fn(1200, 400, |x, y| {
        let t = x as f32 / 1200.0;
        let wave = ((x as f32 / 70.0).sin() * 30.0 + 200.0 - y as f32).abs() < 2.0;
        let grid = x % 60 == 0 || y % 60 == 0;
        let base = [(14.0 + 60.0 * t) as u8, (10.0 + 12.0 * t) as u8, (40.0 + 30.0 * (1.0 - t)) as u8];
        if wave {
            image::Rgba([255, 179, 71, 255])
        } else if grid {
            image::Rgba([base[0].saturating_add(18), base[1].saturating_add(14), base[2].saturating_add(24), 255])
        } else {
            image::Rgba([base[0], base[1], base[2], 255])
        }
    });
    let mut png = Vec::new();
    banner.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
    let av = keep(dir, Kind::Avatar, &gif, "gif").ok()?;
    let bn = keep(dir, Kind::Banner, &png, "png").ok()?;
    Some((av, bn))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_fn(w, h, |x, y| image::Rgba([(x % 255) as u8, (y % 255) as u8, 128, 255]));
        let mut out = Vec::new();
        img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
        out
    }

    fn gif(frames: u32) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = image::codecs::gif::GifEncoder::new(&mut out);
            for i in 0..frames {
                let img = image::RgbaImage::from_pixel(40, 40, image::Rgba([(i * 60) as u8, 0, 0, 255]));
                enc.encode_frame(image::Frame::from_parts(img, 0, 0, image::Delay::from_numer_denom_ms(80, 1))).unwrap();
            }
        }
        out
    }

    #[test]
    fn still_pictures_shrink_and_animations_keep_their_frames() {
        let (data, ext, mime) = prepare(&png(2000, 1500), Kind::Avatar).unwrap();
        assert_eq!((ext, mime), ("png", "image/png"));
        let back = image::load_from_memory(&data).unwrap();
        assert!(back.width() <= 512 && back.height() <= 512);
        let g = gif(4);
        assert!(is_animated(&g));
        let fr = frames(&g).unwrap();
        assert_eq!(fr.len(), 4);
        assert!((fr[0].1 - 0.08).abs() < 0.005);
        let (kept, ext, _) = prepare(&g, Kind::Banner).unwrap();
        assert_eq!((kept, ext), (g.clone(), "gif"));
        assert!(!is_animated(&gif(1)));
    }

    #[test]
    fn not_pictures_and_huge_animations_are_refused() {
        assert!(frames(b"definitely not a picture").is_err());
        assert!(prepare(b"\x00\x01\x02", Kind::Avatar).is_err());
        assert_eq!(mime_of("banner-1.webp"), "image/webp");
        assert_eq!(mime_of("avatar-1.jpg"), "image/jpeg");
    }

    #[test]
    fn cover_crops_the_long_side() {
        let uv = cover_uv([200, 100], Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0)));
        assert!((uv.width() - 0.5).abs() < 1e-5 && (uv.height() - 1.0).abs() < 1e-5);
        let uv = cover_uv([100, 400], Rect::from_min_size(Pos2::ZERO, vec2(400.0, 100.0)));
        assert!((uv.height() - 1.0 / 16.0).abs() < 1e-5);
    }
}
