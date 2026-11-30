// SPDX-License-Identifier: MIT
//! Stats overlay: a second small window you can put anywhere: mouse polling rate (measured live),
//! monitor refresh rate, ping, CPU / GPU / RAM load, GPU and CPU-area temperature, clock, session
//! time, actions per minute and clicks per second. Click-through and see-through like the input
//! overlay; drag it into place once.

use super::sysstats::SysStats;
use super::theme::*;
use super::App;
use egui::{Color32, RichText};

/// What the stats overlay can show (bits of `stats_items`).
pub const ITEMS: [(u32, &str); 11] = [
    (1 << 0, "Mouse polling rate"),
    (1 << 1, "Monitor refresh rate"),
    (1 << 2, "Ping"),
    (1 << 3, "CPU load"),
    (1 << 4, "GPU load"),
    (1 << 5, "RAM"),
    (1 << 6, "GPU temperature"),
    (1 << 7, "CPU-area temperature"),
    (1 << 8, "Clock"),
    (1 << 9, "Session time"),
    (1 << 10, "Actions/min and clicks/s"),
];

impl App {
    /// Mouse polling rate from the shared reader's report spacing (while the mouse moves).
    pub fn mouse_hz(&self) -> Option<f64> {
        let now = super::rawinput::now();
        if self.mouse_dts.len() < 40 || now - self.last_move_t > 1.5 {
            return None;
        }
        let mut v: Vec<f64> = self.mouse_dts.iter().copied().collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let med = v[v.len() / 2];
        (med > 0.0).then(|| 1000.0 / med)
    }

    pub fn stats_card(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        let mut changed = false;
        card(ui, "Stats overlay (put it anywhere)", |ui| {
            ui.label(RichText::new(crate::app::i18n::s("A second small window with your numbers: mouse polling rate, monitor refresh rate, ping, CPU / GPU / RAM, temperatures, time. See-through and click-through; drag it where you want once. A game's own FPS can't be read without hooking into the game (which anti-cheats flag): use the game's FPS counter for that.")).size(12.5).color(DIM()));
            changed |= ui.checkbox(&mut self.settings.stats_on, RichText::new(crate::app::i18n::s("Show the stats overlay")).size(15.0)).changed();
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for (bit, name) in ITEMS {
                    let mut on = self.settings.stats_items & bit != 0;
                    if ui.checkbox(&mut on, name).changed() {
                        self.settings.stats_items = if on { self.settings.stats_items | bit } else { self.settings.stats_items & !bit };
                        changed = true;
                    }
                }
            });
            if self.settings.stats_items & (1 << 2) != 0 {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::app::i18n::s("Ping to")).color(DIM()));
                    changed |= ui.add(egui::TextEdit::singleline(&mut self.settings.ping_host).desired_width(220.0).hint_text("server address, e.g. 1.1.1.1")).changed();
                    ui.label(RichText::new(crate::app::i18n::s("(a game server's address shows your real game ping; 1.1.1.1 is a fast public server)")).size(12.0).color(FAINT()));
                });
            }
            ui.horizontal(|ui| {
                if self.stats_move {
                    if primary(ui, "Done moving", acc).clicked() {
                        self.stats_move = false;
                    }
                    ui.label(RichText::new(crate::app::i18n::s("Drag the stats overlay where you want it, then press Done.")).color(acc));
                } else if secondary(ui, "Move it with the mouse").clicked() {
                    self.settings.stats_on = true;
                    self.stats_move = true;
                    changed = true;
                }
                ui.add_space(12.0);
                ui.label(RichText::new(crate::app::i18n::s("Size")).color(DIM()));
                changed |= ui.add(egui::Slider::new(&mut self.settings.stats_scale, 0.6..=2.0).fixed_decimals(2).suffix("x")).changed();
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::app::i18n::s("Layout")).color(DIM()));
                changed |= ui.selectable_value(&mut self.settings.stats_row, false, crate::app::i18n::s("List")).changed();
                changed |= ui.selectable_value(&mut self.settings.stats_row, true, crate::app::i18n::s("One line")).changed();
                ui.add_space(12.0);
                ui.label(RichText::new(crate::app::i18n::s("Background")).color(DIM()));
                for (v, s) in [(0u8, "Transparent"), (3, "Soft panel"), (2, "Dark")] {
                    changed |= ui.selectable_value(&mut self.settings.stats_bg, v, s).changed();
                }
            });
            let st = self.sys_stats.as_ref().map(|s| s.now());
            if let Some(s) = st {
                let hz = self.mouse_hz().map(|h| format!("{h:.0} Hz")).unwrap_or_else(|| "move the mouse".into());
                ui.label(RichText::new(format!("Now: mouse {hz} · display {} · CPU {} · GPU {} · RAM {} · GPU {} · CPU area {}", s.display_hz.map(|h| format!("{h} Hz")).unwrap_or("?".into()), s.cpu.map(|v| format!("{v:.0}%")).unwrap_or("?".into()), s.gpu.map(|v| format!("{v:.0}%")).unwrap_or("?".into()), s.ram.map(|v| format!("{v:.0}%")).unwrap_or("?".into()), s.gpu_temp.map(|v| format!("{v} °C")).unwrap_or("n/a".into()), s.cpu_temp.map(|v| format!("{v:.0} °C")).unwrap_or("n/a".into()))).size(12.0).color(FAINT()));
            }
            ui.label(RichText::new(crate::app::i18n::s("GPU temperature works on NVIDIA cards (through the NVIDIA driver). The CPU-area value is Windows' ACPI thermal zone where the PC has one: exact CPU core temperatures need a kernel driver that anti-cheats flag, so AimJuster doesn't use one.")).size(12.0).color(FAINT()));
        });
        if changed {
            self.save_settings();
            if let Some(s) = &self.sys_stats {
                s.set_ping_host(self.ping_target());
            }
        }
    }

    fn ping_target(&self) -> Option<String> {
        (self.settings.stats_items & (1 << 2) != 0 && !self.settings.ping_host.trim().is_empty()).then(|| self.settings.ping_host.trim().to_string())
    }

    /// Draw the stats overlay (every frame while it's on, also from the tray).
    pub fn show_stats_overlay(&mut self, ctx: &egui::Context) {
        if !self.settings.stats_on || self.tour.is_some() {
            self.sys_stats = None;
            self.stats_move = false;
            return;
        }
        if self.sys_stats.is_none() {
            self.sys_stats = Some(SysStats::start(self.ping_target()));
        }
        let st = self.sys_stats.as_ref().map(|s| s.now()).unwrap_or_default();
        let items = self.settings.stats_items;
        let on = |b: u32| items & (1 << b) != 0;
        let fmt = |v: Option<f32>, unit: &str| v.map(|x| format!("{x:.0}{unit}")).unwrap_or_else(|| "–".into());
        let mut rows: Vec<(&str, String)> = Vec::new();
        if on(0) {
            rows.push(("Mouse", self.mouse_hz().map(|h| format!("{h:.0} Hz")).unwrap_or_else(|| "–".into())));
        }
        if on(1) {
            rows.push(("Display", st.display_hz.map(|h| format!("{h} Hz")).unwrap_or_else(|| "–".into())));
        }
        if on(2) {
            rows.push(("Ping", if st.ping_failed { "no reply".into() } else { st.ping_ms.map(|p| format!("{p} ms")).unwrap_or_else(|| "–".into()) }));
        }
        if on(3) {
            rows.push(("CPU", fmt(st.cpu, "%")));
        }
        if on(4) {
            rows.push(("GPU", fmt(st.gpu, "%")));
        }
        if on(5) {
            rows.push(("RAM", fmt(st.ram, "%")));
        }
        if on(6) {
            rows.push(("GPU temp", st.gpu_temp.map(|t| format!("{t} °C")).unwrap_or_else(|| "n/a".into())));
        }
        if on(7) {
            rows.push(("CPU area", fmt(st.cpu_temp, " °C")));
        }
        if on(8) {
            let secs = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64 + local_offset_secs()).rem_euclid(86_400);
            rows.push(("Time", format!("{:02}:{:02}", secs / 3600, (secs / 60) % 60)));
        }
        if on(9) {
            let s = self.time as u64;
            rows.push(("Session", format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)));
        }
        if on(10) {
            let now = super::rawinput::now();
            let cps = self.click_times.iter().filter(|t| now - **t <= 1.0).count();
            rows.push(("APM / CPS", format!("{} / {cps}", self.press_times.len())));
        }
        if rows.is_empty() {
            return;
        }
        let s = self.settings.stats_scale.clamp(0.6, 2.0);
        let one_line = self.settings.stats_row;
        let (w, h) = if one_line { ((rows.iter().map(|(k, v)| (k.len() + v.len()) as f32 * 7.6 + 24.0).sum::<f32>() + 20.0) * s, 34.0 * s) } else { (190.0 * s, (rows.len() as f32 * 22.0 + 18.0) * s) };
        let pos = egui::pos2(self.settings.stats_x, self.settings.stats_y);
        let acc = if self.settings.overlay_color == 0 { self.acc() } else { accent(ACCENTS[(self.settings.overlay_color as usize - 1).min(ACCENTS.len() - 1)].0) };
        let bg = self.settings.stats_bg;
        let moving = self.stats_move;
        let builder = egui::ViewportBuilder::default()
            .with_title("AimJuster stats")
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_mouse_passthrough(!moving)
            .with_resizable(false)
            .with_taskbar(false)
            .with_active(false)
            .with_inner_size([w, h])
            .with_position(pos);
        let moved_to = ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("aimjuster-stats"), builder, move |ctx, _class| {
            let mut where_now = None;
            egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
                let rect = ui.max_rect();
                if moving {
                    let resp = ui.interact(rect, egui::Id::new("stats-drag"), egui::Sense::drag());
                    if resp.drag_started() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    ctx.set_cursor_icon(egui::CursorIcon::Move);
                    where_now = ctx.input(|i| i.viewport().outer_rect.map(|r| r.min));
                }
                let p = ui.painter();
                match bg {
                    2 => {
                        p.rect_filled(rect, 10.0 * s, Color32::from_rgb(10, 13, 19));
                    }
                    3 => {
                        p.rect_filled(rect.shrink(1.0), 10.0 * s, Color32::from_rgba_unmultiplied(10, 13, 19, 185));
                    }
                    _ => {}
                }
                if moving {
                    p.rect_stroke(rect.shrink(1.5), 10.0 * s, egui::Stroke::new(2.0, acc));
                }
                // Text with a dark outline so it reads on any background, even fully transparent.
                let text = |pos: egui::Pos2, align: egui::Align2, t: &str, size: f32, c: Color32| {
                    for d in [egui::vec2(1.0, 1.0), egui::vec2(-1.0, 1.0), egui::vec2(1.0, -1.0), egui::vec2(-1.0, -1.0)] {
                        p.text(pos + d, align, t, egui::FontId::proportional(size), Color32::from_rgba_unmultiplied(0, 0, 0, 200));
                    }
                    p.text(pos, align, t, egui::FontId::proportional(size), c);
                };
                if one_line {
                    let mut x = rect.left() + 10.0 * s;
                    for (k, v) in &rows {
                        text(egui::pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, k, 12.0 * s, Color32::from_rgb(170, 180, 195));
                        x += (k.len() as f32 * 7.0 + 6.0) * s;
                        text(egui::pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, v, 13.5 * s, acc);
                        x += (v.len() as f32 * 7.8 + 16.0) * s;
                    }
                } else {
                    for (i, (k, v)) in rows.iter().enumerate() {
                        let y = rect.top() + (14.0 + i as f32 * 22.0) * s;
                        text(egui::pos2(rect.left() + 12.0 * s, y), egui::Align2::LEFT_CENTER, k, 12.5 * s, Color32::from_rgb(170, 180, 195));
                        text(egui::pos2(rect.right() - 12.0 * s, y), egui::Align2::RIGHT_CENTER, v, 14.0 * s, acc);
                    }
                }
            });
            where_now
        });
        if let Some(p) = moved_to {
            if (p.x - self.settings.stats_x).abs() > 0.5 || (p.y - self.settings.stats_y).abs() > 0.5 {
                self.settings.stats_x = p.x;
                self.settings.stats_y = p.y;
                self.save_settings();
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
}

/// The local time zone's offset from UTC in seconds (for the clock).
fn local_offset_secs() -> i64 {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct Tzi {
            bias: i32,
            rest: [u8; 168],
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetTimeZoneInformation(t: *mut Tzi) -> u32;
        }
        let mut t = Tzi { bias: 0, rest: [0; 168] };
        // SAFETY: TIME_ZONE_INFORMATION-sized out buffer. Returns 2 when daylight time applies.
        let r = unsafe { GetTimeZoneInformation(&mut t) };
        let daylight_bias = i32::from_ne_bytes(t.rest[164..168].try_into().unwrap_or([0; 4]));
        let standard_bias = i32::from_ne_bytes(t.rest[80..84].try_into().unwrap_or([0; 4]));
        let bias = t.bias + if r == 2 { daylight_bias } else { standard_bias };
        -(bias as i64) * 60
    }
    #[cfg(not(windows))]
    {
        0
    }
}
