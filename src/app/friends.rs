// SPDX-License-Identifier: MIT
//! Friends and chat (signed in): find players by username, send / accept / decline friend
//! requests, see which friends are online, chat with a friend, block or report. In the background
//! (every 30 s) AimJuster tells the server you're here (unless you chose Invisible), reads your
//! friends and new messages, and shows a message when a friend comes online or writes to you
//! (a Windows notification too while AimJuster is in the background). The server enforces every
//! rule: only friends can message each other, blocks hide you, at most 5 messages in 10 s.

use super::online;
use super::theme::*;
use super::App;
use egui::{vec2, Color32, RichText, Sense, Stroke};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Friend {
    pub id: String,
    pub username: String,
    pub avatar: u8,
    pub avatar_url: Option<String>,
    /// "friend", "sent" or "received".
    pub state: String,
    pub online: bool,
    pub last_seen: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Message {
    pub id: i64,
    pub sender: String,
    pub recipient: Option<String>,
    pub body: String,
    pub created_at: String,
}

enum Done {
    Poll(Result<(Vec<Friend>, Vec<Message>), String>),
    Search(Result<Vec<Friend>, String>),
    Chat(String, Result<Vec<Message>, String>),
    Action(Result<String, String>),
    Profile(String, Result<super::profile::ServerProfile, String>),
}

#[derive(Default)]
pub struct FriendsUi {
    pub list: Vec<Friend>,
    online_before: HashSet<String>,
    polled: bool,
    last_poll: f64,
    busy_poll: Option<Receiver<Done>>,
    busy: Option<Receiver<Done>>,
    pub search: String,
    results: Vec<Friend>,
    pub chat_with: Option<String>,
    chat: Vec<Message>,
    chat_loaded_at: f64,
    draft: String,
    /// Newest message id already told about.
    last_msg: i64,
    pub unread: HashMap<String, usize>,
    msg: Option<(String, Color32)>,
    /// Chat pictures and profile pictures.
    pub pics: super::chat_media::PictureCache,
    /// A friend invite opened from a link (aimjuster://add/NAME): search that name.
    pub pending_add: Option<String>,
    last_link_check: f64,
    /// The profile window: whose, and what the server sent.
    view: Option<String>,
    view_profile: Option<Result<super::profile::ServerProfile, String>>,
    /// Sending a picture or video: the file being picked (for whom), then the upload.
    attach: Option<(String, Receiver<Option<std::path::PathBuf>>)>,
    uploading: Option<Receiver<Result<(String, String), String>>>,
}

/// The page that opens AimJuster on someone's invite, or offers the download.
pub const INVITE_PAGE: &str = "https://sebastiangoldschmidt13-boop.github.io/AimJuster/add/";

/// The username in an invite link (aimjuster://add/NAME), if it is a valid one.
pub fn invite_name(link: &str) -> Option<String> {
    let rest = link.trim().trim_end_matches('/').strip_prefix("aimjuster://add/")?;
    let name = rest.split(['?', '#', '/']).next()?;
    (name.len() >= 3 && name.len() <= 20 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then(|| name.to_string())
}

/// A challenge from the browser test (aimjuster://play/CODE?g=GHOST), checked before use.
pub fn challenge_link(link: &str) -> Option<String> {
    let l = link.trim();
    let ok = l.len() < 9500 && l.starts_with("aimjuster://play/") && l.chars().all(|c| c.is_ascii_alphanumeric() || "-_:/?&=".contains(c));
    (ok && !aimjuster::core::challenge::read_shared(l).0.is_empty()).then(|| l.to_string())
}

/// Where a challenge link that started AimJuster waits for the running copy.
pub fn pending_challenge(dir: &std::path::Path) -> std::path::PathBuf {
    dir.join("pending_challenge.txt")
}

/// Where a link that started AimJuster leaves its name for the running copy.
pub fn pending_file(dir: &std::path::Path) -> std::path::PathBuf {
    dir.join("pending_friend.txt")
}

fn rpc(name: &str, body: serde_json::Value, token: &str) -> Result<String, String> {
    match online::request("POST", &format!("/rest/v1/rpc/{name}"), Some(token), Some(&body)) {
        Ok((200 | 204, b)) => Ok(b),
        Ok((_, b)) => Err(online::error_text(&b)),
        Err(e) => Err(e),
    }
}

fn poll(token: &str, uid: &str, visible: bool) -> Result<(Vec<Friend>, Vec<Message>), String> {
    let _ = rpc("heartbeat", serde_json::json!({ "visible": visible }), token);
    let friends: Vec<Friend> = serde_json::from_str(&rpc("my_friends", serde_json::json!({}), token)?).map_err(|e| e.to_string())?;
    let path = format!("/rest/v1/messages?recipient=eq.{uid}&select=id,sender,recipient,body,created_at&order=id.desc&limit=30");
    let msgs = match online::request("GET", &path, Some(token), None) {
        Ok((200, b)) => serde_json::from_str(&b).unwrap_or_default(),
        _ => vec![],
    };
    Ok((friends, msgs))
}

fn ago(t: &str) -> String {
    let secs = aimjuster::core::store::seconds_since_iso(t);
    match secs {
        Some(s) if s < 120 => "just now".into(),
        Some(s) if s < 3600 => format!("{} min ago", s / 60),
        Some(s) if s < 86400 => format!("{} h ago", s / 3600),
        Some(s) => format!("{} days ago", s / 86400),
        None => String::new(),
    }
}

impl FriendsUi {
    /// The screenshot tour: sample friends, a request and an open chat (no server).
    pub fn tour_sample(&mut self, me: &str) {
        let f = |n: u8, name: &str, state: &str, online: bool| Friend { id: format!("00000000-0000-4000-8000-00000000001{n}"), username: name.into(), avatar: n, avatar_url: None, state: state.into(), online, last_seen: if online { None } else { Some("2026-12-04T10:00:00+00:00".into()) } };
        self.list = vec![f(1, "flickqueen", "friend", true), f(2, "trackgod", "friend", true), f(3, "nova_aim", "friend", false), f(4, "pixelpeek", "received", false), f(5, "ghostclick", "sent", false)];
        self.polled = true;
        let mate = self.list[0].id.clone();
        let m = |id: i64, from: &str, body: &str| Message { id, sender: from.into(), recipient: None, body: body.into(), created_at: "2026-12-04T21:00:00+00:00".into() };
        self.chat = vec![m(4, me, "same, 20 min of tracking then ranked?"), m(3, &mate, "just hit Sharpshooter 2 :)"), m(2, me, "gg! what did you train today?"), m(1, &mate, "you up for a 1v1 challenge?")];
        self.chat_with = Some(mate.clone());
        self.chat_loaded_at = f64::MAX;
        self.unread.insert(self.list[1].id.clone(), 2);
    }

    /// Ask the server again soon (a setting changed).
    pub fn last_poll_reset(&mut self) {
        self.last_poll = -100.0;
    }
}

impl App {
    fn friends_spawn<F: FnOnce() -> Done + Send + 'static>(&mut self, f: F) {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(f());
        });
        self.friends.busy = Some(rx);
    }

    /// Every frame: the background poll (every 30 s while signed in) and its notifications.
    pub fn friends_tick(&mut self, ctx: &egui::Context) {
        // An invite link opened AimJuster (or reached this running copy): go to Friends.
        if self.time - self.friends.last_link_check > 1.5 && self.tour.is_none() {
            self.friends.last_link_check = self.time;
            // A challenge link: the Training page with it on top; you press Play when ready.
            let f = pending_challenge(&self.dir);
            if let Ok(l) = std::fs::read_to_string(&f) {
                let _ = std::fs::remove_file(&f);
                if let Some(l) = challenge_link(&l) {
                    self.open_challenge_link(l);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
            }
            let f = pending_file(&self.dir);
            if let Ok(name) = std::fs::read_to_string(&f) {
                let _ = std::fs::remove_file(&f);
                if let Some(n) = invite_name(&format!("aimjuster://add/{}", name.trim())) {
                    self.friends.pending_add = Some(n);
                    self.page = super::Page::Friends;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
            }
        }
        let Some(s) = self.account.session.clone() else {
            self.friends.polled = false;
            return;
        };
        if self.tour.is_some() || !super::profile::is_uuid(&s.user_id) {
            return;
        }
        if let Some(rx) = &self.friends.busy_poll {
            if let Ok(Done::Poll(r)) = rx.try_recv() {
                self.friends.busy_poll = None;
                if let Ok((list, msgs)) = r {
                    self.friends_got(ctx, list, msgs);
                }
            }
        }
        let due = self.time - self.friends.last_poll > if self.page == super::Page::Friends { 8.0 } else { 30.0 };
        if due && self.friends.busy_poll.is_none() {
            self.friends.last_poll = self.time;
            let (tok, uid, vis) = (s.access_token.clone(), s.user_id.clone(), self.settings.social.visible);
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let _ = tx.send(Done::Poll(poll(&tok, &uid, vis)));
            });
            self.friends.busy_poll = Some(rx);
        }
        if self.friends.busy_poll.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
    }

    fn notify(&mut self, ctx: &egui::Context, title: &str, text: &str) {
        let focused = ctx.input(|i| i.focused);
        self.toast(format!("{title} · {text}"), self.acc());
        super::feedback::play(&self.settings.feedback, super::feedback::Sfx::Unlock);
        if !focused {
            super::tray::balloon(title, text);
        }
    }

    fn friends_got(&mut self, ctx: &egui::Context, list: Vec<Friend>, msgs: Vec<Message>) {
        let now_online: HashSet<String> = list.iter().filter(|f| f.online).map(|f| f.id.clone()).collect();
        let first = !self.friends.polled;
        if !first && self.settings.social.notify_online {
            let came: Vec<String> = list.iter().filter(|f| f.online && !self.friends.online_before.contains(&f.id)).map(|f| f.username.clone()).collect();
            for name in came {
                let t = format!("{} {}", name, super::i18n::t("is online"));
                self.notify(ctx, "AimJuster", &t);
            }
        }
        // New friend requests.
        if !first {
            let before: HashSet<String> = self.friends.list.iter().filter(|f| f.state == "received").map(|f| f.id.clone()).collect();
            for f in list.iter().filter(|f| f.state == "received" && !before.contains(&f.id)) {
                let t = format!("{} {}", f.username, super::i18n::t("wants to be your friend"));
                self.notify(ctx, "AimJuster", &t);
            }
        }
        // New messages.
        let newest = msgs.iter().map(|m| m.id).max().unwrap_or(0);
        if !first && self.settings.social.notify_messages {
            let last = self.friends.last_msg;
            for m in msgs.iter().filter(|m| m.id > last) {
                let viewing = self.page == super::Page::Friends && self.friends.chat_with.as_deref() == Some(m.sender.as_str());
                if !viewing {
                    *self.friends.unread.entry(m.sender.clone()).or_insert(0) += 1;
                    let name = list.iter().find(|f| f.id == m.sender).map(|f| f.username.clone()).unwrap_or_else(|| "A friend".into());
                    let body: String = m.body.chars().take(80).collect();
                    self.notify(ctx, &name, &body);
                }
            }
        }
        self.friends.last_msg = self.friends.last_msg.max(newest);
        self.friends.online_before = now_online;
        self.friends.list = list;
        self.friends.polled = true;
    }

    fn friends_action(&mut self, label: &'static str, f: impl FnOnce(&str, &str) -> Result<(), String> + Send + 'static) {
        let Some(s) = self.account.session.clone() else { return };
        let (tok, uid) = (s.access_token, s.user_id);
        self.friends_spawn(move || Done::Action(f(&tok, &uid).map(|_| label.to_string())));
    }

    pub fn page_friends(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Friends", "Add friends by username, see who's online and chat. Only friends can message you; you can block anyone.");
        let Some(s) = self.account.session.clone() else {
            card(ui, "Sign in to add friends", |ui| {
                ui.label(RichText::new(super::i18n::t("Friends, chat and seeing who's online need a free account. Your training stays on this PC either way.")).color(DIM()));
                if primary(ui, "Sign in or create an account", acc).clicked() {
                    self.open_account_screen(false);
                }
            });
            return;
        };
        let ctx = ui.ctx().clone();
        // Background results.
        if let Some(rx) = &self.friends.busy {
            if let Ok(d) = rx.try_recv() {
                self.friends.busy = None;
                match d {
                    Done::Search(Ok(r)) => self.friends.results = r,
                    Done::Search(Err(e)) | Done::Chat(_, Err(e)) => self.friends.msg = Some((e, BAD)),
                    Done::Chat(id, Ok(mut m)) => {
                        if self.friends.chat_with.as_deref() == Some(id.as_str()) {
                            m.sort_by_key(|x| x.id);
                            self.friends.chat = m;
                        }
                    }
                    Done::Action(Ok(t)) => {
                        self.friends.msg = Some((t, GOOD));
                        self.friends.last_poll = -100.0; // read the list again now
                        self.friends.chat_loaded_at = -100.0;
                    }
                    Done::Action(Err(e)) => self.friends.msg = Some((e, BAD)),
                    Done::Profile(id, r) => {
                        if self.friends.view.as_deref() == Some(id.as_str()) {
                            self.friends.view_profile = Some(r);
                        }
                    }
                    Done::Poll(_) => {}
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
            }
        }
        // The open chat refreshes every 4 s.
        if let Some(fid) = self.friends.chat_with.clone() {
            if self.time - self.friends.chat_loaded_at > 4.0 && self.friends.busy.is_none() {
                self.friends.chat_loaded_at = self.time;
                let (tok, me) = (s.access_token.clone(), s.user_id.clone());
                let f2 = fid.clone();
                if !super::profile::is_uuid(&f2) {
                    self.friends.chat_with = None;
                    return;
                }
                self.friends_spawn(move || {
                    let path = format!("/rest/v1/messages?or=(and(sender.eq.{me},recipient.eq.{f2}),and(sender.eq.{f2},recipient.eq.{me}))&select=id,sender,recipient,body,created_at&order=id.desc&limit=60");
                    Done::Chat(f2, match online::request("GET", &path, Some(&tok), None) {
                        Ok((200, b)) => serde_json::from_str(&b).map_err(|e| e.to_string()),
                        Ok((_, b)) => Err(online::error_text(&b)),
                        Err(e) => Err(e),
                    })
                });
            }
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
        // An invite link: search that player straight away.
        if let Some(name) = self.friends.pending_add.take() {
            self.friends.search = name.clone();
            let tok = s.access_token.clone();
            self.friends_spawn(move || Done::Search(rpc("find_players", serde_json::json!({ "q": name }), &tok).and_then(|b| serde_json::from_str(&b).map_err(|e| e.to_string()))));
            self.friends.msg = Some((super::i18n::s("From an invite: press Add friend to send them a request."), GOOD));
        }
        // A picture or video picked for the chat: upload it, then send its address.
        if let Some((to, rx)) = &self.friends.attach {
            match rx.try_recv() {
                Ok(Some(path)) => {
                    let (to, tok, uid) = (to.clone(), s.access_token.clone(), s.user_id.clone());
                    self.friends.attach = None;
                    let (tx, rx2) = channel();
                    std::thread::spawn(move || {
                        let r = (|| {
                            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                            let (mime, video) = super::chat_media::attachment_kind(&name).ok_or("Pictures (PNG, JPEG, GIF, WebP) or videos (MP4, WebM, MOV) only.")?;
                            let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
                            let max = if video { super::chat_media::MAX_VIDEO } else { super::chat_media::MAX_PICTURE };
                            if bytes.len() > max {
                                return Err(format!("Too big: at most {} MB.", max / 1024 / 1024));
                            }
                            let ext = name.rsplit('.').next().unwrap_or("bin").to_ascii_lowercase();
                            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
                            let rnd = format!("{:x}{:x}", stamp, std::process::id() as u128 * 2654435761 ^ stamp.rotate_left(17));
                            let url = online::upload_to("chat-media", &uid, &format!("{rnd}.{ext}"), &bytes, mime, &tok)?;
                            match online::request("POST", "/rest/v1/messages", Some(&tok), Some(&serde_json::json!({ "recipient": to, "body": url }))) {
                                Ok((200 | 201 | 204, _)) => Ok((to, url)),
                                Ok((_, b)) => Err(online::error_text(&b)),
                                Err(e) => Err(e),
                            }
                        })();
                        let _ = tx.send(r);
                    });
                    self.friends.uploading = Some(rx2);
                }
                Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => self.friends.attach = None,
                Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(150)),
            }
        }
        if let Some(rx) = &self.friends.uploading {
            match rx.try_recv() {
                Ok(Ok(_)) => {
                    self.friends.uploading = None;
                    self.friends.chat_loaded_at = -100.0;
                }
                Ok(Err(e)) => {
                    self.friends.uploading = None;
                    self.friends.msg = Some((e, BAD));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.friends.uploading = None,
                Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(200)),
            }
        }
        if let Some((m, c)) = &self.friends.msg {
            ui.label(RichText::new(m).color(*c));
        }
        let list = self.friends.list.clone();
        let mut open_profile: Option<String> = None;
        let mut duel: Option<String> = None;
        let mut open_chat: Option<String> = None;
        ui.columns(2, |cols| {
            // ---------------------------------------------------- left: add, requests, friends
            card(&mut cols[0], "Add a friend", |ui| {
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut self.friends.search).hint_text(RichText::new(super::i18n::s("Their username…")).color(FAINT())).char_limit(20).desired_width(200.0));
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (ui.button(super::i18n::s("Search")).clicked() || enter) && self.friends.search.trim().len() >= 2 {
                        let (q, tok) = (self.friends.search.trim().to_string(), s.access_token.clone());
                        self.friends_spawn(move || Done::Search(rpc("find_players", serde_json::json!({ "q": q }), &tok).and_then(|b| serde_json::from_str(&b).map_err(|e| e.to_string()))));
                    }
                });
                ui.horizontal(|ui| {
                    if secondary(ui, "Copy my invite link").on_hover_text(super::i18n::s("A link to send in Discord or anywhere: it opens AimJuster on your name, or offers the free download.")).clicked() {
                        let link = format!("{INVITE_PAGE}?u={}", s.username);
                        ui.ctx().copy_text(format!("{} {link}", super::i18n::t("Add me on AimJuster, the free aim trainer:")));
                        self.friends.msg = Some((super::i18n::s("Invite link copied. Paste it in Discord or anywhere; friends without AimJuster get the free download."), GOOD));
                    }
                    ui.label(RichText::new(format!("{} {}", super::i18n::t("Your name:"), s.username)).size(12.0).color(FAINT()));
                });
                for p in self.friends.results.clone() {
                    let known = list.iter().find(|f| f.id == p.id).map(|f| f.state.clone());
                    ui.horizontal(|ui| {
                        super::profile::draw_avatar(ui.painter(), ui.cursor().min + vec2(12.0, 12.0), 11.0, p.avatar);
                        ui.add_space(28.0);
                        ui.label(RichText::new(&p.username).strong());
                        match known.as_deref() {
                            Some("friend") => {
                                ui.label(RichText::new(super::i18n::s("friend")).color(GOOD));
                            }
                            Some("sent") => {
                                ui.label(RichText::new(super::i18n::s("request sent")).color(DIM()));
                            }
                            Some("received") => {
                                ui.label(RichText::new(super::i18n::s("wants to be your friend")).color(acc));
                            }
                            _ => {
                                if ui.button(super::i18n::s("Add friend")).clicked() {
                                    let id = p.id.clone();
                                    self.friends_action("Friend request sent.", move |tok, me| {
                                        match online::request("POST", "/rest/v1/friendships", Some(tok), Some(&serde_json::json!({ "requester": me, "addressee": id }))) {
                                            Ok((201 | 200 | 204, _)) => Ok(()),
                                            Ok((_, b)) => Err(if b.contains("duplicate") { "You already asked (or they asked you).".into() } else { online::error_text(&b) }),
                                            Err(e) => Err(e),
                                        }
                                    });
                                }
                            }
                        }
                    });
                }
            });
            cols[0].add_space(8.0);
            let received: Vec<&Friend> = list.iter().filter(|f| f.state == "received").collect();
            let sent: Vec<&Friend> = list.iter().filter(|f| f.state == "sent").collect();
            if !received.is_empty() || !sent.is_empty() {
                card(&mut cols[0], "Friend requests", |ui| {
                    for f in &received {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&f.username).strong());
                            if ui.button(RichText::new(super::i18n::s("Accept")).color(GOOD)).clicked() {
                                let id = f.id.clone();
                                self.friends_action("You're friends now.", move |tok, me| match online::request("PATCH", &format!("/rest/v1/friendships?requester=eq.{id}&addressee=eq.{me}"), Some(tok), Some(&serde_json::json!({ "accepted": true }))) {
                                    Ok((200 | 204, _)) => Ok(()),
                                    Ok((_, b)) => Err(online::error_text(&b)),
                                    Err(e) => Err(e),
                                });
                            }
                            if ui.button(super::i18n::s("Decline")).clicked() {
                                let id = f.id.clone();
                                self.friends_action("Request declined.", move |tok, me| delete_pair(tok, me, &id));
                            }
                        });
                    }
                    for f in &sent {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&f.username).color(DIM()));
                            ui.label(RichText::new(super::i18n::s("waiting for them")).size(12.0).color(FAINT()));
                            if ui.small_button(super::i18n::s("Cancel")).clicked() {
                                let id = f.id.clone();
                                self.friends_action("Request cancelled.", move |tok, me| delete_pair(tok, me, &id));
                            }
                        });
                    }
                });
                cols[0].add_space(8.0);
            }
            card(&mut cols[0], "Your friends", |ui| {
                let friends: Vec<&Friend> = list.iter().filter(|f| f.state == "friend").collect();
                if friends.is_empty() {
                    ui.label(RichText::new(super::i18n::t("No friends yet: search for a username above.")).color(DIM()));
                }
                for f in friends {
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
                    let p = ui.painter();
                    let sel = self.friends.chat_with.as_deref() == Some(f.id.as_str());
                    if sel || resp.hovered() {
                        p.rect_filled(r, 8.0, see_through(acc, if sel { 0.16 } else { 0.07 }));
                    }
                    let ac = r.left_center() + vec2(22.0, 0.0);
                    match f.avatar_url.as_deref().and_then(|u| self.friends.pics.get(ui.ctx(), u)) {
                        Some(t) => egui::Image::new(&t).rounding(16.0).paint_at(ui, egui::Rect::from_center_size(ac, vec2(32.0, 32.0))),
                        None => super::profile::draw_avatar(ui.painter(), ac, 16.0, f.avatar),
                    }
                    // Online dot like Discord: green, or a grey ring when offline, on a dark rim.
                    let p = ui.painter();
                    let dot = r.left_center() + vec2(34.0, 11.0);
                    p.circle_filled(dot, 7.0, card_fill());
                    if f.online {
                        p.circle_filled(dot, 5.0, GOOD);
                    } else {
                        p.circle_stroke(dot, 3.6, Stroke::new(2.2, see_through(TEXT(), 0.35)));
                    }
                    p.text(r.left_center() + vec2(48.0, -8.0), egui::Align2::LEFT_CENTER, &f.username, strong_font(14.5), TEXT());
                    let status = if f.online { super::i18n::s("online") } else { f.last_seen.as_deref().map(ago).filter(|s| !s.is_empty()).map(|s| format!("{} {s}", super::i18n::t("seen"))).unwrap_or_else(|| super::i18n::s("offline")) };
                    p.text(r.left_center() + vec2(48.0, 10.0), egui::Align2::LEFT_CENTER, status, egui::FontId::proportional(12.0), if f.online { GOOD } else { DIM() });
                    if let Some(n) = self.friends.unread.get(&f.id).copied().filter(|n| *n > 0) {
                        p.circle_filled(r.right_center() - vec2(16.0, 0.0), 10.0, acc);
                        p.text(r.right_center() - vec2(16.0, 0.0), egui::Align2::CENTER_CENTER, format!("{n}"), egui::FontId::proportional(11.0), Color32::BLACK);
                    }
                    if resp.clicked() {
                        open_chat = Some(f.id.clone());
                    }
                    resp.context_menu(|ui| {
                        if ui.button(super::i18n::s("View profile")).clicked() {
                            open_profile = Some(f.id.clone());
                            ui.close_menu();
                        }
                        if ui.button(super::i18n::s("Remove friend")).clicked() {
                            let id = f.id.clone();
                            self.friends_action("Friend removed.", move |tok, me| delete_pair(tok, me, &id));
                            ui.close_menu();
                        }
                        if ui.button(RichText::new(super::i18n::s("Block")).color(BAD)).clicked() {
                            let id = f.id.clone();
                            self.friends_action("Blocked: they can't message or find you.", move |tok, me| {
                                delete_pair(tok, me, &id)?;
                                match online::request("POST", "/rest/v1/blocks", Some(tok), Some(&serde_json::json!({ "blocker": me, "blocked": id }))) {
                                    Ok((200 | 201 | 204, _)) => Ok(()),
                                    Ok((_, b)) => Err(online::error_text(&b)),
                                    Err(e) => Err(e),
                                }
                            });
                            ui.close_menu();
                        }
                    });
                }
                ui.label(RichText::new(super::i18n::t("Click a friend to chat; right-click for their profile, remove or block.")).size(11.5).color(FAINT()));
            });

            // ---------------------------------------------------- right: the chat
            let with = self.friends.chat_with.clone().and_then(|id| list.iter().find(|f| f.id == id).cloned());
            let chat_title = with.as_ref().map(|f| f.username.clone()).unwrap_or_else(|| "Chat".into());
            card(&mut cols[1], &chat_title, |ui| {
                let Some(f) = with else {
                    ui.label(RichText::new(super::i18n::t("Pick a friend on the left to chat.")).color(DIM()));
                    return;
                };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if f.online { super::i18n::s("● online") } else { super::i18n::s("○ offline") }).size(12.5).color(if f.online { GOOD } else { DIM() }));
                    if ui.small_button(super::i18n::s("View profile")).clicked() {
                        open_profile = Some(f.id.clone());
                    }
                    if ui.small_button(super::i18n::s("Live duel")).on_hover_text(super::i18n::t("Opens in your browser and sends them the link here. The same targets for both, at the same moment.")).clicked() {
                        duel = Some(f.id.clone());
                    }
                });
                egui::ScrollArea::vertical().id_salt("chat").max_height(420.0).stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                    if self.friends.chat.is_empty() {
                        ui.label(RichText::new(super::i18n::t("No messages yet. Say hi!")).color(DIM()));
                    }
                    for m in self.friends.chat.clone() {
                        let mine = m.sender == s.user_id;
                        ui.with_layout(egui::Layout::top_down(if mine { egui::Align::Max } else { egui::Align::Min }), |ui| {
                            let resp = egui::Frame::none().fill(if mine { see_through(acc, 0.22) } else { card_fill() }).rounding(12.0).inner_margin(egui::Margin::symmetric(12.0, 7.0)).show(ui, |ui| {
                                ui.set_max_width(320.0);
                                self.chat_message(ui, &m.body);
                            }).response;
                            ui.label(RichText::new(ago(&m.created_at)).size(10.5).color(FAINT()));
                            if !mine {
                                resp.context_menu(|ui| {
                                    if ui.button(super::i18n::s("Report this message")).clicked() {
                                        let (mid, target, body) = (m.id, m.sender.clone(), m.body.clone());
                                        self.friends_action("Reported. Thanks: the team will look at it.", move |tok, _| match online::request("POST", "/rest/v1/reports", Some(tok), Some(&serde_json::json!({ "target_user": target, "message_id": mid, "reason": "Reported from chat", "message_body": body.chars().take(500).collect::<String>() }))) {
                                            Ok((200 | 201 | 204, _)) => Ok(()),
                                            Ok((_, b)) => Err(online::error_text(&b)),
                                            Err(e) => Err(e),
                                        });
                                        ui.close_menu();
                                    }
                                });
                            }
                        });
                        ui.add_space(4.0);
                    }
                });
                ui.horizontal(|ui| {
                    let sending = self.friends.attach.is_some() || self.friends.uploading.is_some();
                    if ui.add_enabled(!sending, egui::Button::new(if sending { "…" } else { "📎" })).on_hover_text(super::i18n::s("Send a picture (up to 8 MB) or a video (up to 25 MB)")).clicked() {
                        self.friends.attach = Some((f.id.clone(), super::filepick::open("Send a picture or video", &[("Pictures and videos", "*.png;*.jpg;*.jpeg;*.gif;*.webp;*.mp4;*.webm;*.mov")])));
                    }
                    let r = ui.add(egui::TextEdit::singleline(&mut self.friends.draft).hint_text(RichText::new(super::i18n::s("Write a message… links work too")).color(FAINT())).char_limit(500).desired_width(ui.available_width() - 80.0));
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (ui.button(super::i18n::s("Send")).clicked() || enter) && !self.friends.draft.trim().is_empty() {
                        let (body, to) = (self.friends.draft.trim().to_string(), f.id.clone());
                        self.friends.draft.clear();
                        r.request_focus();
                        self.friends_action("", move |tok, _| match online::request("POST", "/rest/v1/messages", Some(tok), Some(&serde_json::json!({ "recipient": to, "body": body }))) {
                            Ok((200 | 201 | 204, _)) => Ok(()),
                            Ok((_, b)) => Err(online::error_text(&b)),
                            Err(e) => Err(e),
                        });
                    }
                });
            });
        });
        if let Some(to) = duel {
            let body = format!("{} {}", super::i18n::t("Duel me live on AimJuster:"), self.open_live_duel(&ctx));
            self.friends_action("", move |tok, _| match online::request("POST", "/rest/v1/messages", Some(tok), Some(&serde_json::json!({ "recipient": to, "body": body }))) {
                Ok((200 | 201 | 204, _)) => Ok(()),
                Ok((_, b)) => Err(online::error_text(&b)),
                Err(e) => Err(e),
            });
        }
        if let Some(id) = open_profile {
            self.friends_open_profile(&id);
        }
        self.friend_profile_window(&ctx, &list);
        if let Some(id) = open_chat {
            self.friends.unread.remove(&id);
            self.friends.chat_with = Some(id);
            self.friends.chat.clear();
            self.friends.chat_loaded_at = -100.0;
        }
        // An empty "done" message after sending isn't worth showing.
        if matches!(&self.friends.msg, Some((m, _)) if m.is_empty()) {
            self.friends.msg = None;
        }
    }
}

impl App {
    /// Open a player's profile (read from the server; counts as a profile view).
    fn friends_open_profile(&mut self, id: &str) {
        let Some(s) = self.account.session.clone() else { return };
        if !super::profile::is_uuid(id) {
            return;
        }
        self.friends.view = Some(id.to_string());
        self.friends.view_profile = None;
        let (id, tok) = (id.to_string(), s.access_token.clone());
        self.friends_spawn(move || {
            let _ = rpc("view_profile", serde_json::json!({ "p_target": id }), &tok);
            let path = format!("/rest/v1/profiles?id=eq.{id}&select=username,bio,avatar,banner,background,training_seconds,profile_views,created_at,avatar_url,banner_url,links,fav_games,showcase");
            Done::Profile(id, match online::request("GET", &path, Some(&tok), None) {
                Ok((200, b)) => serde_json::from_str::<Vec<super::profile::ServerProfile>>(&b).map_err(|e| e.to_string()).and_then(|v| v.into_iter().next().ok_or_else(|| "This player has no profile.".to_string())),
                Ok((_, b)) => Err(online::error_text(&b)),
                Err(e) => Err(e),
            })
        });
    }

    /// A friend's profile: banner, picture, name, online dot, bio, links, games, training time.
    fn friend_profile_window(&mut self, ctx: &egui::Context, list: &[Friend]) {
        let Some(id) = self.friends.view.clone() else { return };
        let acc = self.acc();
        let friend = list.iter().find(|f| f.id == id).cloned();
        let mut open = true;
        let mut chat = false;
        egui::Window::new(super::i18n::s("Profile")).id(egui::Id::new("friend-profile")).collapsible(false).resizable(false).fixed_size(vec2(420.0, 0.0)).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).open(&mut open).show(ctx, |ui| {
            match &self.friends.view_profile {
                None => {
                    ui.label(RichText::new(super::i18n::t("Loading…")).color(DIM()));
                }
                Some(Err(e)) => {
                    ui.label(RichText::new(e).color(BAD));
                }
                Some(Ok(p)) => {
                    let p = p.clone();
                    // Banner (their picture or gradient) with the profile picture over its edge.
                    let (band, _) = ui.allocate_exact_size(vec2(ui.available_width(), 110.0), Sense::hover());
                    match p.banner_url.as_deref().and_then(|u| self.friends.pics.get(ctx, u)) {
                        Some(t) => egui::Image::new(&t).rounding(10.0).fit_to_exact_size(band.size()).paint_at(ui, band),
                        None => {
                            let (a, b) = super::profile::BANNERS[(p.banner as usize).min(super::profile::BANNERS.len() - 1)];
                            let mut m = egui::Mesh::default();
                            m.colored_vertex(band.left_top(), a);
                            m.colored_vertex(band.right_top(), b);
                            m.colored_vertex(band.right_bottom(), b);
                            m.colored_vertex(band.left_bottom(), a);
                            m.add_triangle(0, 1, 2);
                            m.add_triangle(0, 2, 3);
                            ui.painter().add(m);
                        }
                    }
                    let ac = band.left_bottom() + vec2(52.0, 0.0);
                    ui.painter().circle_filled(ac, 38.0, card_fill());
                    match p.avatar_url.as_deref().and_then(|u| self.friends.pics.get(ctx, u)) {
                        Some(t) => egui::Image::new(&t).rounding(34.0).paint_at(ui, egui::Rect::from_center_size(ac, vec2(68.0, 68.0))),
                        None => super::profile::draw_avatar(ui.painter(), ac, 34.0, p.avatar),
                    }
                    let online = friend.as_ref().map(|f| f.online).unwrap_or(false);
                    let dot = ac + vec2(25.0, 25.0);
                    ui.painter().circle_filled(dot, 10.0, card_fill());
                    if online {
                        ui.painter().circle_filled(dot, 7.0, GOOD);
                    } else {
                        ui.painter().circle_stroke(dot, 5.0, Stroke::new(3.0, see_through(TEXT(), 0.35)));
                    }
                    ui.add_space(42.0);
                    ui.label(RichText::new(&p.username).font(strong_font(22.0)));
                    let status = match &friend {
                        Some(f) if f.online => super::i18n::s("online"),
                        Some(f) => f.last_seen.as_deref().map(ago).filter(|s| !s.is_empty()).map(|s| format!("{} {s}", super::i18n::t("seen"))).unwrap_or_else(|| super::i18n::s("offline")),
                        None => String::new(),
                    };
                    ui.label(RichText::new(status).size(12.5).color(if online { GOOD } else { DIM() }));
                    if !p.bio.trim().is_empty() {
                        ui.add_space(4.0);
                        ui.label(RichText::new(&p.bio).color(TEXT()));
                    }
                    ui.add_space(6.0);
                    ui.label(RichText::new(format!("{:.1} h {} · {} {}", p.training_seconds as f64 / 3600.0, super::i18n::t("trained"), super::i18n::t("joined"), p.created_at.get(..10).unwrap_or(""))).size(12.5).color(DIM()));
                    if !p.fav_games.is_empty() {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            for g in &p.fav_games {
                                ui.label(RichText::new(format!("{} · {} h", g.game, g.hours)).size(12.5).background_color(see_through(acc, 0.12)));
                            }
                        });
                    }
                    if !p.links.is_empty() {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            for l in &p.links {
                                let label = if l.label.is_empty() { aimjuster::core::store::link_label(&l.url) } else { l.label.clone() };
                                ui.hyperlink_to(label, &l.url).on_hover_text(&l.url);
                            }
                        });
                    }
                    ui.add_space(10.0);
                    if friend.as_ref().map(|f| f.state == "friend").unwrap_or(false) && primary(ui, "Message", acc).clicked() {
                        chat = true;
                    }
                }
            }
        });
        if chat {
            self.friends.unread.remove(&id);
            self.friends.chat_with = Some(id.clone());
            self.friends.chat.clear();
            self.friends.chat_loaded_at = -100.0;
            open = false;
        }
        if !open {
            self.friends.view = None;
            self.friends.view_profile = None;
        }
    }

    /// One chat message: text, clickable links, pictures shown in place, video cards.
    fn chat_message(&mut self, ui: &mut egui::Ui, body: &str) {
        use super::chat_media::Part;
        let acc = self.acc();
        let parts = super::chat_media::split(body);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for part in &parts {
                match part {
                    Part::Text(t) => {
                        ui.label(RichText::new(t).size(14.0));
                    }
                    Part::Link(u) => {
                        ui.hyperlink_to(RichText::new(u).size(14.0).color(acc), u).on_hover_text(super::i18n::s("Opens in your browser"));
                    }
                    _ => {}
                }
            }
        });
        for part in &parts {
            match part {
                Part::Image(u) => match self.friends.pics.get(ui.ctx(), u) {
                    Some(t) => {
                        let sz = t.size_vec2();
                        let k = (300.0 / sz.x).min(240.0 / sz.y).min(1.0);
                        let r = ui.add(egui::Image::new(&t).fit_to_exact_size(sz * k).rounding(8.0).sense(Sense::click()));
                        if r.on_hover_text(super::i18n::s("Click to open it full size")).clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(u));
                        }
                    }
                    None if self.friends.pics.failed(u) => {
                        ui.hyperlink_to(super::i18n::s("Picture (couldn't load: open it)"), u);
                    }
                    None => {
                        ui.label(RichText::new(super::i18n::t("Loading picture…")).size(12.0).color(DIM()));
                    }
                },
                Part::Video(u) => {
                    let name = u.rsplit('/').next().unwrap_or(u).split('?').next().unwrap_or("");
                    let label = if u.contains("youtu") { "YouTube".to_string() } else { name.chars().take(32).collect() };
                    let r = egui::Frame::none().fill(see_through(acc, 0.12)).rounding(8.0).inner_margin(egui::Margin::symmetric(10.0, 8.0)).show(ui, |ui| {
                        ui.label(RichText::new(format!("▶  {} · {label}", super::i18n::t("Video"))).strong());
                    }).response.interact(Sense::click());
                    if r.on_hover_text(super::i18n::s("Opens the video")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(u));
                    }
                }
                _ => {}
            }
        }
    }
}

/// Let invite links (aimjuster://add/NAME) open this AimJuster: registered for the current
/// Windows user only (no admin), and only rewritten when it points somewhere else.
pub fn register_link_protocol() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let Ok(exe) = std::env::current_exe() else { return };
        let cmd = format!("\"{}\" \"%1\"", exe.display());
        let key = r"HKCU\Software\Classes\aimjuster";
        let hidden = |args: &[&str]| std::process::Command::new("reg").args(args).creation_flags(0x0800_0000).output();
        if let Ok(o) = hidden(&["query", &format!(r"{key}\shell\open\command"), "/ve"]) {
            if String::from_utf8_lossy(&o.stdout).contains(&cmd) {
                return;
            }
        }
        let _ = hidden(&["add", key, "/ve", "/d", "URL:AimJuster", "/f"]);
        let _ = hidden(&["add", key, "/v", "URL Protocol", "/d", "", "/f"]);
        let _ = hidden(&["add", &format!(r"{key}\shell\open\command"), "/ve", "/d", &cmd, "/f"]);
    }
}

fn delete_pair(tok: &str, me: &str, other: &str) -> Result<(), String> {
    if !super::profile::is_uuid(me) || !super::profile::is_uuid(other) {
        return Err("not a player".into());
    }
    let path = format!("/rest/v1/friendships?or=(and(requester.eq.{me},addressee.eq.{other}),and(requester.eq.{other},addressee.eq.{me}))");
    match online::request("DELETE", &path, Some(tok), None) {
        Ok((200 | 204, _)) => Ok(()),
        Ok((_, b)) => Err(online::error_text(&b)),
        Err(e) => Err(e),
    }
}
