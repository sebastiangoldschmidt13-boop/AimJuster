// SPDX-License-Identifier: MIT
//! Your crosshair: lines, gap, dot and outline like the big shooters use, or a picture you
//! paint pixel by pixel. It draws itself into an RGBA picture (preview, PNG, Minecraft pack) and
//! converts to and from the games' own crosshair codes (see `crosshair_codes`).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lines {
    pub show: bool,
    /// Arm length, thickness and the gap from the centre, in screen pixels at 1080p.
    pub length: f32,
    pub thickness: f32,
    pub gap: f32,
    pub alpha: f32,
}

impl Default for Lines {
    fn default() -> Self {
        Lines { show: true, length: 6.0, thickness: 2.0, gap: 3.0, alpha: 1.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Mode {
    #[default]
    Lines,
    Painted,
}

/// A painted crosshair: a square grid of pixels (RGBA, 0 = empty).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Painted {
    pub size: usize,
    pub pixels: Vec<u32>,
}

impl Painted {
    pub fn new(size: usize) -> Painted {
        let size = size.clamp(5, 63) | 1; // odd, so there is a centre pixel
        Painted { size, pixels: vec![0; size * size] }
    }
    pub fn get(&self, x: usize, y: usize) -> u32 {
        if x < self.size && y < self.size {
            self.pixels[y * self.size + x]
        } else {
            0
        }
    }
    pub fn set(&mut self, x: usize, y: usize, rgba: u32) {
        if x < self.size && y < self.size {
            self.pixels[y * self.size + x] = rgba;
        }
    }
    /// Set a pixel and its mirror images (left-right, up-down, or both).
    pub fn set_mirrored(&mut self, x: usize, y: usize, rgba: u32, mirror_x: bool, mirror_y: bool) {
        let n = self.size - 1;
        self.set(x, y, rgba);
        if mirror_x {
            self.set(n - x, y, rgba);
        }
        if mirror_y {
            self.set(x, n - y, rgba);
        }
        if mirror_x && mirror_y {
            self.set(n - x, n - y, rgba);
        }
    }
    pub fn clear(&mut self) {
        self.pixels.iter_mut().for_each(|p| *p = 0);
    }
    pub fn is_empty(&self) -> bool {
        self.pixels.iter().all(|&p| p & 0xFF == 0)
    }
}

pub fn rgba(c: [u8; 3], a: f32) -> u32 {
    let a = (a.clamp(0.0, 1.0) * 255.0).round() as u32;
    (c[0] as u32) << 24 | (c[1] as u32) << 16 | (c[2] as u32) << 8 | a
}

pub fn split_rgba(p: u32) -> [u8; 4] {
    [(p >> 24) as u8, (p >> 16) as u8, (p >> 8) as u8, p as u8]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Crosshair {
    pub mode: Mode,
    pub color: [u8; 3],
    pub outline: bool,
    pub outline_thickness: f32,
    pub outline_alpha: f32,
    pub outline_color: [u8; 3],
    pub dot: bool,
    pub dot_size: f32,
    pub dot_alpha: f32,
    pub inner: Lines,
    pub outer: Lines,
    /// No top arm (a "T" crosshair).
    pub t_style: bool,
    pub painted: Painted,
}

impl Default for Crosshair {
    fn default() -> Self {
        Crosshair {
            mode: Mode::Lines,
            color: [0, 255, 255],
            outline: true,
            outline_thickness: 1.0,
            outline_alpha: 0.5,
            outline_color: [0, 0, 0],
            dot: false,
            dot_size: 2.0,
            dot_alpha: 1.0,
            inner: Lines { show: true, length: 4.0, thickness: 2.0, gap: 2.0, alpha: 1.0 },
            outer: Lines { show: false, length: 2.0, thickness: 2.0, gap: 10.0, alpha: 0.35 },
            t_style: false,
            painted: Painted::new(15),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedCrosshair {
    pub name: String,
    pub crosshair: Crosshair,
}

/// An RGBA picture, row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct Raster {
    pub size: usize,
    pub rgba: Vec<u8>,
}

impl Raster {
    fn new(size: usize) -> Raster {
        Raster { size, rgba: vec![0; size * size * 4] }
    }
    /// Paint a rectangle (inclusive-exclusive pixel bounds, centre-relative) with "over" blending.
    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: [u8; 3], a: f32) {
        let half = (self.size / 2) as i32;
        for y in y0.max(-half)..y1.min(half + 1) {
            for x in x0.max(-half)..x1.min(half + 1) {
                let i = (((y + half) as usize) * self.size + (x + half) as usize) * 4;
                let da = self.rgba[i + 3] as f32 / 255.0;
                let oa = a + da * (1.0 - a);
                if oa <= 0.0 {
                    continue;
                }
                for k in 0..3 {
                    let d = self.rgba[i + k] as f32;
                    self.rgba[i + k] = ((c[k] as f32 * a + d * da * (1.0 - a)) / oa).round() as u8;
                }
                self.rgba[i + 3] = (oa * 255.0).round() as u8;
            }
        }
    }
    pub fn pixel(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.size + x) * 4;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }
}

/// The rectangles of one set of arms (centre-relative pixel bounds).
fn arms(l: &Lines, t_style: bool) -> Vec<(i32, i32, i32, i32)> {
    if !l.show || l.length <= 0.0 || l.thickness <= 0.0 {
        return vec![];
    }
    let th = l.thickness.round().max(1.0) as i32;
    let len = l.length.round().max(1.0) as i32;
    let gap = l.gap.round().max(0.0) as i32;
    // Odd thickness is centred on the middle pixel, even thickness on the line between the two
    // middle pixels; the arms keep the same gap on both sides either way.
    let a = -(th / 2);
    let b = a + th;
    let near = if th % 2 == 1 { 1 + gap } else { gap }; // first pixel of the right / lower arm
    let mut v = vec![
        (near, a, near + len, b),     // right
        (-gap - len, a, -gap, b),     // left
        (a, near, b, near + len),     // down
    ];
    if !t_style {
        v.push((a, -gap - len, b, -gap)); // up
    }
    v
}

impl Crosshair {
    /// How big a square picture must be to hold this crosshair (odd).
    pub fn extent(&self) -> usize {
        if self.mode == Mode::Painted {
            return self.painted.size;
        }
        let ol = if self.outline { self.outline_thickness.round() as i32 } else { 0 };
        let mut r = 2;
        for l in [&self.inner, &self.outer] {
            if l.show {
                r = r.max(1 + l.gap.round() as i32 + l.length.round() as i32 + ol);
                r = r.max(l.thickness.round() as i32 / 2 + 1 + ol);
            }
        }
        if self.dot {
            r = r.max(self.dot_size.round() as i32 / 2 + 1 + ol);
        }
        (r as usize * 2 + 1).max(7)
    }

    /// Draw the crosshair at 1 pixel per unit into a square of `size` (odd; at least `extent`).
    pub fn raster(&self, size: usize) -> Raster {
        let size = size.max(1) | 1;
        let mut r = Raster::new(size);
        if self.mode == Mode::Painted {
            let p = &self.painted;
            let off = size as i32 / 2 - p.size as i32 / 2;
            for y in 0..p.size {
                for x in 0..p.size {
                    let [cr, cg, cb, ca] = split_rgba(p.get(x, y));
                    if ca == 0 {
                        continue;
                    }
                    let (px, py) = (x as i32 + off, y as i32 + off);
                    if px >= 0 && py >= 0 && (px as usize) < size && (py as usize) < size {
                        let i = (py as usize * size + px as usize) * 4;
                        r.rgba[i..i + 4].copy_from_slice(&[cr, cg, cb, ca]);
                    }
                }
            }
            return r;
        }
        let ol = self.outline_thickness.round().max(1.0) as i32;
        let mut shapes: Vec<((i32, i32, i32, i32), f32)> = vec![];
        for l in [&self.inner, &self.outer] {
            for s in arms(l, self.t_style) {
                shapes.push((s, l.alpha));
            }
        }
        if self.dot && self.dot_size > 0.0 {
            let d = self.dot_size.round().max(1.0) as i32;
            let a = -(d / 2);
            shapes.push(((a, a, a + d, a + d), self.dot_alpha));
        }
        if self.outline {
            for ((x0, y0, x1, y1), _) in &shapes {
                r.rect(x0 - ol, y0 - ol, x1 + ol, y1 + ol, self.outline_color, self.outline_alpha);
            }
        }
        for ((x0, y0, x1, y1), a) in shapes {
            r.rect(x0, y0, x1, y1, self.color, a);
        }
        r
    }

    /// Copy the line crosshair into the paint grid (to start painting from it).
    pub fn lines_to_painted(&mut self, size: usize) {
        let mut lines = self.clone();
        lines.mode = Mode::Lines;
        let r = lines.raster(size | 1);
        let mut p = Painted::new(size);
        let off = (r.size as i32 - p.size as i32) / 2;
        for y in 0..p.size {
            for x in 0..p.size {
                let (sx, sy) = (x as i32 + off, y as i32 + off);
                if sx >= 0 && sy >= 0 && (sx as usize) < r.size && (sy as usize) < r.size {
                    let [cr, cg, cb, ca] = r.pixel(sx as usize, sy as usize);
                    p.set(x, y, (cr as u32) << 24 | (cg as u32) << 16 | (cb as u32) << 8 | ca as u32);
                }
            }
        }
        self.painted = p;
    }

    /// AimJuster's own share code: everything, painted pixels included.
    pub fn to_code(&self) -> String {
        let json = serde_json::to_vec(self).unwrap_or_default();
        format!("AJX1-{}", b64_encode(&json))
    }

    pub fn from_code(code: &str) -> Option<Crosshair> {
        let body = code.trim().strip_prefix("AJX1-")?;
        let bytes = b64_decode(body)?;
        serde_json::from_slice(&bytes).ok()
    }
}

// ------------------------------------------------------------------ base64 (URL-safe, no padding)

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len() * 4 / 3 + 4);
    for chunk in data.chunks(3) {
        let n = match chunk.len() {
            3 => (chunk[0] as u32) << 16 | (chunk[1] as u32) << 8 | chunk[2] as u32,
            2 => (chunk[0] as u32) << 16 | (chunk[1] as u32) << 8,
            _ => (chunk[0] as u32) << 16,
        };
        let chars = chunk.len() + 1;
        for i in 0..chars {
            out.push(B64[((n >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut vals = Vec::with_capacity(s.len());
    for c in s.trim().trim_end_matches('=').bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            b'\n' | b'\r' | b' ' => continue,
            _ => return None,
        };
        vals.push(v as u32);
    }
    let mut out = Vec::with_capacity(vals.len() * 3 / 4);
    for chunk in vals.chunks(4) {
        if chunk.len() == 1 {
            return None;
        }
        let mut n = 0u32;
        for (i, v) in chunk.iter().enumerate() {
            n |= v << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plus_crosshair_draws_where_expected() {
        let c = Crosshair {
            outline: false,
            dot: false,
            inner: Lines { show: true, length: 3.0, thickness: 1.0, gap: 1.0, alpha: 1.0 },
            outer: Lines { show: false, ..Lines::default() },
            ..Crosshair::default()
        };
        let r = c.raster(c.extent());
        let mid = r.size / 2;
        assert_eq!(r.pixel(mid, mid)[3], 0, "gap leaves the centre empty");
        assert_eq!(r.pixel(mid + 1, mid)[3], 0, "gap of 1");
        assert_eq!(r.pixel(mid + 2, mid)[3], 255, "arm starts after the gap");
        assert_eq!(r.pixel(mid + 4, mid)[3], 255, "arm is 3 long");
        assert_eq!(r.pixel(mid + 5, mid)[3], 0);
        assert_eq!(r.pixel(mid, mid - 2)[3], 255, "top arm");
        let t = Crosshair { t_style: true, ..c.clone() };
        let r = t.raster(t.extent());
        assert_eq!(r.pixel(mid, mid - 2)[3], 0, "T style has no top arm");
    }

    #[test]
    fn even_thickness_arms_have_equal_gaps() {
        let c = Crosshair {
            outline: false,
            inner: Lines { show: true, length: 4.0, thickness: 2.0, gap: 2.0, alpha: 1.0 },
            outer: Lines { show: false, ..Lines::default() },
            ..Crosshair::default()
        };
        let r = c.raster(c.extent());
        let m = r.size / 2; // the pixel right of the centre line
        let row = m; // a row inside the arms (thickness covers m-1 and m)
        let filled: Vec<usize> = (0..r.size).filter(|&x| r.pixel(x, row)[3] > 0).collect();
        let left_end = *filled.iter().filter(|&&x| x < m).max().unwrap();
        let right_start = *filled.iter().filter(|&&x| x >= m).min().unwrap();
        // Gap pixels: left side m-1-left_end ... must equal right_start - m.
        assert_eq!((m - 1) - left_end, right_start - m);
    }

    #[test]
    fn outline_and_dot() {
        let c = Crosshair { dot: true, dot_size: 2.0, outline: true, outline_alpha: 1.0, ..Crosshair::default() };
        let r = c.raster(c.extent());
        let m = r.size / 2;
        assert_eq!(&r.pixel(m, m)[..3], &c.color, "dot drawn in the crosshair colour");
        // An outline pixel sits just outside the right arm's end.
        let end = m + c.inner.gap as usize + c.inner.length as usize; // even thickness: arm starts at the gap
        assert_eq!(&r.pixel(end, m)[..3], &[0, 0, 0]);
        assert_eq!(r.pixel(end, m)[3], 255);
    }

    #[test]
    fn paint_mirror_and_code_round_trip() {
        let mut c = Crosshair { mode: Mode::Painted, ..Crosshair::default() };
        c.painted = Painted::new(15);
        c.painted.set_mirrored(2, 3, rgba([255, 0, 0], 1.0), true, true);
        assert_ne!(c.painted.get(12, 3), 0);
        assert_ne!(c.painted.get(2, 11), 0);
        assert_ne!(c.painted.get(12, 11), 0);
        let code = c.to_code();
        assert!(code.starts_with("AJX1-"));
        assert_eq!(Crosshair::from_code(&code), Some(c.clone()));
        let r = c.raster(15);
        assert_eq!(r.pixel(12, 11), [255, 0, 0, 255]);
    }

    #[test]
    fn lines_copy_into_the_paint_grid() {
        let mut c = Crosshair::default();
        c.lines_to_painted(21);
        assert!(!c.painted.is_empty());
        assert_eq!(c.painted.size, 21);
    }

    #[test]
    fn base64_round_trip() {
        for data in [&b""[..], b"a", b"ab", b"abc", b"hello world!", &[0, 255, 128, 7, 9]] {
            assert_eq!(b64_decode(&b64_encode(data)).unwrap(), data);
        }
    }
}
