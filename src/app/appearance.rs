// SPDX-License-Identifier: MIT
//! Layout and fonts: where the sidebar sits (left, right, top) and whether it is slid shut, the
//! font (five that ship with Windows, or your own .ttf / .otf dropped on the window), and which
//! hand holds the gun in the 3D room.

use super::icons::{self, Icon};
use super::theme::{self, *};
use super::App;
use aimjuster::core::store::{Hand, HitSound, NavSide};
use egui::RichText;

/// Guns for the 3D room, drawn in code (no model files). Index 0 = no gun.
pub const GUNS: [&str; 10] = ["No gun", "Pistol", "Rifle", "SMG", "Sniper", "Shotgun", "Laser", "Revolver", "Marksman", "LMG"];

impl App {
    /// Switch the font now and keep the choice.
    pub fn set_font(&mut self, ctx: &egui::Context, id: String) {
        if theme::install_fonts(ctx, &id, &self.dir) {
            self.settings.layout.font = id;
        } else {
            self.toast(crate::app::i18n::s("That font could not be read; kept the one you had."), WARN);
            theme::install_fonts(ctx, &self.settings.layout.font, &self.dir);
        }
        self.save_settings();
    }

    /// A .ttf / .otf dropped on the window: checked, copied to the fonts folder, switched to.
    pub fn handle_dropped_fonts(&mut self, ctx: &egui::Context) {
        let files: Vec<std::path::PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        for path in files {
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let lower = name.to_lowercase();
            if lower.ends_with(".json") {
                self.offer_import(path.clone());
                continue;
            }
            // Editing the profile: a picture dropped on the window becomes the avatar or banner.
            if self.page == super::Page::Profile && self.profile.editing && [".png", ".jpg", ".jpeg", ".gif", ".webp"].iter().any(|e| lower.ends_with(e)) {
                self.profile_drop(ctx, &path);
                continue;
            }
            if lower.ends_with(".png") {
                if std::fs::metadata(&path).map(|m| m.len() > 4 * 1024 * 1024).unwrap_or(true) {
                    self.toast(crate::app::i18n::s("That picture is too big to be a skin."), WARN);
                    continue;
                }
                match std::fs::read(&path) {
                    Ok(b) => self.add_skin(&b),
                    Err(e) => self.toast(e.to_string(), BAD),
                }
                continue;
            }
            if !(lower.ends_with(".ttf") || lower.ends_with(".otf")) {
                continue;
            }
            let bytes = match std::fs::read(&path) {
                Ok(b) if b.len() <= 30 * 1024 * 1024 => b,
                Ok(_) => {
                    self.toast(crate::app::i18n::s("That font file is over 30 MB; not added."), WARN);
                    continue;
                }
                Err(e) => {
                    self.toast(format!("Could not read the font: {e}"), BAD);
                    continue;
                }
            };
            if !theme::font_parses(&bytes) {
                self.toast(format!("{name} isn't a font AimJuster can use."), WARN);
                continue;
            }
            // Only the file name is kept (no folders), so a strange name can't write elsewhere.
            let safe: String = name.chars().filter(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ')).collect();
            let dir = theme::fonts_dir(&self.dir);
            let saved = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join(&safe), &bytes));
            match saved {
                Ok(()) => {
                    self.set_font(ctx, format!("file:{safe}"));
                    self.toast(format!("Font {safe} added and in use."), GOOD);
                }
                Err(e) => self.toast(format!("Could not save the font: {e}"), BAD),
            }
        }
    }

    pub fn layout_card(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        card(ui, "Language", |ui| {
            let cur = self.settings.layout.lang.clone();
            let name = super::i18n::picker_name(&cur);
            let mut pick: Option<String> = None;
            egui::ComboBox::from_id_salt("lang").selected_text(name).width(260.0).show_ui(ui, |ui| {
                for (code, _) in super::i18n::LANGS {
                    if ui.selectable_label(cur == code, super::i18n::picker_name(code)).clicked() {
                        pick = Some(code.to_string());
                    }
                }
            });
            ui.label(RichText::new(crate::app::i18n::s("Translations are made by machine and not yet checked by native speakers. Spotted a mistake? Report it on GitHub.")).size(11.5).color(FAINT()));
            if let Some(code) = pick {
                self.settings.layout.lang = code.clone();
                super::i18n::set(&code);
                theme::install_fonts(ui.ctx(), &self.settings.layout.font, &self.dir);
                self.save_settings();
            }
        });
        ui.add_space(12.0);
        card(ui, "Layout", |ui| {
            ui.horizontal(|ui| {
                icons::show(ui, Icon::Panel, 16.0, DIM());
                ui.label(RichText::new(crate::app::i18n::s("Pages list")).color(DIM()));
                for (side, name) in [(NavSide::Left, "Left"), (NavSide::Right, "Right"), (NavSide::Top, "Top")] {
                    if ui.selectable_label(self.settings.layout.side == side, crate::app::i18n::s(name)).clicked() && self.settings.layout.side != side {
                        self.settings.layout.side = side;
                        self.save_settings();
                    }
                }
            });
            if self.settings.layout.side != NavSide::Top {
                let mut t = self.settings.layout.tucked;
                if ui.checkbox(&mut t, crate::app::i18n::s("Slide the sidebar shut (icons only). Ctrl+B or the button at its top does the same")).changed() {
                    self.toggle_tucked();
                }
            }
        });
        ui.add_space(12.0);
        card(ui, "Font", |ui| {
            let ctx = ui.ctx().clone();
            let mut pick: Option<String> = None;
            for (id, name) in theme::available_fonts() {
                let on = self.settings.layout.font == id;
                if ui.radio(on, RichText::new(name).size(14.0)).clicked() && !on {
                    pick = Some(id.to_string());
                }
            }
            let custom = theme::custom_fonts(&self.dir);
            let mut remove: Option<String> = None;
            for f in &custom {
                let id = format!("file:{f}");
                ui.horizontal(|ui| {
                    let on = self.settings.layout.font == id;
                    if ui.radio(on, RichText::new(format!("{f} (yours)")).size(14.0)).clicked() && !on {
                        pick = Some(id.clone());
                    }
                    if ui.small_button(crate::app::i18n::s("Remove")).clicked() {
                        remove = Some(f.clone());
                    }
                });
            }
            ui.add_space(4.0);
            ui.label(RichText::new(crate::app::i18n::s("Add your own: drag a .ttf or .otf font file onto this window. It's checked, copied to AimJuster's fonts folder and used right away.")).size(12.0).color(FAINT()));
            if ui.link(crate::app::i18n::s("Open the fonts folder")).clicked() {
                let dir = theme::fonts_dir(&self.dir);
                let _ = std::fs::create_dir_all(&dir);
                super::pages::open_in_explorer(&dir);
            }
            if let Some(f) = remove {
                if self.settings.layout.font == format!("file:{f}") {
                    pick = Some("segoe".into());
                }
                let _ = std::fs::remove_file(theme::fonts_dir(&self.dir).join(&f));
            }
            if let Some(id) = pick {
                self.set_font(&ctx, id);
            }
        });
        ui.add_space(12.0);
        card(ui, "3D room", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::app::i18n::s("Gun hand")).color(DIM()));
                for (h, name) in [(Hand::Right, "Right"), (Hand::Left, "Left")] {
                    if ui.selectable_label(self.settings.layout.hand == h, crate::app::i18n::s(name)).clicked() && self.settings.layout.hand != h {
                        self.settings.layout.hand = h;
                        self.save_settings();
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(crate::app::i18n::s("Gun")).color(DIM()));
                for (i, g) in GUNS.iter().enumerate() {
                    if ui.selectable_label(self.settings.layout.gun == i, crate::app::i18n::s(*g)).clicked() && self.settings.layout.gun != i {
                        self.settings.layout.gun = i;
                        self.save_settings();
                    }
                }
            });
            // Live preview: click it to see the kick.
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(520.0), 190.0), egui::Sense::click());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 10.0, egui::Color32::from_rgb(14, 18, 28));
            let c = rect.center();
            p.line_segment([c - egui::vec2(8.0, 0.0), c + egui::vec2(8.0, 0.0)], egui::Stroke::new(1.5, egui::Color32::WHITE));
            p.line_segment([c - egui::vec2(0.0, 8.0), c + egui::vec2(0.0, 8.0)], egui::Stroke::new(1.5, egui::Color32::WHITE));
            let now = ui.ctx().input(|i| i.time);
            let id = egui::Id::new("gun-preview-shot");
            if resp.clicked() {
                ui.ctx().data_mut(|d| d.insert_temp(id, now));
            }
            let shot: f64 = ui.ctx().data(|d| d.get_temp(id)).unwrap_or(-10.0);
            let since = (now - shot) as f32;
            if since < 0.4 {
                ui.ctx().request_repaint();
            }
            let left = self.settings.layout.hand == Hand::Left;
            let ctx = ui.ctx().clone();
            match self.gun_sprites(&ctx, self.settings.layout.gun) {
                Some(sp) => sp.draw(&p, rect, since, left),
                None => super::arena3d::draw_gun(&p, rect, self.settings.layout.gun, left, since, acc),
            }
            ui.label(RichText::new(crate::app::i18n::s("Modelled in Blender. Click the picture to see the kick. Only a look: the gun never changes where your shots go.")).size(12.0).color(FAINT()));
        });
    }
}

impl App {
    /// Sounds, rumble, hit effects and using the app with a controller.
    pub fn feedback_card(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        card(ui, "Sound, rumble and effects", |ui| {
            let f = &mut self.settings.feedback;
            changed |= ui.checkbox(&mut f.sounds, crate::app::i18n::s("Sounds in training (hits, misses, stars, new bests)")).changed();
            ui.add_enabled_ui(f.sounds || f.ui_sounds, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::app::i18n::s("Volume")).color(DIM()));
                    let mut pct = (f.volume * 100.0).round();
                    if ui.add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix("%")).changed() {
                        f.volume = pct / 100.0;
                        changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::app::i18n::s("Sound style")).color(DIM()));
                    for (name, style, lv) in [
                        ("Arcade", HitSound::Pop, aimjuster::core::store::SoundLevels::default()),
                        ("Soft", HitSound::Tick, aimjuster::core::store::SoundLevels { hit: 0.6, miss: 0.3, done: 0.7, stars: 0.7, best: 0.8, ui: 0.4 }),
                        ("Focus (no misses)", HitSound::Click, aimjuster::core::store::SoundLevels { hit: 0.8, miss: 0.0, done: 0.8, stars: 0.8, best: 1.0, ui: 0.0 }),
                        ("Silent", HitSound::Pop, aimjuster::core::store::SoundLevels { hit: 0.0, miss: 0.0, done: 0.0, stars: 0.0, best: 0.0, ui: 0.0 }),
                    ] {
                        if ui.selectable_label(f.levels == lv && (name == "Silent" || f.hit_sound == style), crate::app::i18n::s(name)).clicked() {
                            f.levels = lv;
                            if name != "Silent" {
                                f.hit_sound = style;
                            }
                            changed = true;
                            super::feedback::play(f, super::feedback::Sfx::Stars(2));
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(crate::app::i18n::s("Hit sound")).color(DIM()));
                    for (h, name) in [(HitSound::Pop, "Pop"), (HitSound::Click, "Click"), (HitSound::Chime, "Chime"), (HitSound::Tick, "Tick"), (HitSound::Thud, "Thud"), (HitSound::Ding, "Ding"), (HitSound::Laser, "Laser")] {
                        if ui.selectable_label(f.hit_sound == h, crate::app::i18n::s(name)).clicked() {
                            f.hit_sound = h;
                            changed = true;
                            super::feedback::play(f, super::feedback::Sfx::Hit { combo: 0 });
                        }
                    }
                    if ui.small_button(crate::app::i18n::s("Play")).clicked() {
                        super::feedback::play(f, super::feedback::Sfx::Stars(3));
                    }
                });
                changed |= ui.checkbox(&mut f.combo_pitch, crate::app::i18n::s("Hits climb in pitch while your streak of first-click hits grows")).changed();
                egui::CollapsingHeader::new(crate::app::i18n::s("Each sound's own volume")).id_salt("sound-levels").show(ui, |ui| {
                    use super::feedback::Sfx;
                    egui::Grid::new("sound-levels-grid").num_columns(3).spacing([12.0, 4.0]).show(ui, |ui| {
                        let rows: [(&str, Sfx); 6] = [("Hit", Sfx::Hit { combo: 0 }), ("Miss", Sfx::Miss), ("Round done", Sfx::Done), ("Stars", Sfx::Stars(3)), ("New best, level up and rank", Sfx::Best), ("Menu tick", Sfx::Tick)];
                        for (name, sfx) in rows {
                            ui.label(crate::app::i18n::s(name));
                            let test = f.clone();
                            let lv = match sfx {
                                Sfx::Hit { .. } => &mut f.levels.hit,
                                Sfx::Miss => &mut f.levels.miss,
                                Sfx::Done => &mut f.levels.done,
                                Sfx::Stars(_) => &mut f.levels.stars,
                                Sfx::Best | Sfx::LevelUp | Sfx::Promote | Sfx::Demote | Sfx::Unlock => &mut f.levels.best,
                                Sfx::Tick => &mut f.levels.ui,
                            };
                            let mut pct = (*lv * 100.0).round();
                            if ui.add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix("%")).changed() {
                                *lv = pct / 100.0;
                                changed = true;
                            }
                            if ui.small_button("▶").on_hover_text(crate::app::i18n::s("Play")).clicked() {
                                let mut t = test;
                                t.sounds = true;
                                t.ui_sounds = true;
                                super::feedback::play(&t, sfx);
                            }
                            ui.end_row();
                        }
                    });
                });
            });
            changed |= ui.checkbox(&mut f.ui_sounds, crate::app::i18n::s("Soft tick when you change page")).changed();
            ui.add_space(6.0);
            changed |= ui.checkbox(&mut f.effects, crate::app::i18n::s("Hit effects in the 3D room (hit marker, target pop, combo counter)")).changed();
            changed |= ui.checkbox(&mut f.live_coach, crate::app::i18n::s("Live coach: a short tip during training rounds, from your last shots")).changed();
            changed |= ui.checkbox(&mut f.ghost, crate::app::i18n::s("Ghost crosshair: race your best run on daily challenges, challenge codes and rank rounds")).changed();
            ui.add_space(6.0);
            changed |= ui.checkbox(&mut f.rumble, crate::app::i18n::s("Controller rumble on hits and finished rounds")).changed();
            ui.add_enabled_ui(f.rumble, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::app::i18n::s("Rumble strength")).color(DIM()));
                    let mut pct = (f.rumble_strength * 100.0).round();
                    if ui.add(egui::Slider::new(&mut pct, 10.0..=100.0).suffix("%")).changed() {
                        f.rumble_strength = pct / 100.0;
                        changed = true;
                    }
                    if ui.small_button(crate::app::i18n::s("Test")).clicked() {
                        super::feedback::rumble(f, 0.8, 200);
                    }
                });
            });
            ui.label(RichText::new(crate::app::i18n::s("Mice don't have rumble; the sounds and the hit marker are the mouse's feedback.")).size(12.0).color(FAINT()));
        });
        ui.add_space(12.0);
        card(ui, "Tutorial", |ui| {
            let f = &mut self.settings.feedback;
            changed |= ui.checkbox(&mut f.tutorial_sounds, crate::app::i18n::s("A soft tick on each step")).changed();
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::app::i18n::s("Dim the screen")).color(DIM()));
                let mut pct = (f.tutorial_dim * 100.0).round();
                if ui.add(egui::Slider::new(&mut pct, 20.0..=90.0).suffix("%")).changed() {
                    f.tutorial_dim = pct / 100.0;
                    changed = true;
                }
            });
        });
        let mut replay = false;
        ui.add_space(4.0);
        if ui.button(super::i18n::t("Replay the tour")).clicked() {
            replay = true;
        }
        if ui.button(super::i18n::t("Run the quick setup again")).clicked() {
            self.setup_step = Some(0);
        }
        if replay {
            super::tutorial::start(self);
        }
        ui.add_space(12.0);
        card(ui, "Use the app with a controller", |ui| {
            let f = &mut self.settings.feedback;
            changed |= ui.checkbox(&mut f.controller_nav, crate::app::i18n::s("On (Xbox controllers, and PlayStation through Steam Input or DS4Windows)")).changed();
            ui.add_enabled_ui(f.controller_nav, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::app::i18n::s("Pointer speed")).color(DIM()));
                    changed |= ui.add(egui::Slider::new(&mut f.controller_speed, 0.3..=3.0).fixed_decimals(1).suffix("x")).changed();
                });
                ui.label(RichText::new(crate::app::i18n::s("Left stick moves a pointer · A clicks · right stick scrolls · D-pad moves between buttons (A presses) · B goes back · LB / RB change page · Y slides the sidebar · Start opens Settings")).size(12.0).color(FAINT()));
            });
        });
        if changed {
            self.save_settings();
        }
    }
}

impl App {
    /// Export everything (or only the settings) to a file the person picks.
    pub fn export_backup(&mut self, full: bool) {
        let kind = if full { "backup" } else { "settings" };
        let name = format!("aimjuster-{kind}-{}.json", aimjuster::core::store::now_stamp().replace([':', ' '], "-"));
        let Some(path) = super::pages::dialog("save", "AimJuster file (*.json)|*.json", &name) else { return };
        let mut b = aimjuster::core::store::make_backup(&self.dir);
        if !full {
            b.presets.clear();
            b.custom_games.clear();
            b.sessions.clear();
            b.training = None;
        }
        match aimjuster::core::store::write_json(&path, &b) {
            Ok(()) => self.toast(if full { "Saved: settings, look, crosshair, presets, games, sessions and training." } else { "Saved: your settings (look, crosshair, layout, sound, devices)." }, GOOD),
            Err(e) => self.toast(e, BAD),
        }
    }

    /// Read a backup file and ask before applying it.
    pub fn offer_import(&mut self, path: std::path::PathBuf) {
        match aimjuster::core::store::load_backup(&path) {
            Ok(_) => {
                self.pending_import = Some(path);
                self.page = super::Page::Settings;
                self.scroll_frac = Some(0.0);
            }
            Err(e) => self.toast(e, BAD),
        }
    }

    fn apply_import(&mut self, ctx: &egui::Context, path: &std::path::Path) {
        match aimjuster::core::store::load_backup(path).and_then(|b| aimjuster::core::store::restore_backup(&self.dir, &b, true)) {
            Ok(report) => {
                // Keep how this PC's first start was answered (account), take everything else.
                let mode = self.settings.account_mode;
                self.settings = aimjuster::core::store::Settings::load(&self.dir);
                self.settings.account_mode = mode;
                self.save_settings();
                self.restyle(ctx);
                theme::install_fonts(ctx, &self.settings.layout.font, &self.dir);
                self.custom_games = aimjuster::core::store::load_custom_games(&self.dir);
                self.reload_presets();
                self.refresh_sessions();
                self.training.progress = None;
                self.toast(report, GOOD);
            }
            Err(e) => self.toast(e, BAD),
        }
    }

    /// Settings: save, share and bring back every setting.
    pub fn share_card(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        let ctx = ui.ctx().clone();
        card(ui, "Save & share your settings", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("Everything you set saves by itself, the moment you change it. Export it to keep a copy, move to another PC or share your setup; import brings it back. Your sign-in is never in the file.")).size(12.5).color(DIM()));
            ui.add_space(6.0);
            if let Some(path) = self.pending_import.clone() {
                egui::Frame::none().fill(CARD_HI()).rounding(10.0).inner_margin(12.0).show(ui, |ui| {
                    ui.label(RichText::new(format!("Import {}?", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())).font(strong_font(15.0)));
                    ui.label(RichText::new(crate::app::i18n::s("Your settings are replaced by the file's. Presets, sessions and training in the file are added to yours (nothing is deleted).")).size(12.5).color(DIM()));
                    ui.horizontal(|ui| {
                        if primary(ui, "Import", acc).clicked() {
                            self.pending_import = None;
                            self.apply_import(&ctx, &path);
                        }
                        if secondary(ui, "Cancel").clicked() {
                            self.pending_import = None;
                        }
                    });
                });
                ui.add_space(6.0);
            }
            ui.horizontal_wrapped(|ui| {
                if primary(ui, "Export everything…", acc).clicked() {
                    self.export_backup(true);
                }
                if secondary(ui, "Export settings only…").clicked() {
                    self.export_backup(false);
                }
                if secondary(ui, "Import…").clicked() {
                    if let Some(p) = super::pages::dialog("open", "AimJuster file (*.json)|*.json", "") {
                        self.offer_import(p);
                    }
                }
            });
            ui.label(RichText::new(crate::app::i18n::s("You can also drop an AimJuster .json file onto the window.")).size(11.5).color(FAINT()));
        });
    }
}

