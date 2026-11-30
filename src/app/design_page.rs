// SPDX-License-Identifier: MIT
//! Design page: the app's look (seven designs, own background and accent colour with a colour
//! wheel and numbers) and your crosshair (lines or painted pixel by pixel), with import and export
//! for VALORANT, Counter-Strike 2, Minecraft, Overwatch 2, a PNG and AimJuster's own code.

use super::colorwheel;
use super::pages::dialog;
use super::theme::*;
use super::App;
use aimjuster::core::crosshair::{self as xh, Crosshair, Lines, Mode, Painted, SavedCrosshair};
use aimjuster::core::crosshair_codes as codes;
use aimjuster::core::design::{self, Design};
use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Game {
    #[default]
    Valorant,
    Cs2,
    Minecraft,
    Overwatch,
    Png,
    Code,
}

impl Game {
    const ALL: [(Game, &'static str); 6] = [
        (Game::Valorant, "VALORANT"),
        (Game::Cs2, "Counter-Strike 2"),
        (Game::Minecraft, "Minecraft"),
        (Game::Overwatch, "Overwatch 2"),
        (Game::Png, "Picture (PNG)"),
        (Game::Code, "AimJuster code"),
    ];
}

/// Page state that isn't saved.
#[derive(Default)]
pub struct DesignUi {
    pub game: Game,
    pub import_text: String,
    pub msg: Option<(String, Color32)>,
    /// Preview background: 0 dark, 1 bright, 2 sky, 3 busy.
    pub preview_bg: u8,
    pub zoom: f32,
    pub erase: bool,
    pub mirror_x: bool,
    pub mirror_y: bool,
    pub paint_color: [u8; 3],
    pub save_name: String,
    pub painting: bool,
}

fn slider(ui: &mut egui::Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, step: f64) -> bool {
    ui.label(RichText::new(label).color(DIM()));
    let r = ui.add(egui::Slider::new(v, range).step_by(step).fixed_decimals(if step >= 1.0 { 0 } else { 2 }));
    ui.end_row();
    r.changed()
}

impl App {
    fn save_design(&mut self, ctx: &egui::Context) {
        self.restyle(ctx);
        self.save_settings();
    }

    pub fn page_design(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Design", "How AimJuster looks, and your own crosshair to take into your games.");
        self.design_looks(ui, acc);
        ui.add_space(12.0);
        self.design_colours(ui, acc);
        ui.add_space(12.0);
        self.design_crosshair(ui, acc);
        ui.add_space(12.0);
        self.design_import_export(ui, acc);
    }

    // ------------------------------------------------------------------ looks

    fn design_looks(&mut self, ui: &mut egui::Ui, acc: Color32) {
        let ctx = ui.ctx().clone();
        let now = self.time as f32;
        let current = self.settings.design.design;
        let own_bg = self.settings.design.own_bg;
        let mut pick = None;
        let mut tile_hovered = false;
        card(ui, "Look", |ui| {
            ui.label(RichText::new("Seven designs, each with its own colours, corners and motion. Pages and cards come in differently in each one.").size(12.5).color(DIM()));
            ui.add_space(6.0);
            let w = ((ui.available_width() - 3.0 * 12.0) / 4.0).max(150.0);
            for row in Design::ALL.chunks(4) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for &d in row {
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 132.0), Sense::click());
                        let hover = ctx.animate_bool(egui::Id::new(("design-tile", d.name())), resp.hovered());
                        tile_hovered |= resp.hovered() || (hover > 0.0 && hover < 1.0);
                        draw_design_tile(ui.painter(), rect, d, d == current, hover, acc, own_bg.filter(|_| d == current), now);
                        if resp.on_hover_text(d.blurb()).clicked() {
                            pick = Some(d);
                        }
                    }
                });
                ui.add_space(10.0);
            }
            ui.horizontal(|ui| {
                if ui.checkbox(&mut self.settings.design.animate_bg, "Moving background").changed() {
                    self.save_settings();
                }
                ui.label(RichText::new("Stops by itself while you train, while the window is in the background, and with \"Fewer animations\" in Settings.").size(12.0).color(FAINT()));
            });
            // Tiles only move while one is hovered (and not with fewer animations).
            if tile_hovered && !self.settings.reduce_motion {
                ctx.request_repaint_after(std::time::Duration::from_millis(33));
            }
        });
        if let Some(d) = pick {
            if d != current {
                self.settings.design.design = d;
                // A design comes with its own background; keep your own only if you chose one.
                self.save_design(&ctx);
                self.page_since = self.time; // replay the page entry in the new style
                self.toast(format!("{} design on.", d.name()), acc);
            }
        }
    }

    // ------------------------------------------------------------------ colours

    fn design_colours(&mut self, ui: &mut egui::Ui, acc: Color32) {
        let ctx = ui.ctx().clone();
        let mut restyle = false;
        ui.columns(2, |cols| {
            card(&mut cols[0], "Background colour", |ui| {
                let d = self.settings.design.design;
                let mut own = self.settings.design.own_bg.is_some();
                if ui.checkbox(&mut own, format!("Use my own colour (instead of {}'s)", d.name())).changed() {
                    self.settings.design.own_bg = if own { Some(d.default_bg()) } else { None };
                    restyle = true;
                }
                let mut c = self.settings.design.own_bg.unwrap_or(d.default_bg());
                ui.add_enabled_ui(own, |ui| {
                    if colorwheel::picker(ui, "bg", &mut c, acc) {
                        self.settings.design.own_bg = Some(c);
                        restyle = true;
                    }
                });
                let p = design::palette(d, self.settings.design.own_bg);
                ui.label(RichText::new(if p.light { "Light background: text turns dark." } else { "Dark background: cards and lines are lifted from it." }).size(12.0).color(FAINT()));
            });
            card(&mut cols[1], "Accent colour", |ui| {
                ui.horizontal(|ui| {
                    for (rgb, name) in ACCENTS {
                        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                        ui.painter().circle_filled(rect.center(), 10.0, accent(rgb));
                        if self.settings.accent == rgb {
                            ui.painter().circle_stroke(rect.center(), 12.5, Stroke::new(2.0, TEXT()));
                        }
                        if resp.on_hover_text(name).clicked() {
                            self.settings.accent = rgb;
                            restyle = true;
                        }
                    }
                });
                ui.add_space(4.0);
                let mut c = self.settings.accent;
                if colorwheel::picker(ui, "accent", &mut c, acc) {
                    self.settings.accent = c;
                    restyle = true;
                }
                ui.label(RichText::new("Buttons, the selected page, charts and highlights use it.").size(12.0).color(FAINT()));
            });
        });
        if restyle {
            self.save_design(&ctx);
        }
    }

    // ------------------------------------------------------------------ crosshair editor

    fn design_crosshair(&mut self, ui: &mut egui::Ui, acc: Color32) {
        if self.design_ui.zoom == 0.0 {
            self.design_ui.zoom = 8.0;
            self.design_ui.paint_color = [255, 255, 255];
            self.design_ui.mirror_x = true;
            self.design_ui.mirror_y = true;
        }
        let mut changed = false;
        card(ui, "Crosshair", |ui| {
            ui.label(RichText::new("Build it from lines like the shooters do, or paint your own pixel by pixel. Import a code from a game or export yours below.").size(12.5).color(DIM()));
            ui.add_space(6.0);
            ui.horizontal_top(|ui| {
                // ---- preview / paint canvas
                ui.vertical(|ui| {
                    ui.set_width(300.0);
                    let painting = self.settings.design.crosshair.mode == Mode::Painted;
                    let resp = self.crosshair_canvas(ui, painting);
                    changed |= resp;
                    ui.horizontal(|ui| {
                        for (i, n) in ["Dark", "Bright", "Sky", "Busy"].iter().enumerate() {
                            if ui.selectable_label(self.design_ui.preview_bg == i as u8, *n).clicked() {
                                self.design_ui.preview_bg = i as u8;
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Zoom").size(12.0).color(DIM()));
                        ui.add(egui::Slider::new(&mut self.design_ui.zoom, 2.0..=14.0).step_by(1.0).fixed_decimals(0).suffix("x"));
                    });
                    // Real size, as it would look in a game at 1080p.
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Real size").size(12.0).color(DIM()));
                        let r = self.settings.design.crosshair.raster(self.settings.design.crosshair.extent());
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(r.size as f32 + 16.0), Sense::hover());
                        ui.painter().rect_filled(rect, 4.0, Color32::from_rgb(70, 76, 84));
                        paint_raster(ui.painter(), rect.center(), &r, 1.0 / ui.ctx().pixels_per_point());
                    });
                });
                ui.add_space(14.0);
                // ---- controls
                ui.vertical(|ui| {
                    let c = &mut self.settings.design.crosshair;
                    ui.horizontal(|ui| {
                        if ui.selectable_label(c.mode == Mode::Lines, RichText::new("Lines").strong()).clicked() && c.mode != Mode::Lines {
                            c.mode = Mode::Lines;
                            changed = true;
                        }
                        if ui.selectable_label(c.mode == Mode::Painted, RichText::new("Paint your own").strong()).clicked() && c.mode != Mode::Painted {
                            if c.painted.is_empty() {
                                c.lines_to_painted(21);
                            }
                            c.mode = Mode::Painted;
                            changed = true;
                        }
                    });
                    ui.add_space(6.0);
                    if c.mode == Mode::Lines {
                        changed |= lines_controls(ui, c, acc);
                    } else {
                        changed |= paint_controls(ui, c, &mut self.design_ui, acc);
                    }
                    ui.add_space(8.0);
                    if ui.checkbox(&mut self.settings.design.crosshair_in_trainer, "Use it in AimJuster's trainer and 3D test").changed() {
                        changed = true;
                    }
                    if ui.button("Reset to the default crosshair").clicked() {
                        self.settings.design.crosshair = Crosshair::default();
                        changed = true;
                    }
                });
            });
            ui.add_space(8.0);
            ui.separator();
            ui.label(RichText::new("Saved crosshairs").strong().color(TEXT()));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.design_ui.save_name).hint_text("Name").desired_width(180.0));
                let name = self.design_ui.save_name.trim().to_string();
                if ui.add_enabled(!name.is_empty(), egui::Button::new("Save this one")).clicked() {
                    self.settings.design.saved.retain(|s| s.name != name);
                    self.settings.design.saved.push(SavedCrosshair { name: name.clone(), crosshair: self.settings.design.crosshair.clone() });
                    self.design_ui.save_name.clear();
                    changed = true;
                }
            });
            let mut remove = None;
            let mut load = None;
            ui.horizontal_wrapped(|ui| {
                for (i, s) in self.settings.design.saved.iter().enumerate() {
                    egui::Frame::none().fill(CARD_HI()).rounding(8.0).inner_margin(egui::Margin::symmetric(8.0, 4.0)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let r = s.crosshair.raster(s.crosshair.extent());
                            let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                            ui.painter().rect_filled(rect, 4.0, Color32::from_rgb(40, 44, 52));
                            paint_raster(ui.painter(), rect.center(), &r, (26.0 / r.size as f32).min(2.0));
                            if ui.link(&s.name).clicked() {
                                load = Some(i);
                            }
                            if ui.small_button("✕").on_hover_text("Delete").clicked() {
                                remove = Some(i);
                            }
                        });
                    });
                }
                if self.settings.design.saved.is_empty() {
                    ui.label(RichText::new("None yet.").size(12.0).color(FAINT()));
                }
            });
            if let Some(i) = load {
                self.settings.design.crosshair = self.settings.design.saved[i].crosshair.clone();
                changed = true;
            }
            if let Some(i) = remove {
                self.settings.design.saved.remove(i);
                changed = true;
            }
        });
        if changed {
            self.save_settings();
        }
    }

    /// The big preview; in paint mode it is the canvas you paint on. Returns true if painted.
    fn crosshair_canvas(&mut self, ui: &mut egui::Ui, painting: bool) -> bool {
        let size = 300.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), if painting { Sense::click_and_drag() } else { Sense::hover() });
        let p = ui.painter_at(rect);
        draw_preview_bg(&p, rect, self.design_ui.preview_bg);
        let c = &mut self.settings.design.crosshair;
        let mut changed = false;
        if painting {
            let n = c.painted.size;
            let cell = (size / n as f32).floor();
            let grid = Rect::from_center_size(rect.center(), Vec2::splat(cell * n as f32));
            // Grid lines so you can see the pixels.
            for i in 0..=n {
                let f = i as f32 * cell;
                let col = if i == n / 2 || i == n / 2 + 1 { Color32::from_white_alpha(40) } else { Color32::from_white_alpha(14) };
                p.line_segment([Pos2::new(grid.left() + f, grid.top()), Pos2::new(grid.left() + f, grid.bottom())], Stroke::new(1.0, col));
                p.line_segment([Pos2::new(grid.left(), grid.top() + f), Pos2::new(grid.right(), grid.top() + f)], Stroke::new(1.0, col));
            }
            for y in 0..n {
                for x in 0..n {
                    let [r, g, b, a] = xh::split_rgba(c.painted.get(x, y));
                    if a > 0 {
                        let cr = Rect::from_min_size(Pos2::new(grid.left() + x as f32 * cell, grid.top() + y as f32 * cell), Vec2::splat(cell));
                        p.rect_filled(cr, 0.0, see_through(Color32::from_rgb(r, g, b), a as f32 / 255.0));
                    }
                }
            }
            if let Some(pos) = resp.interact_pointer_pos() {
                if (resp.dragged() || resp.clicked()) && grid.contains(pos) {
                    let x = ((pos.x - grid.left()) / cell) as usize;
                    let y = ((pos.y - grid.top()) / cell) as usize;
                    let v = if self.design_ui.erase || ui.input(|i| i.pointer.secondary_down()) { 0 } else { xh::rgba(self.design_ui.paint_color, 1.0) };
                    if c.painted.get(x, y) != v {
                        c.painted.set_mirrored(x, y, v, self.design_ui.mirror_x, self.design_ui.mirror_y);
                        changed = true;
                    }
                }
            }
            if let Some(pos) = resp.hover_pos() {
                if grid.contains(pos) {
                    let x = ((pos.x - grid.left()) / cell).floor();
                    let y = ((pos.y - grid.top()) / cell).floor();
                    p.rect_stroke(Rect::from_min_size(Pos2::new(grid.left() + x * cell, grid.top() + y * cell), Vec2::splat(cell)), 0.0, Stroke::new(1.5, Color32::WHITE));
                }
            }
        } else {
            let r = c.raster(c.extent());
            paint_raster(&p, rect.center(), &r, self.design_ui.zoom);
        }
        // Painting ends: save once, not on every pixel.
        if changed {
            self.design_ui.painting = true;
        }
        if self.design_ui.painting && !resp.dragged() {
            self.design_ui.painting = false;
            return true;
        }
        changed && !resp.dragged()
    }

    // ------------------------------------------------------------------ import / export

    fn design_import_export(&mut self, ui: &mut egui::Ui, acc: Color32) {
        card(ui, "Import and export", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (g, name) in Game::ALL {
                    if ui.selectable_label(self.design_ui.game == g, RichText::new(name).strong()).clicked() {
                        self.design_ui.game = g;
                        self.design_ui.msg = None;
                        self.design_ui.import_text.clear();
                    }
                }
            });
            ui.add_space(6.0);
            let c = self.settings.design.crosshair.clone();
            let painted = c.mode == Mode::Painted;
            let lines_note = |ui: &mut egui::Ui| {
                if painted {
                    ui.label(RichText::new("This game only knows line crosshairs: the export uses your Lines settings, not the painted picture.").size(12.0).color(WARN));
                }
            };
            match self.design_ui.game {
                Game::Valorant => {
                    lines_note(ui);
                    let code = codes::valorant_encode(&c);
                    export_row(ui, "Crosshair profile code", &code, acc);
                    ui.label(RichText::new("In VALORANT: Settings → Crosshair → Import Profile Code, paste, Import.").size(12.0).color(FAINT()));
                    self.import_row(ui, "Paste a VALORANT code", codes::valorant_decode);
                }
                Game::Cs2 => {
                    lines_note(ui);
                    let code = codes::cs2_encode(&c);
                    export_row(ui, "Share code", &code, acc);
                    ui.label(RichText::new("In CS2: Settings → Game → Crosshair → Share or Import, paste the code. Or paste the console lines below into the console.").size(12.0).color(FAINT()));
                    let console = codes::cs2_console(&c);
                    ui.add(egui::TextEdit::multiline(&mut console.as_str()).desired_rows(3).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
                    if ui.button("Copy console lines").clicked() {
                        ui.ctx().copy_text(console.clone());
                        self.design_ui.msg = Some(("Console lines copied.".into(), GOOD));
                    }
                    self.import_row(ui, "Paste a CS2 share code (CSGO-…)", codes::cs2_decode);
                }
                Game::Minecraft => {
                    ui.label(RichText::new("A resource pack that replaces Minecraft's crosshair with yours (lines or painted). Works for Java Edition 1.20.2 and newer.").size(12.5).color(DIM()));
                    let found = codes::minecraft_dir();
                    ui.horizontal(|ui| {
                        if let Some(dir) = &found {
                            if primary(ui, "Install into Minecraft", acc).clicked() {
                                match codes::minecraft_write_pack(&c, dir) {
                                    Ok(p) => self.design_ui.msg = Some((format!("Installed: {}. In Minecraft: Options → Resource Packs → move \"AimJuster Crosshair\" to the right.", show_path(&p)), GOOD)),
                                    Err(e) => self.design_ui.msg = Some((e, BAD)),
                                }
                            }
                        }
                        if ui.button("Save the pack to a folder…").clicked() {
                            if let Some(dir) = dialog("folder", "", "") {
                                match codes::minecraft_write_pack(&c, &dir) {
                                    Ok(p) => self.design_ui.msg = Some((format!("Saved: {}", show_path(&p)), GOOD)),
                                    Err(e) => self.design_ui.msg = Some((e, BAD)),
                                }
                            }
                        }
                    });
                    ui.label(RichText::new(match &found {
                        Some(d) => format!("Minecraft's resource pack folder: {}", show_path(d)),
                        None => "Minecraft's resource pack folder wasn't found; save the pack and copy it into .minecraft\\resourcepacks.".into(),
                    }).size(12.0).color(FAINT()));
                    if codes::minecraft_sprite(&c).1 {
                        ui.label(RichText::new("Minecraft's crosshair is 15×15 pixels: the parts of yours outside that are cut off. Shorter lines or a smaller gap fit.").size(12.0).color(WARN));
                    }
                    ui.label(RichText::new("Minecraft draws its crosshair inverted against what's behind it, so white shows best and colours change with the background.").size(12.0).color(FAINT()));
                }
                Game::Overwatch => {
                    lines_note(ui);
                    ui.label(RichText::new("Overwatch 2 has no crosshair code: set these in Options → Controls → General → Reticle → Advanced.").size(12.5).color(DIM()));
                    egui::Grid::new("ow-grid").num_columns(2).spacing([24.0, 4.0]).show(ui, |ui| {
                        for (k, v) in codes::overwatch_settings(&c) {
                            ui.label(RichText::new(k).color(DIM()));
                            ui.label(RichText::new(v).monospace().color(TEXT()));
                            ui.end_row();
                        }
                    });
                }
                Game::Png => {
                    ui.label(RichText::new("A picture of your crosshair with a see-through background, for crosshair apps, streams or games that take an image.").size(12.5).color(DIM()));
                    ui.horizontal(|ui| {
                        for scale in [1usize, 2, 4] {
                            if ui.button(format!("Save PNG ({scale}x)…")).clicked() {
                                if let Some(path) = dialog("save", "PNG picture (*.png)|*.png", "crosshair.png") {
                                    let r = c.raster(c.extent());
                                    let (n, px) = upscale(&r, scale);
                                    if aimjuster::core::png::save_rgba(&path, n, n, &px) {
                                        self.design_ui.msg = Some((format!("Saved {}", show_path(&path)), GOOD));
                                    } else {
                                        self.design_ui.msg = Some(("Couldn't save the picture.".into(), BAD));
                                    }
                                }
                            }
                        }
                    });
                }
                Game::Code => {
                    let code = c.to_code();
                    export_row(ui, "AimJuster crosshair code (everything, painted pixels too)", &code, acc);
                    self.import_row(ui, "Paste an AimJuster code (AJX1-…)", |s| Crosshair::from_code(s).ok_or_else(|| "That isn't an AimJuster crosshair code.".to_string()));
                }
            }
            if let Some((m, col)) = &self.design_ui.msg {
                ui.add_space(4.0);
                ui.label(RichText::new(m).size(12.5).color(*col));
            }
        });
    }

    fn import_row(&mut self, ui: &mut egui::Ui, hint: &str, parse: impl Fn(&str) -> Result<Crosshair, String>) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.design_ui.import_text).hint_text(hint).desired_width(ui.available_width() - 110.0).font(egui::TextStyle::Monospace));
            if ui.add_enabled(!self.design_ui.import_text.trim().is_empty(), egui::Button::new("Import")).clicked() {
                match parse(self.design_ui.import_text.trim()) {
                    Ok(mut c) => {
                        // Keep your painted picture when a line crosshair comes in.
                        if c.mode == Mode::Lines {
                            c.painted = self.settings.design.crosshair.painted.clone();
                        }
                        self.settings.design.crosshair = c;
                        self.save_settings();
                        self.design_ui.import_text.clear();
                        self.design_ui.msg = Some(("Imported. It's in the editor above.".into(), GOOD));
                    }
                    Err(e) => self.design_ui.msg = Some((e, BAD)),
                }
            }
        });
    }
}

fn export_row(ui: &mut egui::Ui, label: &str, code: &str, _acc: Color32) {
    ui.label(RichText::new(label).color(DIM()));
    ui.horizontal(|ui| {
        let mut shown = code;
        ui.add(egui::TextEdit::singleline(&mut shown).desired_width(ui.available_width() - 90.0).font(egui::TextStyle::Monospace));
        if ui.button("Copy").clicked() {
            ui.ctx().copy_text(code.to_string());
        }
    });
}

fn lines_group(ui: &mut egui::Ui, id: &str, title: &str, l: &mut Lines, max_gap: f32) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ch |= ui.checkbox(&mut l.show, RichText::new(title).strong()).changed();
    });
    if l.show {
        egui::Grid::new(id).num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
            ch |= slider(ui, "Length", &mut l.length, 0.0..=20.0, 1.0);
            ch |= slider(ui, "Thickness", &mut l.thickness, 0.0..=10.0, 1.0);
            ch |= slider(ui, "Gap", &mut l.gap, 0.0..=max_gap, 1.0);
            ch |= slider(ui, "Opacity", &mut l.alpha, 0.0..=1.0, 0.05);
        });
    }
    ch
}

fn lines_controls(ui: &mut egui::Ui, c: &mut Crosshair, acc: Color32) -> bool {
    let mut ch = false;
    ui.label(RichText::new("Colour").color(DIM()));
    ui.horizontal(|ui| {
        // The colours every shooter offers, then your own below.
        for (rgb, name) in [([255, 255, 255], "White"), ([0, 255, 0], "Green"), ([127, 255, 0], "Yellow-green"), ([223, 255, 0], "Green-yellow"), ([255, 255, 0], "Yellow"), ([0, 255, 255], "Cyan"), ([255, 0, 255], "Pink"), ([255, 0, 0], "Red")] {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
            ui.painter().rect_filled(rect.shrink(2.0), 4.0, rgb_c(rgb));
            if c.color == rgb {
                ui.painter().rect_stroke(rect, 5.0, Stroke::new(2.0, TEXT()));
            }
            if resp.on_hover_text(name).clicked() {
                c.color = rgb;
                ch = true;
            }
        }
    });
    egui::CollapsingHeader::new("Own colour (wheel and numbers)").id_salt("xh-colour").show(ui, |ui| {
        ch |= colorwheel::picker(ui, "xhair", &mut c.color, acc);
    });
    ui.add_space(4.0);
    egui::Grid::new("xh-main").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
        ui.label(RichText::new("Outline").color(DIM()));
        ch |= ui.checkbox(&mut c.outline, "").changed();
        ui.end_row();
        if c.outline {
            ch |= slider(ui, "Outline thickness", &mut c.outline_thickness, 1.0..=6.0, 1.0);
            ch |= slider(ui, "Outline opacity", &mut c.outline_alpha, 0.0..=1.0, 0.05);
        }
        ui.label(RichText::new("Centre dot").color(DIM()));
        ch |= ui.checkbox(&mut c.dot, "").changed();
        ui.end_row();
        if c.dot {
            ch |= slider(ui, "Dot size", &mut c.dot_size, 1.0..=6.0, 1.0);
            ch |= slider(ui, "Dot opacity", &mut c.dot_alpha, 0.0..=1.0, 0.05);
        }
        ui.label(RichText::new("T shape (no top line)").color(DIM()));
        ch |= ui.checkbox(&mut c.t_style, "").changed();
        ui.end_row();
    });
    ui.add_space(4.0);
    ch |= lines_group(ui, "xh-inner", "Inner lines", &mut c.inner, 20.0);
    ch |= lines_group(ui, "xh-outer", "Outer lines", &mut c.outer, 40.0);
    ch
}

fn paint_controls(ui: &mut egui::Ui, c: &mut Crosshair, st: &mut DesignUi, acc: Color32) -> bool {
    let mut ch = false;
    ui.label(RichText::new("Left mouse paints, right mouse erases. Mirroring paints the matching spots on the other sides.").size(12.0).color(FAINT()));
    ui.horizontal(|ui| {
        if ui.selectable_label(!st.erase, "Pen").clicked() {
            st.erase = false;
        }
        if ui.selectable_label(st.erase, "Eraser").clicked() {
            st.erase = true;
        }
        ui.separator();
        ui.checkbox(&mut st.mirror_x, "Mirror left-right");
        ui.checkbox(&mut st.mirror_y, "Mirror up-down");
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("Grid").color(DIM()));
        for n in [15usize, 21, 31] {
            if ui.selectable_label(c.painted.size == n, format!("{n}×{n}")).clicked() && c.painted.size != n {
                // Keep the picture centred when the grid changes size.
                let old = c.painted.clone();
                let mut p = Painted::new(n);
                let off = n as i32 / 2 - old.size as i32 / 2;
                for y in 0..old.size {
                    for x in 0..old.size {
                        let (nx, ny) = (x as i32 + off, y as i32 + off);
                        if nx >= 0 && ny >= 0 {
                            p.set(nx as usize, ny as usize, old.get(x, y));
                        }
                    }
                }
                c.painted = p;
                ch = true;
            }
        }
    });
    ui.horizontal(|ui| {
        if ui.button("Start from my lines").clicked() {
            c.lines_to_painted(c.painted.size);
            ch = true;
        }
        if ui.button("Clear").clicked() {
            c.painted.clear();
            ch = true;
        }
    });
    ui.add_space(4.0);
    ui.label(RichText::new("Paint colour").color(DIM()));
    ui.horizontal(|ui| {
        for rgb in [[255, 255, 255], [0, 0, 0], [0, 255, 0], [255, 255, 0], [0, 255, 255], [255, 0, 255], [255, 0, 0], [255, 140, 0]] {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
            ui.painter().rect_filled(rect.shrink(2.0), 4.0, rgb_c(rgb));
            if st.paint_color == rgb {
                ui.painter().rect_stroke(rect, 5.0, Stroke::new(2.0, TEXT()));
            }
            if resp.clicked() {
                st.paint_color = rgb;
                st.erase = false;
            }
        }
    });
    egui::CollapsingHeader::new("Own paint colour (wheel and numbers)").id_salt("xh-paint-colour").show(ui, |ui| {
        if colorwheel::picker(ui, "paint", &mut st.paint_color, acc) {
            st.erase = false;
        }
    });
    ch
}

fn rgb_c(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Draw a raster centred on `centre`, `zoom` points per pixel.
fn paint_raster(p: &egui::Painter, centre: Pos2, r: &xh::Raster, zoom: f32) {
    let n = r.size as f32;
    let origin = centre - Vec2::splat(n * zoom / 2.0);
    for y in 0..r.size {
        for x in 0..r.size {
            let [cr, cg, cb, ca] = r.pixel(x, y);
            if ca > 0 {
                let rect = Rect::from_min_size(origin + Vec2::new(x as f32 * zoom, y as f32 * zoom), Vec2::splat(zoom));
                p.rect_filled(rect, 0.0, see_through(Color32::from_rgb(cr, cg, cb), ca as f32 / 255.0));
            }
        }
    }
}

fn draw_preview_bg(p: &egui::Painter, rect: Rect, kind: u8) {
    match kind {
        1 => {
            p.rect_filled(rect, 8.0, Color32::from_rgb(214, 208, 196));
        }
        2 => {
            let mut m = egui::Mesh::default();
            m.colored_vertex(rect.left_top(), Color32::from_rgb(92, 150, 220));
            m.colored_vertex(rect.right_top(), Color32::from_rgb(92, 150, 220));
            m.colored_vertex(rect.left_bottom(), Color32::from_rgb(196, 222, 240));
            m.colored_vertex(rect.right_bottom(), Color32::from_rgb(196, 222, 240));
            m.add_triangle(0, 1, 2);
            m.add_triangle(1, 3, 2);
            p.add(m);
        }
        3 => {
            // A busy wall: bricks in mixed tones, like a map corner.
            p.rect_filled(rect, 8.0, Color32::from_rgb(120, 96, 78));
            let bw = 38.0;
            let bh = 18.0;
            let mut row = 0;
            let mut y = rect.top();
            while y < rect.bottom() {
                let mut x = rect.left() - if row % 2 == 1 { bw / 2.0 } else { 0.0 };
                let mut i = 0;
                while x < rect.right() {
                    let tone = ((row * 7 + i * 13) % 5) as u8 * 9;
                    let b = Rect::from_min_size(Pos2::new(x + 1.0, y + 1.0), Vec2::new(bw - 2.0, bh - 2.0)).intersect(rect);
                    p.rect_filled(b, 1.0, Color32::from_rgb(150 - tone, 112 - tone / 2, 88 - tone / 2));
                    x += bw;
                    i += 1;
                }
                y += bh;
                row += 1;
            }
        }
        _ => {
            p.rect_filled(rect, 8.0, Color32::from_rgb(30, 33, 40));
        }
    }
}

/// A small preview of a design: its background, a card, a button and the accent.
fn draw_design_tile(p: &egui::Painter, rect: Rect, d: Design, selected: bool, hover: f32, acc: Color32, own_bg: Option<[u8; 3]>, t: f32) {
    let pal = design::palette(d, own_bg);
    let c = |v: [u8; 3]| Color32::from_rgb(v[0], v[1], v[2]);
    let round = d.rounding().min(14.0);
    let lift = hover * 3.0;
    let r = rect.translate(Vec2::new(0.0, -lift));
    p.rect_filled(r, round.max(4.0), c(pal.bg));
    // A hint of each design's background.
    let inner = r.shrink(1.0);
    let pp = p.with_clip_rect(inner);
    match d {
        Design::Glass => {
            pp.circle_filled(inner.left_top() + Vec2::new(inner.width() * (0.3 + 0.05 * (t * 0.6).sin()), inner.height() * 0.35), inner.height() * 0.45, see_through(acc, 0.35));
            pp.circle_filled(inner.right_bottom() - Vec2::new(inner.width() * 0.25, inner.height() * (0.3 + 0.05 * (t * 0.5).cos())), inner.height() * 0.4, see_through(Color32::from_rgb(150, 116, 255), 0.3));
        }
        Design::Aurora => {
            for i in 0..3 {
                let y = inner.top() + inner.height() * (0.3 + 0.2 * i as f32);
                let pts: Vec<Pos2> = (0..=20).map(|k| {
                    let f = k as f32 / 20.0;
                    Pos2::new(inner.left() + f * inner.width(), y + (f * 6.0 + t * 0.8 + i as f32).sin() * 8.0)
                }).collect();
                pp.add(egui::Shape::line(pts, Stroke::new(6.0, see_through(acc, 0.3))));
            }
        }
        Design::Carbon => {
            let mut x = inner.left() - inner.height() + (t * 6.0) % 10.0;
            while x < inner.right() {
                pp.line_segment([Pos2::new(x, inner.bottom()), Pos2::new(x + inner.height(), inner.top())], Stroke::new(1.0, c(pal.line).linear_multiply(0.5)));
                x += 10.0;
            }
            pp.rect_filled(Rect::from_min_size(inner.left_top(), Vec2::new(inner.width(), 2.0)), 0.0, acc);
        }
        Design::Terminal => {
            let mut y = inner.top();
            while y < inner.bottom() {
                pp.line_segment([Pos2::new(inner.left(), y), Pos2::new(inner.right(), y)], Stroke::new(1.0, Color32::from_black_alpha(60)));
                y += 3.0;
            }
        }
        Design::Paper => {
            let mut y = inner.top() + 6.0;
            while y < inner.bottom() {
                let mut x = inner.left() + 6.0;
                while x < inner.right() {
                    pp.circle_filled(Pos2::new(x, y), 0.9, c(pal.line));
                    x += 12.0;
                }
                y += 12.0;
            }
        }
        Design::Clay => {
            for i in 0..3 {
                let fi = i as f32;
                pp.circle_filled(inner.left_top() + Vec2::new(inner.width() * (0.2 + 0.3 * fi), inner.height() * (0.3 + 0.25 * (fi * 1.3).sin().abs()) + (t + fi).sin() * 3.0), 22.0, see_through(acc, 0.16));
            }
        }
        Design::Classic => {}
    }
    // A mini card with a title bar, two text lines and an accent button.
    let card_r = Rect::from_min_size(r.min + Vec2::new(12.0, 12.0), Vec2::new(r.width() - 24.0, 62.0));
    let alpha = pal.card_alpha;
    pp.rect_filled(card_r, round * 0.6, see_through(Color32::from_rgb(pal.card[0], pal.card[1], pal.card[2]), alpha as f32 / 255.0));
    pp.rect_stroke(card_r, round * 0.6, Stroke::new(1.0, if d == Design::Terminal { acc.linear_multiply(0.5) } else { c(pal.line) }));
    if d == Design::Carbon {
        pp.rect_filled(Rect::from_min_size(card_r.min, Vec2::new(2.0, card_r.height())), 0.0, acc);
    }
    pp.rect_filled(Rect::from_min_size(card_r.min + Vec2::new(10.0, 10.0), Vec2::new(card_r.width() * 0.45, 7.0)), 3.0, c(pal.text));
    pp.rect_filled(Rect::from_min_size(card_r.min + Vec2::new(10.0, 24.0), Vec2::new(card_r.width() * 0.7, 5.0)), 2.0, c(pal.dim));
    pp.rect_filled(Rect::from_min_size(card_r.min + Vec2::new(10.0, 34.0), Vec2::new(card_r.width() * 0.55, 5.0)), 2.0, c(pal.faint));
    pp.rect_filled(Rect::from_min_size(card_r.left_bottom() + Vec2::new(10.0, -14.0), Vec2::new(34.0, 9.0)), (round * 0.4).min(4.0), acc);
    // Name and a check mark.
    let text_col = if selected { c(pal.text) } else { c(pal.dim) };
    let font = if d == Design::Terminal { egui::FontId::monospace(14.0) } else { egui::FontId::proportional(15.0) };
    pp.text(Pos2::new(r.left() + 12.0, r.bottom() - 26.0), egui::Align2::LEFT_CENTER, d.name(), font, text_col);
    let blurb = d.blurb();
    let short = if blurb.len() > 34 { blurb[..blurb[..34].rfind(' ').unwrap_or(34)].trim_end_matches([',', ':', '.']) } else { blurb };
    let shown = if short.len() < blurb.len() { format!("{short}…") } else { short.to_string() };
    pp.text(Pos2::new(r.left() + 12.0, r.bottom() - 11.0), egui::Align2::LEFT_CENTER, shown, egui::FontId::proportional(10.5), c(pal.faint));
    let border = if selected { Stroke::new(2.0, acc) } else { Stroke::new(1.0, LINE().linear_multiply(0.6 + 0.4 * hover)) };
    p.rect_stroke(r, round.max(4.0), border);
    if selected {
        let m = r.right_top() + Vec2::new(-15.0, 15.0);
        p.circle_filled(m, 9.0, acc);
        let ink = Stroke::new(2.0, on_color(acc));
        p.line_segment([m + Vec2::new(-4.0, 0.0), m + Vec2::new(-1.0, 3.0)], ink);
        p.line_segment([m + Vec2::new(-1.0, 3.0), m + Vec2::new(4.5, -3.0)], ink);
    }
}

fn upscale(r: &xh::Raster, k: usize) -> (usize, Vec<u8>) {
    let n = r.size * k;
    let mut out = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let px = r.pixel(x / k, y / k);
            let i = (y * n + x) * 4;
            out[i..i + 4].copy_from_slice(&px);
        }
    }
    (n, out)
}

/// Let the trainer and the 3D test use your crosshair (set once a frame by the app).
pub fn share_crosshair(ctx: &egui::Context, c: Option<&Crosshair>) {
    ctx.data_mut(|d| match c {
        Some(c) => d.insert_temp(egui::Id::new("aj_user_crosshair"), c.raster(c.extent())),
        None => d.remove::<xh::Raster>(egui::Id::new("aj_user_crosshair")),
    });
}

/// Draw your crosshair at its real pixel size; false if you chose to keep the built-in one.
pub fn draw_user_crosshair(ctx: &egui::Context, p: &egui::Painter, centre: Pos2) -> bool {
    let Some(r) = ctx.data(|d| d.get_temp::<xh::Raster>(egui::Id::new("aj_user_crosshair"))) else {
        return false;
    };
    let ppp = ctx.pixels_per_point();
    // Snap to whole screen pixels so lines stay crisp.
    let c = Pos2::new((centre.x * ppp).round() / ppp, (centre.y * ppp).round() / ppp);
    paint_raster(p, c, &r, 1.0 / ppp);
    true
}
