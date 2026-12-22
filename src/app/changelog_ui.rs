// SPDX-License-Identifier: MIT
//! Update log: CHANGELOG.md built into the app, shown on the About page and, once after an update,
//! as "What's new".

use super::theme::*;
use super::{App, Page};
use egui::{Color32, RichText};

pub const CHANGELOG: &str = include_str!("../../CHANGELOG.md");

/// The newest version's section (from its "## " heading to the next one).
pub fn latest_section() -> &'static str {
    let start = CHANGELOG.find("\n## ").map(|i| i + 1).unwrap_or(0);
    let rest = &CHANGELOG[start..];
    let end = rest[3..].find("\n## ").map(|i| i + 3).unwrap_or(rest.len());
    &rest[..end]
}

/// One change: its number within the version, title and description ("- **Title**: text").
pub fn parse_change(line: &str) -> Option<(String, String)> {
    let b = line.trim_end().strip_prefix("- ")?;
    if let Some(rest) = b.strip_prefix("**") {
        let end = rest.find("**")?;
        let title = rest[..end].to_string();
        let desc = rest[end + 2..].trim_start_matches(':').trim().to_string();
        Some((title, desc))
    } else {
        Some((String::new(), b.to_string()))
    }
}

/// Where a change's "Try it" button leads: a page of the app or an address in the browser.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Try {
    Page(Page),
    Web(&'static str),
}

/// The changes with a "Try it" button, by their title in the log.
pub const TRY: &[(&str, Try)] = &[
    ("Live duel", Try::Page(Page::Training)),
    ("Sensitivity finder", Try::Web("https://sebastiangoldschmidt13-boop.github.io/AimJuster/play/?find=1")),
    ("Reaction test", Try::Web("https://sebastiangoldschmidt13-boop.github.io/AimJuster/react/")),
    ("Mouse test", Try::Web("https://sebastiangoldschmidt13-boop.github.io/AimJuster/mouse/")),
    ("Your best time of day", Try::Page(Page::Stats)),
    ("Performance mode", Try::Page(Page::Settings)),
    ("Colour-blind targets", Try::Page(Page::Design)),
];

/// Draw the log: "## " versions, "### " groups, numbered changes (#1, #2, … per version) with a
/// title and description, plain lines. Returns the "Try it" that was pressed.
pub fn render(ui: &mut egui::Ui, md: &str, acc: Color32, with_try: bool) -> Option<Try> {
    let mut hit = None;
    let mut n = 0;
    for line in md.lines() {
        let l = line.trim_end();
        if let Some(h) = l.strip_prefix("## ") {
            n = 0;
            ui.add_space(12.0);
            ui.label(RichText::new(h).font(strong_font(25.0)).color(acc));
            ui.add_space(2.0);
        } else if let Some(h) = l.strip_prefix("### ") {
            ui.add_space(10.0);
            ui.label(RichText::new(h.to_uppercase()).size(13.5).strong().color(FAINT()));
            ui.add_space(2.0);
        } else if let Some((title, desc)) = parse_change(l) {
            n += 1;
            // Each change on its own soft row: a big number, the title, the description.
            egui::Frame::none().fill(CARD_HI()).rounding(10.0).inner_margin(egui::Margin::symmetric(12.0, 9.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_top(|ui| {
                    ui.add_sized([40.0, 24.0], egui::Label::new(RichText::new(format!("#{n}")).font(strong_font(18.0)).color(acc)));
                    ui.vertical(|ui| {
                        if !title.is_empty() {
                            ui.label(RichText::new(&title).font(strong_font(17.0)).color(TEXT()));
                        }
                        ui.label(RichText::new(&desc).size(15.0).color(DIM()));
                        if let Some((_, t)) = TRY.iter().find(|t| with_try && t.0 == title) {
                            if matches!(t, Try::Web(_)) || matches!(t, Try::Page(p) if p.available()) {
                                ui.push_id(n, |ui| {
                                    if secondary(ui, "Try it").clicked() {
                                        hit = Some(*t);
                                    }
                                });
                            }
                        }
                    });
                });
            });
            ui.add_space(6.0);
        } else if l.starts_with("# ") || l.is_empty() {
            continue;
        } else {
            ui.label(RichText::new(l).size(13.0).color(DIM()));
        }
    }
    hit
}

/// The whole log by version: the newest open, every older version kept below, folded.
pub fn render_versions(ui: &mut egui::Ui, md: &str, acc: Color32) -> Option<Try> {
    let mut hit = None;
    let sections = split_versions(md);
    for (i, sec) in sections.iter().enumerate() {
        if i == 0 {
            hit = render(ui, sec, acc, true);
        } else {
            ui.add_space(8.0);
            let title = sec.lines().next().unwrap_or("").trim_start_matches("## ");
            egui::CollapsingHeader::new(RichText::new(format!("{title}  ·  {} changes  ·  earlier version", count_changes(sec))).font(strong_font(17.0)).color(acc))
                .id_salt(("changelog-version", i))
                .default_open(false)
                .show(ui, |ui| render(ui, sec, acc, false));
        }
    }
    hit
}

/// Each "## " version section of a log, newest first (the intro above them is left out).
pub fn split_versions(md: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in md.lines() {
        if line.starts_with("## ") {
            out.push(String::new());
        }
        if let Some(cur) = out.last_mut() {
            cur.push_str(line);
            cur.push('\n');
        }
    }
    out
}

/// What a version is about, for its banner: the intro line's words before the colon ("The
/// training update"), if short.
pub fn tagline(section: &str) -> String {
    let intro = section.lines().skip(1).find(|l| !l.trim().is_empty() && !l.starts_with('#')).unwrap_or("");
    match intro.split_once(':') {
        Some((t, _)) if t.len() <= 40 => t.trim().to_string(),
        _ => String::new(),
    }
}

/// The release banner ("image for the update"), drawn so every version gets its own without
/// image files. Kept minimal so it reads at a glance: a dark background with one soft glow, the
/// app icon and name, the update's name as the headline, one line with the version and the number
/// of changes, one crosshair mark on the right, and a thin magenta-to-amber line along the bottom.
pub fn banner(ui: &mut egui::Ui, height: f32, version: &str, changes: usize, _acc: Color32, icon: Option<&egui::TextureHandle>) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover());
    let p = ui.painter_at(rect);
    let s = height / 160.0;
    let magenta = Color32::from_rgb(255, 61, 127);
    let amber = Color32::from_rgb(255, 179, 71);
    p.rect_filled(rect, 0.0, Color32::from_rgb(14, 10, 22));
    // The mark: one crosshair on the right, with a soft glow behind it.
    let mc = egui::pos2(rect.right() - rect.height() * 0.62, rect.center().y);
    super::theme::soft_blob(&p, mc, height * 0.95, magenta, 0.16);
    super::theme::soft_blob(&p, mc + egui::vec2(height * 0.25, 0.0), height * 0.7, amber, 0.10);
    p.circle_stroke(mc, 40.0 * s, egui::Stroke::new(2.5 * s, magenta));
    p.circle_stroke(mc, 22.0 * s, egui::Stroke::new(2.5 * s, amber));
    p.circle_filled(mc, 5.0 * s, Color32::WHITE);
    let tick = egui::Stroke::new(2.5 * s, Color32::WHITE);
    for (dx, dy) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        p.line_segment([mc + egui::vec2(dx * 30.0 * s, dy * 30.0 * s), mc + egui::vec2(dx * 52.0 * s, dy * 52.0 * s)], tick);
    }
    // Text: icon and name, the headline, one line of facts.
    let x = rect.left() + 28.0 * s;
    let mut name_x = x;
    if let Some(tex) = icon {
        let r = egui::Rect::from_min_size(egui::pos2(x, rect.top() + 26.0 * s), egui::vec2(34.0 * s, 34.0 * s));
        p.image(tex.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        name_x = r.right() + 10.0 * s;
    }
    p.text(egui::pos2(name_x, rect.top() + 43.0 * s), egui::Align2::LEFT_CENTER, "AimJuster", strong_font(18.0 * s), Color32::from_rgb(220, 212, 228));
    let sec = latest_section();
    let tag = if section_version(sec) == version { tagline(sec) } else { String::new() };
    let headline = if tag.is_empty() { format!("Version {version}") } else { tag };
    p.text(egui::pos2(x, rect.top() + 92.0 * s), egui::Align2::LEFT_CENTER, headline, strong_font(34.0 * s), Color32::WHITE);
    let vg = p.layout_no_wrap(format!("v{version}"), strong_font(14.0 * s), amber);
    let vw = vg.size().x;
    p.galley(egui::pos2(x, rect.top() + 128.0 * s - vg.size().y / 2.0), vg, amber);
    p.text(
        egui::pos2(x + vw + 10.0 * s, rect.top() + 128.0 * s),
        egui::Align2::LEFT_CENTER,
        format!("{changes} changes  ·  free & open source"),
        egui::FontId::proportional(14.0 * s),
        Color32::from_rgb(170, 160, 182),
    );
    // A thin sunset line along the bottom.
    let bl = egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - 3.0 * s), rect.right_bottom());
    let mut lm = egui::Mesh::default();
    for (pos, c) in [(bl.left_top(), magenta), (bl.right_top(), amber), (bl.right_bottom(), amber), (bl.left_bottom(), magenta)] {
        lm.colored_vertex(pos, c);
    }
    lm.add_triangle(0, 1, 2);
    lm.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(lm));
}

/// The version string of a "## v1.0.0 (date)" section.
pub fn section_version(section: &str) -> String {
    section.lines().next().and_then(|l| l.strip_prefix("## ")).map(|h| h.split_whitespace().next().unwrap_or("").trim_start_matches('v').to_string()).unwrap_or_default()
}

/// How many changes a version section lists.
pub fn count_changes(section: &str) -> usize {
    section.lines().filter(|l| parse_change(l).is_some()).count()
}

impl App {
    /// After an update: show the newest section once. A first install just remembers the version.
    pub fn whats_new_window(&mut self, ctx: &egui::Context) {
        if self.tour.is_some() || self.setup.is_some() {
            return;
        }
        if self.settings.last_seen_version.is_empty() {
            self.settings.last_seen_version = aimjuster::APP_VERSION.to_string();
            self.save_settings();
            return;
        }
        if self.settings.last_seen_version == aimjuster::APP_VERSION {
            return;
        }
        let acc = self.acc();
        let mut close = false;
        let mut go = None;
        modal_backdrop(ctx);
        egui::Window::new(format!("What's new in AimJuster {}", aimjuster::APP_VERSION))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .default_width(760.0)
            .show(ctx, |ui| {
                // Every version since the one you had (several, if you skipped updates); the older
                // logs stay on the About page.
                let since = super::updates::newer_sections(CHANGELOG, &self.settings.last_seen_version);
                let notes = if since.trim().is_empty() { latest_section().to_string() } else { since };
                banner(ui, 170.0, aimjuster::APP_VERSION, count_changes(&notes), acc, self.icon.as_ref());
                egui::ScrollArea::vertical().max_height(560.0).show(ui, |ui| go = render(ui, &notes, acc, true));
                ui.label(RichText::new(crate::app::i18n::s("Every earlier version's update log stays on the About page.")).size(12.5).color(FAINT()));
                ui.add_space(8.0);
                if primary(ui, "Got it", acc).clicked() {
                    close = true;
                }
            });
        if go.is_some() {
            self.follow_try(ctx, go);
            close = true;
        }
        if close {
            self.settings.last_seen_version = aimjuster::APP_VERSION.to_string();
            self.save_settings();
        }
    }

    fn follow_try(&mut self, ctx: &egui::Context, go: Option<Try>) {
        match go {
            Some(Try::Page(p)) => self.page = p,
            Some(Try::Web(url)) => ctx.open_url(egui::OpenUrl::new_tab(url)),
            None => {}
        }
    }

    pub fn changelog_card(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        let mut go = None;
        card(ui, "Update log", |ui| {
            let sec = latest_section();
            banner(ui, 180.0, &section_version(sec), count_changes(sec), acc, self.icon.as_ref());
            egui::ScrollArea::vertical().id_salt("changelog").max_height(720.0).show(ui, |ui| go = render_versions(ui, CHANGELOG, acc));
        });
        self.follow_try(ui.ctx(), go);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn latest_section_is_the_newest_version() {
        let s = super::latest_section();
        assert!(s.starts_with("## v"), "{}", &s[..20.min(s.len())]);
        assert!(!s[3..].contains("\n## "));
        // The newest section is this build's version and lists its changes (the updater shows it).
        assert!(s.starts_with(&format!("## v{} ", aimjuster::APP_VERSION)), "update log has no section for v{}", aimjuster::APP_VERSION);
        assert!(super::count_changes(s) >= 1);
    }

    #[test]
    fn every_try_button_belongs_to_a_change() {
        for (title, _) in super::TRY {
            assert!(super::CHANGELOG.contains(&format!("- **{title}**:")), "no change called {title}");
        }
    }

    #[test]
    fn every_change_has_a_title_and_description() {
        assert_eq!(super::parse_change("- **Flick curve**: faster flicks"), Some(("Flick curve".into(), "faster flicks".into())));
        for line in super::CHANGELOG.lines().filter(|l| l.starts_with("- ")) {
            let (t, d) = super::parse_change(line).unwrap();
            assert!(!t.is_empty() && d.len() > 10, "change without title or description: {line}");
        }
    }
}
