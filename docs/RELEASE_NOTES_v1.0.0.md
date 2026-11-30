<p align="center">
  <img src="https://raw.githubusercontent.com/sebastiangoldschmidt13-boop/AimJuster/v1.0.0/docs/banner.png" alt="AimJuster v1.0.0" width="100%">
</p>

<h3 align="center">Measure your aim. Fix your mouse. Everywhere.</h3>

<p align="center">
  <b>First public release, made by FrDevSpeefe.</b>
</p>

<p align="center">
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/download/v1.0.0/AimJuster-v1.0.0-windows-x64.exe"><img alt="Download for Windows" src="https://img.shields.io/badge/Download-Windows%2010%20%2F%2011-0078d4?style=for-the-badge&logo=windows&logoColor=white"></a>
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/download/v1.0.0/aimjuster_1.0.0_amd64.deb"><img alt="Download for Linux" src="https://img.shields.io/badge/Download-Linux%20.deb-e95420?style=for-the-badge&logo=linux&logoColor=white"></a>
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/download/v1.0.0/AimJuster-v1.0.0-macos-universal.dmg"><img alt="Download for macOS" src="https://img.shields.io/badge/Download-macOS%20.dmg-111111?style=for-the-badge&logo=apple&logoColor=white"></a>
</p>
<p align="center">
  <img alt="Version" src="https://img.shields.io/badge/version-1.0.0-40e0d0?style=flat-square">
  <img alt="Released" src="https://img.shields.io/badge/released-2026--11--29-555?style=flat-square">
  <img alt="Changes" src="https://img.shields.io/badge/changes-26-9674ff?style=flat-square">
  <img alt="Licence" src="https://img.shields.io/badge/licence-MIT-2ea44f?style=flat-square">
  <img alt="Price" src="https://img.shields.io/badge/price-free-ff7a59?style=flat-square">
</p>

---

## About AimJuster

**AimJuster** measures how your aim really behaves and fixes it at the source: your mouse. You flick
at about a hundred targets; AimJuster reads your raw mouse counts (not the cursor) and finds the
steady part of your error in every direction, such as flicks that overshoot to the left or come up
short going up. It turns that into a profile that lives in your mouse driver, so it works in every
game and on the desktop, with nothing running in the background.

Free and open source (MIT), made by **FrDevSpeefe**. No account, no ads, no data leaves your PC.

| | |
|:--|:--|
| 🎯 **Calibrate by direction**<br>Your overshoot per direction, kept only when it wins on flicks it never saw. | 🖱️ **Fix it in every game**<br>Written to the Raw Accel driver (installed for you, signature checked). |
| 📈 **Find your best sensitivity**<br>Five sensitivities in one shuffled round; a 3D flick test at your real settings. | 🧠 **Coach and blind check**<br>Drills for what holds you back, an A/B round that hides which profile is on. |
| 🎨 **Make it yours**<br>Seven designs, your own colours, a crosshair editor with game codes. | ⌨️ **Keyboard, mouse and controller**<br>Key layout, input and stats overlays, controller drift check. |
| 🔄 **Updates itself**<br>An Update button with the new version's log; one click on Windows. | 🛡️ **Fair play**<br>Never reads or changes a game. No aim assist, macros or injection. |

## Install

| System | Download | Then |
|:--|:--|:--|
| **Windows 10 / 11** | `AimJuster-v1.0.0-windows-x64.exe` (or the `.zip`) | Start it and press **Install**. It installs, opens and sets up Raw Accel if you leave that ticked. |
| **Linux x64** · preview | `aimjuster_1.0.0_amd64.deb` (or the `.tar.gz`) | Double-click → **Install**. For exact counts: `sudo usermod -aG input $USER`, then log out and in. |
| **macOS 11+** · preview | `AimJuster-v1.0.0-macos-universal.dmg` (or the `.zip`) | Drag to Applications, first start with right-click → **Open**, allow Input Monitoring. |

**Already have AimJuster?** It shows an **Update** button with this update log; on Windows one click
updates it and keeps every setting. Checksums of all downloads are in `SHA256SUMS.txt`.

<details>
<summary>Notes for Windows, Linux and macOS</summary>

- **Windows:** the exe isn't code-signed yet, so SmartScreen may say "Windows protected your PC":
  **More info → Run anyway**. Windows asks once for permission when Raw Accel is installed; restart
  afterwards.
- **Linux and macOS** measure your aim and give you the numbers to set (mouse X/Y DPI, game
  sensitivity and vertical setting). The mouse driver, key layout, overlays, controller page, game
  mode and flick curve need Windows. These builds are made and tested on GitHub's machines but
  haven't been tried by hand yet.
- **macOS 15+:** if right-click → Open isn't offered, use System Settings → Privacy & Security →
  **Open Anyway** (the app isn't notarized).
</details>

---

## Update log · v1.0.0

<sub>Released 2026-11-29 · 26 changes · <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/blob/v1.0.0/CHANGELOG.md">every version's log</a></sub>

#### Aim

1. **Calibration**: about 100 flicks in 16 directions; AimJuster reads raw mouse counts and finds your steady overshoot per direction (overall, vertical, left, up, rotation), checked on flicks it never saw.
2. **Blind check, Coach and practice**: an A/B round that hides which profile is on, drills for what holds you back, and progress over time.
3. **Find my best sensitivity**: one round of 60 targets mixes five sensitivities in shuffled order and fits the one you aim best with, within what your mousepad allows.
4. **3D flick test**: a 3D room you look around in at your exact game sensitivity, with your preset and curve applied; time to hit, first-click accuracy and error.
5. **Mousepad measuring**: one sweep gives your pad size, or your mouse's true DPI when you know the pad's width, and checks that a 180° turn fits.

#### Mouse curve

6. **Flick curve**: calmer slow movement, normal middle, faster flicks; presets, a flick test that sets it up for you, and a strength slider with undo.
7. **AimJuster Curve**: drag up to 12 points on the live graph; smooth, never overshoots your points, applied exactly as drawn.
8. **Straight lines and distance correction**: angle snapping for wobbly sweeps, and an automatic correction for short vs long flicks.
9. **Hand tests**: Extra tools proves, with your own hand, that the driver applies your direction values and your curve, speed by speed.

#### Driver

10. **Raw Accel install**: downloads the free, Microsoft-signed driver from its official release, checks checksum and signature, and puts your settings back after every restart.
11. **Game mode**: the right preset for the game in front, switched automatically, with optional learning while you play.
12. **AimJuster Driver**: our own driver, built and tested, in the Windows .zip (driver folder) with install scripts; until it has a Microsoft signature Windows loads it only in test-signing mode.

#### Keyboard, mouse and controller

13. **Key layout**: any key or mouse side button can be another key, nothing, a text, a shortcut or an AimJuster function, everywhere or per game; Ctrl+Alt+End pauses everything.
14. **Last input wins**: A/D and W/S like Snap Tap, always off in CS2; nothing changes in kernel anti-cheat games.
15. **Live input and tests**: every key and button lights up live, plus a heatmap, a switch chatter test and a clicks-per-second test.
16. **Controller page**: Xbox and PlayStation live view, drift and range checks with deadzone advice, battery, rumble, button check.

#### Overlays

17. **Input overlay**: one click for keyboard and mouse, keyboard only, mouse only or cursor movement only; keys, mouse buttons, movement trail, controller and live stats; transparent on screen or as a window for OBS; drag it anywhere.
18. **Stats overlay**: mouse polling rate, monitor refresh rate, ping, CPU / GPU / RAM load, GPU and CPU-area temperature, clock, session time.

#### App

19. **Linux and macOS (preview)**: calibration, results, coach, blind check, sensitivity finder, 3D flick test, mousepad and the game and DPI numbers on Linux (exact counts from /dev/input, or the window's unaccelerated movement) and macOS 11+ (exact counts through IOKit, universal app for Apple Silicon and Intel). Built and tested by GitHub's machines, not yet tried by hand.
20. **Setup and background**: one-click install with shortcuts (and Raw Accel in the same step if you want), plus .deb and .dmg packages on Linux and macOS, start with Windows, tray, one copy at a time; a newer version replaces the installed one and keeps your settings.
21. **Look and feel**: animations, live status and quick actions on Home, grouped sidebar, interface size, fewer-animations option.
22. **Updates and update log**: AimJuster checks for a new version at start and every 12 hours, shows an Update button with the new version's numbered update log, and on Windows updates itself in one click (download checked against its SHA-256); "What's new" after an update, and every earlier version's log stays in the app.
23. **Bug reports and ideas**: forms on the project page for bug reports and feature requests, plus contributing and security notes.
24. **Check everything**: every end-to-end check in one click.
25. **Safe saving**: settings, presets and sessions are written safely with a backup copy, so a crash, a forced exit or a power cut never loses them.
26. **Licence**: MIT; credits and third-party notices included.

<details>
<summary>Known limits</summary>

- Hardware settings (sensor DPI, polling rate, Rapid Trigger, actuation) stay in your devices' own
  software.
- AimJuster Driver ships in the Windows `.zip` for testers; it isn't Microsoft-signed yet, so Windows
  loads it only in test-signing mode, which kernel anti-cheat games refuse. Raw Accel gives the same
  result for everyday play.
- Crosshair sizes differ slightly between games, so an exported crosshair is very close, not
  pixel-identical; Minecraft draws its crosshair inverted against the background.
- PlayStation controller reading follows the published report layout and hasn't been tried with
  every pad.
</details>

---

<p align="center">
  <a href="https://4fund.com/z/FrDevSpeefe"><img alt="Support on 4Fund" src="https://img.shields.io/badge/Support-4Fund-ff5e5b?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
  <a href="https://linktr.ee/FrSpeefe"><img alt="Socials" src="https://img.shields.io/badge/Socials-Linktree-43e660?style=for-the-badge&logo=linktree&logoColor=white"></a>
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/issues/new?template=bug_report.yml"><img alt="Report a bug" src="https://img.shields.io/badge/Report-a%20bug-d73a4a?style=for-the-badge&logo=github&logoColor=white"></a>
</p>
<p align="center"><sub>Made by <b>FrDevSpeefe</b> · AimJuster is free; if it helps you, you can support it on 4Fund.<br>Found a bug? Use the bug report form and paste the result of <b>Settings → Check everything</b>.</sub></p>
