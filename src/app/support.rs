// SPDX-License-Identifier: MIT
//! Help & support: a searchable FAQ (grouped, each answer opens on click) and the ways to get
//! help: the Discord server first, a bug report on GitHub, and "copy my system info" so a helper
//! sees your version and setup without you typing it.

use super::theme::*;
use super::App;
use egui::RichText;

pub const FAQ: &[(&str, &[(&str, &str)])] = &[
    ("Getting started", &[
        ("What does AimJuster do?", "It measures where your flicks land in every direction and builds a profile that cancels your steady overshoot, then trains your aim in a 3D room that turns exactly like your game, with levels for six games, movement, tracking and Minecraft practice."),
        ("Do I need an account?", "No. Everything works as a guest and stays on your PC. An account only adds online features (profile, friends, chat, the friends league) and can be made later."),
        ("Where are my settings and rounds saved?", "In AimJuster's data folder on your PC (Windows: %APPDATA%\\AimJuster). Settings → Save & share your settings exports everything into one file you can import on another PC."),
        ("How do I see the tour or the setup again?", "Settings → Sound, rumble and effects → Replay the tour, or Run the quick setup again."),
    ]),
    ("Aim and sensitivity", &[
        ("Calibration says a correction \"wouldn't help\". Is that bad?", "No: it means your error isn't steady enough in one direction to correct, so AimJuster refuses to change anything rather than guess. Train a little and calibrate again later."),
        ("Does AimJuster change my in-game sensitivity?", "Never by itself. The Apply page shows the numbers and writes your profile only to the mouse driver you pick, when you press the button."),
        ("How do I convert my sensitivity between games?", "Open the Sensitivity page: pick both games and your DPI and it converts hip-fire and zoomed sensitivity, and matches a new mouse to your old one."),
    ]),
    ("Training", &[
        ("How are scores and stars worked out?", "100 points means par for that target size and distance (Fitts's law), so a star means the same on every level: 55 for one star, 85 for two, 105 for three."),
        ("Why did my shot count as a miss in a movement round?", "Movement rounds count shots only once you've nearly stopped, like real counter-strafing: tap the opposite key, then click. The speed meter turns green when you're still enough."),
        ("Why should I train at my game's sensitivity?", "Muscle memory is the distance your hand moves for a turn. Set your game, DPI and sensitivity in the quick setup and every round turns exactly like your game."),
        ("Is the Minecraft 1v1 a real Minecraft server?", "No, it runs inside AimJuster with Minecraft 1.8's reach, knockback, sprint-hit and w-tap rules, so you can practise anywhere."),
    ]),
    ("Ranked, levels and rewards", &[
        ("How does ranked work?", "Play 5 placement matches to get a division (Iron 1 up to Sharpshooter 5 from placements). After that, every match compares your score with what your division expects: beat it and you gain rank points (RP), fall short and you lose some. 100 RP is a division; there are 9 tiers of 5 divisions, Iron 1 to Grandmaster 5."),
        ("What is the shield after a promotion?", "Right after you move up a division, one bad match can't drop you straight back down: it takes your RP to 0 instead. The next loss counts normally."),
        ("How do I get XP and levels?", "Every round gives XP: more for a good score, stars, a new best, ranked matches, the daily challenge, your first round of the day, a running streak and finished daily quests. Levels get a little longer each time."),
        ("How does the day streak work?", "Train at least one round a day to keep it. Every 7 days in a row earns a freeze (up to 2): a freeze saves your streak for one missed day."),
        ("What are daily quests?", "Three small goals a day (the same for everyone on that date), like playing 3 rounds or getting 2 stars. Each one gives extra XP when you finish it."),
        ("What is a challenge code?", "After a round, Challenge a friend gives a code like AJ1-.... Your friend pastes it on the Training path page and plays exactly the same round (the same targets) to beat your score. It's just for fun: codes never count toward ranked."),
    ]),
    ("Audio, microphone and soundboard", &[
        ("How do I get the clean microphone into Discord and games?", "On Audio & microphone press Install VB-CABLE for me (or install it from vb-audio.com), restart your PC, press Set it up for me, then pick \"CABLE Output\" as the microphone in Discord and your games."),
        ("Is VB-CABLE safe? Why can't AimJuster make its own virtual microphone?", "VB-CABLE is free, used by most streamers and AimJuster checks its installer is signed by VB-Audio before running it. Windows only loads a new microphone through a signed audio driver, which is why AimJuster uses VB-CABLE instead of its own."),
        ("How do I use the soundboard?", "Open Soundboard, add sounds (MP3, WAV, OGG, FLAC, or the sound from an MP4 / MOV / M4A video), trim them, give each one a key and press Start the soundboard. Sounds go into your microphone (others hear them) and your headphones."),
        ("My soundboard key doesn't work in my game.", "Keys are Windows hot keys: if another program already uses that key, AimJuster tells you. A bound key goes to the soundboard instead of the game, so use keys you don't play with, like Ctrl + a number, the numpad or F13-F24."),
        ("Can I make my own voice?", "Yes: pick Custom in the voice changer, set pitch, robot, echo, grit and the radio sound, name it and press Save as my voice. Your voices show under My voices; right-click one to delete it."),
        ("Does the footsteps EQ work with Bluetooth headphones?", "Yes. It converts any sample format and rate, so Bluetooth headsets work. The game's sound has to come in through a second device (for example a second virtual cable) that you pick as the game sound input."),
    ]),
    ("Profile and sharing", &[
        ("Can I use my own picture or a GIF?", "Yes: Profile → Edit profile → Upload a picture or GIF (or drop it on the window). PNG, JPEG, GIF and WebP work, and animated GIFs and WebPs play. Videos aren't supported; turn the clip into a GIF first."),
        ("How do I change my name?", "Signed in: Profile → Edit profile → Name → Change name, once every 30 days. As a guest you can change it any time."),
        ("What is my Aim DNA?", "Your aim style read from the rounds you've played: six traits and an archetype (like The Sniper or The Tracker). Open it from the results screen or your profile and press Save image to get a picture you can post."),
        ("What does 3D hover do and can I turn it off?", "Cards lift and the charts and banner lean toward your mouse. Turn it off in Settings (it's also off with Fewer animations)."),
    ]),
    ("Fair play and anti-cheat", &[
        ("Can AimJuster get me banned?", "AimJuster never reads a game's memory or screen, never aims or shoots for you and never presses keys in a game; its keyboard features switch off while a kernel anti-cheat game runs. Raw Accel is a Microsoft-signed driver many players use. Only AimJuster Driver needs Windows test-signing mode, which anti-cheat games refuse: leave it off if you play those."),
        ("Why is there no aim assist or recoil control?", "Those play the game for you and break every game's rules. AimJuster only measures and trains your own hand."),
    ]),
    ("Accounts and privacy", &[
        ("What does AimJuster send over the internet?", "As a guest: only the update check (can be turned off on the About page) and the connection test when you press it. Signed in: your account and profile data to AimJuster's account server. No tracking, no ads."),
        ("How is my password kept?", "Only the account server sees it (stored hashed). AimJuster keeps a sign-in token, encrypted with Windows' own protection."),
        ("How do I delete my account?", "Settings → Account → Delete my account. Type your username to confirm: your profile, friends, messages and pictures are removed for good. Your training stays on this PC."),
    ]),
    ("Troubleshooting", &[
        ("The app feels slow on my PC.", "Settings → Look and feel → Performance mode turns off everything that moves on its own."),
        ("My mouse isn't recognised.", "Settings → Your devices → Look again, then move the mouse. If it's still unknown, find it in the A–Z list; everything works without it being recognised."),
        ("I hear no sounds.", "Settings → Sound, rumble and effects: check Sounds is on and the volume, and that Windows isn't muting AimJuster in the volume mixer."),
        ("An update failed.", "If your antivirus is still checking the new version, try again later. Otherwise download the newest version from GitHub and run it: your settings stay in the data folder. Tell us in Discord so it gets fixed."),
    ]),
];

/// A few lines for a helper: version, system, language, design (no names or paths).
pub fn system_info(app: &App) -> String {
    let os = if cfg!(windows) { "Windows" } else if cfg!(target_os = "macos") { "macOS" } else { "Linux" };
    format!(
        "AimJuster {}\nSystem: {os} ({})\nLanguage: {}\nDesign: {}\nGame: {} · DPI {:.0} · sens {}\nAccount: {:?}",
        aimjuster::APP_VERSION,
        std::env::consts::ARCH,
        app.settings.layout.lang,
        app.settings.design.design.name(),
        app.settings.game_id,
        app.settings.dpi,
        app.settings.game_sens,
        app.settings.account_mode,
    )
}

impl App {
    pub fn page_support(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Help & support", "Answers to common questions, and real people on Discord when you need more.");
        card(ui, "Get help", |ui| {
            ui.label(RichText::new(super::i18n::t("The fastest help is the Discord server: ask in the support channel, share clips, find people who play your game.")).color(DIM()));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if primary(ui, "Join the Discord", acc).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(aimjuster::DISCORD_URL));
                }
                if secondary(ui, "Report a bug on GitHub").clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(format!("{}/issues/new", aimjuster::REPO_URL)));
                }
                if secondary(ui, "Copy my system info").on_hover_text(super::i18n::t("Version, system, language and design, to paste into your message. No names or paths.")).clicked() {
                    let info = system_info(self);
                    ui.ctx().copy_text(info);
                    self.toast("Copied: paste it into your message.", GOOD);
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui.link(super::i18n::t("FrSpeefe's links")).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(aimjuster::SOCIALS_URL));
                }
                ui.label(RichText::new("·").color(FAINT()));
                if ui.link(super::i18n::t("Support AimJuster on 4Fund")).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(aimjuster::DONATE_URL));
                }
                ui.label(RichText::new("·").color(FAINT()));
                if ui.link(super::i18n::t("Security problem? Report it privately")).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(format!("{}/security", aimjuster::REPO_URL)));
                }
            });
        });
        ui.add_space(12.0);
        card(ui, "Questions and answers", |ui| {
            let search_id = egui::Id::new("faq-search");
            let mut q: String = ui.ctx().data(|d| d.get_temp(search_id)).unwrap_or_default();
            ui.add(egui::TextEdit::singleline(&mut q).hint_text(super::i18n::s("Search the answers")).desired_width(320.0));
            ui.ctx().data_mut(|d| d.insert_temp(search_id, q.clone()));
            let ql = q.to_lowercase();
            let mut shown = 0;
            for (group, items) in FAQ {
                let hits: Vec<_> = items
                    .iter()
                    .filter(|(qq, a)| ql.is_empty() || super::i18n::t(qq).to_lowercase().contains(&ql) || super::i18n::t(a).to_lowercase().contains(&ql) || qq.to_lowercase().contains(&ql))
                    .collect();
                if hits.is_empty() {
                    continue;
                }
                ui.add_space(8.0);
                ui.label(RichText::new(super::i18n::t(group).to_uppercase()).size(11.5).strong().color(acc));
                for (qq, a) in hits {
                    shown += 1;
                    egui::CollapsingHeader::new(RichText::new(super::i18n::t(qq)).size(14.0))
                        .id_salt(("faq", qq))
                        .default_open(!ql.is_empty())
                        .show(ui, |ui| {
                            ui.label(RichText::new(super::i18n::t(a)).color(DIM()));
                        });
                }
            }
            if shown == 0 {
                ui.add_space(6.0);
                ui.label(RichText::new(super::i18n::t("Nothing found. Ask on Discord: someone will know.")).color(DIM()));
                if secondary(ui, "Ask on Discord").clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(aimjuster::DISCORD_URL));
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faq_has_answers_and_no_empty_entries() {
        let n: usize = FAQ.iter().map(|g| g.1.len()).sum();
        assert!(n >= 20);
        for (_, items) in FAQ {
            for (q, a) in *items {
                assert!(q.ends_with('?') || q.ends_with('.'), "{q}");
                assert!(a.len() > 30, "{q}");
            }
        }
    }
}
