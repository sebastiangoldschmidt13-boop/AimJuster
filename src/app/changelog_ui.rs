// SPDX-License-Identifier: MIT
//! Update log: CHANGELOG.md built into the app, shown on the About page and, once after an update,
//! as "What's new".

use super::theme::*;
use super::App;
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

/// Draw the log: "## " versions, "### " groups, numbered changes (#1, #2, … per version) with a
/// title and description, plain lines.
pub fn render(ui: &mut egui::Ui, md: &str, acc: Color32) {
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
}

/// The whole log by version: the newest open, every older version kept below, folded.
pub fn render_versions(ui: &mut egui::Ui, md: &str, acc: Color32) {
    let sections = split_versions(md);
    for (i, sec) in sections.iter().enumerate() {
        if i == 0 {
            render(ui, sec, acc);
        } else {
            ui.add_space(8.0);
            let title = sec.lines().next().unwrap_or("").trim_start_matches("## ");
            egui::CollapsingHeader::new(RichText::new(format!("{title}  ·  {} changes  ·  earlier version", count_changes(sec))).font(strong_font(17.0)).color(acc))
                .id_salt(("changelog-version", i))
                .default_open(false)
                .show(ui, |ui| render(ui, sec, acc));
        }
    }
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

/// The release banner ("image for the update"): a gradient band with the app icon, the version
/// and how many changes it brings. Drawn, so every version gets its own without image files.
pub fn banner(ui: &mut egui::Ui, height: f32, version: &str, changes: usize, acc: Color32, icon: Option<&egui::TextureHandle>) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover());
    let p = ui.painter_at(rect);
    // Diagonal gradient: the accent fading into the dark card colour.
    let mut mesh = egui::Mesh::default();
    let dark = Color32::from_rgb(16, 20, 30);
    let mid = Color32::from_rgb((acc.r() as u16 * 2 / 5 + 10) as u8, (acc.g() as u16 * 2 / 5 + 12) as u8, (acc.b() as u16 * 2 / 5 + 18) as u8);
    let corners = [(rect.left_top(), mid), (rect.right_top(), dark), (rect.right_bottom(), dark), (rect.left_bottom(), Color32::from_rgb(20, 26, 38))];
    for (pos, c) in corners {
        mesh.colored_vertex(pos, c);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(mesh));
    // Soft rings behind the text (a nod to the aim target).
    let c = rect.right_center() - egui::vec2(height * 0.9, 0.0);
    for (i, r) in [0.35f32, 0.6, 0.85, 1.1].iter().enumerate() {
        p.circle_stroke(c, height * r, egui::Stroke::new(1.5, acc.linear_multiply(0.22 - i as f32 * 0.045)));
    }
    p.circle_filled(c, height * 0.08, acc.linear_multiply(0.6));
    let s = height / 160.0;
    let mut x = rect.left() + 28.0 * s;
    if let Some(tex) = icon {
        let r = egui::Rect::from_min_size(egui::pos2(x, rect.center().y - 36.0 * s), egui::vec2(72.0 * s, 72.0 * s));
        p.image(tex.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        x += 90.0 * s;
    }
    p.text(egui::pos2(x, rect.center().y - 22.0 * s), egui::Align2::LEFT_CENTER, "AimJuster", strong_font(34.0 * s), TEXT());
    p.text(egui::pos2(x, rect.center().y + 16.0 * s), egui::Align2::LEFT_CENTER, format!("v{version}  ·  {changes} changes"), strong_font(20.0 * s), acc);
    p.text(egui::pos2(x, rect.center().y + 44.0 * s), egui::Align2::LEFT_CENTER, format!("by {}", aimjuster::AUTHOR), egui::FontId::proportional(14.0 * s), DIM());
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
                egui::ScrollArea::vertical().max_height(560.0).show(ui, |ui| render(ui, &notes, acc));
                ui.label(RichText::new("Every earlier version's update log stays on the About page.").size(12.5).color(FAINT()));
                ui.add_space(8.0);
                if primary(ui, "Got it", acc).clicked() {
                    close = true;
                }
            });
        if close {
            self.settings.last_seen_version = aimjuster::APP_VERSION.to_string();
            self.save_settings();
        }
    }

    pub fn changelog_card(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        card(ui, "Update log", |ui| {
            let sec = latest_section();
            banner(ui, 180.0, &section_version(sec), count_changes(sec), acc, self.icon.as_ref());
            egui::ScrollArea::vertical().id_salt("changelog").max_height(720.0).show(ui, |ui| render_versions(ui, CHANGELOG, acc));
        });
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
    fn every_change_has_a_title_and_description() {
        assert_eq!(super::parse_change("- **Flick curve**: faster flicks"), Some(("Flick curve".into(), "faster flicks".into())));
        for line in super::CHANGELOG.lines().filter(|l| l.starts_with("- ")) {
            let (t, d) = super::parse_change(line).unwrap();
            assert!(!t.is_empty() && d.len() > 10, "change without title or description: {line}");
        }
    }
}
