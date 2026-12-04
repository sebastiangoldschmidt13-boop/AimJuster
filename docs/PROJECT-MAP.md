# AimJuster project map

This is the whole project on one page: what it is, how it's built, where everything lives, and how
to get it back if something goes wrong. It covers a crash, a lost PC, or a hacked GitHub account.
Keep it current with every release (last update: 2026-12-01, 1.2.0 released).

## 1. What AimJuster is

AimJuster is a free, open-source aim tool for PC shooters. It runs on Windows, Linux and macOS and
is written in Rust with egui. It has four parts:

- **Calibrate**: it measures how your hand really flicks in each direction, then fits a
  per-direction sensitivity correction. A driver carries that correction into games (Raw Accel, or
  our own AimJuster Driver).
- **Train**: aim training in a 3D room. 1.2.0 adds a training path, skills, a daily challenge, an
  aim rank, a league, and stats.
- **Tools**: a flick curve (acceleration), per-game profiles (game mode), sensitivity conversion
  between games, keyboard remapping, a controller check, an input overlay, and a stats overlay.
- **Looks**: 11 designs, a crosshair editor with import and export to the games' codes, fonts, and
  a sidebar that can go left, right or top, or slide shut.

**Fair play is part of the product.** AimJuster never does any of these:
- aim assist toward targets, triggerbot, recoil control or gameplay macros;
- reading or writing game memory or the screen;
- sending input while an anti-cheat game runs.

Corrections are sensitivity only: the same kind of change a mouse driver makes.

| | |
|---|---|
| Owner | Sebastian (GitHub `sebastiangoldschmidt13-boop`) |
| Repository | https://github.com/sebastiangoldschmidt13-boop/AimJuster (public, MIT licence) |
| Local folder | `%USERPROFILE%\OneDrive\Área de Trabalho\projects\Rea\AimJuster` |
| Build output | `%USERPROFILE%\dev\adventrius-target` (outside OneDrive, so it doesn't sync) |
| Released versions | 1.0.0, 1.1.0, 1.1.1, 1.2.0 (each has its own release page, banner and log) |
| In progress | Nothing open. Known limits are in the 1.2.0 release notes |
| Next | 1.3.0: Sebastian has an idea he'll share after 1.2.0 |

## 2. Rules that must never be broken

1. **Fair play** (above). Anything that would act in a game for the player is out.
2. **Never push the `history` branch.** It holds the owner's private email. Commits use the
   no-reply address `255196850+sebastiangoldschmidt13-boop@users.noreply.github.com`.
3. **No secrets in the repository.** No keys, tokens or passwords, and no Supabase service key.
   Only the public "anon" key may ever ship in the app.
4. **Stage files by name** (never `git add -A`). `docs/research/` and work notes stay untracked
   unless chosen.
5. **The release order** (Sebastian, 2026-11-30):
   1. I test everything against the roadmap and polish it.
   2. Sebastian tests it and tells me what to fix.
   3. I fix it and test again.
   4. Only when he says so do I upload the version (tag, release page, banner, update log).
6. **Ask before** any download, install, driver install, test signing or `bcdedit`. Never turn off
   Memory Integrity. Never touch disk 0 partitions 6 and 7 (Linux dual boot).
7. **Publish releases from the draft's `releases/edit/untagged-…` link.** Publishing from
   `releases/edit/vX` made an empty duplicate once.

## 3. Rebuild from nothing

1. **Toolchain.**
   - Rust 1.96 with the **GNU** toolchain (`x86_64-pc-windows-gnu`).
   - MSYS2 at `C:\msys64` with MinGW binutils. Rust's bundled `dlltool` fails here without it.
   - Python 3, for `scripts/release_notes.py`.
2. **Clone.** Run `git clone https://github.com/sebastiangoldschmidt13-boop/AimJuster`. If GitHub
   is gone, use the local folder or any copy of it.
3. **Build** in PowerShell:
   ```powershell
   $env:CARGO_TARGET_DIR='%USERPROFILE%\dev\adventrius-target'
   powershell -ExecutionPolicy Bypass -File scripts\cargo.ps1 build --release
   ```
4. **Test.** Run `scripts\cargo.ps1 test --release`. About 150 unit tests should pass.
5. **Check end to end.** All of these run the real app:
   - `aimjuster --selftest`
   - `aimjuster --check-everything` (Windows)
   - `aimjuster --save-check <dir>`
   - `aimjuster --tour <dir>`: screenshots of every page.
     - Set `AIMJUSTER_HOME=<scratch folder>` so your real settings are never touched.
     - Set `AIMJUSTER_TOUR_FROM=44` to shoot only the 1.2.0 pages.
     - Set `AIMJUSTER_TOUR_DESIGN=Paper` to shoot in one design.
6. **The driver** (optional; Windows only loads it with test signing or once it's signed):
   - Run `driver\build.ps1`. Its harness passes 34/34.
   - Builds without `driver/build/ajdrv.sys` still work; they just don't carry the driver.
7. **CI.** `.github/workflows/build.yml` builds, tests and packages for Windows, Linux and macOS on
   every push. A `v*` tag also makes a draft release.

## 4. How the code is laid out

- `src/core/`: the engine. It has no UI code, so all of it is unit-tested: maths, fitting,
  profiles, scoring, saving.
- `src/app/`: the window (eframe/egui 0.29). It contains pages, input readers, drawing and tools.
- `src/main.rs`: command-line options, then the window.
- `driver/`: AimJuster Driver, a C kernel filter whose maths mirror `core/ajdriver.rs` bit for bit.

Dependencies are kept tiny on purpose: `eframe`, `egui`, `serde`, `serde_json`, `dirs`, and
`ab_glyph` (already used by egui; we call it to check font files). There is no image crate, no
HTTP crate and no chrono. PNG, SHA-256 and dates are written in-house.

### Core modules (`src/core`)

| File | What it does |
|---|---|
| profile.rs | The directional sensitivity profile and its exact transform |
| analysis.rs, calibrate.rs, fit.rs, methods.rs, linalg.rs | Turn recorded flicks into measurements and fit the profile |
| curve.rs | Automatic distance correction (speed-dependent gain) |
| flick.rs | Flick curve: speed-dependent sensitivity ("acceleration") |
| verify.rs | Blind A/B check with and without the profile |
| coach.rs | Finds the patterns behind aim errors and turns each into a fix |
| sensfind.rs | Sensitivity finder (mixed-sensitivity rounds) |
| sensconv.rs | Converts sensitivity between games, zoom/ADS matching, new-mouse matching |
| training.rs | 1.2.0 training: scenarios, scoring, stars, path, skills, rank, daily, league, progress file |
| games.rs | Games: in-game sensitivity to degrees per count |
| rawaccel.rs, ajdriver.rs | The two drivers: Raw Accel settings, and our driver's profile encoding |
| switcher.rs, ingame.rs, tune.rs | Game mode, learning from real games, auto-tune |
| keys.rs, pad.rs, mousepad.rs | Keyboard logic, controllers, mousepad measuring |
| crosshair.rs, crosshair_codes.rs, design.rs, icon.rs | Crosshair, game crosshair codes, designs, the app icon |
| store.rs | Settings, presets, sessions, backups, safe saving. Imports never take folder paths (Raw Accel folder, driver state stay as on this PC); network/relative folders dropped at load; session names sanitised |
| mcphys.rs | Minecraft Java movement rules at 20 TPS (walk/sprint/sneak/jump, edge clamp, reach 4.5, place delay), DDA raycast, block placing; unit-tested |
| sim.rs, bench.rs, rng.rs | Simulated players and the accuracy benchmark |
| png.rs, sha256.rs | Screenshots, and checking downloaded updates |

### Window modules (`src/app`)

| File | What it does |
|---|---|
| mod.rs | The window: sidebar (left, right or top; slides shut with Ctrl+B), page switching, saving |
| pages.rs | Most of the older pages (Home, Calibrate, Results, Apply, Settings, About…) |
| training_page.rs | Training path, Skills, Daily challenge, Aim rank, League, Stats & progress, exercise window |
| arena3d.rs | The 3D room: flick, tracking, laser (hold to fire), health targets, quickscope (right-click scope), movement (A/D strafe, shots count only when still, speed meter), the gun, the room look, the simulated player |
| mcbridge.rs, mcrender.rs | Minecraft bridging (Bridge 30, Speed 50, Free build), voxel drawing |
| mcduel.rs, mcskin.rs | Minecraft 1v1 with 1.8 knockback / sprint-hit / w-tap; 3D player model drawn from a 64×64 skin (your own, gray dummy, or the CHR-005 character) |
| gunsprites.rs, oppsprites.rs | Blender-rendered gun frames (9 guns, sword, block) carried in the exe |
| promo.rs | The rotating Home banner (slides drawn in code, links to Discord / Linktree / 4Fund / pages) |
| support.rs | Help & support: FAQ and the support links |
| shortcuts.rs | Rebindable app shortcuts (Settings.shortcuts holds only your changes) |
| profile.rs | Profile page (avatars and banners drawn in code; online profile read/saved via PostgREST) |
| onboard.rs | Shared motion for the welcome screen and quick setup |
| results.rs | The results screen after a round (tiles, rank, leaderboard) |
| lowdelay.rs | Settings → Low delay: power plan, Game Mode, GPU scheduling, pointer precision, USB sleep, and a ping / jitter / loss test (Windows ping.exe) |
| devices.rs, devices_db.rs | Device identifier (Raw Input, USB IDs, HID names) and the A–Z device database (assets/devices) |
| quicksetup.rs | The 5-step quick setup after the welcome screen |
| i18n.rs | 25 languages: English (UK) source, tables in assets/i18n/<code>.json; texts collected by scripts/i18n_strings.py |
| sens_page.rs | Sensitivity page |
| design_page.rs, colorwheel.rs, theme.rs | Designs, colours, fonts, the palette |
| appearance.rs | Layout card (sidebar side, slide shut), fonts (5 built in and your own), gun and hand |
| feedback.rs | Synth sounds (Windows PlaySound, no files), controller rumble, using the app with a controller |
| online.rs | Supabase Auth over curl (all secrets on stdin), sign up / in / refresh / out, reset password, DPAPI-saved sign-in, `--online-check` |
| account_page.rs | Welcome screen (sign in, create account, guest), Account card in Settings |
| icons.rs | The minimal line icons, drawn in code |
| trainer.rs, sensfind_ui.rs, mousepad_ui.rs | The calibration trainer and helpers |
| live.rs, tools.rs, driver_files.rs | Game mode, driver tools, the driver files inside the exe |
| keyboard.rs, layout_page.rs, inputmon.rs, overlay.rs, stats_overlay.rs, sysstats.rs | Keyboard features and overlays |
| pad.rs, pad_page.rs | Controllers |
| rawinput.rs | Raw mouse input (Windows WM_INPUT; Linux evdev; window fallback) |
| setup.rs, tray.rs, updates.rs, winsettings.rs | Install, tray, updates, Windows settings checks |
| tutorial.rs, tour.rs, checks.rs, changelog_ui.rs, charts.rs, home_quick.rs | Tutorial, screenshot tour, checks, update log |

## 5. Pages (sidebar order)

| Group | Pages |
|---|---|
| (top) | Home |
| TRAIN | Training path, Skills training, Calibrate |
| COMPETE | Aim rank, Daily challenge, League |
| ANALYZE | Stats & progress, Results, Coach, Verify |
| MOUSE | Apply, Sensitivity, Flick curve, Presets |
| INPUT DEVICES | Keyboard & mouse, Key layout, Controller |
| SETUP | Game mode, Extra tools, Design, Settings, About |

Linux and macOS hide the Windows-only pages: Flick curve, Keyboard & mouse, Key layout,
Controller, Extra tools and Game mode.

## 6. The training idea (1.2.0)

- **Rounds** run in the 3D room at the player's exact game sensitivity and field of view.
  - Flick rounds: N targets of a set size and distance.
  - Tracking rounds: a moving target held for a set time.
- **Score: 100 means "par"**, scaled from target size and distance.
  - Flick par time per target (Fitts's law): `0.25 + 0.12·log2(D/W + 1)` seconds.
  - Flick score: `100 · speed^0.8 · (0.4 + 0.6·accuracy) / (0.4 + 0.6·0.85)`.
  - Tracking score: `100 · on-target share / par share`.
- **Stars:** 55 or more is ★, 85 or more is ★★, 105 or more is ★★★.
- **Training path:** 6 chapters of 7 levels (First flicks, Wider turns, Small targets, Every
  direction, Tracking, Mastery). A star on a level opens the next one.
- **Skills:** 20 cards with 3 difficulties each: flicking, clicking, switching, tracking,
  precision, wide flicks, vertical, reflex, laser tracking, health targets, quickscope, strafe &
  shoot, strafe tracking, six game cards (VALORANT, CS2, Overwatch 2, Apex Legends, Fortnite,
  Rainbow Six Siege) and Minecraft PvP; plus Minecraft bridging and the 1v1 card.
- **Aim rank:** your best scores on 4 fixed rounds, with tiers from Novice to Grandmaster.
- **Daily challenge:** the same seeded round for everyone, all day, with a streak.
- **League:** weekly. Points come from score plus a bonus per star. Reach the week's goal to move
  up; below the stay goal you move down. Signed in, a Friends table shows you and your real
  friends' points this week (no bots).
- **Stats:** best and last play, accuracy, time to hit, overshoot and undershoot (first clicks along
  the flick), a trend chart, and where first clicks land.

## 7. Saving (nothing may be lost)

- **Data folder:** `%APPDATA%\AimJuster`, or `data\` next to the exe when `portable.txt` is there.
- **Files:**
  - `settings.json`: settings, designs, crosshair, layout, drafts.
  - `presets/`, `sessions/`: calibration presets and saved sessions.
  - `training.json`: training progress.
  - `fonts/`: fonts you added.
- **Every save is safe:** write a temp file, flush it to disk, keep the old file as `.bak`, then
  rename. Reading falls back to `.bak`.
- **When saves happen:**
  - Settings are bundled during drags (0.4 s), then saved.
  - Saving also runs on exit, on hiding to the tray, and before an update.
- **Backups:** `--export-backup` / `--import-backup` carry settings, presets, sessions and training.

## 8. Releasing (summary of `docs/RELEASING.md`)

1. Bump `Cargo.toml`.
2. Add a CHANGELOG section `## vX (date)`.
3. Run `python scripts/release_notes.py vX`.
4. Update the README links and make `docs/banners/vX.png`.
5. **Wait for Sebastian's yes.**
6. Commit (no-reply email), tag `vX`, and push the tag.
7. CI makes a draft. Publish it from the `releases/edit/untagged-…` link.
8. Check the downloads (HTTP 206) and SHA256SUMS.
9. Run `--update-check` on the installed copy.

Poll CI on the public run page, not the API: unauthenticated API calls are limited to 60 an hour.

## 9. Online (Supabase free tier, project created 2026-11-30)

| | |
|---|---|
| Project | `AimJuster`, ref `hshcssiwdpkprootjzzu`, region eu-central-1 (Frankfurt), free plan ($0) |
| API URL | https://hshcssiwdpkprootjzzu.supabase.co (the publishable key may ship in the app; the service key never) |
| Database | `supabase/migrations/` in this repo is the source of truth: `20261130000000_init.sql` (tables, rules), `20261130000100_private_helpers.sql` and `20261130000200_security_hardening.sql` (server-set timestamps, report snapshots, reserved usernames) |
| Rebuild | Create a project and run the migration files in order (Supabase SQL editor or `supabase db push`) |

Tables: `profiles`, `friendships`, `blocks`, `round_tickets` (server only), `scores` (server writes only),
`profile_view_log` (server only), `groups`, `group_members`, `messages`, `reports`. Function
`leaderboard(scenario, period, limit)` returns the best score per player for today / week / month / all.
Every rule was tested on 2026-11-30 by a rolled-back test block (two test players):
- bad and duplicate usernames are refused;
- nobody can edit another profile, a counter or a score;
- strangers and blocked players can't message;
- the 6th message in 10 s is refused;
- logged-out visitors read only public data.

**Accounts in the app:**
- Sign up with username, email and password. The username goes in the sign-up metadata, and a
  database trigger makes the profile.
- Sign in with email and password.
- The refresh token is kept in `account.json`, encrypted with DPAPI on Windows. Each refresh hands
  out a new token, which is saved.
- Settings → Account signs out.

**Dashboard settings that live outside the repo (set by hand):**
- Auth → URL Configuration → Site URL: where the confirmation link lands.
- Auth → SMTP: a custom mail sender before release, because the built-in one only sends a few
  emails an hour.

**Still to build:**
- the Edge Functions `start-round` (hands out a ticket with the seed) and `submit-round` (replays
  the round from seed and input, checks it, writes the score);
- the sign-in screen and the online pages in the app;
- tamper tests with the REA tools.


- **Accounts:** sign in, sign up with username and password, or continue as a guest (guests aren't
  ranked). Passwords live only in Supabase Auth, never in AimJuster.
- **Social:** profiles, friends, teams and groups, and chat between friends or group members (with
  block, report, a word filter and rate limits).
- **Competition:** leaderboards for today, this week, this month and all time; the global aim rank.
- **Score protection:**
  - The server rebuilds each round from its seed, the recorded view path and the click times.
  - It recomputes the score and rejects inhuman input (reaction, speed, straightness, timing).
  - It allows one score per round id, with rate limits.
  - It gets tested against tampering with the REA tools (`06-Projects/REA`).
  - Honest limit: an open-source client can always be changed. The server check is what makes faked
    numbers fail.

## 10. If something goes wrong

| What happened | What to do |
|---|---|
| PC crashed or was lost | Clone from GitHub. Settings come back from an exported backup, or from `%APPDATA%\AimJuster` if the disk survived |
| GitHub account hacked | 1. Recover the account through GitHub support (2FA recovery codes). 2. Rotate any tokens. 3. Check the repository's commits and releases against the local folder and this map. 4. The local folder and the vault copy are the reference. Re-tag only from a checked commit |
| A release looks wrong | Each release has its own tag, banner (`docs/banners/vX.png`) and notes (`docs/RELEASE_NOTES_vX.md`). Rebuild the page with `release_notes.py` |
| Settings broken | The app reads `.bak` automatically. Otherwise import a backup |
| Lost the plan | `docs/ROADMAP-1.2.md` (what's asked and its status), this map, `CHANGELOG.md`, `docs/FEATURES.md` |

**Copies of this knowledge:**
- the GitHub repository;
- the local folder;
- the Obsidian vault note `06-Projects/GitHub/Projects/AimJuster.md`;
- Claude's memory note `aimjuster-project.md`.
