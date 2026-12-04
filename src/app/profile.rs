// SPDX-License-Identifier: MIT
//! Your profile: a banner and an avatar (your own picture or GIF, or a drawn one), your name,
//! level and rank, bio, clickable links, favourite games with hours, and the stats you choose to
//! show, in your order. Guests keep it on this PC (in the settings); signed in, it is also saved
//! to the account server, which only lets you change what's yours (never the counters) and checks
//! every link and picture address. Pictures go to your own folder of the profile-media bucket.

use super::icons::{self, Icon};
use super::online;
use super::profile_media::{self as media, Kind, Media};
use super::theme::*;
use super::App;
use aimjuster::core::progression as pg;
use aimjuster::core::store::{self, FavGame, ProfileLink, SHOWCASE};
use aimjuster::core::training::Progress;
use egui::{pos2, vec2, Color32, Rect, RichText, Stroke};
use std::path::PathBuf;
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

const PICTURES: [(&str, &str); 2] = [("Pictures (PNG, JPEG, GIF, WebP)", "*.png;*.jpg;*.jpeg;*.gif;*.webp"), ("All files", "*.*")];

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
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub links: Vec<ProfileLink>,
    pub fav_games: Vec<FavGame>,
    pub showcase: Vec<String>,
    pub username_changed_at: Option<String>,
}

enum Done {
    Loaded(Result<ServerProfile, String>),
    Saved(Result<(), String>),
    Name(Result<String, String>),
    Fetched(Kind, Result<Vec<u8>, String>),
}

#[derive(Default)]
pub struct ProfileUi {
    pub server: Option<ServerProfile>,
    busy: Option<Receiver<Done>>,
    loaded_for: Option<String>,
    pub editing: bool,
    draft_bio: String,
    draft_avatar: u8,
    draft_banner: u8,
    draft_avatar_file: String,
    draft_banner_file: String,
    draft_links: Vec<ProfileLink>,
    new_link: String,
    link_msg: Option<String>,
    draft_games: Vec<FavGame>,
    draft_showcase: Vec<String>,
    new_name: String,
    name_msg: Option<(String, Color32)>,
    media_msg: Option<String>,
    avatar_media: Option<(String, Media)>,
    banner_media: Option<(String, Media)>,
    pick: Option<(Kind, Receiver<Option<PathBuf>>)>,
    /// Where a dropped picture goes (the zone under the pointer when it's dropped).
    pub avatar_zone: Option<Rect>,
    pub banner_zone: Option<Rect>,
    fetched: bool,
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

/// A colour of its own for a game name (stable), for the drawn game badge.
fn game_color(name: &str) -> Color32 {
    let h = name.bytes().fold(2166136261u32, |a, b| (a ^ b as u32).wrapping_mul(16777619));
    let hue = (h % 360) as f32;
    hue_shift(Color32::from_rgb(230, 90, 110), hue)
}

/// Our own game badge: a rounded square in the game's colour with its initials (no logos).
pub fn game_badge(p: &egui::Painter, r: Rect, name: &str) {
    let col = game_color(name);
    p.rect_filled(r, r.height() * 0.24, col);
    let initials: String = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).take(2).filter_map(|w| w.chars().next()).collect::<String>().to_uppercase();
    p.text(r.center(), egui::Align2::CENTER_CENTER, initials, strong_font(r.height() * 0.42), Color32::WHITE);
}

/// A chip for a link: the site's name, opens the link.
fn link_chip(ui: &mut egui::Ui, l: &ProfileLink, acc: Color32) {
    let label = if l.label.is_empty() { store::link_label(&l.url) } else { l.label.clone() };
    let resp = ui.add(egui::Button::new(RichText::new(format!("↗  {label}")).size(13.0).color(TEXT())).fill(see_through(acc, 0.14)).stroke(Stroke::new(1.0, see_through(acc, 0.45))).rounding(14.0));
    if resp.clone().on_hover_text(&l.url).clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(&l.url));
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

    #[test]
    fn game_colours_are_stable_and_differ() {
        assert_eq!(super::game_color("VALORANT"), super::game_color("VALORANT"));
        assert_ne!(super::game_color("VALORANT"), super::game_color("Minecraft"));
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
        if let Some((kind, rx)) = &self.profile.pick {
            let kind = *kind;
            match rx.try_recv() {
                Ok(Some(path)) => {
                    self.profile.pick = None;
                    self.profile_take_picture(ctx, kind, &path);
                }
                Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => self.profile.pick = None,
                Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(150)),
            }
        }
        if let Some(rx) = &self.profile.busy {
            match rx.try_recv() {
                Ok(done) => {
                    self.profile.busy = None;
                    match done {
                        Done::Loaded(Ok(p)) => self.profile.server = Some(p),
                        Done::Loaded(Err(e)) => self.toast(format!("{} {e}", super::i18n::t("Couldn't load your profile:")), WARN),
                        Done::Saved(Ok(())) => {
                            self.toast("Profile saved.", GOOD);
                            self.profile.loaded_for = None; // read it back
                        }
                        Done::Saved(Err(e)) => self.toast(format!("{} {e}", super::i18n::t("Couldn't save:")), BAD),
                        Done::Name(Ok(n)) => {
                            self.profile.name_msg = Some((format!("{} {n}", super::i18n::t("Your name is now")), GOOD));
                            if let Some(s) = &mut self.account.session {
                                s.username = n;
                            }
                            self.profile.loaded_for = None;
                        }
                        Done::Name(Err(e)) => self.profile.name_msg = Some((e, BAD)),
                        Done::Fetched(kind, Ok(bytes)) => {
                            if let Ok((data, ext, _)) = media::prepare(&bytes, kind) {
                                if let Ok(name) = media::keep(&self.dir, kind, &data, ext) {
                                    match kind {
                                        Kind::Avatar => self.settings.profile.avatar_file = name,
                                        Kind::Banner => self.settings.profile.banner_file = name,
                                    }
                                    self.save_settings();
                                }
                            }
                        }
                        Done::Fetched(_, Err(_)) => {}
                    }
                }
                Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(120)),
            }
        }
    }

    /// A picture chosen or dropped for the avatar or banner: checked, made the right size, kept.
    pub fn profile_take_picture(&mut self, ctx: &egui::Context, kind: Kind, path: &std::path::Path) {
        let bytes = match std::fs::metadata(path) {
            Ok(m) if m.len() > 25 * 1024 * 1024 => {
                self.profile.media_msg = Some(super::i18n::s("That file is too big (over 25 MB)."));
                return;
            }
            _ => match std::fs::read(path) {
                Ok(b) => b,
                Err(e) => {
                    self.profile.media_msg = Some(e.to_string());
                    return;
                }
            },
        };
        match media::prepare(&bytes, kind).and_then(|(data, ext, _)| media::keep(&self.dir, kind, &data, ext)) {
            Ok(name) => {
                self.profile.media_msg = None;
                match kind {
                    Kind::Avatar => self.profile.draft_avatar_file = name,
                    Kind::Banner => self.profile.draft_banner_file = name,
                }
                super::feedback::play(&self.settings.feedback, super::feedback::Sfx::Unlock);
                ctx.request_repaint();
            }
            Err(e) => self.profile.media_msg = Some(e),
        }
    }

    /// A picture dropped on the window while editing the profile: banner if dropped on the
    /// banner part, otherwise the avatar.
    pub fn profile_drop(&mut self, ctx: &egui::Context, path: &std::path::Path) {
        let at = ctx.input(|i| i.pointer.hover_pos().or(i.pointer.latest_pos()));
        let kind = match (at, self.profile.banner_zone) {
            (Some(p), Some(z)) if z.contains(p) => Kind::Banner,
            _ => Kind::Avatar,
        };
        self.profile_take_picture(ctx, kind, path);
    }

    /// The picture for `file` (loaded once and kept while it stays the same).
    fn profile_media(&mut self, ctx: &egui::Context, kind: Kind, file: &str) -> Option<&Media> {
        if file.is_empty() {
            return None;
        }
        let slot_has = match kind {
            Kind::Avatar => self.profile.avatar_media.as_ref().map(|m| m.0 == file),
            Kind::Banner => self.profile.banner_media.as_ref().map(|m| m.0 == file),
        };
        if slot_has != Some(true) {
            let loaded = std::fs::read(media::file_path(&self.dir, file)).ok().and_then(|b| media::load(ctx, &b, kind, &format!("profile-{file}")).ok());
            let entry = loaded.map(|m| (file.to_string(), m));
            match kind {
                Kind::Avatar => self.profile.avatar_media = entry,
                Kind::Banner => self.profile.banner_media = entry,
            }
        }
        match kind {
            Kind::Avatar => self.profile.avatar_media.as_ref().map(|m| &m.1),
            Kind::Banner => self.profile.banner_media.as_ref().map(|m| &m.1),
        }
    }

    pub fn page_profile(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        let ctx = ui.ctx().clone();
        self.profile_poll(&ctx);
        let now = ui.input(|i| i.time);
        let session = self.account.session.clone().filter(|s| is_uuid(&s.user_id));
        // Signed in: read the profile from the server once.
        if let Some(s) = &session {
            if self.profile.loaded_for.as_deref() != Some(&s.user_id) && self.profile.busy.is_none() && self.tour.is_none() {
                self.profile.loaded_for = Some(s.user_id.clone());
                let (uid, tok) = (s.user_id.clone(), s.access_token.clone());
                self.profile_spawn(move || {
                    let path = format!("/rest/v1/profiles?id=eq.{uid}&select=username,bio,avatar,banner,background,training_seconds,profile_views,created_at,avatar_url,banner_url,links,fav_games,showcase,username_changed_at");
                    Done::Loaded(match online::request("GET", &path, Some(&tok), None) {
                        Ok((200, body)) => serde_json::from_str::<Vec<ServerProfile>>(&body).ok().and_then(|v| v.into_iter().next()).ok_or_else(|| "no profile found".to_string()),
                        Ok((code, _)) => Err(format!("HTTP {code}")),
                        Err(e) => Err(e),
                    })
                });
            }
        }
        // New PC, signed in: the server has pictures this PC doesn't; bring them over once.
        if let (Some(sp), false, None) = (&self.profile.server, self.profile.fetched, &self.profile.busy) {
            self.profile.fetched = true;
            let missing = [(Kind::Avatar, sp.avatar_url.clone(), self.settings.profile.avatar_file.is_empty()), (Kind::Banner, sp.banner_url.clone(), self.settings.profile.banner_file.is_empty())];
            if let Some((kind, Some(url), true)) = missing.into_iter().find(|m| m.1.is_some() && m.2) {
                self.profile_spawn(move || Done::Fetched(kind, online::download_media(&url)));
            }
        }
        // What shows: the server's copy when signed in, this PC's otherwise; drafts while editing.
        let local = self.settings.profile.clone();
        let (name, bio, avatar, banner, links, games, showcase) = match (&session, &self.profile.server) {
            (Some(_), Some(p)) => (p.username.clone(), p.bio.clone(), p.avatar, p.banner, if p.links.is_empty() { local.links.clone() } else { p.links.clone() }, if p.fav_games.is_empty() { local.fav_games.clone() } else { p.fav_games.clone() }, if p.showcase.is_empty() { local.showcase.clone() } else { p.showcase.clone() }),
            (Some(s), None) => (s.username.clone(), local.bio.clone(), local.avatar, local.banner, local.links.clone(), local.fav_games.clone(), local.showcase.clone()),
            _ => (if local.name.is_empty() { super::i18n::s("Guest") } else { local.name.clone() }, local.bio.clone(), local.avatar, local.banner, local.links.clone(), local.fav_games.clone(), local.showcase.clone()),
        };
        let editing = self.profile.editing;
        let (avatar, banner) = if editing { (self.profile.draft_avatar, self.profile.draft_banner) } else { (avatar, banner) };
        let (avatar_file, banner_file) = if editing { (self.profile.draft_avatar_file.clone(), self.profile.draft_banner_file.clone()) } else { (local.avatar_file.clone(), local.banner_file.clone()) };
        let links = if editing { self.profile.draft_links.clone() } else { links };
        let games = if editing { self.profile.draft_games.clone() } else { games };
        let showcase = if editing { self.profile.draft_showcase.clone() } else if showcase.is_empty() { store::default_showcase() } else { showcase };
        if self.training.progress.is_none() {
            self.training.progress = Some(Progress::load(&self.dir));
        }
        let prog = self.training.progress.clone().unwrap_or_default();
        let g = &prog.growth;

        // ------------------------------------------------------------ header
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(w, 214.0), egui::Sense::hover());
        let band = Rect::from_min_size(rect.min, vec2(w, 138.0));
        let p = ui.painter_at(rect);
        let has_banner = self.profile_media(&ctx, Kind::Banner, &banner_file).is_some();
        if has_banner {
            if let Some(m) = self.profile.banner_media.as_ref().map(|m| &m.1) {
                media::paint_cover(&p.with_clip_rect(band), band, m, now);
                if m.animated() {
                    ctx.request_repaint_after(std::time::Duration::from_millis(30));
                }
            }
        } else {
            let (b1, b2) = BANNERS[banner as usize % BANNERS.len()];
            gradient(&p, band, b1, b2);
            let bp = p.with_clip_rect(band);
            for i in 0..6 {
                let x = band.left() + band.width() * (0.55 + i as f32 * 0.08);
                bp.circle_stroke(pos2(x, band.center().y), 40.0 + i as f32 * 14.0, Stroke::new(1.0, Color32::from_white_alpha(18)));
            }
        }
        // A soft fade at the bottom of the banner so the name reads on any picture.
        let mut fade = egui::Mesh::default();
        let fr = Rect::from_min_max(pos2(band.left(), band.bottom() - 40.0), band.right_bottom());
        fade.colored_vertex(fr.left_top(), Color32::TRANSPARENT);
        fade.colored_vertex(fr.right_top(), Color32::TRANSPARENT);
        fade.colored_vertex(fr.right_bottom(), see_through(BG(), 0.55));
        fade.colored_vertex(fr.left_bottom(), see_through(BG(), 0.55));
        fade.add_triangle(0, 1, 2);
        fade.add_triangle(0, 2, 3);
        p.add(fade);
        let ac = pos2(rect.left() + 76.0, band.bottom());
        p.circle_filled(ac, 54.0, BG());
        let has_avatar = self.profile_media(&ctx, Kind::Avatar, &avatar_file).is_some();
        if has_avatar {
            if let Some(m) = self.profile.avatar_media.as_ref().map(|m| &m.1) {
                media::paint_circle(&p, ac, 48.0, m, now);
                if m.animated() {
                    ctx.request_repaint_after(std::time::Duration::from_millis(30));
                }
            }
            p.circle_stroke(ac, 48.0, Stroke::new(2.5, see_through(acc, 0.8)));
        } else {
            draw_avatar(&p, ac, 48.0, avatar);
        }
        let tx = ac.x + 70.0;
        p.text(pos2(tx, band.bottom() + 10.0), egui::Align2::LEFT_TOP, &name, strong_font(26.0), TEXT());
        let name_w = p.layout_no_wrap(name.clone(), strong_font(26.0), TEXT()).size().x;
        // Level and rank chips next to the name.
        let mut cx = tx + name_w + 14.0;
        let (lvl, _, _) = g.level();
        for (text, col) in [(format!("LEVEL {lvl}"), acc), (if g.ranked.placed() { pg::rank_name(g.ranked.step).to_uppercase() } else { "UNRANKED".into() }, if g.ranked.placed() { super::growth_ui::tier_color(pg::tier_of(g.ranked.step)) } else { FAINT() })] {
            let gl = p.layout_no_wrap(text, egui::FontId::proportional(11.5), col);
            let r = Rect::from_min_size(pos2(cx, band.bottom() + 17.0), gl.size() + vec2(16.0, 6.0));
            p.rect_filled(r, 10.0, see_through(col, 0.16));
            p.galley(r.min + vec2(8.0, 3.0), gl, col);
            cx = r.right() + 6.0;
        }
        let sub = match (&session, &self.profile.server) {
            (Some(_), Some(sp)) => format!("{} {} · {} {}", super::i18n::t("Joined"), sp.created_at.get(..10).unwrap_or(""), sp.profile_views, super::i18n::t("profile views")),
            (Some(_), None) => super::i18n::s("Loading your profile…"),
            _ => super::i18n::s("Local profile (guest): sign in to have it online"),
        };
        p.text(pos2(tx, band.bottom() + 46.0), egui::Align2::LEFT_TOP, sub, egui::FontId::proportional(13.0), DIM());
        if !bio.is_empty() && !editing {
            ui.label(RichText::new(&bio).size(14.5));
            ui.add_space(4.0);
        }
        if !links.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for l in &links {
                    link_chip(ui, l, acc);
                }
            });
            ui.add_space(4.0);
        }
        if !games.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for gm in &games {
                    egui::Frame::none().fill(card_fill()).stroke(Stroke::new(1.0, LINE())).rounding(10.0).inner_margin(egui::Margin::symmetric(8.0, 5.0)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::hover());
                            game_badge(ui.painter(), r, &gm.game);
                            ui.label(RichText::new(&gm.game).size(13.0).strong());
                            if gm.hours > 0 {
                                ui.label(RichText::new(format!("{} h", gm.hours)).size(12.5).color(DIM()));
                            }
                        });
                    });
                }
            });
            ui.add_space(4.0);
        }
        ui.add_space(6.0);

        // ------------------------------------------------------------ showcase
        let secs: f64 = prog.history.iter().map(|r| r.seconds).sum();
        let best = prog.history.iter().map(|r| r.score).fold(0.0, f64::max);
        let day = aimjuster::core::training::day_of(&store::now_stamp());
        let ranked_games = g.ranked.matches as usize - g.ranked.placements.len().min(pg::PLACEMENTS);
        let tile = |id: &str| -> (String, String, String) {
            match id {
                "rank" => ("Ranked".into(), if g.ranked.placed() { pg::rank_name(g.ranked.step) } else { super::i18n::s("Unranked") }, format!("{} RP", g.ranked.rp)),
                "level" => ("Level".into(), format!("{}", g.level().0), format!("{} XP", g.xp)),
                "rounds" => ("Rounds".into(), prog.history.len().to_string(), super::i18n::s("played")),
                "time" => ("Time trained".into(), hours(secs), super::i18n::s("in rounds")),
                "stars" => ("Stars".into(), prog.total_stars().to_string(), super::i18n::s("best per level")),
                "streak" => ("Day streak".into(), g.streak.current(day).to_string(), format!("{} {}", super::i18n::t("best"), g.streak.best)),
                "best" => ("Best score".into(), format!("{best:.0}"), "100 = par".into()),
                "badges" => ("Badges".into(), format!("{} / {}", g.badges.len(), pg::BADGES.len()), super::i18n::s("earned")),
                "matches" => ("Ranked matches".into(), g.ranked.matches.to_string(), super::i18n::s("played")),
                "winrate" => ("Ranked wins".into(), if ranked_games > 0 { format!("{:.0}%", g.ranked.wins as f64 / ranked_games as f64 * 100.0) } else { "—".into() }, super::i18n::s("above your division")),
                _ => (String::new(), String::new(), String::new()),
            }
        };
        let shown: Vec<(String, String, String)> = showcase.iter().map(|id| tile(id)).filter(|t| !t.0.is_empty()).collect();
        for row in shown.chunks(3) {
            ui.columns(3, |cols| {
                for (c, (cap, val, hint)) in cols.iter_mut().zip(row) {
                    stat_fill(c, cap, val, hint, acc);
                }
            });
            ui.add_space(6.0);
        }
        ui.add_space(10.0);

        // ------------------------------------------------------------ edit
        card(ui, "Edit profile", |ui| {
            if !self.profile.editing {
                ui.label(RichText::new(super::i18n::t("Your own picture or GIF, a banner, your links, favourite games and the stats you want to show.")).color(DIM()));
                if secondary(ui, "My Aim DNA card").clicked() {
                    self.open_aim_dna();
                }
                if primary(ui, "Edit profile", acc).clicked() {
                    self.profile.editing = true;
                    self.profile.draft_bio = bio.clone();
                    self.profile.draft_avatar = avatar;
                    self.profile.draft_banner = banner;
                    self.profile.draft_avatar_file = local.avatar_file.clone();
                    self.profile.draft_banner_file = local.banner_file.clone();
                    self.profile.draft_links = links.clone();
                    self.profile.draft_games = games.clone();
                    self.profile.draft_showcase = showcase.clone();
                    self.profile.new_name = name.clone();
                    self.profile.name_msg = None;
                    self.profile.media_msg = None;
                }
                return;
            }
            let picking = self.profile.pick.is_some();
            // Picture.
            ui.label(RichText::new(super::i18n::t("PICTURE")).size(11.0).strong().color(FAINT()));
            let zone = ui.horizontal(|ui| {
                if secondary(ui, if picking { "Choosing…" } else { "Upload a picture or GIF" }).clicked() && !picking {
                    self.profile.pick = Some((Kind::Avatar, super::filepick::open("Choose your profile picture", &PICTURES)));
                }
                if !self.profile.draft_avatar_file.is_empty() && secondary(ui, "Use a drawn one").clicked() {
                    self.profile.draft_avatar_file.clear();
                }
                ui.label(RichText::new(super::i18n::t("or drop it here · PNG, JPEG, GIF or WebP")).size(12.0).color(FAINT()));
            }).response.rect;
            self.profile.avatar_zone = Some(zone);
            if self.profile.draft_avatar_file.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for i in 0..AVATARS.len() as u8 {
                        let (r, resp) = ui.allocate_exact_size(vec2(44.0, 44.0), egui::Sense::click());
                        draw_avatar(ui.painter(), r.center(), if resp.hovered() { 20.0 } else { 18.0 }, i);
                        if self.profile.draft_avatar == i {
                            ui.painter().circle_stroke(r.center(), 21.5, Stroke::new(2.5, acc));
                        }
                        if resp.clicked() {
                            self.profile.draft_avatar = i;
                        }
                    }
                });
            }
            ui.add_space(8.0);
            // Banner.
            ui.label(RichText::new(super::i18n::t("BANNER")).size(11.0).strong().color(FAINT()));
            let zone = ui.horizontal(|ui| {
                if secondary(ui, if picking { "Choosing…" } else { "Upload a banner or GIF" }).clicked() && !picking {
                    self.profile.pick = Some((Kind::Banner, super::filepick::open("Choose your banner", &PICTURES)));
                }
                if !self.profile.draft_banner_file.is_empty() && secondary(ui, "Use a colour").clicked() {
                    self.profile.draft_banner_file.clear();
                }
                ui.label(RichText::new(super::i18n::t("or drop it here · wide pictures fit best")).size(12.0).color(FAINT()));
            }).response.rect;
            self.profile.banner_zone = Some(zone);
            if self.profile.draft_banner_file.is_empty() {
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
            }
            if let Some(m) = &self.profile.media_msg {
                ui.label(RichText::new(m).color(BAD));
            }
            ui.add_space(8.0);
            // Name.
            ui.label(RichText::new(super::i18n::t("NAME")).size(11.0).strong().color(FAINT()));
            ui.horizontal(|ui| {
                if session.is_none() {
                    let mut n = self.settings.profile.name.clone();
                    if ui.add(egui::TextEdit::singleline(&mut n).char_limit(20).desired_width(220.0)).changed() {
                        self.settings.profile.name = n;
                    }
                } else {
                    ui.add(egui::TextEdit::singleline(&mut self.profile.new_name).char_limit(20).desired_width(220.0));
                    let changed = self.profile.new_name.trim() != name;
                    if ui.add_enabled(changed && self.profile.busy.is_none(), egui::Button::new(super::i18n::s("Change name"))).clicked() {
                        if online::valid_username(self.profile.new_name.trim()) {
                            let (n, tok) = (self.profile.new_name.trim().to_string(), session.as_ref().map(|s| s.access_token.clone()).unwrap_or_default());
                            self.profile_spawn(move || Done::Name(online::change_username(&n, &tok)));
                        } else {
                            self.profile.name_msg = Some((super::i18n::s("Names are 3 to 20 letters, numbers or _."), BAD));
                        }
                    }
                    ui.label(RichText::new(super::i18n::t("once every 30 days")).size(12.0).color(FAINT()));
                }
            });
            if let Some((m, c)) = &self.profile.name_msg {
                ui.label(RichText::new(m).color(*c));
            }
            ui.add_space(8.0);
            ui.label(RichText::new(super::i18n::t("BIO (160 CHARACTERS)")).size(11.0).strong().color(FAINT()));
            ui.add(egui::TextEdit::multiline(&mut self.profile.draft_bio).char_limit(160).desired_rows(2).desired_width(f32::INFINITY));
            ui.add_space(8.0);
            // Links.
            ui.label(RichText::new(super::i18n::t("LINKS (UP TO 6)")).size(11.0).strong().color(FAINT()));
            let mut remove = None;
            for (i, l) in self.profile.draft_links.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(store::link_label(&l.url)).strong());
                    ui.label(RichText::new(&l.url).size(12.5).color(DIM()));
                    if ui.small_button("✕").on_hover_text(super::i18n::s("Remove")).clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                self.profile.draft_links.remove(i);
            }
            if self.profile.draft_links.len() < 6 {
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut self.profile.new_link).hint_text("https://discord.gg/… · youtube.com/@you · twitch.tv/you").desired_width(360.0));
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if secondary(ui, "Add link").clicked() || enter {
                        match store::clean_link(&self.profile.new_link) {
                            Some(url) => {
                                self.profile.draft_links.push(ProfileLink { label: store::link_label(&url), url });
                                self.profile.new_link.clear();
                                self.profile.link_msg = None;
                            }
                            None => self.profile.link_msg = Some(super::i18n::s("That isn't a web address (like youtube.com/@you).")),
                        }
                    }
                });
                if let Some(m) = &self.profile.link_msg {
                    ui.label(RichText::new(m).color(BAD));
                }
            }
            ui.add_space(8.0);
            // Favourite games.
            ui.label(RichText::new(super::i18n::t("FAVOURITE GAMES (UP TO 5)")).size(11.0).strong().color(FAINT()));
            let names: Vec<String> = aimjuster::core::games::builtin().into_iter().map(|g| g.name).filter(|n| !n.to_lowercase().starts_with("any game")).collect();
            let mut remove = None;
            for (i, gm) in self.profile.draft_games.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::hover());
                    game_badge(ui.painter(), r, &gm.game);
                    egui::ComboBox::from_id_salt(("fav-game", i)).selected_text(&gm.game).width(200.0).show_ui(ui, |ui| {
                        for n in &names {
                            ui.selectable_value(&mut gm.game, n.clone(), n);
                        }
                    });
                    ui.add(egui::DragValue::new(&mut gm.hours).range(0..=100_000).suffix(" h"));
                    if ui.small_button("✕").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                self.profile.draft_games.remove(i);
            }
            if self.profile.draft_games.len() < 5 && secondary(ui, "Add a game").clicked() {
                let next = names.iter().find(|n| !self.profile.draft_games.iter().any(|g| &g.game == *n)).cloned().unwrap_or_default();
                self.profile.draft_games.push(FavGame { game: next, hours: 0 });
            }
            ui.add_space(8.0);
            // Showcase.
            ui.label(RichText::new(super::i18n::t("WHAT YOUR PROFILE SHOWS (ORDER WITH THE ARROWS)")).size(11.0).strong().color(FAINT()));
            let mut order = self.profile.draft_showcase.clone();
            let mut moved: Option<(usize, i32)> = None;
            for (id, label) in SHOWCASE {
                let pos = order.iter().position(|x| x == id);
                ui.horizontal(|ui| {
                    let mut on = pos.is_some();
                    if ui.checkbox(&mut on, super::i18n::s(label)).changed() {
                        if on {
                            order.push(id.to_string());
                        } else {
                            order.retain(|x| x != id);
                        }
                    }
                    if let Some(i) = pos {
                        if ui.add_enabled(i > 0, egui::Button::new("▲").small()).clicked() {
                            moved = Some((i, -1));
                        }
                        if ui.add_enabled(i + 1 < order.len(), egui::Button::new("▼").small()).clicked() {
                            moved = Some((i, 1));
                        }
                        ui.label(RichText::new(format!("#{}", i + 1)).size(12.0).color(FAINT()));
                    }
                });
            }
            if let Some((i, d)) = moved {
                let j = (i as i32 + d) as usize;
                order.swap(i, j);
            }
            self.profile.draft_showcase = order;
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let busy = self.profile.busy.is_some();
                if primary(ui, if busy { "Saving…" } else { "Save" }, acc).clicked() && !busy {
                    self.profile_save(session.clone());
                }
                if secondary(ui, "Cancel").clicked() {
                    self.profile.editing = false;
                }
            });
        });
        ui.add_space(12.0);
        self.account_card(ui);
    }

    fn profile_save(&mut self, session: Option<online::Session>) {
        let d = &self.profile;
        let pr = &mut self.settings.profile;
        pr.bio = d.draft_bio.trim().to_string();
        pr.avatar = d.draft_avatar;
        pr.banner = d.draft_banner;
        pr.avatar_file = d.draft_avatar_file.clone();
        pr.banner_file = d.draft_banner_file.clone();
        pr.links = d.draft_links.clone();
        pr.fav_games = d.draft_games.clone();
        pr.showcase = d.draft_showcase.clone();
        let local = pr.clone();
        self.save_settings();
        self.profile.editing = false;
        let Some(s) = session else {
            self.toast("Profile saved on this PC.", GOOD);
            return;
        };
        let server = self.profile.server.clone().unwrap_or_default();
        let dir = self.dir.clone();
        let (uid, tok) = (s.user_id.clone(), s.access_token.clone());
        self.profile_spawn(move || {
            // Upload a picture only if the server doesn't already have this one.
            let url_for = |file: &str, have: &Option<String>| -> Result<Option<String>, String> {
                if file.is_empty() {
                    return Ok(None);
                }
                if have.as_deref().map(|u| u.ends_with(&format!("/{file}"))).unwrap_or(false) {
                    return Ok(have.clone());
                }
                let bytes = std::fs::read(media::file_path(&dir, file)).map_err(|e| e.to_string())?;
                online::upload_media(&uid, file, &bytes, media::mime_of(file), &tok).map(Some)
            };
            let avatar_url = match url_for(&local.avatar_file, &server.avatar_url) {
                Ok(u) => u,
                Err(e) => return Done::Saved(Err(e)),
            };
            let banner_url = match url_for(&local.banner_file, &server.banner_url) {
                Ok(u) => u,
                Err(e) => return Done::Saved(Err(e)),
            };
            let body = serde_json::json!({
                "bio": local.bio, "avatar": local.avatar, "banner": local.banner,
                "avatar_url": avatar_url, "banner_url": banner_url,
                "links": local.links, "fav_games": local.fav_games, "showcase": local.showcase,
            });
            Done::Saved(match online::request("PATCH", &format!("/rest/v1/profiles?id=eq.{uid}"), Some(&tok), Some(&body)) {
                Ok((200 | 204, _)) => Ok(()),
                Ok((code, b)) => Err(format!("HTTP {code} {}", b.chars().take(120).collect::<String>())),
                Err(e) => Err(e),
            })
        });
    }
}
