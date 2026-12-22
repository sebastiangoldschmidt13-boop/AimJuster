// SPDX-License-Identifier: MIT
//! The Audio page (Windows): your clean microphone (AI noise removal, voice gate, auto-gain, EQ,
//! limiter) sent to a virtual microphone, the voice changer, the mic check (hear yourself, record
//! and compare before / after), push-to-talk, the app mixer with ducking, the output device
//! switch and the game-audio EQ. The automatic setup finds your devices, checks the virtual cable
//! with a loop test, measures your room and your voice and tunes the settings for you.

use super::audio::{self, GameEqEngine, VoiceEngine};
use super::mixer;
use super::theme::*;
use super::App;
use aimjuster::core::voice::{self, GameEq, Ptt, VoiceFx, VoicePrefs};
use egui::{vec2, Color32, RichText, Sense};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

pub const VB_CABLE_URL: &str = "https://vb-audio.com/Cable/";

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum SetupStep {
    #[default]
    Idle,
    Verifying,
    Quiet,
    Speak,
    Done,
}

#[derive(Default)]
pub struct AudioUi {
    pub engine: Option<VoiceEngine>,
    pub game: Option<GameEqEngine>,
    pub game_prefs: Option<Arc<Mutex<VoicePrefs>>>,
    pub ducker: Option<mixer::Ducker>,
    devices: Option<(Vec<String>, Vec<String>)>,
    outputs_win: Vec<String>,
    mixer: Vec<mixer::AppSound>,
    mixer_at: f64,
    msg: Option<(String, Color32)>,
    verify: Option<Receiver<Result<f32, String>>>,
    verified: Option<Result<f32, String>>,
    step: SetupStep,
    step_at: f64,
    quiet: Vec<(f32, f32)>,
    rec_at: Option<f64>,
    capture_key: bool,
    autostart_tried: bool,
    /// The one-click VB-CABLE install running in the background.
    vb_install: Option<Receiver<Result<String, String>>>,
    /// Name for saving the Custom voice.
    voice_name: String,
}

/// egui key → Windows virtual-key code (letters, digits, F keys, a few others).
fn vk_of(k: egui::Key) -> Option<u32> {
    use egui::Key::*;
    let n = k.name();
    if n.len() == 1 {
        let c = n.chars().next()?;
        if c.is_ascii_alphanumeric() {
            return Some(c.to_ascii_uppercase() as u32);
        }
    }
    if let Some(f) = n.strip_prefix('F').and_then(|d| d.parse::<u32>().ok()) {
        if (1..=24).contains(&f) {
            return Some(0x6F + f);
        }
    }
    Some(match k {
        Space => 0x20,
        Tab => 0x09,
        Backtick => 0xC0,
        _ => return None,
    })
}

fn vk_name(vk: u32) -> String {
    match vk {
        0x05 => "Mouse 4".into(),
        0x06 => "Mouse 5".into(),
        0x04 => "Middle mouse".into(),
        0x20 => "Space".into(),
        0x09 => "Tab".into(),
        0xC0 => "`".into(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk).map(|c| c.to_string()).unwrap_or_default(),
        _ => format!("key {vk:#x}"),
    }
}

fn combo(ui: &mut egui::Ui, id: &str, value: &mut String, options: &[String], none: &str) -> bool {
    let mut changed = false;
    let shown = if value.is_empty() { super::i18n::s(none) } else { value.clone() };
    egui::ComboBox::from_id_salt(id).width(330.0).selected_text(shown).show_ui(ui, |ui| {
        if !none.is_empty() && ui.selectable_label(value.is_empty(), super::i18n::s(none)).clicked() {
            value.clear();
            changed = true;
        }
        for o in options {
            if ui.selectable_label(value == o, o).clicked() {
                *value = o.clone();
                changed = true;
            }
        }
    });
    changed
}

fn meter(ui: &mut egui::Ui, label: &str, level: f32, col: Color32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(super::i18n::s(label)).size(12.0).color(DIM()));
        let (r, _) = ui.allocate_exact_size(vec2(220.0, 10.0), Sense::hover());
        ui.painter().rect_filled(r, 5.0, see_through(TEXT(), 0.1));
        // dB scale: -60 .. 0 dBFS.
        let k = ((voice::db(level) + 60.0) / 60.0).clamp(0.0, 1.0);
        let mut f = r;
        f.set_width(r.width() * k);
        ui.painter().rect_filled(f, 5.0, if level > 0.89 { WARN } else { col });
        ui.label(RichText::new(format!("{:.0} dB", voice::db(level).max(-60.0))).size(11.5).color(FAINT()));
    });
}

fn slider(ui: &mut egui::Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, suffix: &str) -> bool {
    ui.horizontal(|ui| {
        ui.label(RichText::new(super::i18n::s(label)).color(DIM()));
        ui.add(egui::Slider::new(v, range).suffix(suffix)).changed()
    })
    .inner
}

impl App {
    /// Start the virtual microphone on app start if it was on (so it works without opening the
    /// page); called every frame, acts once.
    pub fn audio_autostart(&mut self) {
        if self.audio.autostart_tried || self.tour.is_some() {
            return;
        }
        self.audio.autostart_tried = true;
        if self.settings.voice.enabled && self.audio.engine.is_none() {
            match VoiceEngine::start(self.settings.voice.clone()) {
                Ok(e) => self.audio.engine = Some(e),
                Err(e) => self.audio.msg = Some((e, WARN)),
            }
        }
        if self.settings.voice.duck {
            self.audio.ducker = Some(mixer::Ducker::start(self.settings.voice.duck_app.clone(), self.settings.voice.duck_db));
        }
    }

    fn audio_apply(&mut self, v: VoicePrefs) {
        if v != self.settings.voice {
            let duck_changed = v.duck != self.settings.voice.duck || v.duck_app != self.settings.voice.duck_app || v.duck_db != self.settings.voice.duck_db;
            self.settings.voice = v;
            if let Some(e) = &self.audio.engine {
                e.set_prefs(&self.settings.voice);
            }
            if let Some(g) = &self.audio.game_prefs {
                if let Ok(mut p) = g.lock() {
                    *p = self.settings.voice.clone();
                }
            }
            if duck_changed {
                self.audio.ducker = self.settings.voice.duck.then(|| mixer::Ducker::start(self.settings.voice.duck_app.clone(), self.settings.voice.duck_db));
            }
            self.save_settings();
        }
    }

    fn audio_start(&mut self, v: &mut VoicePrefs) {
        self.audio.engine = None;
        match VoiceEngine::start(v.clone()) {
            Ok(e) => {
                v.enabled = true;
                self.audio.msg = Some((format!("{} {} → {}", super::i18n::t("Running:"), e.input_name, e.output_name), GOOD));
                self.audio.engine = Some(e);
            }
            Err(e) => {
                v.enabled = false;
                self.audio.msg = Some((e, BAD));
            }
        }
    }

    pub fn page_audio(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        let now = self.time;
        heading(ui, "Audio & microphone", "A clean, loud microphone for every game and Discord (AI noise removal and a virtual microphone), a voice changer, an app mixer and a footsteps EQ.");
        if self.audio.devices.is_none() {
            self.audio.devices = Some(audio::devices());
            self.audio.outputs_win = mixer::outputs().map(|v| v.into_iter().map(|(_, n)| n).collect()).unwrap_or_default();
        }
        let (ins, outs) = self.audio.devices.clone().unwrap_or_default();
        let cable = audio::find_cable(&ins, &outs);
        let mut v = self.settings.voice.clone();
        // The virtual cable is there (e.g. after the one-click install and a restart) but not
        // chosen yet: choose it, so the clean microphone is ready to start.
        if let (Some((_, sink)), true) = (&cable, v.output.is_empty()) {
            v.output = sink.clone();
            self.audio.msg = Some((super::i18n::s("Found VB-CABLE and picked it for your clean voice. Press Set it up for me."), GOOD));
        }
        if let Some(rx) = &self.audio.vb_install {
            match rx.try_recv() {
                Ok(Ok(src)) => {
                    self.audio.vb_install = None;
                    self.audio.devices = None;
                    self.audio.msg = Some((format!("{} ({src}). {}", super::i18n::t("VB-CABLE's installer finished"), super::i18n::t("Restart your PC; AimJuster then finds it and sets it up.")), GOOD));
                }
                Ok(Err(e)) => {
                    self.audio.vb_install = None;
                    self.audio.msg = Some((e, BAD));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.audio.vb_install = None,
                Err(_) => ui.ctx().request_repaint_after(std::time::Duration::from_millis(200)),
            }
        }
        let running = self.audio.engine.is_some();
        let st = self.audio.engine.as_ref().map(|e| e.stats()).unwrap_or_default();
        if running {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        }
        // A room noise print the engine just learned: keep it.
        if let Some(np) = self.audio.engine.as_ref().and_then(|e| e.shared.learned_print.lock().ok().and_then(|mut l| l.take())) {
            v.noise_print = np;
            v.isolate = true;
            self.audio.msg = Some((super::i18n::s("Learned your room's noise print."), GOOD));
        }
        // Background checks finishing.
        if let Some(rx) = &self.audio.verify {
            if let Ok(r) = rx.try_recv() {
                self.audio.verify = None;
                self.audio.verified = Some(r);
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            }
        }

        // ---------------------------------------------------------------- automatic setup
        card(ui, "Clean microphone in one click", |ui| {
            ui.label(RichText::new(super::i18n::t("Finds your devices, checks the virtual cable end to end with test tones, measures your room (stay quiet 3 s) and your voice (talk 5 s), then tunes the gate and the level for you.")).color(DIM()));
            ui.add_space(4.0);
            match self.audio.step {
                SetupStep::Idle | SetupStep::Done => {
                    if primary(ui, if self.audio.step == SetupStep::Done { "Run the setup again" } else { "Set it up for me" }, acc).clicked() {
                        if v.input.is_empty() {
                            v.input = ins.iter().find(|n| !n.to_lowercase().contains("cable") && !n.contains("Steam")).cloned().unwrap_or_default();
                        }
                        if let Some((mic, sink)) = cable.clone() {
                            v.output = sink.clone();
                            self.audio.engine = None;
                            let (tx, rx) = std::sync::mpsc::channel();
                            std::thread::spawn(move || {
                                let _ = tx.send(audio::verify_route(&sink, &mic));
                            });
                            self.audio.verify = Some(rx);
                            self.audio.verified = None;
                            self.audio.step = SetupStep::Verifying;
                        } else {
                            self.audio.msg = Some((super::i18n::s("Install VB-CABLE first (button below), restart, then run the setup."), WARN));
                        }
                    }
                }
                SetupStep::Verifying => {
                    ui.label(RichText::new(super::i18n::t("1/3 Checking the virtual cable with test tones…")).color(acc));
                    match &self.audio.verified {
                        Some(Ok(db)) => {
                            let db = *db;
                            self.audio.msg = Some((format!("{} ({db:.0} dB)", super::i18n::t("Virtual cable works.")), GOOD));
                            v.learn_noise = true;
                            self.audio_start(&mut v);
                            if let Some(e) = &self.audio.engine {
                                e.begin_measure();
                            }
                            self.audio.step = SetupStep::Quiet;
                            self.audio.step_at = now;
                        }
                        Some(Err(e)) => {
                            self.audio.msg = Some((e.clone(), BAD));
                            self.audio.step = SetupStep::Idle;
                        }
                        None => {}
                    }
                }
                SetupStep::Quiet => {
                    let left = 3.0 - (now - self.audio.step_at);
                    ui.label(RichText::new(format!("{} {:.0} s", super::i18n::t("2/3 Stay quiet so AimJuster hears your room…"), left.max(0.0))).font(strong_font(16.0)).color(acc));
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                    if left <= 0.0 {
                        v.learn_noise = false;
                        if let Some(e) = &self.audio.engine {
                            self.audio.quiet = e.end_measure();
                            e.begin_measure();
                        }
                        self.audio.step = SetupStep::Speak;
                        self.audio.step_at = now;
                    }
                }
                SetupStep::Speak => {
                    let left = 5.0 - (now - self.audio.step_at);
                    ui.label(RichText::new(format!("{} {:.0} s", super::i18n::t("3/3 Now talk normally, like in a game…"), left.max(0.0))).font(strong_font(16.0)).color(acc));
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                    if left <= 0.0 {
                        let speech = self.audio.engine.as_ref().map(|e| e.end_measure()).unwrap_or_default();
                        let noise_voice: Vec<f32> = self.audio.quiet.iter().map(|x| x.0).collect();
                        let voiced: Vec<f32> = speech.iter().filter(|x| x.0 > 0.8).map(|x| x.1).collect();
                        if voiced.len() < 40 {
                            self.audio.msg = Some((super::i18n::s("I didn't hear enough talking. Check the microphone and run the setup again."), WARN));
                            self.audio.step = SetupStep::Idle;
                        } else {
                            let (gate, gain) = voice::suggest(&noise_voice, &voiced);
                            v.gate_open = gate;
                            v.gain_db = gain;
                            v.agc = true;
                            v.denoise = true;
                            v.gate = true;
                            self.audio.msg = Some((format!("{} {:.0}% · {} {:+.0} dB", super::i18n::t("Tuned: gate opens at voice"), gate * 100.0, super::i18n::t("gain"), gain), GOOD));
                            self.audio.step = SetupStep::Done;
                        }
                    }
                }
            }
        });
        ui.add_space(12.0);

        // ---------------------------------------------------------------- the microphone
        card(ui, "Your clean microphone", |ui| {
            if cable.is_none() {
                egui::Frame::none().fill(see_through(WARN, 0.12)).rounding(8.0).inner_margin(10.0).show(ui, |ui| {
                    ui.label(RichText::new(super::i18n::t("For games and Discord to hear your clean voice, Windows needs a virtual microphone: VB-CABLE (free, used by most streamers). AimJuster can install it for you: it uses a copy in your Downloads if you have one, or gets the newest one from vb-audio.com, checks it's signed by VB-Audio, and opens VB-Audio's installer (press Install Driver). Then restart your PC.")).color(TEXT()));
                    ui.horizontal(|ui| {
                        let busy = self.audio.vb_install.is_some();
                        if primary(ui, if busy { "Installing… (answer Windows' prompt)" } else { "Install VB-CABLE for me" }, acc).clicked() && !busy {
                            let (tx, rx) = std::sync::mpsc::channel();
                            std::thread::spawn(move || {
                                let _ = tx.send(super::tools::install_vbcable());
                            });
                            self.audio.vb_install = Some(rx);
                        }
                        if secondary(ui, "Official site").clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(VB_CABLE_URL));
                        }
                        if secondary(ui, "Look again").clicked() {
                            self.audio.devices = None;
                        }
                    });
                    ui.label(RichText::new(super::i18n::t("Until then you can still use the mic check and the voice changer on your headphones.")).size(12.0).color(DIM()));
                });
                ui.add_space(8.0);
            }
            // The devices: picked by the setup above; open this to choose them yourself.
            let shown = |n: &str| if n.is_empty() { super::i18n::s("Windows default") } else { n.to_string() };
            ui.label(RichText::new(format!("{} {}  →  {}", super::i18n::t("Microphone:"), shown(&v.input), if v.output.is_empty() { super::i18n::s("not set") } else { v.output.clone() })).size(12.5).color(DIM()));
            egui::CollapsingHeader::new(super::i18n::s("Choose devices yourself")).id_salt("mic-devices").default_open(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(super::i18n::s("Microphone")).color(DIM()));
                combo(ui, "mic-in", &mut v.input, &ins, "Windows default");
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new(super::i18n::s("Send my clean voice to")).color(DIM()));
                combo(ui, "mic-out", &mut v.output, &outs, "");
                if let Some((_, sink)) = &cable {
                    if v.output != *sink && ui.small_button(super::i18n::s("Use the virtual cable")).clicked() {
                        v.output = sink.clone();
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new(super::i18n::s("Hear it on (monitor)")).color(DIM()));
                combo(ui, "mic-mon", &mut v.monitor_device, &outs, "Windows default");
            });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if !running {
                    if primary(ui, "Start my clean microphone", acc).clicked() {
                        self.audio_start(&mut v);
                    }
                } else if secondary(ui, "Stop").clicked() {
                    self.audio.engine = None;
                    v.enabled = false;
                    self.audio.msg = Some((super::i18n::s("Stopped."), DIM()));
                }
                if running && v.input != self.audio.engine.as_ref().map(|e| e.input_name.clone()).unwrap_or_default() && !v.input.is_empty() && ui.small_button(super::i18n::s("Restart with the new devices")).clicked() {
                    self.audio_start(&mut v);
                }
            });
            if let Some((m, c)) = &self.audio.msg {
                ui.label(RichText::new(m).size(12.5).color(*c));
            }
            if running {
                ui.add_space(6.0);
                meter(ui, "Mic in", st.in_peak, acc);
                meter(ui, "Clean out", st.out_peak, GOOD);
                ui.horizontal(|ui| {
                    let talking = st.voice > v.gate_open;
                    let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 5.0, if talking { GOOD } else { see_through(TEXT(), 0.2) });
                    ui.label(RichText::new(format!("{} {:.0}%  ·  {} {:+.0} dB  ·  {} {:.0} dB", super::i18n::t("voice"), st.voice * 100.0, super::i18n::t("auto-gain"), st.agc_db, super::i18n::t("compressor"), -st.comp_db)).size(12.0).color(DIM()));
                });
                if let Some((mic, _)) = &cable {
                    ui.label(RichText::new(format!("{} \"{mic}\"", super::i18n::t("In Discord and your games, pick this as the microphone:"))).size(12.5).color(acc));
                }
                ui.label(RichText::new(super::i18n::t("Keeps running while AimJuster is open or in the tray, and starts again when AimJuster starts.")).size(11.5).color(FAINT()));
            }
        });
        ui.add_space(12.0);

        // ---------------------------------------------------------------- tuning
        card(ui, "Noise removal and voice", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(super::i18n::s("Style")).color(DIM()));
                for (name, f) in [
                    ("Natural", (true, 0.85, true, 0.7, -35.0, true, -18.0, -1.0, 2.0, 0.0, true)),
                    ("Broadcast", (true, 1.0, true, 0.75, -50.0, true, -16.0, -3.0, 4.0, 2.0, true)),
                    ("Loud & clear", (true, 1.0, true, 0.7, -45.0, true, -12.0, -2.0, 5.0, 2.0, true)),
                    ("Raw (off)", (false, 0.0, false, 0.5, 0.0, false, -18.0, 0.0, 0.0, 0.0, false)),
                ] {
                    if ui.selectable_label(false, super::i18n::s(name)).clicked() {
                        (v.denoise, v.denoise_strength, v.gate, v.gate_open, v.gate_floor_db, v.agc, v.agc_target_db, v.eq_low_db, v.eq_presence_db, v.eq_high_db, v.compressor) = f;
                    }
                }
            });
            ui.checkbox(&mut v.denoise, super::i18n::s("AI noise removal (keyboard, fans, room noise)"));
            ui.add_enabled_ui(v.denoise, |ui| {
                let mut pct = v.denoise_strength * 100.0;
                if slider(ui, "Strength", &mut pct, 0.0..=100.0, "%") {
                    v.denoise_strength = pct / 100.0;
                }
                ui.checkbox(&mut v.gate, super::i18n::s("Voice gate (silence between words)"));
                ui.add_enabled_ui(v.gate, |ui| {
                    let mut g = v.gate_open * 100.0;
                    if slider(ui, "Opens at voice", &mut g, 30.0..=95.0, "%") {
                        v.gate_open = g / 100.0;
                    }
                    slider(ui, "Closed level", &mut v.gate_floor_db, -80.0..=0.0, " dB");
                });
            });
            ui.checkbox(&mut v.isolate, super::i18n::s("AimJuster voice isolation (learns your room's noise print)"));
            ui.add_enabled_ui(v.isolate, |ui| {
                let mut pct = v.isolate_strength * 100.0;
                if slider(ui, "Isolation", &mut pct, 0.0..=100.0, "%") {
                    v.isolate_strength = pct / 100.0;
                }
                ui.horizontal(|ui| {
                    let learned = v.noise_print.len() == voice::ISO_BINS;
                    ui.label(RichText::new(if learned { super::i18n::s("Room noise print: learned") } else { super::i18n::s("Room noise print: not learned yet (run Set it up for me); following the room by itself until then") }).size(12.0).color(if learned { GOOD } else { DIM() }));
                    if learned && ui.small_button(super::i18n::s("Forget it")).clicked() {
                        v.noise_print.clear();
                    }
                });
            });
            ui.checkbox(&mut v.declick, super::i18n::s("Remove keyboard and mouse clicks while you aren't talking"));
            slider(ui, "Low cut", &mut v.low_cut_hz, 20.0..=300.0, " Hz");
            ui.checkbox(&mut v.agc, super::i18n::s("Auto-gain (steady, louder voice)"));
            ui.add_enabled_ui(v.agc, |ui| {
                slider(ui, "Target level", &mut v.agc_target_db, -30.0..=-8.0, " dB");
            });
            slider(ui, "Extra gain", &mut v.gain_db, -12.0..=24.0, " dB");
            ui.label(RichText::new(super::i18n::s("Equaliser")).strong());
            slider(ui, "Bass", &mut v.eq_low_db, -12.0..=12.0, " dB");
            slider(ui, "Presence (clarity)", &mut v.eq_presence_db, -12.0..=12.0, " dB");
            slider(ui, "Air", &mut v.eq_high_db, -12.0..=12.0, " dB");
            ui.checkbox(&mut v.compressor, super::i18n::s("Compressor (evens out loud and quiet)"));
            slider(ui, "Limiter ceiling", &mut v.ceiling_db, -12.0..=0.0, " dB");
        });
        ui.add_space(12.0);

        // ---------------------------------------------------------------- voice changer
        card(ui, "Voice changer", |ui| {
            ui.horizontal_wrapped(|ui| {
                for f in VoiceFx::ALL {
                    if ui.selectable_label(v.fx == f, super::i18n::s(f.name())).clicked() {
                        v.fx = f;
                    }
                }
            });
            // Your own saved voices: one click loads them into Custom.
            if !v.my_voices.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(super::i18n::t("MY VOICES")).size(11.0).strong().color(FAINT()));
                let mut remove = None;
                ui.horizontal_wrapped(|ui| {
                    for (i, mv) in v.my_voices.clone().iter().enumerate() {
                        let on = v.fx == VoiceFx::Custom && v.pitch == mv.pitch && v.robot_hz == mv.robot_hz && v.echo_ms == mv.echo_ms && v.fx_radio == mv.radio && v.fx_grit == mv.grit;
                        let r = ui.selectable_label(on, &mv.name);
                        if r.clicked() {
                            mv.apply(&mut v);
                        }
                        r.context_menu(|ui| {
                            if ui.button(super::i18n::s("Delete this voice")).clicked() {
                                remove = Some(i);
                                ui.close_menu();
                            }
                        });
                    }
                });
                if let Some(i) = remove {
                    v.my_voices.remove(i);
                }
            }
            if v.fx == VoiceFx::Custom {
                ui.add_space(4.0);
                ui.label(RichText::new(super::i18n::t("MAKE YOUR OWN VOICE")).size(11.0).strong().color(FAINT()));
                slider(ui, "Pitch", &mut v.pitch, -12.0..=12.0, " st");
                slider(ui, "Robot", &mut v.robot_hz, 0.0..=200.0, " Hz");
                slider(ui, "Echo", &mut v.echo_ms, 0.0..=900.0, " ms");
                let mut fb = v.echo_feedback * 100.0;
                if slider(ui, "Echo repeats", &mut fb, 0.0..=80.0, "%") {
                    v.echo_feedback = fb / 100.0;
                }
                let mut grit = v.fx_grit * 100.0;
                if slider(ui, "Grit", &mut grit, 0.0..=100.0, "%") {
                    v.fx_grit = grit / 100.0;
                }
                ui.checkbox(&mut v.fx_radio, super::i18n::s("Radio / walkie-talkie sound"));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.audio.voice_name).hint_text(super::i18n::s("Name your voice")).char_limit(24).desired_width(180.0));
                    if ui.add_enabled(!self.audio.voice_name.trim().is_empty() && v.my_voices.len() < 20, egui::Button::new(super::i18n::s("Save as my voice"))).clicked() {
                        let mv = aimjuster::core::voice::MyVoice::from_prefs(&self.audio.voice_name, &v);
                        v.my_voices.retain(|x| x.name != mv.name);
                        v.my_voices.push(mv);
                        self.audio.voice_name.clear();
                    }
                });
            }
            if v.fx != VoiceFx::Off {
                let mut mix = v.fx_mix * 100.0;
                if slider(ui, "Effect amount", &mut mix, 0.0..=100.0, "%") {
                    v.fx_mix = mix / 100.0;
                }
            }
            ui.label(RichText::new(super::i18n::t("Turn on \"Hear yourself\" below to try it. Some games' rules forbid voice changers in ranked voice chat: check before you use it there.")).size(11.5).color(FAINT()));
        });
        ui.add_space(12.0);

        // ---------------------------------------------------------------- mic check
        card(ui, "Mic check", |ui| {
            ui.checkbox(&mut v.monitor, super::i18n::s("Hear yourself (use headphones, or you'll hear an echo)"));
            ui.add_enabled_ui(v.monitor, |ui| {
                slider(ui, "Level", &mut v.monitor_db, -40.0..=6.0, " dB");
            });
            ui.add_space(4.0);
            ui.add_enabled_ui(running, |ui| {
                ui.horizontal(|ui| {
                    let recording = self.audio.rec_at.map(|t| now - t < 5.2).unwrap_or(false);
                    if recording {
                        let left = 5.0 - (now - self.audio.rec_at.unwrap_or(now));
                        ui.label(RichText::new(format!("{} {:.0} s", super::i18n::t("Recording… talk now:"), left.max(0.0))).color(acc));
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                    } else if primary(ui, "Record 5 seconds", acc).clicked() {
                        if let Some(e) = &self.audio.engine {
                            e.start_recording();
                            self.audio.rec_at = Some(now);
                        }
                    }
                    if self.audio.rec_at.is_some() && !recording {
                        if secondary(ui, "▶ Before (raw)").clicked() {
                            if let Some(e) = &self.audio.engine {
                                e.play_recording(false);
                            }
                        }
                        if secondary(ui, "▶ After (clean)").clicked() {
                            if let Some(e) = &self.audio.engine {
                                e.play_recording(true);
                            }
                        }
                    }
                });
            });
            if !running {
                ui.label(RichText::new(super::i18n::t("Start your clean microphone to record.")).size(12.0).color(DIM()));
            }
        });
        ui.add_space(12.0);

        // ---------------------------------------------------------------- push to talk
        card(ui, "Push to talk", |ui| {
            ui.horizontal(|ui| {
                for (p, name) in [(Ptt::Off, "Always on"), (Ptt::PushToTalk, "Push to talk"), (Ptt::PushToMute, "Push to mute")] {
                    if ui.selectable_label(v.ptt == p, super::i18n::s(name)).clicked() {
                        v.ptt = p;
                    }
                }
            });
            ui.add_enabled_ui(v.ptt != Ptt::Off, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(super::i18n::s("Key")).color(DIM()));
                    let label = if self.audio.capture_key { super::i18n::s("Press a key…") } else { vk_name(v.ptt_key) };
                    if ui.button(label).clicked() {
                        self.audio.capture_key = !self.audio.capture_key;
                    }
                    for (vk, n) in [(0x05u32, "Mouse 4"), (0x06, "Mouse 5")] {
                        if ui.selectable_label(v.ptt_key == vk, super::i18n::s(n)).clicked() {
                            v.ptt_key = vk;
                            self.audio.capture_key = false;
                        }
                    }
                    let held = self.audio.engine.as_ref().and_then(|e| e.shared.talking_key.lock().ok().map(|k| *k)).unwrap_or(false);
                    if running {
                        ui.label(RichText::new(if held { super::i18n::s("held") } else { super::i18n::s("released") }).color(if held { GOOD } else { FAINT() }));
                    }
                });
                if self.audio.capture_key {
                    if let Some(k) = ui.ctx().input(|i| i.events.iter().find_map(|e| match e {
                        egui::Event::Key { key, pressed: true, .. } => Some(*key),
                        _ => None,
                    })) {
                        if let Some(vk) = vk_of(k) {
                            v.ptt_key = vk;
                        }
                        self.audio.capture_key = false;
                    }
                }
            });
            ui.label(RichText::new(super::i18n::t("Works while a game has focus: AimJuster only reads whether the key is held, it never sends anything to the game.")).size(11.5).color(FAINT()));
        });
        ui.add_space(12.0);

        // ---------------------------------------------------------------- mixer
        card(ui, "App volume mixer", |ui| {
            if now - self.audio.mixer_at > 0.5 {
                self.audio.mixer = mixer::list().unwrap_or_default();
                self.audio.mixer_at = now;
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
            if self.audio.mixer.is_empty() {
                ui.label(RichText::new(super::i18n::t("No app is playing sound on your default output right now.")).color(DIM()));
            }
            let rows = self.audio.mixer.clone();
            egui::Grid::new("mixer").num_columns(4).spacing([14.0, 6.0]).show(ui, |ui| {
                for r in rows {
                    ui.label(&r.name);
                    let mut vol = r.volume * 100.0;
                    if ui.add(egui::Slider::new(&mut vol, 0.0..=100.0).suffix("%").show_value(true)).changed() {
                        let _ = mixer::set(&r.name, Some(vol / 100.0), None);
                    }
                    let mut m = r.muted;
                    if ui.checkbox(&mut m, super::i18n::s("mute")).changed() {
                        let _ = mixer::set(&r.name, None, Some(m));
                    }
                    let (bar, _) = ui.allocate_exact_size(vec2(80.0, 6.0), Sense::hover());
                    ui.painter().rect_filled(bar, 3.0, see_through(TEXT(), 0.1));
                    let mut f = bar;
                    f.set_width(bar.width() * r.peak.clamp(0.0, 1.0));
                    ui.painter().rect_filled(f, 3.0, acc);
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
            ui.checkbox(&mut v.duck, super::i18n::s("Turn other apps down while this app plays sound (ducking):"));
            ui.add_enabled_ui(v.duck, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut v.duck_app).desired_width(160.0));
                    slider(ui, "by", &mut v.duck_db, -40.0..=-3.0, " dB");
                });
                let ducking = self.audio.ducker.as_ref().map(|d| d.active.load(std::sync::atomic::Ordering::Relaxed)).unwrap_or(false);
                ui.label(RichText::new(if ducking { super::i18n::s("Ducking now") } else { super::i18n::s("Waiting for it to play sound") }).size(12.0).color(if ducking { GOOD } else { FAINT() }));
            });
        });
        ui.add_space(12.0);

        // ---------------------------------------------------------------- device switch
        card(ui, "Output device switch", |ui| {
            let current = mixer::default_output().unwrap_or_default();
            ui.label(RichText::new(format!("{} {current}", super::i18n::t("Now playing on:"))).color(DIM()));
            let wins = self.audio.outputs_win.clone();
            ui.horizontal(|ui| {
                ui.label("A");
                combo(ui, "swap-a", &mut v.swap_a, &wins, "");
            });
            ui.horizontal(|ui| {
                ui.label("B");
                combo(ui, "swap-b", &mut v.swap_b, &wins, "");
            });
            ui.horizontal(|ui| {
                if primary(ui, "Switch now", acc).clicked() {
                    let target = if current == v.swap_a { v.swap_b.clone() } else { v.swap_a.clone() };
                    match mixer::set_default_output(&target) {
                        Ok(()) => self.audio.msg = Some((format!("{} {target}", super::i18n::t("Now playing on:")), GOOD)),
                        Err(e) => self.audio.msg = Some((e, BAD)),
                    }
                }
                ui.label(RichText::new(super::i18n::t("Shortcut: Ctrl+Shift+A (change it in Settings → Shortcuts).")).size(11.5).color(FAINT()));
            });
        });
        ui.add_space(12.0);

        // ---------------------------------------------------------------- game audio EQ
        card(ui, "Game audio EQ (footsteps)", |ui| {
            ui.label(RichText::new(super::i18n::t("Make footsteps or voices stand out. Set your game's sound output to a second virtual device, pick it here as the input and your headphones as the output; AimJuster passes it through the EQ (about 20 ms).")).color(DIM()));
            ui.horizontal_wrapped(|ui| {
                for g in GameEq::ALL {
                    if ui.selectable_label(v.game_eq == g, super::i18n::s(g.name())).clicked() {
                        v.game_eq = g;
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new(super::i18n::s("Game sound comes in on")).color(DIM()));
                combo(ui, "geq-in", &mut v.game_input, &ins, "");
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new(super::i18n::s("Play it on")).color(DIM()));
                combo(ui, "geq-out", &mut v.game_output, &outs, "");
            });
            ui.horizontal(|ui| {
                if self.audio.game.is_none() {
                    if primary(ui, "Start the EQ", acc).clicked() {
                        let shared = Arc::new(Mutex::new(VoicePrefs { game_eq_on: true, ..v.clone() }));
                        match GameEqEngine::start(&v.game_input, &v.game_output, shared.clone()) {
                            Ok(g) => {
                                v.game_eq_on = true;
                                self.audio.game = Some(g);
                                self.audio.game_prefs = Some(shared);
                            }
                            Err(e) => self.audio.msg = Some((e, BAD)),
                        }
                    }
                } else if secondary(ui, "Stop the EQ").clicked() {
                    self.audio.game = None;
                    self.audio.game_prefs = None;
                    v.game_eq_on = false;
                }
            });
        });
        self.audio_apply(v);
    }

    /// Settings → Shortcuts: swap the output device (A ↔ B).
    pub fn audio_swap(&mut self) {
        let v = &self.settings.voice;
        if v.swap_a.is_empty() || v.swap_b.is_empty() {
            self.toast("Pick devices A and B on the Audio page first.", WARN);
            return;
        }
        let current = mixer::default_output().unwrap_or_default();
        let target = if current == v.swap_a { v.swap_b.clone() } else { v.swap_a.clone() };
        match mixer::set_default_output(&target) {
            Ok(()) => self.toast(format!("{} {target}", super::i18n::t("Now playing on:")), GOOD),
            Err(e) => self.toast(e, BAD),
        }
    }
}
