// SPDX-License-Identifier: MIT
//! Your profile: a banner, an avatar, your name, bio and joined date, and what your training
//! says about you (rank, rounds, time trained, stars, bests, streak). Guests have a local profile
//! (kept in the settings); signed in, it is read from and saved to the account server, which only
//! lets you change your bio, avatar, banner and background (never the counters).

use super::icons::{self, Icon};
use super::online;
use super::theme::*;
use super::App;
use aimjuster::core::training::{self as tr, Progress};
use egui::{pos2, vec2, Color32, Rect, RichText, Stroke};
use std::sync::mpsc::Receiver;

/// Avatar = a colour and an icon (the index is what the server stores, 0-63).
pub const AVATARS: [(Color32, Icon); 16] = [
    (Color32::from_rgb(64, 196, 180), Icon::Crosshair),
    (Color32::from_rgb(88, 101, 242), Icon::Target),
    (Color32::from_rgb(232, 88, 96), Icon::Flame),
    (Color32::from_rgb(240, 180, 70), Icon::Bolt),
    (Color32::from_rgb(150, 110, 240), Icon::Star),
    (Color32::from_rgb(90, 190, 110), Icon::Cube),
    (Color32::from_rgb(70, 160, 240), Icon::Shield),
    (Color32::from_rgb(230, 120, 200), Icon::Trophy),
    (Color32::from_rgb(40, 40, 52), Icon::Crosshair),
    (Color32::from_rgb(210, 90, 50), Icon::Mouse),
    (Color32::from_rgb(50, 130, 120), Icon::Keyboard),
    (Color32::from_rgb(120, 120, 140), Icon::Gamepad),
    (Color32::from_rgb(200, 60, 140), Icon::Path),
    (Color32::from_rgb(30, 110, 200), Icon::Chart),
    (Color32::from_rgb(170, 140, 60), Icon::Calendar),
    (Color32::from_rgb(100, 210, 230), Icon::Curve),
];

/// Banner gradients (left, right).
pub const BANNERS: [(Color32, Color32); 12] = [
    (Color32::from_rgb(12, 60, 64), Color32::from_rgb(40, 190, 170)),
    (Color32::from_rgb(30, 34, 96), Color32::from_rgb(88, 101, 242)),
    (Color32::from_rgb(70, 16, 28), Color32::from_rgb(214, 60, 74)),
    (Color32::from_rgb(70, 40, 10), Color32::from_rgb(232, 150, 52)),
    (Color32::from_rgb(56, 18, 72), Color32::from_rgb(196, 74, 168)),
    (Color32::from_rgb(14, 48, 24), Color32::from_rgb(90, 190, 110)),
    (Color32::from_rgb(20, 20, 26), Color32::from_rgb(80, 84, 100)),
    (Color32::from_rgb(10, 40, 80), Color32::from_rgb(70, 160, 240)),
    (Color32::from_rgb(80, 20, 60), Color32::from_rgb(255, 120, 90)),
    (Color32::from_rgb(20, 60, 90), Color32::from_rgb(140, 230, 220)),
    (Color32::from_rgb(40, 10, 70), Color32::from_rgb(255, 80, 200)),
    (Color32::from_rgb(60, 50, 10), Color32::from_rgb(240, 220, 120)),
];

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct ServerProfile {
    pub username: String,
    pub bio: String,
    pub avatar: u8,
    pub banner: u8,
    pub background: u8,
    pub training_seconds: i64,
    pub profile_views: i64,
    pub created_at: String,
}

enum Done {
    Loaded(Result<ServerProfile, String>),
    Saved(Result<(), String>),
}

#[derive(Default)]
pub struct ProfileUi {
    pub server: Option<ServerProfile>,
    busy: Option<Receiver<Done>>,
    loaded_for: Option<String>,
    editing: bool,
    draft_bio: String,
    draft_avatar: u8,
    draft_banner: u8,
}

pub fn draw_avatar(p: &egui::Painter, c: egui::Pos2, r: f32, idx: u8) {
    let (col, icon) = AVATARS[idx as usize % AVATARS.len()];
    p.circle_filled(c, r, col);
    p.circle_stroke(c, r, Stroke::new((r * 0.06).max(1.5), Color32::from_white_alpha(70)));
    icons::draw(p, Rect::from_center_size(c, vec2(r * 1.1, r * 1.1)), icon, Color32::WHITE);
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

/// A user id as the account server makes them (8-4-4-4-12 hex), and nothing else.
pub fn is_uuid(s: &str) -> bool {
    s.len() == 36 && s.char_indices().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { c == '-' } else { c.is_ascii_hexdigit() })
}

fn hours(sec: f64) -> String {
    let sec = sec.max(0.0);
    if sec < 3600.0 {
        format!("{:.0} min", sec / 60.0)
    } else {
        format!("{:.1} h", sec / 3600.0)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_real_user_ids_reach_the_server_address() {
        assert!(super::is_uuid("3f2b8c1e-9a7d-4e21-b5c3-0d9e8f7a6b54"));
        assert!(!super::is_uuid("3f2b8c1e-9a7d-4e21-b5c3-0d9e8f7a6b54&select=*"));
        assert!(!super::is_uuid("../../rest/v1/x"));
        assert!(!super::is_uuid(""));
    }
}

impl App {
    fn profile_spawn<F: FnOnce() -> Done + Send + 'static>(&mut self, f: F) {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(f());
        });
        self.profile.busy = Some(rx);
    }

    fn profile_poll(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.profile.busy {
            match rx.try_recv() {
                Ok(Done::Loaded(Ok(p))) => {
                    self.profile.busy = None;
                    self.profile.server = Some(p);
                }
                Ok(Done::Loaded(Err(e))) => {
                    self.profile.busy = None;
                    self.toast(format!("{} {e}", super::i18n::t("Couldn't load your profile:")), WARN);
                }
                Ok(Done::Saved(r)) => {
                    self.profile.busy = None;
                    match r {
                        Ok(()) => {
                            self.toast("Profile saved.", GOOD);
                            self.profile.loaded_for = None; // read it back
                        }
                        Err(e) => self.toast(format!("{} {e}", super::i18n::t("Couldn't save:")), BAD),
                    }
                }
                Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(120)),
            }
        }
    }

    pub fn page_profile(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        self.profile_poll(ui.ctx());
        let session = self.account.session.clone();
        // Signed in: read the profile from the server once.
        let session = session.filter(|s| is_uuid(&s.user_id));
        if let Some(s) = &session {
            if self.profile.loaded_for.as_deref() != Some(&s.user_id) && self.profile.busy.is_none() && self.tour.is_none() {
                self.profile.loaded_for = Some(s.user_id.clone());
                let (uid, tok) = (s.user_id.clone(), s.access_token.clone());
                self.profile_spawn(move || {
                    let path = format!("/rest/v1/profiles?id=eq.{uid}&select=username,bio,avatar,banner,background,training_seconds,profile_views,created_at");
                    Done::Loaded(match online::request("GET", &path, Some(&tok), None) {
                        Ok((200, body)) => serde_json::from_str::<Vec<ServerProfile>>(&body).ok().and_then(|v| v.into_iter().next()).ok_or_else(|| "no profile found".to_string()),
                        Ok((code, _)) => Err(format!("HTTP {code}")),
                        Err(e) => Err(e),
                    })
                });
            }
        }
        let local = self.settings.profile.clone();
        let (name, bio, avatar, banner) = match (&session, &self.profile.server) {
            (Some(_), Some(p)) => (p.username.clone(), p.bio.clone(), p.avatar, p.banner),
            (Some(s), None) => (s.username.clone(), local.bio.clone(), local.avatar, local.banner),
            _ => (if local.name.is_empty() { super::i18n::s("Guest") } else { local.name.clone() }, local.bio.clone(), local.avatar, local.banner),
        };
        let (avatar, banner) = if self.profile.editing { (self.profile.draft_avatar, self.profile.draft_banner) } else { (avatar, banner) };

        // Header: banner, avatar, name.
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(w, 190.0), egui::Sense::hover());
        let p = ui.painter_at(rect);
        let (b1, b2) = BANNERS[banner as usize % BANNERS.len()];
        let band = Rect::from_min_size(rect.min, vec2(w, 120.0));
        gradient(&p, band, b1, b2);
        let bp = p.with_clip_rect(band);
        for i in 0..6 {
            let x = band.left() + band.width() * (0.55 + i as f32 * 0.08);
            bp.circle_stroke(pos2(x, band.center().y), 40.0 + i as f32 * 14.0, Stroke::new(1.0, Color32::from_white_alpha(18)));
        }
        let ac = pos2(rect.left() + 70.0, band.bottom());
        p.circle_filled(ac, 50.0, BG());
        draw_avatar(&p, ac, 44.0, avatar);
        p.text(pos2(ac.x + 64.0, band.bottom() + 12.0), egui::Align2::LEFT_TOP, &name, strong_font(24.0), TEXT());
        let sub = match (&session, &self.profile.server) {
            (Some(_), Some(sp)) => format!("{} {} · {} {}", super::i18n::t("Joined"), sp.created_at.get(..10).unwrap_or(""), sp.profile_views, super::i18n::t("profile views")),
            (Some(_), None) => super::i18n::s("Loading your profile…"),
            _ => super::i18n::s("Local profile (guest): sign in to have it online"),
        };
        p.text(pos2(ac.x + 64.0, band.bottom() + 44.0), egui::Align2::LEFT_TOP, sub, egui::FontId::proportional(13.0), DIM());
        if !bio.is_empty() && !self.profile.editing {
            ui.label(RichText::new(&bio).size(14.0));
        }
        ui.add_space(6.0);

        // What your training says.
        if self.training.progress.is_none() {
            self.training.progress = Some(Progress::load(&self.dir));
        }
        let prog = self.training.progress.clone().unwrap_or_default();
        let rounds = prog.history.len();
        let secs: f64 = prog.history.iter().map(|r| r.seconds).sum();
        let stars = prog.total_stars();
        let rank = prog.rank_score().map(|s| tr::TIERS[tr::tier(s).0].0).unwrap_or("Unranked");
        let best = prog.history.iter().map(|r| r.score).fold(0.0, f64::max);
        // Two rows of three, sized to the page (never wider than it).
        let tiles: [(&str, String, &str); 6] = [
            ("Aim rank", super::i18n::s(rank), "from the 4 rank rounds"),
            ("Rounds", rounds.to_string(), "played on this PC"),
            ("Time trained", hours(secs), "in rounds"),
            ("Stars", stars.to_string(), "best per level"),
            ("Best score", format!("{best:.0}"), "100 = par"),
            ("Daily streak", prog.streak.to_string(), "days in a row"),
        ];
        for row in tiles.chunks(3) {
            ui.columns(3, |cols| {
                for (c, (cap, val, hint)) in cols.iter_mut().zip(row) {
                    stat(c, cap, val, hint, acc);
                }
            });
            ui.add_space(6.0);
        }
        ui.add_space(12.0);

        card(ui, "Edit profile", |ui| {
            if !self.profile.editing {
                if primary(ui, "Edit profile", acc).clicked() {
                    self.profile.editing = true;
                    self.profile.draft_bio = bio.clone();
                    self.profile.draft_avatar = avatar;
                    self.profile.draft_banner = banner;
                }
                return;
            }
            if session.is_none() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(super::i18n::s("Name")).color(DIM()));
                    let mut n = self.settings.profile.name.clone();
                    if ui.add(egui::TextEdit::singleline(&mut n).char_limit(20).desired_width(200.0)).changed() {
                        self.settings.profile.name = n;
                    }
                });
            }
            ui.label(RichText::new(super::i18n::s("Avatar")).color(DIM()));
            ui.horizontal_wrapped(|ui| {
                for i in 0..AVATARS.len() as u8 {
                    let (r, resp) = ui.allocate_exact_size(vec2(44.0, 44.0), egui::Sense::click());
                    let on = self.profile.draft_avatar == i;
                    draw_avatar(ui.painter(), r.center(), if resp.hovered() { 20.0 } else { 18.0 }, i);
                    if on {
                        ui.painter().circle_stroke(r.center(), 21.5, Stroke::new(2.5, acc));
                    }
                    if resp.clicked() {
                        self.profile.draft_avatar = i;
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new(super::i18n::s("Banner")).color(DIM()));
            ui.horizontal_wrapped(|ui| {
                for i in 0..BANNERS.len() as u8 {
                    let (r, resp) = ui.allocate_exact_size(vec2(64.0, 28.0), egui::Sense::click());
                    let (a, b) = BANNERS[i as usize];
                    gradient(ui.painter(), r.shrink(if resp.hovered() { 0.0 } else { 2.0 }), a, b);
                    if self.profile.draft_banner == i {
                        ui.painter().rect_stroke(r.expand(1.5), 4.0, Stroke::new(2.5, acc));
                    }
                    if resp.clicked() {
                        self.profile.draft_banner = i;
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new(super::i18n::s("Bio (160 characters)")).color(DIM()));
            ui.add(egui::TextEdit::multiline(&mut self.profile.draft_bio).char_limit(160).desired_rows(2).desired_width(f32::INFINITY));
            ui.horizontal(|ui| {
                let busy = self.profile.busy.is_some();
                if primary(ui, if busy { "Saving…" } else { "Save" }, acc).clicked() && !busy {
                    let (bio, av, bn) = (self.profile.draft_bio.trim().to_string(), self.profile.draft_avatar, self.profile.draft_banner);
                    self.settings.profile.bio = bio.clone();
                    self.settings.profile.avatar = av;
                    self.settings.profile.banner = bn;
                    self.save_settings();
                    if let Some(s) = &session {
                        let (uid, tok) = (s.user_id.clone(), s.access_token.clone());
                        self.profile_spawn(move || {
                            let body = serde_json::json!({ "bio": bio, "avatar": av, "banner": bn });
                            Done::Saved(match online::request("PATCH", &format!("/rest/v1/profiles?id=eq.{uid}"), Some(&tok), Some(&body)) {
                                Ok((200 | 204, _)) => Ok(()),
                                Ok((code, b)) => Err(format!("HTTP {code} {}", b.chars().take(80).collect::<String>())),
                                Err(e) => Err(e),
                            })
                        });
                    } else {
                        self.toast("Profile saved on this PC.", GOOD);
                    }
                    self.profile.editing = false;
                }
                if secondary(ui, "Cancel").clicked() {
                    self.profile.editing = false;
                }
            });
        });
        ui.add_space(12.0);
        self.account_card(ui);
        ui.add_space(12.0);
        card(ui, "Coming with accounts", |ui| {
            ui.label(RichText::new(super::i18n::t("Friends, teams and chat, and leaderboards for every exercise are on the way. The server side is ready; the screens come next.")).color(DIM()));
            if secondary(ui, "Get news on Discord").clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(aimjuster::DISCORD_URL));
            }
        });
    }
}
