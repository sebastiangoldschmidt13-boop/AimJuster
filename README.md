<p align="center">
  <img src="docs/banner.png" alt="AimJuster v1.0.0 by FrDevSpeefe" width="100%">
</p>

<p align="center">
  <img src="assets/icon-256.png" alt="AimJuster icon" width="96"><br>
  <b>AimJuster</b> · measure your aim, fix your mouse, everywhere<br>
  <sub>Windows 10 / 11 · Linux and macOS (preview) · free and open source (MIT) · made by FrDevSpeefe</sub>
</p>

<p align="center">
  <a href="LICENSE"><img alt="Licence: MIT" src="https://img.shields.io/badge/licence-MIT-2ea44f"></a>
  <img alt="Version 1.0.0" src="https://img.shields.io/badge/version-1.0.0-40e0d0">
  <img alt="Windows, Linux, macOS" src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-0078d4">
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/actions/workflows/build.yml"><img alt="Build" src="https://github.com/sebastiangoldschmidt13-boop/AimJuster/actions/workflows/build.yml/badge.svg"></a>
  <img alt="Rust" src="https://img.shields.io/badge/made%20with-Rust-b7410e">
</p>

AimJuster measures where your flicks really land in every direction and how your error changes
with speed, then puts the fix into your mouse driver, so it works in every game and on the
desktop. It comes with its own speed curve editor, a 3D flick test, a sensitivity finder, a key
layout for any keyboard and mouse, controller tools and overlays for streaming.

**No cheats, ever:** AimJuster never reads or changes a game. Everything works on your own mouse,
keyboard and controller input, like any mouse setting.

## Download

Everything is on the [latest release](https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/latest) page.

| System | One-click download | Also there |
|---|---|---|
| **Windows 10 / 11** | `AimJuster-v1.0.0-windows-x64.exe` | `.zip` with licence and readme |
| **Linux** (x64, preview) | `aimjuster_1.0.0_amd64.deb` (Ubuntu, Mint, Debian, Pop!_OS…) | `.tar.gz` for any distribution |
| **macOS 11+** (Apple Silicon and Intel, preview) | `AimJuster-v1.0.0-macos-universal.dmg` | `.zip` |

**Windows:** start the `.exe` and press **Install**. That's it: AimJuster installs (desktop and
Start-menu shortcuts, no admin rights), opens, and also installs Raw Accel, the free,
Microsoft-signed mouse driver that carries your settings into games, if you leave that box ticked.
Windows asks for permission once for Raw Accel; restart afterwards. The exe isn't code-signed yet,
so SmartScreen may say "Windows protected your PC": press **More info → Run anyway**.

**Linux:** double-click the `.deb` and press **Install** in your software centre (or
`sudo apt install ./aimjuster_1.0.0_amd64.deb`). Other distributions: unpack the `.tar.gz` and run
`install.sh` (app menu entry, no sudo), or run `./aimjuster` directly.
For exact mouse counts AimJuster reads `/dev/input`, which needs the `input` group
(`sudo usermod -aG input $USER`, then log out and in). That lets programs you run read input
devices directly; without it AimJuster uses the window's own unaccelerated movement (X11 raw
motion or Wayland's relative pointer), which also works.

**macOS:** open the `.dmg` and drag AimJuster onto Applications. It isn't notarized by Apple, so
open it the first time with right-click → **Open** (macOS 15+: System Settings → Privacy &
Security → **Open Anyway**). Allow **Input Monitoring** when asked and restart AimJuster: it then
reads exact mouse counts before macOS pointer acceleration.

On Linux and macOS there is no mouse driver like Raw Accel, so AimJuster gives you the numbers to
set instead: your mouse's X/Y DPI and your game's sensitivity and vertical setting. The key layout,
overlays, controller page, game mode and flick curve are Windows-only. The Linux and macOS builds
are made and tested (unit tests, self-test, screenshot tour) on GitHub's machines but haven't been
tried by hand yet: please report anything that looks wrong.

Updating later: press **Check for updates** on the About page. On Windows, start the new version
and it replaces the installed one and keeps all your settings.

## What it does

| | |
|---|---|
| **Calibrate** | About 100 flicks in 16 directions. AimJuster reads raw mouse counts (not the cursor) and finds your steady overshoot per direction: overall, vertical, left, up, rotation. Only changes that win on flicks it never saw are kept. |
| **Find my best sensitivity** | One round of 60 targets mixes five sensitivities in shuffled order, then fits the one you aim best with (first-flick accuracy, time to click, hits), within what your mousepad allows. One click applies it. |
| **3D flick test** | A 3D room you look around in at your exact game sensitivity, with your preset and curve applied. Measures time to hit, first-click accuracy and error. |
| **Flick curve and AimJuster Curve** | Your own acceleration: calmer slow movement, faster flicks. Presets, a test that sets it up for you, a strength slider, or drag up to 12 points on the live graph. |
| **Hand tests** | Prove with your own hand that the driver really applies your direction values and your curve, speed by speed. |
| **Straight lines, distance correction** | Angle snapping for wobbly sweeps; an automatic correction when your short and long flicks differ. |
| **Mousepad** | One sweep measures your pad, or your mouse's true DPI when you know the pad's width, and checks that a 180° turn fits. |
| **Coach and blind check** | Drills for what holds you back, progress over time, and an A/B round that hides which profile is on. |
| **Game mode** | The right preset for the game in front, switched automatically; optional learning while you play. |
| **Key layout** | Any key or mouse side button: another key, nothing, a text, a shortcut or an AimJuster function, everywhere or per game. Live key display, heatmap, switch chatter test, clicks-per-second test. Ctrl+Alt+End pauses everything. |
| **Last input wins** | A/D and W/S like Snap Tap, for any keyboard; always off in CS2. |
| **Controller** | Xbox and PlayStation: live view, stick drift and range checks with the deadzone to set in your game, battery, rumble, button check. |
| **Input overlay** | Keys, mouse buttons, movement trail, controller and live stats in a corner or wherever you drag it; see-through on screen or as a window for OBS (green background for Chroma Key). |
| **Stats overlay** | Mouse polling rate, monitor refresh rate, ping, CPU / GPU / RAM, GPU and CPU-area temperature, clock, session time. |
| **App** | Install, start with Windows, tray, update check and update log, Check everything (every end-to-end test in one click), interface size. |

The full list of every change is in the [update log](CHANGELOG.md).

## Screenshots

| | |
|---|---|
| ![Home](docs/screenshots/01_home.jpg) | ![Results](docs/screenshots/04_results.jpg) |
| ![3D flick test](docs/screenshots/23_arena3d.jpg) | ![Flick curve](docs/screenshots/15_flick_curve.jpg) |
| ![AimJuster Curve](docs/screenshots/16b_aimjuster_curve.jpg) | ![Key layout](docs/screenshots/20_key_layout.jpg) |
| ![Extra tools](docs/screenshots/19_extra_tools.jpg) | ![Controller](docs/screenshots/21_controller.jpg) |
| ![Coach](docs/screenshots/12_coach.jpg) | ![About and update log](docs/screenshots/24_about_update_log.jpg) |

## Fair play and privacy

- AimJuster never reads or changes a game: no injection, no memory or screen reading, no aim assist
  that looks at targets, no triggerbot, no recoil control.
- Your corrections, curve and straight lines live in the mouse driver (Raw Accel), which applies the
  same fixed formulas everywhere, like any sensitivity setting.
- Keys are only sent for what you set yourself (remaps, shortcuts, texts). Texts and shortcuts never
  run in games or anything full-screen, last-input-wins is always off in CS2, and nothing runs in
  kernel anti-cheat games such as VALORANT.
- Input is read only where you ask for it: the trainer, the Key layout page, the overlays, and
  learning while you play if you turn it on. The overlays are their own windows; they never draw
  into a game.
- No network unless you ask: installing Raw Accel, checking for updates, and ping in the stats
  overlay. No telemetry, no account. Your data stays on your computer (`%APPDATA%\AimJuster`,
  `~/.config/AimJuster` on Linux, `~/Library/Application Support/AimJuster` on macOS).
- Check your game's or league's rules on mouse drivers and key remaps; Raw Accel is widely used, but
  rules differ.

## How accurate is it?

Tested with simulated players whose biases are **known**, with realistic motor noise, misfires,
range effects and polling from 125 Hz to 8 kHz, through the complete pipeline (raw reports →
parser → fit), on seeds never used while tuning, 60 players per row:

| Scenario | First-flick error: none → AimJuster → perfect profile |
|---|---|
| Typical players | 11.11% → **8.21%** → 7.98% |
| Quick length (48 flicks) | 9.96% → **8.23%** → 8.04% |
| Precision length (144 flicks) | 11.20% → **8.02%** → 7.99% |
| 125 Hz mice | 11.29% → **8.39%** → 8.37% |

On the developer's PC with Raw Accel 1.7.1, hand tests confirmed that the driver applies both the
direction values and the flick curve. Every number and test is in [docs/TESTING.md](docs/TESTING.md);
the feature-by-feature proof list is in [docs/FEATURES.md](docs/FEATURES.md).

## Honest limits

- Hardware settings (sensor DPI, polling rate, Rapid Trigger, key actuation, onboard lighting) live in
  your devices' own software. AimJuster measures them where it can and says so where it can't.
- A game's own FPS and exact CPU core temperatures can't be read without hooking into the game or a
  kernel driver that anti-cheats flag, so they aren't offered.
- Controllers are read and measured; what games receive from a controller stays as it is.
- Your brain adapts to any change: recalibrate every few weeks.
- AimJuster Driver (our own, in `driver/`) is built and tested but not yet Microsoft-signed, so
  normal Windows won't load it; Raw Accel gives the same result today.

## Report a bug or ask for a feature

Use the [bug report](https://github.com/sebastiangoldschmidt13-boop/AimJuster/issues/new?template=bug_report.yml)
or [feature request](https://github.com/sebastiangoldschmidt13-boop/AimJuster/issues/new?template=feature_request.yml)
form. **Check everything** (Settings) gives a pass/fail list that helps a lot in a bug report.
Security problems: see [SECURITY.md](SECURITY.md). Contributions: see [CONTRIBUTING.md](CONTRIBUTING.md).

## Build from source

Rust 1.77 or newer. Windows is built with the GNU toolchain; Linux needs eframe's packages
(`sudo apt-get install libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev`).

```
cargo build --release
cargo test --release
target/release/aimjuster --selftest
```

`scripts/release.ps1` runs the tests and the self-test, builds the driver, and packages `dist/` on
Windows. `.github/workflows/build.yml` builds, tests and packages all three systems on every push;
a version tag (`v1.0.0`) also makes a draft release with every download. The whole release process is in
[docs/RELEASING.md](docs/RELEASING.md).
`aimjuster --help` lists the command-line checks (`--check-everything`, `--keyboard-check`,
`--rawaccel-check`, `--pad-check`, `--stats-check` and more).

```
src/core/   engine, no UI: profile maths, flick parser, fitting, curves, sensitivity finder,
            mousepad, keys, controller parsing, Raw Accel export, driver mirror, storage
src/app/    the window: pages, trainer, 3D test, overlays, raw input (Windows, Linux evdev,
            macOS IOKit), hooks, tray, setup
packaging/  Linux desktop entry and installer, macOS app bundle files
driver/     AimJuster Driver (ajdrv.sys): C source, tests, build and install scripts
docs/       testing report, feature list, screenshots
```

## Credits

Made by **FrDevSpeefe** · [socials](https://linktr.ee/FrSpeefe)

AimJuster is free. If it helps your aim, you can support it on [4Fund](https://4fund.com/z/FrDevSpeefe).

- [Raw Accel](https://github.com/RawAccelOfficial/rawaccel) by a1xd and contributors (MIT): the signed
  mouse driver AimJuster writes your settings into. AimJuster is an independent project.
- [egui / eframe](https://github.com/emilk/egui) (MIT or Apache-2.0), serde and dirs (MIT or Apache-2.0).
- Custom Curve is a separate paid product; AimJuster Curve is an independent implementation.

Details in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Licence

MIT © 2026 FrDevSpeefe. The whole project is MIT-licensed: the app, AimJuster Curve and AimJuster
Driver, code and docs. See [LICENSE](LICENSE).
