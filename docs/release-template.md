<!--
  Release page template. Do not edit a release page by hand: change this file or CHANGELOG.md and
  run `python scripts/release_notes.py vX.Y.Z` (GitHub's release build runs it too).
  Placeholders: {{TAG}} v1.1.0 · {{V}} 1.1.0 · {{DATE}} {{DATE_BADGE}} · {{TAGLINE}} · {{COUNT}} · {{CHANGES}} · {{REPO}}
-->
<p align="center">
  <img src="https://raw.githubusercontent.com/{{REPO}}/{{TAG}}/docs/banner.png" alt="AimJuster {{TAG}}" width="100%">
</p>

<h3 align="center">Measure your aim. Fix your mouse. Everywhere.</h3>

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
| **Windows 10 / 11** | `AimJuster-{{TAG}}-windows-x64.exe` (or the `.zip`) | Start it and press **Install**. It installs, opens and sets up Raw Accel if you leave that ticked. |
| **Linux x64** · preview | `aimjuster_{{V}}_amd64.deb` (or the `.tar.gz`) | Double-click → **Install**. For exact counts: `sudo usermod -aG input $USER`, then log out and in. |
| **macOS 11+** · preview | `AimJuster-{{TAG}}-macos-universal.dmg` (or the `.zip`) | Drag to Applications, first start with right-click → **Open**, allow Input Monitoring. |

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
</details>

---

<p align="center">
  <a href="https://4fund.com/z/FrDevSpeefe"><img alt="Support on 4Fund" src="https://img.shields.io/badge/Support-4Fund-ff5e5b?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
  <a href="https://linktr.ee/FrSpeefe"><img alt="Socials" src="https://img.shields.io/badge/Socials-Linktree-43e660?style=for-the-badge&logo=linktree&logoColor=white"></a>
  <a href="https://github.com/{{REPO}}/issues/new?template=bug_report.yml"><img alt="Report a bug" src="https://img.shields.io/badge/Report-a%20bug-d73a4a?style=for-the-badge&logo=github&logoColor=white"></a>
</p>
<p align="center"><sub>Made by <b>FrDevSpeefe</b> · AimJuster is free; if it helps you, you can support it on 4Fund.<br>Found a bug? Use the bug report form and paste the result of <b>Settings → Check everything</b>.</sub></p>
