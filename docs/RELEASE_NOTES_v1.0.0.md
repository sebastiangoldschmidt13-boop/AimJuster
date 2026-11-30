# AimJuster v1.0.0

![AimJuster v1.0.0](https://raw.githubusercontent.com/sebastiangoldschmidt13-boop/AimJuster/v1.0.0/docs/banner.png)

The first public release of **AimJuster** by **FrDevSpeefe**: measure your aim, fix your mouse,
everywhere. Free and open source (MIT), for Windows 10 and 11, with preview builds for Linux and macOS.

<p align="center">
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/download/v1.0.0/AimJuster-v1.0.0-windows-x64.exe"><img alt="Download for Windows" src="https://img.shields.io/badge/Download-Windows%2010%20%2F%2011-0078d4?style=for-the-badge&logo=windows&logoColor=white"></a>
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/download/v1.0.0/aimjuster_1.0.0_amd64.deb"><img alt="Download for Linux" src="https://img.shields.io/badge/Download-Linux%20.deb-e95420?style=for-the-badge&logo=linux&logoColor=white"></a>
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/download/v1.0.0/AimJuster-v1.0.0-macos-universal.dmg"><img alt="Download for macOS" src="https://img.shields.io/badge/Download-macOS%20.dmg-111111?style=for-the-badge&logo=apple&logoColor=white"></a>
</p>
<p align="center">
  <a href="https://4fund.com/z/FrDevSpeefe"><img alt="Support on 4Fund" src="https://img.shields.io/badge/Support-4Fund-ff5e5b?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
  <a href="https://linktr.ee/FrSpeefe"><img alt="Socials" src="https://img.shields.io/badge/Socials-Linktree-43e660?style=for-the-badge&logo=linktree&logoColor=white"></a>
</p>

## Get it

| System | One-click download |
|---|---|
| Windows 10 / 11 | **AimJuster-v1.0.0-windows-x64.exe** (or the `.zip`) |
| Linux x64 (preview) | **aimjuster_1.0.0_amd64.deb** for Ubuntu, Mint, Debian (or the `.tar.gz` for any distribution) |
| macOS 11+, Apple Silicon and Intel (preview) | **AimJuster-v1.0.0-macos-universal.dmg** (or the `.zip`) |

**Windows:** start the exe and press **Install**. AimJuster installs, opens, and installs Raw Accel
(the free, Microsoft-signed mouse driver; checksum and signature are checked) if you leave that box
ticked. Windows asks for permission once; restart afterwards. The exe isn't code-signed yet, so
SmartScreen may warn: **More info → Run anyway**.

**Linux:** double-click the `.deb` → **Install** (or `sudo apt install ./aimjuster_1.0.0_amd64.deb`).
For exact mouse counts add yourself to the `input` group (`sudo usermod -aG input $USER`, log out
and in); otherwise the window's unaccelerated movement is used.

**macOS:** open the `.dmg`, drag AimJuster onto Applications, open it the first time with
right-click → **Open** (macOS 15+: System Settings → Privacy & Security → **Open Anyway**; the app
isn't notarized). Allow **Input Monitoring** when asked and restart it.

On Linux and macOS AimJuster measures your aim and gives you the numbers to set (mouse X/Y DPI, game
sensitivity and vertical setting); the mouse driver, key layout, overlays, controller page, game
mode and flick curve are Windows-only.
Checksums of every download are in `SHA256SUMS.txt`.

## Highlights

1. **Calibration by direction**: about 100 flicks; your steady overshoot per direction, kept only
   when it wins on flicks it never saw.
2. **Find my best sensitivity**: 60 targets, five sensitivities mixed, best one fitted within what
   your mousepad allows.
3. **3D flick test** at your exact game sensitivity, with your preset and curve applied.
4. **Flick curve and AimJuster Curve**: your own acceleration, presets, a strength slider, or drag
   up to 12 points.
5. **Hand tests** that prove the driver really applies your settings, speed by speed.
6. **Mousepad measuring** and true-DPI check.
7. **Key layout**: any action on any key or mouse side button, per game, with Ctrl+Alt+End to pause.
8. **Controller page** for Xbox and PlayStation: drift, range, deadzone advice, battery.
9. **Input and stats overlays**: keys, mouse, controller, polling rate, ping, CPU / GPU / RAM,
   temperatures; on screen or for OBS.
10. **Automatic updates**: an Update button with the new version's numbered update log, one-click update on Windows (checked against SHA-256), every earlier log kept.
11. **Input overlay in one click**: keyboard and mouse, keyboard only, mouse only, or cursor movement only.
12. **Safe saving**: a crash, forced exit or power cut never loses your settings.
13. **AimJuster Driver** in the Windows `.zip` for testers, **game mode**, tray, start with Windows.

The complete numbered list is in the [update log](https://github.com/sebastiangoldschmidt13-boop/AimJuster/blob/v1.0.0/CHANGELOG.md).

## Fair play

AimJuster never reads or changes a game. No injection, no memory or screen reading, no aim assist
toward targets, no triggerbot, no recoil control, no gameplay macros. Nothing runs in kernel
anti-cheat games such as VALORANT. Check your league's rules on mouse drivers.

## Known limits

- Hardware settings (sensor DPI, polling rate, Rapid Trigger, actuation) stay in your devices' own
  software.
- A game's FPS and exact CPU core temperatures aren't readable without hooking or a kernel driver,
  so they aren't offered.
- PlayStation controller reading follows the published report layout and hasn't been tried with
  every pad yet; please report anything that looks wrong.
- AimJuster Driver is in the Windows `.zip` (`driver` folder) for testers: it isn't Microsoft-signed yet, so Windows loads it only in test-signing mode (which kernel anti-cheat games refuse). Raw Accel gives the same result for everyday play.
- The Linux and macOS builds are made, unit-tested and screenshot-tested on GitHub's machines but haven't been tried by hand yet.

Made by **FrDevSpeefe** · [socials](https://linktr.ee/FrSpeefe) · AimJuster is free; if it helps, you can [support it on 4Fund](https://4fund.com/z/FrDevSpeefe).

Found a bug? Use the **Bug report** form on the Issues page and paste the result of
**Settings → Check everything**.
