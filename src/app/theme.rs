// SPDX-License-Identifier: MIT
//! Look and feel: a dark, quiet palette with one accent colour, Segoe UI when Windows has it,
//! and a few reusable widgets (cards, stat tiles, buttons, pills).

use egui::{Color32, FontFamily, FontId, RichText, Rounding, Stroke, TextStyle, Vec2};

pub const BG: Color32 = Color32::from_rgb(10, 13, 19);
pub const PANEL: Color32 = Color32::from_rgb(15, 19, 27);
pub const CARD: Color32 = Color32::from_rgb(21, 26, 37);
pub const CARD_HI: Color32 = Color32::from_rgb(28, 34, 48);
pub const LINE: Color32 = Color32::from_rgb(38, 46, 62);
pub const TEXT: Color32 = Color32::from_rgb(230, 236, 243);
pub const DIM: Color32 = Color32::from_rgb(139, 152, 169);
pub const FAINT: Color32 = Color32::from_rgb(88, 99, 116);
pub const VIOLET: Color32 = Color32::from_rgb(150, 116, 255);
pub const GOOD: Color32 = Color32::from_rgb(86, 211, 140);
pub const WARN: Color32 = Color32::from_rgb(240, 182, 72);
pub const BAD: Color32 = Color32::from_rgb(242, 99, 99);

pub fn accent(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

pub const ACCENTS: [([u8; 3], &str); 6] = [
    ([64, 224, 208], "Teal"),
    ([150, 116, 255], "Violet"),
    ([255, 122, 89], "Ember"),
    ([92, 170, 255], "Sky"),
    ([240, 200, 70], "Gold"),
    ([255, 105, 180], "Pink"),
];

/// Install fonts: Segoe UI (regular + semibold) from Windows if present, egui's own otherwise.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let try_load = |name: &str| std::fs::read(format!("{win}\\Fonts\\{name}")).ok();
    if let Some(regular) = try_load("segoeui.ttf") {
        fonts.font_data.insert("segoe".into(), egui::FontData::from_owned(regular));
        fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "segoe".into());
    }
    let semibold = try_load("seguisb.ttf").or_else(|| try_load("segoeuib.ttf"));
    let mut strong = vec![];
    if let Some(sb) = semibold {
        fonts.font_data.insert("segoe-sb".into(), egui::FontData::from_owned(sb));
        strong.push("segoe-sb".to_string());
    }
    strong.extend(fonts.families[&FontFamily::Proportional].iter().cloned());
    fonts.families.insert(FontFamily::Name("strong".into()), strong);
    if let Some(mono) = try_load("consola.ttf") {
        fonts.font_data.insert("consolas".into(), egui::FontData::from_owned(mono));
        fonts.families.get_mut(&FontFamily::Monospace).unwrap().insert(0, "consolas".into());
    }
    ctx.set_fonts(fonts);
}

pub fn strong_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("strong".into()))
}

pub fn apply_style(ctx: &egui::Context, acc: Color32) {
    let mut st = (*ctx.style()).clone();
    st.text_styles = [
        (TextStyle::Heading, FontId::new(24.0, FontFamily::Name("strong".into()))),
        (TextStyle::Body, FontId::new(14.5, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(14.5, FontFamily::Proportional)),
        (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(13.5, FontFamily::Monospace)),
    ]
    .into();
    st.spacing.item_spacing = Vec2::new(10.0, 8.0);
    st.spacing.button_padding = Vec2::new(14.0, 7.0);
    st.spacing.interact_size.y = 30.0;
    st.spacing.slider_width = 220.0;
    st.spacing.combo_width = 220.0;
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = CARD;
    v.extreme_bg_color = Color32::from_rgb(12, 15, 22);
    v.faint_bg_color = CARD;
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = acc;
    v.selection.bg_fill = acc.linear_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, acc);
    v.window_rounding = Rounding::same(12.0);
    v.menu_rounding = Rounding::same(8.0);
    v.window_stroke = Stroke::new(1.0, LINE);
    let r = Rounding::same(8.0);
    v.widgets.noninteractive.bg_fill = CARD;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, DIM);
    v.widgets.noninteractive.rounding = r;
    v.widgets.inactive.bg_fill = CARD_HI;
    v.widgets.inactive.weak_bg_fill = CARD_HI;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.inactive.rounding = r;
    v.widgets.hovered.bg_fill = Color32::from_rgb(36, 44, 62);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(36, 44, 62);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, acc.linear_multiply(0.6));
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, TEXT);
    v.widgets.hovered.rounding = r;
    v.widgets.active.bg_fill = acc.linear_multiply(0.45);
    v.widgets.active.weak_bg_fill = acc.linear_multiply(0.45);
    v.widgets.active.bg_stroke = Stroke::new(1.0, acc);
    v.widgets.active.fg_stroke = Stroke::new(1.5, TEXT);
    v.widgets.active.rounding = r;
    // Hover: widgets grow a little; pressed: they sink in. Short, smooth transitions.
    v.widgets.hovered.expansion = 1.5;
    v.widgets.active.expansion = -0.5;
    v.widgets.open = v.widgets.active;
    st.visuals = v;
    st.animation_time = 0.14;
    ctx.set_style(st);
}

/// Tell the cards when the current page opened and the accent colour (once per frame, from the
/// app), so they can slide in one after another and glow on hover.
pub fn set_page_clock(ctx: &egui::Context, page_since: f64, acc: Color32) {
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::new("aj_page_since"), page_since);
        d.insert_temp(egui::Id::new("aj_acc"), acc);
    });
}

/// A rounded card with a title row. Cards fade and slide in, one after another, when a page
/// opens, and get a soft accent outline on hover.
/// A path for display, with your home folder shortened (`%USERPROFILE%` on Windows, `~`
/// elsewhere), so screenshots and bug reports don't show your account name.
pub fn show_path(p: &std::path::Path) -> String {
    let s = p.display().to_string();
    if let Some(home) = dirs::home_dir() {
        let h = home.display().to_string();
        if !h.is_empty() && s.len() >= h.len() && s[..h.len()].eq_ignore_ascii_case(&h) {
            return format!("{}{}", if cfg!(windows) { "%USERPROFILE%" } else { "~" }, &s[h.len()..]);
        }
    }
    s
}

/// Dim everything behind a dialog window (drawn above the panels, below windows).
pub fn modal_backdrop(ctx: &egui::Context) {
    let layer = egui::LayerId::new(egui::Order::PanelResizeLine, egui::Id::new("modal-backdrop"));
    ctx.layer_painter(layer).rect_filled(ctx.screen_rect(), 0.0, Color32::from_black_alpha(170));
}

pub fn card<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let ctx = ui.ctx().clone();
    let now = ctx.input(|i| i.time);
    let (since, acc) = ctx.data(|d| (d.get_temp::<f64>(egui::Id::new("aj_page_since")).unwrap_or(-10.0), d.get_temp::<Color32>(egui::Id::new("aj_acc")).unwrap_or(LINE)));
    // This card's place on the page this frame (the counter starts again every frame).
    let frame = now.to_bits();
    let idx = ctx.data_mut(|d| {
        let e = d.get_temp_mut_or_insert_with(egui::Id::new("aj_card_ix"), || (frame, 0u32));
        if e.0 != frame {
            *e = (frame, 0);
        }
        e.1 += 1;
        e.1 - 1
    });
    let t = ((now - since - idx.min(8) as f64 * 0.05) / 0.32).clamp(0.0, 1.0) as f32;
    let ease = 1.0 - (1.0 - t).powi(3);
    if ease < 1.0 {
        ctx.request_repaint();
        ui.add_space((1.0 - ease) * 12.0);
    }
    let before = ui.opacity();
    ui.set_opacity(before * (0.1 + 0.9 * ease));
    let shown = egui::Frame::none()
        .fill(CARD)
        .stroke(Stroke::new(1.0, LINE))
        .rounding(Rounding::same(12.0))
        .inner_margin(egui::Margin::same(18.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() {
                ui.label(RichText::new(title).font(strong_font(16.0)).color(TEXT));
                ui.add_space(6.0);
            }
            add(ui)
        });
    ui.set_opacity(before);
    let hover = ctx.animate_bool(egui::Id::new(("aj_card_hover", title, idx)), shown.response.contains_pointer());
    if hover > 0.01 {
        ui.painter().rect_stroke(shown.response.rect, 12.0, Stroke::new(1.2, acc.linear_multiply(0.5 * hover)));
    }
    shown.inner
}

/// A stat tile: small caption, big value, optional hint.
pub fn stat(ui: &mut egui::Ui, caption: &str, value: &str, hint: &str, color: Color32) {
    egui::Frame::none()
        .fill(CARD_HI)
        .rounding(Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
            ui.set_min_width(150.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(caption).size(12.0).color(DIM));
                ui.label(RichText::new(value).font(strong_font(22.0)).color(color));
                if !hint.is_empty() {
                    ui.label(RichText::new(hint).size(11.5).color(FAINT));
                }
            });
        });
}

/// Filled accent button.
pub fn primary(ui: &mut egui::Ui, text: &str, acc: Color32) -> egui::Response {
    let dark = Color32::from_rgb(8, 12, 16);
    ui.add(egui::Button::new(RichText::new(text).font(strong_font(15.0)).color(dark)).fill(acc).min_size(Vec2::new(0.0, 36.0)).rounding(Rounding::same(9.0)))
}

pub fn secondary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).size(14.5)).min_size(Vec2::new(0.0, 34.0)).rounding(Rounding::same(9.0)))
}

/// A small coloured label with a soft background.
pub fn pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::none()
        .fill(color.linear_multiply(0.16))
        .rounding(Rounding::same(20.0))
        .inner_margin(egui::Margin::symmetric(10.0, 3.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(12.0).color(color));
        });
}

pub fn heading(ui: &mut egui::Ui, title: &str, sub: &str) {
    ui.label(RichText::new(title).font(strong_font(26.0)).color(TEXT));
    if !sub.is_empty() {
        ui.label(RichText::new(sub).size(14.0).color(DIM));
    }
    ui.add_space(10.0);
}

pub fn pct(v: f64) -> String {
    let p = (v - 1.0) * 100.0;
    format!("{:+.1}%", if p.abs() < 0.05 { 0.0 } else { p })
}
