// SPDX-License-Identifier: MIT
//! Tutorials: the narrated video tour and short step-by-step guides for every part of AimJuster,
//! each with a button that takes you to the right page.

use super::theme::*;
use super::{App, Page};
use egui::RichText;

/// The narrated video tour (English voice, subtitles): shipped next to AimJuster.exe, and as a
/// download on the release page for copies without it.
pub const VIDEO_FILE: &str = "AimJuster-video-tour.mp4";

/// The video next to the program, if it's there.
pub fn video_path() -> Option<std::path::PathBuf> {
    let p = std::env::current_exe().ok()?.parent()?.join(VIDEO_FILE);
    p.is_file().then_some(p)
}

/// Play the video tour in the PC's video player (or open its download).
pub fn open_video(ctx: &egui::Context) {
    match video_path() {
        Some(p) => {
            #[cfg(windows)]
            let _ = std::process::Command::new("explorer").arg(&p).spawn();
            #[cfg(not(windows))]
            ctx.open_url(egui::OpenUrl::new_tab(format!("file://{}", p.display())));
        }
        None => ctx.open_url(egui::OpenUrl::new_tab(format!("{}/releases/latest/download/{VIDEO_FILE}", aimjuster::REPO_URL))),
    }
}

/// (title, who it's for / what you get, steps, page to open, button)
pub const GUIDES: &[(&str, &str, &[&str], Page, &str)] = &[
    ("Set up in 2 minutes", "The first thing to do: your game, mouse and PC.", &[
        "Open Settings and run the quick setup: pick your game, your mouse DPI and your in-game sensitivity.",
        "Let Low delay check your PC (power plan, Game Mode, mouse acceleration, USB sleep).",
        "Play one round on the Training path to feel your sensitivity in the 3D room.",
    ], Page::Settings, "Open Settings"),
    ("Training path and skills", "Get better step by step, with stars and a plan.", &[
        "Start the Training path at chapter 1; earn stars to open the next level (three stars = you beat par).",
        "Skills training has exercises per skill (flicking, tracking, precision…) and per game.",
        "After every round the results screen shows your hits, accuracy, points and what to train next.",
    ], Page::Training, "Open the Training path"),
    ("Ranked, levels and streak", "Climb from Iron 1 to Grandmaster 5.", &[
        "Open Ranked and play 5 placement matches to get your division.",
        "Every match after that moves your rank points; 100 RP is a division, and a promotion comes with a one-match shield.",
        "Every round gives XP and levels; train every day to grow your streak and finish the daily quests.",
    ], Page::Rank, "Open Ranked"),
    ("Calibrate your aim", "Fix the steady part of your aim error, in every game.", &[
        "Calibrate: flick to about 100 targets in 16 directions.",
        "Verify with a blind A/B round that the correction really helps.",
        "Apply: AimJuster writes it to the Raw Accel mouse driver (or gives you the numbers for your game).",
    ], Page::Calibrate, "Open Calibrate"),
    ("A clean microphone for Discord and games", "AI noise removal and a virtual microphone (Windows).", &[
        "On Audio & microphone press Install VB-CABLE for me and answer Windows' prompt; restart your PC.",
        "Press Set it up for me: it checks the cable with test tones, then measures your room and your voice.",
        "In Discord and your games pick \"CABLE Output\" as the microphone.",
    ], Page::Audio, "Open Audio"),
    ("Soundboard", "Play sounds into voice chat with a key.", &[
        "Open Soundboard and add sounds: MP3, WAV, OGG, FLAC, or the sound from a video.",
        "Trim each sound, set its volume and give it a key (Ctrl + a number or the numpad work best).",
        "Press Start the soundboard: your keys work while you play.",
    ], Page::Soundboard, "Open the Soundboard"),
    ("Voice changer and your own voices", "17 voices, plus voices you make yourself.", &[
        "On Audio & microphone pick a voice in the Voice changer and turn on Hear yourself to try it.",
        "Pick Custom to make your own: pitch, robot, echo, grit and a radio sound.",
        "Name it and press Save as my voice; it stays under My voices.",
    ], Page::Audio, "Open Audio"),
    ("Your profile, Aim DNA and challenges", "Make it yours and share it.", &[
        "Profile → Edit profile: your own picture or GIF, a banner, links, favourite games and the stats you show.",
        "My Aim DNA card shows your aim style; Save image and post it.",
        "After a round, copy your challenge code and send it to a friend to beat.",
    ], Page::Profile, "Open your profile"),
    ("Footsteps EQ", "Hear footsteps clearer in your games (Windows).", &[
        "Send the game's sound to a second device (for example a second virtual cable) in Windows' app volume settings.",
        "On Audio & microphone pick that device as the game sound input and your headphones (Bluetooth works) as output.",
        "Turn on the footsteps EQ and pick a preset.",
    ], Page::Audio, "Open Audio"),
    ("Minecraft practice", "Bridging and 1v1 with Minecraft's movement.", &[
        "Skills training → Minecraft: bridging on Minecraft's movement rules (sneak, jump, sprint).",
        "The 1v1 uses 1.8 reach and knockback against a bot.",
        "Set your game to Minecraft in Calibrate for the exact feel; drop your own skin on the window.",
    ], Page::Skills, "Open Skills training"),
];

impl App {
    pub fn page_tutorials(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Tutorials", "Short guides for every part of AimJuster. Each one ends with a button that takes you there.");
        card(ui, "Video tour", |ui| {
            ui.label(RichText::new(super::i18n::t("AimJuster in 75 seconds")).font(strong_font(18.0)));
            ui.label(RichText::new(super::i18n::t("A narrated tour of the whole app · English, with subtitles")).color(DIM()));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if primary(ui, "▶  Watch the video", acc).clicked() {
                    open_video(ui.ctx());
                }
                if secondary(ui, "Join the Discord").clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(aimjuster::DISCORD_URL));
                }
            });
        });
        ui.add_space(10.0);
        let mut go: Option<Page> = None;
        let guides: Vec<_> = GUIDES.iter().filter(|g| g.3.available()).collect();
        for pair in guides.chunks(2) {
            ui.columns(2, |cols| {
                for (c, (title, about, steps, page, button)) in cols.iter_mut().zip(pair) {
                    card(c, title, |ui| {
                        ui.label(RichText::new(super::i18n::t(about)).size(12.5).color(DIM()));
                        ui.add_space(4.0);
                        for (i, st) in steps.iter().enumerate() {
                            ui.horizontal_top(|ui| {
                                let (r, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
                                ui.painter().circle_filled(r.center(), 10.0, see_through(acc, 0.18));
                                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("{}", i + 1), egui::FontId::proportional(12.0), acc);
                                ui.add(egui::Label::new(RichText::new(super::i18n::t(st)).size(13.0)).wrap());
                            });
                        }
                        ui.add_space(4.0);
                        if secondary(ui, button).clicked() {
                            go = Some(*page);
                        }
                    });
                }
            });
            ui.add_space(8.0);
        }
        if let Some(p) = go {
            self.page = p;
            self.scroll_frac = Some(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_guide_has_steps() {
        for g in super::GUIDES {
            assert!(g.2.len() >= 2, "{}", g.0);
            assert!(!g.4.is_empty());
        }
    }
}
