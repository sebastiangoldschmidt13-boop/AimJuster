<!--
  Release page template. Do not edit a release page by hand: change this file or CHANGELOG.md and
  run `python scripts/release_notes.py vX.Y.Z` (GitHub's release build runs it too).
  Placeholders: {{TAG}} v1.1.0 · {{V}} 1.1.0 · {{DATE}} {{DATE_BADGE}} · {{TAGLINE}} · {{COUNT}} · {{CHANGES}} · {{REPO}}
-->
<p align="center">
  <img src="https://raw.githubusercontent.com/{{REPO}}/{{TAG}}/docs/banner.png" alt="AimJuster {{TAG}}" width="100%">
</p>

<h3 align="center">Train your aim. Fix your mouse. Clean your voice.</h3>

<p align="center">
  <b>{{TAGLINE}}</b>
</p>

<p align="center">
  <a href="https://github.com/{{REPO}}/releases/download/{{TAG}}/AimJuster-{{TAG}}-windows-x64.exe"><img alt="Download for Windows" src="https://img.shields.io/badge/Download-Windows%2010%20%2F%2011-0078d4?style=for-the-badge&logo=windows&logoColor=white"></a>
  <a href="https://github.com/{{REPO}}/releases/download/{{TAG}}/aimjuster_{{V}}_amd64.deb"><img alt="Download for Linux" src="https://img.shields.io/badge/Download-Linux%20.deb-e95420?style=for-the-badge&logo=linux&logoColor=white"></a>
  <a href="https://github.com/{{REPO}}/releases/download/{{TAG}}/AimJuster-{{TAG}}-macos-universal.dmg"><img alt="Download for macOS" src="https://img.shields.io/badge/Download-macOS%20.dmg-111111?style=for-the-badge&logo=apple&logoColor=white"></a>
</p>
<p align="center">
  <img alt="Version" src="https://img.shields.io/badge/version-{{V}}-40e0d0?style=flat-square">
  <img alt="Released" src="https://img.shields.io/badge/released-{{DATE_BADGE}}-555?style=flat-square">
  <img alt="Changes" src="https://img.shields.io/badge/changes-{{COUNT}}-9674ff?style=flat-square">
  <img alt="Licence" src="https://img.shields.io/badge/licence-MIT-2ea44f?style=flat-square">
  <img alt="Price" src="https://img.shields.io/badge/price-free-ff7a59?style=flat-square">
</p>

---

## About AimJuster

**AimJuster** is a free aim trainer and mouse tool in one. Train in a 3D room that turns exactly
like your game (flicks, tracking, laser, quickscope, movement, levels for six games, Minecraft
bridging and 1v1), then let AimJuster measure where your flicks land in every direction and fix
the steady part of your error in your mouse driver, so it works in every game with nothing running
in the background. On Windows it also gives you a clean, loud microphone (AI noise removal, your
own room's noise print, a virtual microphone), a voice changer and an app mixer.

Free and open source (MIT), made by **FrDevSpeefe**. No ads; an account is optional; 25 languages.

| | |
|:--|:--|
| 🏋️ **Aim training**<br>A training path, 23 skills × 3 levels, game levels for VALORANT, CS2, OW2, Apex, Fortnite, Siege; a results screen after every round. | 🧱 **Minecraft practice**<br>Bridging on Minecraft's movement rules and a 1v1 with 1.8 knockback, your own skin on a real 3D model. |
| 🎯 **Calibrate by direction**<br>Your overshoot per direction, kept only when it wins on flicks it never saw. | 🖱️ **Fix it in every game**<br>Written to the Raw Accel driver (installed for you, signature checked). |
| 🎙️ **Clean microphone** (Windows)<br>AI noise removal + AimJuster's own voice isolation, auto-gain, voice changer, push to talk, app mixer. | 🎨 **Make it yours**<br>15 designs, fonts, sidebar anywhere, your 3D world, guns modelled in Blender, rebindable shortcuts. |
| 🌍 **25 languages**<br>From English and Portuguese to Japanese and Vietnamese. | 🛡️ **Fair play**<br>Never reads or changes a game. No aim assist, macros or injection. |

## Requirements and best settings

| | Minimum | Recommended |
|:--|:--|:--|
| **Windows** | Windows 10 64-bit, OpenGL 2.1 graphics, 2 cores, 4 GB RAM, 100 MB disk | Windows 11, 144 Hz+ monitor, 1000 Hz+ mouse |
| **Linux** · preview | x64, X11 or Wayland, OpenGL 2.1 | |
| **macOS** · preview | macOS 11+, Apple Silicon or Intel | |

AimJuster uses about 70 MB of memory and under 1% of one CPU core while it sits open. Best
settings: set your game, DPI and in-game sensitivity in the quick setup; on Windows let
**Settings → Low delay** check your power plan, Game Mode, mouse acceleration and USB sleep; in your
game turn on NVIDIA Reflex / AMD Anti-Lag and play fullscreen.

## Install

| System | Download | Then |
|:--|:--|:--|
| **Windows 10 / 11** | `AimJuster-{{TAG}}-windows-x64.exe` (or the `.zip`) | Start it and press **Install**. It installs, opens and sets up Raw Accel if you leave that ticked. For the clean microphone, also install [VB-CABLE](https://vb-audio.com/Cable/) (free) and use **Audio → Set it up for me**. |
| **Linux x64** · preview | `aimjuster_{{V}}_amd64.deb` (or the `.tar.gz`) | Double-click → **Install**. For exact counts: `sudo usermod -aG input $USER`, then log out and in. |
| **macOS 11+** · preview | `AimJuster-{{TAG}}-macos-universal.dmg` (or the `.zip`) | Drag to Applications, first start with right-click → **Open**, allow Input Monitoring. |

**Already have AimJuster?** It shows an **Update** button with this update log; on Windows one click
updates it and keeps every setting. Checksums of all downloads are in `SHA256SUMS.txt`.

<details>
<summary>Notes for Windows, Linux and macOS</summary>

- **Windows:** the exe isn't code-signed yet, so SmartScreen may say "Windows protected your PC":
  **More info → Run anyway**. Windows asks once for permission when Raw Accel is installed; restart
  afterwards.
- **Linux and macOS** have the whole aim training, Minecraft practice, calibration and designs, and
  give you the numbers to set (mouse X/Y DPI, game sensitivity and vertical setting). The mouse
  driver, key layout, overlays, controller page, game mode, flick curve and the Audio page need
  Windows. These builds are made and tested on GitHub's machines but
  haven't been tried by hand yet.
- **macOS 15+:** if right-click → Open isn't offered, use System Settings → Privacy & Security →
  **Open Anyway** (the app isn't notarized).
</details>

---

## Update log · {{TAG}}

<sub>Released {{DATE}} · {{COUNT}} changes · <a href="https://github.com/{{REPO}}/blob/{{TAG}}/CHANGELOG.md">every version's log</a></sub>

{{CHANGES}}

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
- The clean microphone needs a virtual audio cable (VB-CABLE, free) for games to hear it; Windows
  only allows a new microphone through a signed audio driver.
- Translations are machine-made and not yet checked by native speakers.
- Online leaderboards, friends and chat screens come once scores are checked by the server; the
  account server and its rules are ready.
</details>

---

<p align="center">
  <a href="https://4fund.com/6etmng"><img alt="Support on 4Fund" src="https://img.shields.io/badge/Support-4Fund-ff5e5b?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
  <a href="https://discord.com/invite/4K9pHzcAfx"><img alt="Discord" src="https://img.shields.io/badge/Discord-join-5865f2?style=for-the-badge&logo=discord&logoColor=white"></a>
  <a href="https://linktr.ee/FrSpeefe"><img alt="Socials" src="https://img.shields.io/badge/Socials-Linktree-43e660?style=for-the-badge&logo=linktree&logoColor=white"></a>
  <a href="https://github.com/{{REPO}}/issues/new?template=bug_report.yml"><img alt="Report a bug" src="https://img.shields.io/badge/Report-a%20bug-d73a4a?style=for-the-badge&logo=github&logoColor=white"></a>
</p>
<p align="center"><sub>Made by <b>FrDevSpeefe</b> · AimJuster is free; if it helps you, you can support it on 4Fund.<br>Found a bug? Use the bug report form and paste the result of <b>Settings → Check everything</b>.</sub></p>
