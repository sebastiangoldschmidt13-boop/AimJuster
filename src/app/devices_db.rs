// SPDX-License-Identifier: MIT
//! The device spec database (assets/devices, every entry with its source page) and the "Your
//! devices" card: what's plugged in (devices.rs), matched to the database by USB ID or name, plus
//! a search box and an A–Z list to find your model and see its specs.

use super::devices::{self, Detected, Kind};
use super::theme::*;
use super::App;
use egui::RichText;
use std::sync::OnceLock;

const MICE: &str = include_str!("../../assets/devices/mice.json");
const KEYBOARDS: &str = include_str!("../../assets/devices/keyboards.json");
const CONTROLLERS: &str = include_str!("../../assets/devices/controllers.json");

#[derive(Debug, Clone)]
pub struct Entry {
    pub kind: Kind,
    pub brand: String,
    pub model: String,
    pub data: serde_json::Value,
}

impl Entry {
    pub fn name(&self) -> String {
        format!("{} {}", self.brand, self.model)
    }

    fn usb_ids(&self) -> Vec<String> {
        self.data.get("usb_ids").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_uppercase())).collect()).unwrap_or_default()
    }

    /// Spec lines worth showing: (label, value), skipping unknowns.
    pub fn specs(&self) -> Vec<(&'static str, String)> {
        let d = &self.data;
        let num = |k: &str| d.get(k).and_then(|v| v.as_f64());
        let txt = |k: &str| d.get(k).and_then(|v| v.as_str()).map(|s| s.to_string());
        let yes = |k: &str| d.get(k).and_then(|v| v.as_bool()).map(|b| if b { "yes".to_string() } else { "no".to_string() });
        let mut v: Vec<(&'static str, Option<String>)> = vec![("Year", num("year").map(|y| format!("{y:.0}")))];
        match self.kind {
            Kind::Mouse => {
                v.push(("Sensor", txt("sensor")));
                v.push(("DPI", match (num("dpi_min"), num("dpi_max")) {
                    (Some(a), Some(b)) => Some(format!("{a:.0} – {b:.0}")),
                    (None, Some(b)) => Some(format!("up to {b:.0}")),
                    _ => None,
                }));
                v.push(("Polling rate", num("polling_hz").map(|h| format!("{h:.0} Hz"))));
                v.push(("Weight", num("weight_g").map(|w| format!("{w:.0} g"))));
                v.push(("Size", match (num("length_mm"), num("width_mm"), num("height_mm")) {
                    (Some(l), Some(w), Some(h)) => Some(format!("{l:.1} × {w:.1} × {h:.1} mm")),
                    _ => None,
                }));
                v.push(("Shape", txt("shape")));
                v.push(("Buttons", num("buttons").map(|b| format!("{b:.0}"))));
                v.push(("Switches", txt("switches")));
                v.push(("Wireless", yes("wireless")));
            }
            Kind::Keyboard => {
                v.push(("Layout", txt("layout")));
                v.push(("Switches", txt("switches")));
                v.push(("Polling rate", num("polling_hz").map(|h| format!("{h:.0} Hz"))));
                v.push(("Rapid trigger", yes("rapid_trigger")));
                v.push(("Actuation", d.get("actuation_mm").map(|a| match a {
                    serde_json::Value::Array(r) if r.len() == 2 => format!("{} – {} mm", r[0], r[1]),
                    other => format!("{other} mm"),
                })));
                v.push(("Wireless", yes("wireless")));
            }
            Kind::Controller => {
                v.push(("Connection", txt("connection")));
                v.push(("Polling rate", num("polling_hz").map(|h| format!("{h:.0} Hz"))));
                v.push(("Sticks", txt("stick_type")));
                v.push(("Back buttons", num("back_buttons").map(|b| format!("{b:.0}"))));
                v.push(("Trigger stops", yes("trigger_stops")));
            }
        }
        v.into_iter().filter_map(|(k, val)| val.filter(|s| s != "null").map(|s| (k, s))).collect()
    }

    pub fn source(&self) -> Option<String> {
        self.data.get("source").and_then(|v| v.as_str()).map(|s| s.to_string())
    }
}

/// The whole database, A–Z (parsed once, on first use).
pub fn all() -> &'static [Entry] {
    static DB: OnceLock<Vec<Entry>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut v = Vec::new();
        for (kind, text) in [(Kind::Mouse, MICE), (Kind::Keyboard, KEYBOARDS), (Kind::Controller, CONTROLLERS)] {
            let arr: Vec<serde_json::Value> = serde_json::from_str(text).unwrap_or_default();
            for d in arr {
                let brand = d.get("brand").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let model = d.get("model").and_then(|x| x.as_str()).unwrap_or("").to_string();
                if !model.is_empty() {
                    v.push(Entry { kind, brand, model, data: d });
                }
            }
        }
        v.sort_by_key(|e| e.name().to_lowercase());
        v
    })
}

/// The database entry for a plugged-in device: by USB ID first, then by its name.
pub fn match_device(d: &Detected) -> Option<&'static Entry> {
    let id = d.usb_id();
    let db = all();
    if let Some(e) = db.iter().find(|e| e.kind == d.kind && e.usb_ids().contains(&id)) {
        return Some(e);
    }
    let name = d.name().to_lowercase();
    let maker = d.maker.to_lowercase();
    // The model's words all appear in the device's own name (and the brand matches, if known).
    db.iter().filter(|e| e.kind == d.kind).find(|e| {
        let words: Vec<String> = e.model.to_lowercase().split_whitespace().map(|w| w.to_string()).collect();
        !words.is_empty() && words.iter().all(|w| name.contains(w.as_str())) && (maker.is_empty() || maker.contains(&e.brand.to_lowercase()) || name.contains(&e.brand.to_lowercase()))
    })
}

#[derive(Default)]
pub struct DeviceUi {
    pub detected: Option<Vec<Detected>>,
    query: String,
    kind: Option<Kind>,
    picked: Option<usize>,
}

impl App {
    pub fn devices_card(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        card(ui, "Your devices", |ui| {
            if self.devices.detected.is_none() {
                self.devices.detected = Some(devices::detect());
            }
            let found = self.devices.detected.clone().unwrap_or_default();
            if found.is_empty() {
                ui.label(RichText::new(if cfg!(windows) { "No mouse, keyboard or controller with a USB ID found." } else { "Finding devices by themselves works on Windows; pick yours from the list below." }).color(DIM()));
            }
            for d in &found {
                ui.horizontal(|ui| {
                    let icon = match d.kind {
                        Kind::Mouse => super::icons::Icon::Mouse,
                        Kind::Keyboard => super::icons::Icon::Keyboard,
                        Kind::Controller => super::icons::Icon::Gamepad,
                    };
                    super::icons::show(ui, icon, 20.0, acc);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(d.name()).font(strong_font(14.5)));
                        let maker = if d.maker.is_empty() { String::new() } else { format!(" · maker {}", d.maker) };
                        let hz = if d.kind == Kind::Mouse { self.measured_hz().map(|h| format!(" · measured {h:.0} Hz")).unwrap_or_else(|| " · move it to measure its Hz".into()) } else { String::new() };
                        ui.label(RichText::new(format!("USB {}{maker}{hz}", d.usb_id())).size(12.0).color(FAINT()));
                        match match_device(d) {
                            Some(e) => {
                                ui.label(RichText::new(format!("Matched: {}", e.name())).size(12.5).color(GOOD));
                                specs_grid(ui, e);
                            }
                            None => {
                                ui.label(RichText::new(crate::app::i18n::s("Not in the database yet: find yours in the list below.")).size(12.5).color(DIM()));
                            }
                        }
                    });
                });
                ui.add_space(6.0);
            }
            if ui.small_button(crate::app::i18n::s("Look again")).clicked() {
                self.devices.detected = None;
            }
            ui.separator();
            // Search and A–Z list.
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::app::i18n::s("Find a model")).color(DIM()));
                ui.add(egui::TextEdit::singleline(&mut self.devices.query).hint_text(RichText::new(crate::app::i18n::s("type a brand or model")).color(FAINT())).desired_width(240.0));
                for (k, n) in [(None, "All"), (Some(Kind::Mouse), "Mice"), (Some(Kind::Keyboard), "Keyboards"), (Some(Kind::Controller), "Controllers")] {
                    if ui.selectable_label(self.devices.kind == k, crate::app::i18n::s(n)).clicked() {
                        self.devices.kind = k;
                    }
                }
            });
            let q = self.devices.query.to_lowercase();
            let list: Vec<(usize, &Entry)> = all().iter().enumerate().filter(|(_, e)| self.devices.kind.map(|k| k == e.kind).unwrap_or(true) && (q.is_empty() || e.name().to_lowercase().contains(&q))).collect();
            ui.columns(2, |cols| {
                egui::ScrollArea::vertical().id_salt("device-list").max_height(260.0).show(&mut cols[0], |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let mut letter = ' ';
                    for (i, e) in &list {
                        let first = e.name().chars().next().unwrap_or(' ').to_ascii_uppercase();
                        if first != letter {
                            letter = first;
                            ui.label(RichText::new(letter.to_string()).size(11.0).strong().color(FAINT()));
                        }
                        if ui.selectable_label(self.devices.picked == Some(*i), e.name()).clicked() {
                            self.devices.picked = Some(*i);
                        }
                    }
                    if list.is_empty() {
                        ui.label(RichText::new(crate::app::i18n::s("Nothing found.")).color(DIM()));
                    }
                });
                if let Some(e) = self.devices.picked.and_then(|i| all().get(i)) {
                    cols[1].label(RichText::new(e.name()).font(strong_font(15.0)));
                    specs_grid(&mut cols[1], e);
                }
            });
            ui.label(RichText::new(format!("{} devices so far, each checked against its source page; more are added over time.", all().len())).size(11.5).color(FAINT()));
        });
    }

    /// The mouse's report rate measured on the Keyboard & mouse page, if there are enough samples.
    fn measured_hz(&self) -> Option<f64> {
        let mut v: Vec<f64> = self.poll_dts.iter().copied().collect();
        if v.len() < 30 {
            return None;
        }
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        Some(1000.0 / v[v.len() / 2])
    }
}

fn specs_grid(ui: &mut egui::Ui, e: &Entry) {
    egui::Grid::new(("specs", e.name())).num_columns(2).spacing([16.0, 2.0]).show(ui, |ui| {
        for (k, v) in e.specs() {
            ui.label(RichText::new(k).size(12.0).color(DIM()));
            ui.label(RichText::new(v).size(12.5));
            ui.end_row();
        }
    });
    if let Some(src) = e.source() {
        ui.hyperlink_to(RichText::new(crate::app::i18n::s("Source")).size(11.5), src);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database_loads_sorted_and_matches_by_name() {
        let db = all();
        assert!(db.len() >= 10, "entries: {}", db.len());
        assert!(db.windows(2).all(|w| w[0].name().to_lowercase() <= w[1].name().to_lowercase()), "A–Z");
        assert!(db.iter().all(|e| e.source().map(|s| s.starts_with("https://")).unwrap_or(false)), "every entry has a source");
        if let Some(e) = db.iter().find(|e| e.kind == Kind::Mouse) {
            let d = Detected { kind: Kind::Mouse, vid: 0, pid: 0, product: format!("{} {}", e.brand, e.model), maker: e.brand.clone() };
            assert_eq!(match_device(&d).map(|m| m.name()), Some(e.name()));
            assert!(!e.specs().is_empty());
        }
    }
}
