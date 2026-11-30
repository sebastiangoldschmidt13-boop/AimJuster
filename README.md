<p align="center">
  <img src="docs/banners/v1.1.1.png" alt="AimJuster v1.1.1 by FrDevSpeefe" width="100%">
</p>

<h1 align="center">
  <img src="assets/icon-256.png" alt="" width="72"><br>
  AimJuster
</h1>

<p align="center">
  <b>Measure your aim. Fix your mouse. Everywhere.</b><br>
  Directional aim calibration, your best sensitivity, your own flick curve and a 3D flick test,<br>
  for every game, with no cheats and nothing injected into games.
</p>

<p align="center">
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/sebastiangoldschmidt13-boop/AimJuster?style=flat-square&label=release&color=40e0d0"></a>
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/sebastiangoldschmidt13-boop/AimJuster/total?style=flat-square&color=40e0d0"></a>
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/actions/workflows/build.yml"><img alt="Build" src="https://img.shields.io/github/actions/workflow/status/sebastiangoldschmidt13-boop/AimJuster/build.yml?style=flat-square&label=build"></a>
  <a href="LICENSE"><img alt="MIT licence" src="https://img.shields.io/badge/licence-MIT-2ea44f?style=flat-square"></a>
  <img alt="Windows, Linux, macOS" src="https://img.shields.io/badge/Windows%20%C2%B7%20Linux%20%C2%B7%20macOS-0078d4?style=flat-square">
  <img alt="Made with Rust" src="https://img.shields.io/badge/made%20with-Rust-b7410e?style=flat-square">
</p>

<p align="center">
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/latest/download/AimJuster-v1.1.1-windows-x64.exe"><img alt="Download for Windows" src="https://img.shields.io/badge/Download-Windows%2010%20%2F%2011-0078d4?style=for-the-badge&logo=windows&logoColor=white"></a>
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/latest/download/aimjuster_1.1.1_amd64.deb"><img alt="Download for Linux" src="https://img.shields.io/badge/Download-Linux%20.deb-e95420?style=for-the-badge&logo=linux&logoColor=white"></a>
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/latest/download/AimJuster-v1.1.1-macos-universal.dmg"><img alt="Download for macOS" src="https://img.shields.io/badge/Download-macOS%20.dmg-111111?style=for-the-badge&logo=apple&logoColor=white"></a>
</p>

<p align="center">
  <a href="https://4fund.com/z/FrDevSpeefe"><img alt="Support on 4Fund" src="https://img.shields.io/badge/Support-4Fund-ff5e5b?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
  <a href="https://linktr.ee/FrSpeefe"><img alt="Socials" src="https://img.shields.io/badge/Socials-Linktree-43e660?style=for-the-badge&logo=linktree&logoColor=white"></a>
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/issues/new?template=bug_report.yml"><img alt="Report a bug" src="https://img.shields.io/badge/Report-a%20bug-d73a4a?style=for-the-badge&logo=github&logoColor=white"></a>
</p>

<p align="center">
  <img src="docs/screenshots/01_home.jpg" alt="AimJuster home screen" width="88%">
</p>

---

## Contents

[Download and install](#download-and-install) · [Features](#features) · [Screenshots](#screenshots) ·
[Windows, Linux, macOS](#what-works-where) · [Fair play and privacy](#fair-play-and-privacy) ·
[Accuracy](#how-accurate-is-it) · [FAQ](#faq) · [Build from source](#build-from-source) ·
[Support and credits](#support-and-credits)

## Download and install

Every download is on the **[latest release](https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/latest)** page,
with checksums in `SHA256SUMS.txt`.

| System | One click | Also there |
|:--|:--|:--|
| **Windows 10 / 11** | [`AimJuster-v1.1.1-windows-x64.exe`](https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/latest/download/AimJuster-v1.1.1-windows-x64.exe) | `.zip` with AimJuster Driver, licence and readme (the one-click install brings the driver too) |
| **Linux** x64 · *preview* | [`aimjuster_1.1.1_amd64.deb`](https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/latest/download/aimjuster_1.1.1_amd64.deb) (Ubuntu, Mint, Debian, Pop!_OS) | `.tar.gz` for any distribution |
| **macOS 11+** Apple Silicon and Intel · *preview* | [`AimJuster-v1.1.1-macos-universal.dmg`](https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/latest/download/AimJuster-v1.1.1-macos-universal.dmg) | `.zip` |

<details open>
<summary><b>Windows</b></summary>

1. Start the `.exe` and press **Install**. That's the only click: AimJuster installs (desktop and
   Start-menu shortcuts, no admin rights), opens, and also installs **Raw Accel**, the free,
   Microsoft-signed mouse driver that carries your settings into games, if you leave that box
   ticked. Windows asks for permission once; restart afterwards.
2. The exe isn't code-signed yet, so SmartScreen may say "Windows protected your PC": press
   **More info → Run anyway**.
3. Updates come by themselves: AimJuster shows an **Update** button when a new version is out, with
   its update log, and installs it in one click.

</details>

<details>
<summary><b>Linux</b> (preview)</summary>

1. Double-click the `.deb` and press **Install** in your software centre, or
   `sudo apt install ./aimjuster_1.1.1_amd64.deb`. Other distributions: unpack the `.tar.gz` and run
   `install.sh` (app menu entry, no sudo), or run `./aimjuster` directly.
2. For exact mouse counts AimJuster reads `/dev/input`, which needs the `input` group
   (`sudo usermod -aG input $USER`, then log out and in). That lets programs you run read input
   devices directly; without it AimJuster uses the window's own unaccelerated movement (X11 raw
   motion or Wayland's relative pointer), which also works.

</details>

<details>
<summary><b>macOS</b> (preview)</summary>

1. Open the `.dmg` and drag AimJuster onto Applications.
2. It isn't notarized by Apple yet, so open it the first time with right-click → **Open**
   (macOS 15+: System Settings → Privacy & Security → **Open Anyway**).
3. Allow **Input Monitoring** when asked, then restart AimJuster: it then reads exact mouse counts
   before macOS pointer acceleration.

</details>

## Features

<table>
<tr>
<td width="50%" valign="top">

### 🎯 Aim
- **Calibration by direction**: about 100 flicks in 16 directions; raw mouse counts, not the
  cursor; your steady overshoot per direction (overall, vertical, left, up, rotation), kept only
  when it wins on flicks it never saw.
- **Find my best sensitivity**: 60 targets, five sensitivities mixed, the one you aim best with,
  within what your mousepad allows.
- **3D flick test** at your exact game sensitivity, with your preset and curve applied.
- **Coach, blind A/B check, practice** and progress over time.
- **Mousepad measuring** and a true-DPI check.

</td>
<td width="50%" valign="top">

### 🖱️ Mouse
- **Raw Accel installed for you** (checksum and signature checked), settings back after every restart.
- **Flick curve**: calmer slow movement, faster flicks; presets, a strength slider, undo.
- **AimJuster Curve**: drag up to 12 points on the live graph.
- **Hand tests** that prove the driver applies your settings, speed by speed.
- **Straight lines** and automatic **distance correction**.
- **Game mode**: the right preset for the game in front.

</td>
</tr>
<tr>
<td valign="top">

### ⌨️ Keyboard, mouse buttons, controller
- **Key layout**: any key or side button → another key, nothing, a text, a shortcut or an
  AimJuster function, everywhere or per game. Ctrl+Alt+End pauses everything.
- **Last input wins** (A/D, W/S), always off in CS2.
- **Live input**, heatmap, switch chatter test, clicks-per-second test.
- **Controller page**: Xbox and PlayStation, drift, range, deadzone advice, battery, rumble.

</td>
<td valign="top">

### 🎨 Design and crosshair *(new in 1.1)*
- **Seven designs**: Classic, Glass, Aurora, Carbon, Terminal, Paper, Clay, each animated its own way.
- **Own background and accent colour**: colour wheel, hex / RGB / HSV numbers, key pad.
- **Crosshair editor** with lines, dot and outline, or **paint your own** pixel by pixel.
- **Import and export**: VALORANT and CS2 codes, CS2 console, Minecraft resource pack,
  Overwatch 2 values, PNG, AimJuster code.

### 📺 Overlays and app
- **Input overlay** in one click: keyboard and mouse, keyboard only, mouse only, or cursor
  movement only; see-through on screen or a window for OBS.
- **Stats overlay**: polling rate, refresh rate, ping, CPU / GPU / RAM, temperatures.
- **One-click install and updates** with a numbered update log for every version.
- **Safe saving**: a crash or power cut never loses your settings.
- **Check everything**: every end-to-end test in one click.

</td>
</tr>
</table>

The complete numbered list is in the **[update log](CHANGELOG.md)**.

## Screenshots

| | |
|:--:|:--:|
| ![Results](docs/screenshots/04_results.jpg) **Results by direction** | ![3D flick test](docs/screenshots/23_arena3d.jpg) **3D flick test** |
| ![Flick curve](docs/screenshots/15_flick_curve.jpg) **Flick curve** | ![AimJuster Curve](docs/screenshots/16b_aimjuster_curve.jpg) **AimJuster Curve** |
| ![Key layout](docs/screenshots/20_key_layout.jpg) **Key layout and overlays** | ![Controller](docs/screenshots/21_controller.jpg) **Controller** |
| ![Extra tools](docs/screenshots/19_extra_tools.jpg) **Raw Accel and hand tests** | ![Coach](docs/screenshots/12_coach.jpg) **Coach** |
| ![Design](docs/screenshots/26_design.jpg) **Design: seven looks, your colours** | ![Crosshair](docs/screenshots/27_design_crosshair.jpg) **Crosshair editor** |
| ![Paint your own](docs/screenshots/28_design_paint.jpg) **Paint your own crosshair** | ![Glass design](docs/screenshots/30_look_glass.jpg) **Glass design** |
| ![Update available](docs/screenshots/25_update_available.jpg) **Update with its update log** | ![About and update log](docs/screenshots/24_about_update_log.jpg) **Update log** |

## What works where

| | Windows | Linux *(preview)* | macOS *(preview)* |
|:--|:--:|:--:|:--:|
| Calibration, results, coach, blind check | ✅ | ✅ | ✅ |
| Sensitivity finder, 3D flick test, mousepad | ✅ | ✅ | ✅ |
| Mouse X/Y DPI and game settings to set | ✅ | ✅ | ✅ |
| Exact raw mouse counts | ✅ Raw Input | ✅ evdev (`input` group) | ✅ IOKit (Input Monitoring) |
| Profile in the mouse driver (every game) | ✅ Raw Accel | — | — |
| Flick curve, AimJuster Curve, game mode | ✅ | — | — |
| Key layout, overlays, controller page | ✅ | — | — |
| Designs, colours, crosshair editor and game codes | ✅ | ✅ | ✅ |
| One-click update | ✅ in the app | Download button | Download button |

Linux and macOS have no driver like Raw Accel that corrects each direction separately, so there
AimJuster gives you the numbers to set instead. Those builds are made and tested (unit tests,
self-test, screenshot tour) on GitHub's machines but haven't been tried by hand yet: please
[report anything that looks wrong](https://github.com/sebastiangoldschmidt13-boop/AimJuster/issues/new?template=bug_report.yml).

## Fair play and privacy

- **No cheats, ever.** AimJuster never reads or changes a game: no injection, no memory or screen
  reading, no aim assist that looks at targets, no triggerbot, no recoil control.
- Your corrections, curve and straight lines live in the mouse driver (Raw Accel), which applies the
  same fixed formulas everywhere, like any sensitivity setting.
- Keys are only sent for what you set yourself (remaps, shortcuts, texts). Texts and shortcuts never
  run in games or anything full-screen, last-input-wins is always off in CS2, and nothing runs in
  kernel anti-cheat games such as VALORANT.
- Input is read only where you ask for it: the trainer, the Key layout page, the overlays, and
  learning while you play if you turn it on. The overlays are their own windows; they never draw
  into a game.
- Network: an update check with GitHub at start and every 12 hours (it can be turned off), and
  Raw Accel or update downloads when you press their buttons; updates install only after their
  SHA-256 matches the release's checksum file. Ping in the stats overlay if you turn it on. No
  telemetry, no account. Your data stays on your computer (`%APPDATA%\AimJuster`,
  `~/.config/AimJuster` on Linux, `~/Library/Application Support/AimJuster` on macOS), saved
  safely with a backup copy, so a crash or power cut doesn't lose your settings.
- Check your game's or league's rules on mouse drivers and key remaps; Raw Accel is widely used, but
  rules differ.

## How accurate is it?

Tested with simulated players whose biases are **known**, with realistic motor noise, misfires,
range effects and polling from 125 Hz to 8 kHz, through the complete pipeline (raw reports →
parser → fit), on seeds never used while tuning, 60 players per row:

| Scenario | First-flick error: none → **AimJuster** → perfect profile |
|:--|:--|
| Typical players | 11.11% → **8.21%** → 7.98% |
| Quick length (48 flicks) | 9.96% → **8.23%** → 8.04% |
| Precision length (144 flicks) | 11.20% → **8.02%** → 7.99% |
| 125 Hz mice | 11.29% → **8.39%** → 8.37% |

On the developer's PC with Raw Accel 1.7.1, hand tests confirmed that the driver applies both the
direction values and the flick curve. Every number and test is in [docs/TESTING.md](docs/TESTING.md);
the feature-by-feature proof list is in [docs/FEATURES.md](docs/FEATURES.md).

## FAQ

<details>
<summary><b>Is this a cheat? Can I get banned?</b></summary>

AimJuster never touches a game. It measures your own mouse and writes ordinary sensitivity values
into a mouse driver (Raw Accel) or tells you which values to set, like any mouse software. It has
no aim assist, triggerbot or recoil control, and its key features switch off in kernel anti-cheat
games. Leagues have their own rules on mouse drivers, so check yours.
</details>

<details>
<summary><b>Windows says "Windows protected your PC"</b></summary>

The exe isn't code-signed yet (a certificate costs money). Press **More info → Run anyway**. Every
download's SHA-256 is in `SHA256SUMS.txt` on the release page, and the source is all here.
</details>

<details>
<summary><b>How do updates work?</b></summary>

AimJuster asks GitHub for a new version at start and every 12 hours. When there is one, an
**Update** button appears with the new version's numbered update log. On Windows one click
downloads it, checks it against the release's checksums, replaces your copy and restarts; your
settings stay. Every earlier version's log stays on the About page.
</details>

<details>
<summary><b>What is AimJuster Driver?</b></summary>

Our own mouse filter driver, in the Windows `.zip` (`driver` folder) with install scripts. It isn't
Microsoft-signed yet, so Windows loads it only in test-signing mode, which kernel anti-cheat games
refuse. For everyday play, Raw Accel gives the same result.
</details>

<details>
<summary><b>Where are my settings? What if my PC crashes?</b></summary>

In `%APPDATA%\AimJuster` (Linux `~/.config/AimJuster`, macOS
`~/Library/Application Support/AimJuster`). Every change is saved immediately, written safely and
kept with a backup copy, so a crash, a forced exit or a power cut doesn't lose anything.
</details>

<details>
<summary><b>Does it work with VALORANT, CS2, Fortnite, Apex…?</b></summary>

Your calibration and curve work in every game through the mouse driver. The key layout's texts and
shortcuts never run in games, last-input-wins is off in CS2, and in kernel anti-cheat games
(VALORANT, FACEIT) no key feature runs at all.
</details>

## Build from source

Rust 1.77 or newer. Windows is built with the GNU toolchain; Linux needs eframe's packages
(`sudo apt-get install libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev`).

```
cargo build --release
cargo test --release
target/release/aimjuster --selftest
```

`aimjuster --help` lists the command-line checks (`--check-everything`, `--keyboard-check`,
`--rawaccel-check`, `--update-check`, `--stats-check` and more). Every push is built, tested and
packaged for all three systems by [GitHub Actions](.github/workflows/build.yml); a version tag makes
a draft release with every download. The release process is in [docs/RELEASING.md](docs/RELEASING.md).

```
src/core/   engine, no UI: profile maths, flick parser, fitting, curves, sensitivity finder,
            mousepad, keys, controller parsing, Raw Accel export, driver mirror, storage, SHA-256
src/app/    the window: pages, trainer, 3D test, overlays, raw input (Windows, Linux evdev,
            macOS IOKit), hooks, tray, setup, updates
driver/     AimJuster Driver (ajdrv.sys): C source, tests, build and install scripts
packaging/  Linux desktop entry and installer, macOS app bundle files
docs/       testing report, feature list, release process, screenshots
```

Contributions are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md). Security problems:
[SECURITY.md](SECURITY.md).

## Support and credits

Made by **FrDevSpeefe** · [socials](https://linktr.ee/FrSpeefe)

AimJuster is free and always will be. If it helps your aim, you can support it on
**[4Fund](https://4fund.com/z/FrDevSpeefe)**: thank you.

- [Raw Accel](https://github.com/RawAccelOfficial/rawaccel) by a1xd and contributors (MIT): the signed
  mouse driver AimJuster writes your settings into. AimJuster is an independent project.
- [egui / eframe](https://github.com/emilk/egui) (MIT or Apache-2.0), serde and dirs (MIT or Apache-2.0).
- Custom Curve is a separate paid product; AimJuster Curve is an independent implementation.

Details in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Licence

MIT © 2026 FrDevSpeefe. The whole project is MIT-licensed: the app, AimJuster Curve and AimJuster
Driver, code and docs. See [LICENSE](LICENSE).

<p align="center"><sub>Made with Rust and egui · <a href="https://4fund.com/z/FrDevSpeefe">Support</a> · <a href="https://linktr.ee/FrSpeefe">Socials</a> · <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/issues">Issues</a></sub></p>
