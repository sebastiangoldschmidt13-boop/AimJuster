// SPDX-License-Identifier: MIT
//! Designs (the app's look): which one is chosen, an optional own background colour, and the
//! palette each design gives. No drawing here, so it can be tested without a window.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Design {
    /// The 1.0 look: deep blue-black, cards slide up.
    #[default]
    Classic,
    /// See-through cards over slowly drifting colour light.
    Glass,
    /// Soft bands of colour flowing behind the pages.
    Aurora,
    /// Sharp corners, carbon stripes, pages snap in from the side.
    Carbon,
    /// Terminal: monospace headings, scanlines, cards type themselves open.
    Terminal,
    /// Light paper look with a dot grid, cards drop in.
    Paper,
    /// Very round, soft, cards bounce in.
    Clay,
    /// Light and cool: pale blue-white, slow frost drifting down, cards slide down softly.
    Arctic,
    /// Deep green-black with layered hills and mist, cards rise gently.
    Forest,
    /// Warm charcoal with a few embers rising, cards flicker in.
    Ember,
    /// Black and white, still background, an accent underline sweeps under each title.
    Mono,
    /// Chunky pixels: square corners, twinkling pixel squares, cards pop in in steps.
    Pixel,
    /// Code rain in the accent colour, monospace titles, cards decrypt in.
    Hacker,
    /// Broken grid pieces drifting apart, cards fly in from scattered spots and click together.
    Decomposed,
    /// Sunset purple, a striped sun and a neon grid rolling toward you.
    Synthwave,
}

impl Design {
    /// Saved settings and the theme store the index into this list: only ever append.
    pub const ALL: [Design; 15] = [
        Design::Classic,
        Design::Glass,
        Design::Aurora,
        Design::Carbon,
        Design::Terminal,
        Design::Paper,
        Design::Clay,
        Design::Arctic,
        Design::Forest,
        Design::Ember,
        Design::Mono,
        Design::Pixel,
        Design::Hacker,
        Design::Decomposed,
        Design::Synthwave,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Design::Classic => "Classic",
            Design::Glass => "Glass",
            Design::Aurora => "Aurora",
            Design::Carbon => "Carbon",
            Design::Terminal => "Terminal",
            Design::Paper => "Paper",
            Design::Clay => "Clay",
            Design::Arctic => "Arctic",
            Design::Forest => "Forest",
            Design::Ember => "Ember",
            Design::Mono => "Mono",
            Design::Pixel => "Pixel",
            Design::Hacker => "Hacker",
            Design::Decomposed => "Decomposed",
            Design::Synthwave => "Synthwave",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Design::Classic => "The original: quiet blue-black, cards glide up.",
            Design::Glass => "See-through cards over drifting light.",
            Design::Aurora => "Bands of colour flowing behind the pages.",
            Design::Carbon => "Sharp edges and stripes, pages snap in from the side.",
            Design::Terminal => "Monospace and scanlines, cards type themselves open.",
            Design::Paper => "Light and calm, cards drop in.",
            Design::Clay => "Round and soft, cards bounce in.",
            Design::Arctic => "Cool and light, frost drifts down.",
            Design::Forest => "Deep green hills in slow mist, cards rise.",
            Design::Ember => "Warm charcoal, embers rise, cards flicker in.",
            Design::Mono => "Black and white, an accent line under titles.",
            Design::Pixel => "Chunky pixels twinkle, cards pop in in steps.",
            Design::Hacker => "Code rain and monospace, cards decrypt in.",
            Design::Decomposed => "Pieces drift apart, cards fly in and click together.",
            Design::Synthwave => "A striped sun and a neon grid rolling toward you.",
        }
    }

    /// The background colour the design uses when you haven't picked your own.
    pub fn default_bg(self) -> [u8; 3] {
        match self {
            Design::Classic => [10, 13, 19],
            Design::Glass => [12, 14, 26],
            Design::Aurora => [8, 12, 20],
            Design::Carbon => [12, 12, 13],
            Design::Terminal => [6, 10, 8],
            Design::Paper => [242, 240, 235],
            Design::Clay => [30, 28, 40],
            Design::Arctic => [229, 237, 244],
            Design::Forest => [9, 17, 13],
            Design::Ember => [22, 17, 15],
            Design::Mono => [3, 3, 3],
            Design::Pixel => [20, 16, 36],
            Design::Hacker => [2, 9, 5],
            Design::Decomposed => [15, 15, 19],
            Design::Synthwave => [22, 9, 36],
        }
    }

    /// Corner rounding of cards and buttons.
    pub fn rounding(self) -> f32 {
        match self {
            Design::Classic => 12.0,
            Design::Glass => 16.0,
            Design::Aurora => 14.0,
            Design::Carbon => 2.0,
            Design::Terminal => 0.0,
            Design::Paper => 10.0,
            Design::Clay => 22.0,
            Design::Arctic => 12.0,
            Design::Forest => 18.0,
            Design::Ember => 8.0,
            Design::Mono => 4.0,
            Design::Pixel => 0.0,
            Design::Hacker => 0.0,
            Design::Decomposed => 6.0,
            Design::Synthwave => 10.0,
        }
    }

    pub fn monospace_headings(self) -> bool {
        matches!(self, Design::Terminal | Design::Hacker)
    }
}

/// Every colour the interface uses, for one design and background.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub bg: [u8; 3],
    pub panel: [u8; 3],
    pub card: [u8; 3],
    pub card_hi: [u8; 3],
    pub line: [u8; 3],
    pub text: [u8; 3],
    pub dim: [u8; 3],
    pub faint: [u8; 3],
    /// Card fill opacity (Glass shows the background through its cards).
    pub card_alpha: u8,
    pub light: bool,
}

/// The original 1.0 colours: Classic with no own background gives exactly these.
pub const CLASSIC: Palette = Palette {
    bg: [10, 13, 19],
    panel: [15, 19, 27],
    card: [21, 26, 37],
    card_hi: [28, 34, 48],
    line: [38, 46, 62],
    text: [230, 236, 243],
    dim: [139, 152, 169],
    faint: [88, 99, 116],
    card_alpha: 255,
    light: false,
};

/// Relative brightness 0..1 (sRGB weights, good enough to choose dark or light text).
pub fn luma(c: [u8; 3]) -> f32 {
    (0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32) / 255.0
}

/// Move a colour toward white (k > 0) or black (k < 0) by |k| (0..1).
pub fn shade(c: [u8; 3], k: f32) -> [u8; 3] {
    let f = |v: u8| -> u8 {
        let v = v as f32;
        let out = if k >= 0.0 { v + (255.0 - v) * k } else { v * (1.0 + k) };
        out.round().clamp(0.0, 255.0) as u8
    };
    [f(c[0]), f(c[1]), f(c[2])]
}

pub fn mix(a: [u8; 3], b: [u8; 3], k: f32) -> [u8; 3] {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k).round().clamp(0.0, 255.0) as u8;
    [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2])]
}

/// The palette for a design and an optional own background colour.
pub fn palette(design: Design, own_bg: Option<[u8; 3]>) -> Palette {
    if design == Design::Classic && own_bg.is_none() {
        return CLASSIC;
    }
    let bg = own_bg.unwrap_or(design.default_bg());
    let light = luma(bg) > 0.55;
    let alpha = match design {
        Design::Glass => 150,
        Design::Aurora => 215,
        // Frosted: the drifting frost shows faintly through the cards.
        Design::Arctic => 235,
        _ => 255,
    };
    // Mono has no colour but the accent, so its text is neutral grey instead of blue-grey.
    let mono = design == Design::Mono;
    if light {
        let text = if mono { [20, 20, 20] } else { [24, 28, 36] };
        Palette {
            bg,
            panel: shade(bg, -0.035),
            card: shade(bg, 0.55),
            card_hi: shade(bg, -0.06),
            line: shade(bg, -0.16),
            text,
            dim: mix(text, bg, 0.42),
            faint: mix(text, bg, 0.62),
            card_alpha: alpha,
            light: true,
        }
    } else {
        // Lift the surfaces from the background; very dark backgrounds need a bigger step.
        let step = if luma(bg) < 0.08 { 1.0 } else { 0.7 };
        let up = |k: f32| shade(bg, k * step);
        let text = if mono { [236, 236, 236] } else { [230, 236, 243] };
        Palette {
            bg,
            panel: up(0.025),
            card: up(0.055),
            card_hi: up(0.09),
            line: up(0.16),
            text,
            dim: mix(text, bg, 0.38),
            faint: mix(text, bg, 0.6),
            card_alpha: alpha,
            light: false,
        }
    }
}

fn default_true() -> bool {
    true
}

/// Saved look settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DesignSettings {
    pub design: Design,
    /// Your own background colour (None = the design's own).
    pub own_bg: Option<[u8; 3]>,
    /// Moving backgrounds (off with "fewer animations" too).
    #[serde(default = "default_true")]
    pub animate_bg: bool,
    /// The crosshair you made, and saved ones.
    pub crosshair: crate::core::crosshair::Crosshair,
    pub saved: Vec<crate::core::crosshair::SavedCrosshair>,
    /// Use your crosshair in AimJuster's trainer and 3D test (off: the built-in one).
    pub crosshair_in_trainer: bool,
}

impl Default for DesignSettings {
    fn default() -> Self {
        DesignSettings {
            design: Design::Classic,
            own_bg: None,
            animate_bg: true,
            crosshair: crate::core::crosshair::Crosshair::default(),
            saved: Vec::new(),
            crosshair_in_trainer: false,
        }
    }
}

// ------------------------------------------------------------------ colour helpers

/// RGB (0..255) to HSV (h 0..360, s and v 0..1).
pub fn rgb_to_hsv(c: [u8; 3]) -> (f32, f32, f32) {
    let r = c[0] as f32 / 255.0;
    let g = c[1] as f32 / 255.0;
    let b = c[2] as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if max == 0.0 { 0.0 } else { d / max };
    (h, s, max)
}

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h = h.rem_euclid(360.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let f = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    [f(r), f(g), f(b)]
}

pub fn to_hex(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

/// "#40E0D0", "40e0d0" or "#4ed" (short form).
pub fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let t = s.trim().trim_start_matches('#');
    let t: String = if t.len() == 3 { t.chars().flat_map(|c| [c, c]).collect() } else { t.to_string() };
    if t.len() != 6 || !t.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let b = |i: usize| u8::from_str_radix(&t[i..i + 2], 16).ok();
    Some([b(0)?, b(2)?, b(4)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_without_own_background_is_the_1_0_look() {
        assert_eq!(palette(Design::Classic, None), CLASSIC);
    }

    #[test]
    fn light_backgrounds_get_dark_text() {
        let p = palette(Design::Paper, None);
        assert!(p.light);
        assert!(luma(p.text) < 0.2);
        let d = palette(Design::Carbon, Some([250, 250, 250]));
        assert!(d.light);
        let n = palette(Design::Glass, None);
        assert!(!n.light && luma(n.text) > 0.8);
    }

    #[test]
    fn every_design_has_a_palette() {
        assert_eq!(Design::ALL.len(), 15);
        // The theme saves the index into ALL: earlier designs must never move.
        assert_eq!(&Design::ALL[7..11], &[Design::Arctic, Design::Forest, Design::Ember, Design::Mono]);
        assert_eq!(&Design::ALL[..7], &[Design::Classic, Design::Glass, Design::Aurora, Design::Carbon, Design::Terminal, Design::Paper, Design::Clay]);
        for (i, d) in Design::ALL.iter().enumerate() {
            assert!(!d.name().is_empty() && !d.blurb().is_empty(), "{d:?}");
            // The Design page cuts blurbs by bytes: they must stay plain ASCII.
            assert!(d.blurb().is_ascii(), "{d:?}");
            assert!(Design::ALL[i + 1..].iter().all(|o| o.name() != d.name()), "{d:?} name twice");
            assert!(d.rounding() >= 0.0, "{d:?}");
            let p = palette(*d, None);
            assert_eq!(p.bg, d.default_bg(), "{d:?}");
            assert_eq!(p.light, luma(p.bg) > 0.55, "{d:?}");
            assert!((luma(p.text) - luma(p.bg)).abs() > 0.6, "{d:?}: text must read on the background");
            assert!(p.card_alpha > 100, "{d:?}");
        }
    }

    #[test]
    fn light_designs_get_dark_text() {
        assert!(palette(Design::Arctic, None).light);
        assert!(palette(Design::Paper, None).light);
        for d in [Design::Forest, Design::Ember, Design::Mono] {
            assert!(!palette(d, None).light, "{d:?}");
        }
        for d in Design::ALL {
            for own in [None, Some([250, 250, 250]), Some([200, 220, 235]), Some([10, 10, 10])] {
                let p = palette(d, own);
                if p.light {
                    assert!(luma(p.text) < 0.2, "{d:?} {own:?}");
                    assert!(luma(p.dim) < luma(p.bg) && luma(p.faint) < luma(p.bg), "{d:?} {own:?}");
                } else {
                    assert!(luma(p.text) > 0.8, "{d:?} {own:?}");
                }
            }
        }
        // Mono stays colourless.
        let m = palette(Design::Mono, None);
        assert!(m.text[0] == m.text[1] && m.text[1] == m.text[2]);
        assert!(m.card[0] == m.card[1] && m.card[1] == m.card[2]);
    }

    #[test]
    fn surfaces_sit_above_the_background() {
        for d in Design::ALL {
            for own in [None, Some([0, 0, 0]), Some([30, 12, 40]), Some([60, 64, 70])] {
                let p = palette(d, own);
                if !p.light {
                    assert!(luma(p.panel) > luma(p.bg), "{d:?} {own:?}");
                    assert!(luma(p.card) > luma(p.bg), "{d:?} {own:?}");
                    assert!(luma(p.card_hi) > luma(p.card), "{d:?} {own:?}");
                    assert!(luma(p.line) > luma(p.card), "{d:?} {own:?}");
                }
            }
        }
    }

    #[test]
    fn hsv_round_trip_and_hex() {
        for c in [[0, 0, 0], [255, 255, 255], [64, 224, 208], [255, 122, 89], [12, 200, 3]] {
            let (h, s, v) = rgb_to_hsv(c);
            let back = hsv_to_rgb(h, s, v);
            for i in 0..3 {
                assert!((back[i] as i32 - c[i] as i32).abs() <= 1, "{c:?} -> {back:?}");
            }
            assert_eq!(parse_hex(&to_hex(c)), Some(c));
        }
        assert_eq!(parse_hex("#4ed"), Some([0x44, 0xEE, 0xDD]));
        assert_eq!(parse_hex("zzz"), None);
    }

    #[test]
    fn settings_from_1_0_still_load() {
        // A 1.0.0 settings file has no "design" key: everything must default, nothing may fail.
        let old = r#"{"dpi":1600.0,"accent":[150,116,255],"reduce_motion":false}"#;
        let s: crate::core::store::Settings = serde_json::from_str(old).expect("1.0 settings parse");
        assert_eq!(s.dpi, 1600.0);
        assert_eq!(s.accent, [150, 116, 255]);
        assert_eq!(s.design, DesignSettings::default());
        // A partial design block fills the rest.
        let part = r#"{"design":{"design":"Glass"}}"#;
        let s: crate::core::store::Settings = serde_json::from_str(part).unwrap();
        assert_eq!(s.design.design, Design::Glass);
        assert!(s.design.animate_bg);
    }
}
