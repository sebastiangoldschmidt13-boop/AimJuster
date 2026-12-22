// SPDX-License-Identifier: MIT
//! The welcome screen (first start, or "Sign in" from Settings): sign in with email and password,
//! create an account (username, email, password), or continue as a guest. Guests train fully
//! offline; an account adds friends, chat, the friends league and an online profile. Also the Account card
//! in Settings and staying signed in across starts.

use super::online::{self, Session};
use super::theme::*;
use super::App;
use aimjuster::core::store::AccountMode;
use egui::{RichText, Vec2};
use std::sync::mpsc::Receiver;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    SignIn,
    Create,
}

enum Done {
    SignedIn(Result<Session, String>),
    Created(Result<(), String>),
    Reset(Result<(), String>),
    Refreshed(Result<Session, String>),
    Deleted(Result<(), String>),
}

#[derive(Default)]
pub struct AccountUi {
    pub session: Option<Session>,
    /// The welcome screen is open (first start, or from Settings).
    pub open: bool,
    tab: Tab,
    username: String,
    email: String,
    password: String,
    password2: String,
    busy: Option<Receiver<Done>>,
    msg: Option<(String, egui::Color32)>,
    /// Tried to restore the saved sign-in this run.
    restored: bool,
    /// The server says this account is an admin (asked once per sign-in). Only then does the
    /// sidebar show "Admin", which opens AimJuster Admin if it's on this PC; the admin program
    /// itself is never part of AimJuster.
    pub admin: bool,
    admin_rx: Option<Receiver<bool>>,
    admin_asked: bool,
    /// "Delete my account" is open: what the player typed to confirm.
    pub delete_confirm: Option<String>,
    deleting: bool,
}

impl App {
    /// Background work for the welcome screen and staying signed in.
    fn spawn_account<F: FnOnce() -> Done + Send + 'static>(&mut self, f: F) {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(f());
        });
        self.account.busy = Some(rx);
    }

    /// Restore the saved sign-in once per run, and refresh the access token before it runs out.
    pub fn account_tick(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.account.admin_rx {
            if let Ok(yes) = rx.try_recv() {
                self.account.admin = yes;
                self.account.admin_rx = None;
            }
        }
        if let (Some(s), false) = (&self.account.session, self.account.admin_asked) {
            self.account.admin_asked = true;
            let token = s.access_token.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(online::is_admin(&token));
            });
            self.account.admin_rx = Some(rx);
        }
        if let Some(rx) = &self.account.busy {
            match rx.try_recv() {
                Ok(done) => {
                    self.account.busy = None;
                    self.account_done(done);
                }
                Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
            }
        }
        if self.settings.account_mode != AccountMode::Online || self.account.busy.is_some() || self.tour.is_some() {
            return;
        }
        let now = self.time;
        let due = match &self.account.session {
            Some(s) => now >= s.expires_at,
            None => !self.account.restored,
        };
        if due {
            self.account.restored = true;
            let token = match &self.account.session {
                Some(s) => Some(s.refresh_token.clone()),
                None => online::load(&self.dir).map(|t| t.2),
            };
            match token {
                Some(t) => self.spawn_account(move || Done::Refreshed(online::refresh(&t, now))),
                None => {
                    // Signed in before, but the saved sign-in is gone: ask again.
                    self.settings.account_mode = AccountMode::Unset;
                    self.save_settings();
                }
            }
        }
    }

    fn account_done(&mut self, done: Done) {
        match done {
            Done::SignedIn(Ok(s)) | Done::Refreshed(Ok(s)) => {
                if let Err(e) = online::save(&self.dir, &s) {
                    self.toast(format!("Signed in, but couldn't keep the sign-in: {e}"), WARN);
                }
                let first = self.account.session.is_none() && self.account.open;
                if first {
                    self.toast(format!("Signed in as {}", s.username), GOOD);
                }
                self.account.session = Some(s);
                self.account.open = false;
                self.account.msg = None;
                self.settings.account_mode = AccountMode::Online;
                self.save_settings();
            }
            Done::SignedIn(Err(e)) => self.account.msg = Some((e, BAD)),
            Done::Refreshed(Err(e)) => {
                // Can't reach the server (offline): keep the saved sign-in and try again later.
                // The server said no (signed out elsewhere, expired): ask to sign in again.
                if e.starts_with("Couldn't reach") {
                    self.account.restored = false;
                    if let Some(s) = &mut self.account.session {
                        s.expires_at = self.time + 60.0;
                    }
                } else {
                    online::forget(&self.dir);
                    self.account.session = None;
                    self.account.admin = false;
                    self.account.admin_asked = false;
                    self.settings.account_mode = AccountMode::Unset;
                    self.save_settings();
                    self.toast(crate::app::i18n::s("Please sign in again."), WARN);
                }
            }
            Done::Deleted(r) => {
                self.account.deleting = false;
                match r {
                    Ok(()) => {
                        self.account.delete_confirm = None;
                        self.sign_out();
                        self.toast(crate::app::i18n::s("Your account is deleted. Training stays on this PC."), DIM());
                    }
                    Err(e) => self.toast(format!("{} {e}", crate::app::i18n::t("Your account wasn't deleted:")), BAD),
                }
            }
            Done::Created(Ok(())) => {
                self.account.tab = Tab::SignIn;
                self.account.msg = Some((format!("Account made. We sent a confirmation link to {}: open it, then sign in here.", self.account.email.trim()), GOOD));
            }
            Done::Created(Err(e)) => self.account.msg = Some((e, BAD)),
            Done::Reset(Ok(())) => self.account.msg = Some(("If that email has an account, a reset link is on its way.".into(), GOOD)),
            Done::Reset(Err(e)) => self.account.msg = Some((e, BAD)),
        }
    }

    /// Open the welcome screen on a tab (Settings, and the screenshot tour).
    pub fn open_account_screen(&mut self, create: bool) {
        self.account.open = true;
        self.account.tab = if create { Tab::Create } else { Tab::SignIn };
        self.account.msg = None;
    }

    pub fn sign_out(&mut self) {
        self.account.delete_confirm = None;
        self.account.admin = false;
        self.account.admin_asked = false;
        if let Some(s) = self.account.session.take() {
            std::thread::spawn(move || online::sign_out(&s.access_token));
        }
        online::forget(&self.dir);
        self.settings.account_mode = AccountMode::Guest;
        self.save_settings();
        self.toast(crate::app::i18n::s("Signed out. Training stays on this PC."), DIM());
    }

    /// The welcome screen, full window. Returns true while it shows.
    pub fn account_screen(&mut self, ctx: &egui::Context) -> bool {
        let first_start = self.settings.account_mode == AccountMode::Unset;
        if !(first_start || self.account.open) || (self.tour.is_some() && !self.account.open) || self.save_check || self.setup.is_some() {
            return false;
        }
        let acc = self.acc();
        let busy = self.account.busy.is_some();
        let now = ctx.input(|i| i.time);
        let still = self.settings.calm() || self.tour.is_some();
        // When the screen first showed, for the entrance (kept for this run).
        let since: f64 = ctx.data(|d| d.get_temp(egui::Id::new("welcome-since"))).unwrap_or_else(|| {
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("welcome-since"), now));
            now
        });
        super::onboard::ambient(ctx, acc, now, still);
        if !still && now - since < 1.2 {
            ctx.request_repaint();
        }
        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            ui.add_space((ui.available_height() * 0.08).max(20.0));
            ui.vertical_centered(|ui| {
                let e0 = super::onboard::entrance(now, since, 0.0, still);
                if let Some(tex) = &self.icon {
                    // The icon pops in (a touch bigger, then settles).
                    let s = 64.0 * (0.7 + 0.3 * e0) * (1.0 + 0.06 * (1.0 - e0) * (e0 * 9.0).sin());
                    ui.add(egui::Image::new(tex).fit_to_exact_size(Vec2::splat(s.max(1.0))).tint(egui::Color32::from_white_alpha((255.0 * e0) as u8)));
                }
                super::onboard::rise(ui, super::onboard::entrance(now, since, 0.1, still), |ui| {
                    ui.label(RichText::new(crate::app::i18n::s("Welcome to AimJuster")).font(strong_font(28.0)));
                    ui.label(RichText::new(crate::app::i18n::s("Sign in to add friends, chat and join the friends league. Or train as a guest: everything else works the same.")).color(DIM()));
                });
                ui.add_space(16.0);
            });
            let e_card = super::onboard::entrance(now, since, 0.22, still);
            ui.set_opacity(e_card.max(0.02));
            ui.add_space((1.0 - e_card) * 16.0);
            let w = 440.0;
            ui.horizontal(|ui| {
                ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
                egui::Frame::none().fill(card_fill()).rounding(14.0).stroke(egui::Stroke::new(1.0, LINE())).inner_margin(egui::Margin::same(24.0)).show(ui, |ui| {
                    ui.set_width(w - 48.0);
                    // (Top to bottom: the row around this card only centres it.)
                    ui.vertical(|ui| {
                    let mut tab_rects = [egui::Rect::NOTHING; 2];
                    ui.horizontal(|ui| {
                        for (i, (t, name)) in [(Tab::SignIn, "Sign in"), (Tab::Create, "Create account")].into_iter().enumerate() {
                            let r = ui.selectable_label(self.account.tab == t, RichText::new(crate::app::i18n::s(name)).size(15.0));
                            tab_rects[i] = r.rect;
                            if r.clicked() && self.account.tab != t {
                                self.account.tab = t;
                                self.account.msg = None;
                                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("welcome-tab-at"), now));
                            }
                        }
                    });
                    // An accent underline glides to the chosen tab.
                    let at: f64 = ui.ctx().data(|d| d.get_temp(egui::Id::new("welcome-tab-at"))).unwrap_or(0.0);
                    let tk = if still { 1.0 } else { ((now - at) / 0.25) as f32 };
                    let (from, to) = if self.account.tab == Tab::SignIn { (tab_rects[1], tab_rects[0]) } else { (tab_rects[0], tab_rects[1]) };
                    super::onboard::underline(ui.painter(), from, to, tk.clamp(0.0, 1.0), acc);
                    if tk < 1.0 {
                        ui.ctx().request_repaint();
                    }
                    ui.add_space(12.0);
                    let field = |ui: &mut egui::Ui, label: &str, v: &mut String, pw: bool, hint: &str| {
                        ui.label(RichText::new(crate::app::i18n::s(label)).size(12.5).color(DIM()));
                        ui.add(egui::TextEdit::singleline(v).password(pw).hint_text(RichText::new(if hint.is_empty() { String::new() } else { crate::app::i18n::s(hint) }).color(FAINT())).desired_width(f32::INFINITY).margin(egui::vec2(10.0, 8.0)));
                        ui.add_space(8.0);
                    };
                    let tab = self.account.tab;
                    if tab == Tab::Create {
                        field(ui, "Username (shown to everyone)", &mut self.account.username, false, "3-20 letters, numbers or _");
                        let u = self.account.username.trim().to_string();
                        if !u.is_empty() && !online::valid_username(&u) {
                            ui.label(RichText::new(crate::app::i18n::s("Use 3-20 letters, numbers or _")).size(12.0).color(WARN));
                        }
                    }
                    field(ui, "Email", &mut self.account.email, false, "you@example.com");
                    field(ui, "Password", &mut self.account.password, true, if tab == Tab::Create { "At least 8 characters" } else { "" });
                    let mut problem: Option<String> = None;
                    if tab == Tab::Create {
                        field(ui, "Repeat password", &mut self.account.password2, true, "");
                        let u = self.account.username.trim().to_string();
                        problem = if !online::valid_username(&u) {
                            Some("Pick a username".into())
                        } else if !online::valid_email(&self.account.email) {
                            Some("Enter your email".into())
                        } else if let Some(p) = online::password_problem(&self.account.password, &u) {
                            Some(p.into())
                        } else if self.account.password != self.account.password2 {
                            Some("The passwords don't match".into())
                        } else {
                            None
                        };
                        if let Some(p) = &problem {
                            if !self.account.password.is_empty() || !self.account.email.is_empty() {
                                ui.label(RichText::new(crate::app::i18n::s(p)).size(12.0).color(FAINT()));
                            }
                        }
                    } else if !online::valid_email(&self.account.email) || self.account.password.is_empty() {
                        problem = Some(String::new());
                    }
                    ui.add_space(6.0);
                    let label = match (tab, busy) {
                        (_, true) => "Please wait…",
                        (Tab::SignIn, _) => "Sign in",
                        (Tab::Create, _) => "Create account",
                    };
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let btn = ui.add_enabled(problem.is_none() && !busy, egui::Button::new(RichText::new(crate::app::i18n::s(label)).font(strong_font(15.0)).color(on_color(acc))).fill(acc).min_size(egui::vec2(ui.available_width(), 40.0)).rounding(10.0));
                    if busy {
                        super::onboard::spinner(ui.painter(), btn.rect.left_center() + egui::vec2(22.0, 0.0), 8.0, now, on_color(acc));
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
                    }
                    let go = btn.clicked() || (enter && problem.is_none() && !busy);
                    if go {
                        let (email, pw, user, now) = (self.account.email.clone(), std::mem::take(&mut self.account.password), self.account.username.trim().to_string(), self.time);
                        self.account.password2.clear();
                        self.account.msg = None;
                        match tab {
                            Tab::SignIn => self.spawn_account(move || Done::SignedIn(online::sign_in(&email, &pw, now))),
                            Tab::Create => self.spawn_account(move || Done::Created(online::sign_up(&user, &email, &pw))),
                        }
                    }
                    if tab == Tab::SignIn && ui.add_enabled(!busy, egui::Link::new(RichText::new(crate::app::i18n::s("Forgot your password?")).size(12.5))).clicked() {
                        if online::valid_email(&self.account.email) {
                            let email = self.account.email.clone();
                            self.spawn_account(move || Done::Reset(online::reset_password(&email)));
                        } else {
                            self.account.msg = Some(("Enter your email above first.".into(), WARN));
                        }
                    }
                    if let Some((m, c)) = &self.account.msg {
                        ui.add_space(8.0);
                        ui.label(RichText::new(crate::app::i18n::s(m)).size(13.0).color(*c));
                    }
                    });
                });
            });
            ui.add_space(16.0);
            ui.vertical_centered(|ui| {
                let guest_label = if first_start { "Continue as guest" } else { "Back" };
                if ui.add_enabled(!busy, egui::Button::new(RichText::new(crate::app::i18n::s(guest_label)).size(14.0)).min_size(egui::vec2(200.0, 34.0))).clicked() {
                    if first_start {
                        self.settings.account_mode = AccountMode::Guest;
                        self.save_settings();
                    }
                    self.account.open = false;
                    self.account.password.clear();
                    self.account.password2.clear();
                }
                ui.label(RichText::new(crate::app::i18n::s("Guests get every training mode, ranked and stats, all offline. Friends, chat and an online profile need an account; you can sign in any time in Settings.")).size(12.0).color(FAINT()));
                ui.add_space(6.0);
                ui.label(RichText::new(crate::app::i18n::s("Your password goes straight to the account server (Supabase) and is never stored by AimJuster.")).size(11.5).color(FAINT()));
                ui.add_space(10.0);
                if ui.link(super::video_tour::button_label()).clicked() {
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("open-video-tour"), true));
                }
            });
        });
        true
    }

    /// Deleting the account: what goes, what stays, and your username typed to confirm.
    fn delete_account_panel(&mut self, ui: &mut egui::Ui) {
        let (Some(mut typed), Some(s)) = (self.account.delete_confirm.clone(), self.account.session.clone()) else { return };
        ui.add_space(8.0);
        ui.label(RichText::new(crate::app::i18n::s("This deletes your account for good: your profile, friends, messages, pictures and league points. It can't be undone. Your training, presets and settings stay on this PC.")).size(12.5).color(WARN));
        ui.label(RichText::new(format!("{} {}", crate::app::i18n::t("To confirm, type your username:"), s.username)).size(12.5).color(DIM()));
        ui.add_enabled(!self.account.deleting, egui::TextEdit::singleline(&mut typed).desired_width(220.0));
        let ready = typed.trim() == s.username && !self.account.deleting && self.account.busy.is_none();
        self.account.delete_confirm = Some(typed);
        ui.horizontal(|ui| {
            let label = if self.account.deleting { "Deleting…" } else { "Delete for good" };
            if ui.add_enabled(ready, egui::Button::new(RichText::new(crate::app::i18n::s(label)).strong().color(BAD))).clicked() {
                self.account.deleting = true;
                let (id, token) = (s.user_id.clone(), s.access_token.clone());
                self.spawn_account(move || Done::Deleted(online::delete_account(&id, &token)));
            }
            if ui.add_enabled(!self.account.deleting, egui::Button::new(crate::app::i18n::s("Keep my account"))).clicked() {
                self.account.delete_confirm = None;
            }
        });
    }

    /// Settings: who you are signed in as, sign in / sign out.
    pub fn account_card(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        card(ui, "Account", |ui| {
            match (&self.account.session, self.settings.account_mode) {
                (Some(s), _) => {
                    ui.horizontal(|ui| {
                        super::icons::show(ui, super::icons::Icon::User, 22.0, acc);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&s.username).font(strong_font(16.0)));
                            ui.label(RichText::new(&s.email).size(12.0).color(FAINT()));
                        });
                    });
                    ui.add_space(6.0);
                    ui.label(RichText::new(crate::app::i18n::s("FRIENDS AND PRIVACY")).size(11.0).strong().color(FAINT()));
                    let mut sp = self.settings.social.clone();
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut sp.visible, true, crate::app::i18n::s("● Online"));
                        ui.selectable_value(&mut sp.visible, false, crate::app::i18n::s("○ Invisible"));
                    });
                    ui.label(RichText::new(crate::app::i18n::s(if sp.visible { "Friends see when you're online." } else { "You look offline to everyone; you still see your friends." })).size(12.0).color(DIM()));
                    ui.checkbox(&mut sp.notify_online, crate::app::i18n::s("Tell me when a friend comes online"));
                    ui.checkbox(&mut sp.notify_messages, crate::app::i18n::s("Tell me about new messages and friend requests"));
                    if sp != self.settings.social {
                        self.settings.social = sp;
                        self.save_settings();
                        self.friends.last_poll_reset();
                    }
                    ui.horizontal(|ui| {
                        if secondary(ui, "Sign out").clicked() {
                            self.sign_out();
                        }
                        if self.account.delete_confirm.is_none() && ui.link(RichText::new(crate::app::i18n::s("Delete my account")).size(12.5)).clicked() {
                            self.account.delete_confirm = Some(String::new());
                        }
                    });
                    self.delete_account_panel(ui);
                }
                (None, AccountMode::Online) => {
                    ui.label(RichText::new(crate::app::i18n::s("Signing you in…")).color(DIM()));
                }
                _ => {
                    ui.label(RichText::new(crate::app::i18n::s("You're playing as a guest: all training and ranked work offline. Sign in to add friends, chat and join the friends league.")).color(DIM()));
                    if primary(ui, "Sign in or create an account", acc).clicked() {
                        self.account.open = true;
                        self.account.msg = None;
                    }
                }
            }
        });
    }
}
