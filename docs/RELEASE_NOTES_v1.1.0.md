# AimJuster v1.1.0

![AimJuster v1.1.0](https://raw.githubusercontent.com/sebastiangoldschmidt13-boop/AimJuster/v1.1.0/docs/banner.png)

**The design update.** Make AimJuster look the way you like, and build your own crosshair for your
games. Free and open source (MIT), by **FrDevSpeefe**. Already have AimJuster? It shows an
**Update** button with this update log; on Windows one click updates it and keeps your settings.

<p align="center">
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/download/v1.1.0/AimJuster-v1.1.0-windows-x64.exe"><img alt="Download for Windows" src="https://img.shields.io/badge/Download-Windows%2010%20%2F%2011-0078d4?style=for-the-badge&logo=windows&logoColor=white"></a>
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/download/v1.1.0/aimjuster_1.1.0_amd64.deb"><img alt="Download for Linux" src="https://img.shields.io/badge/Download-Linux%20.deb-e95420?style=for-the-badge&logo=linux&logoColor=white"></a>
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/download/v1.1.0/AimJuster-v1.1.0-macos-universal.dmg"><img alt="Download for macOS" src="https://img.shields.io/badge/Download-macOS%20.dmg-111111?style=for-the-badge&logo=apple&logoColor=white"></a>
</p>
<p align="center">
  <a href="https://4fund.com/z/FrDevSpeefe"><img alt="Support on 4Fund" src="https://img.shields.io/badge/Support-4Fund-ff5e5b?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
  <a href="https://linktr.ee/FrSpeefe"><img alt="Socials" src="https://img.shields.io/badge/Socials-Linktree-43e660?style=for-the-badge&logo=linktree&logoColor=white"></a>
</p>

## Get it

| System | One-click download |
|---|---|
| Windows 10 / 11 | **AimJuster-v1.1.0-windows-x64.exe** (or the `.zip`) |
| Linux x64 (preview) | **aimjuster_1.1.0_amd64.deb** for Ubuntu, Mint, Debian (or the `.tar.gz` for any distribution) |
| macOS 11+, Apple Silicon and Intel (preview) | **AimJuster-v1.1.0-macos-universal.dmg** (or the `.zip`) |

**Windows:** start the exe and press **Install**. AimJuster installs, opens, and installs Raw Accel
(the free, Microsoft-signed mouse driver; checksum and signature are checked) if you leave that box
ticked. Windows asks for permission once; restart afterwards. The exe isn't code-signed yet, so
SmartScreen may warn: **More info → Run anyway**.

**Linux:** double-click the `.deb` → **Install** (or `sudo apt install ./aimjuster_1.1.0_amd64.deb`).
For exact mouse counts add yourself to the `input` group (`sudo usermod -aG input $USER`, log out
and in); otherwise the window's unaccelerated movement is used.

**macOS:** open the `.dmg`, drag AimJuster onto Applications, open it the first time with
right-click → **Open** (macOS 15+: System Settings → Privacy & Security → **Open Anyway**; the app
isn't notarized). Allow **Input Monitoring** when asked and restart it.

On Linux and macOS AimJuster measures your aim and gives you the numbers to set (mouse X/Y DPI, game
sensitivity and vertical setting); the mouse driver, key layout, overlays, controller page, game
mode and flick curve are Windows-only.
Checksums of every download are in `SHA256SUMS.txt`.

## What's new in 1.1.0

1. **Design page** (Setup → Design) for how AimJuster looks and for your crosshair.
2. **Seven designs**: Classic, Glass, Aurora, Carbon, Terminal, Paper and Clay, each with its own
   colours, corners, moving background and its own way of bringing pages in.
3. **Your own background and accent colour** with a colour wheel, hex / R G B / H S V numbers and a
   key pad.
4. **Crosshair editor**: colour, outline, dot, inner and outer lines, gap, opacity, T shape, with a
   real-size preview.
5. **Paint your own crosshair** pixel by pixel, with mirroring.
6. **Import and export**: VALORANT codes and CS2 share codes both ways, CS2 console lines, a
   one-click Minecraft resource pack, Overwatch 2 values, PNG, and AimJuster's own share code.
7. **Saved crosshairs**, and your crosshair in AimJuster's trainer and 3D test if you want.

Everything from 1.0 is still there: calibration by direction, the sensitivity finder, 3D flick
test, flick curve, Raw Accel install, key layout, overlays, controller page and automatic updates.
The complete numbered list is in the [update log](https://github.com/sebastiangoldschmidt13-boop/AimJuster/blob/v1.1.0/CHANGELOG.md).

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
- Crosshair sizes differ slightly between games (each measures its crosshair its own way), so an exported crosshair is very close, not pixel-identical. Minecraft draws its crosshair inverted against the background, so colours change with what's behind it.
- The Linux and macOS builds are made, unit-tested and screenshot-tested on GitHub's machines but haven't been tried by hand yet.

Made by **FrDevSpeefe** · [socials](https://linktr.ee/FrSpeefe) · AimJuster is free; if it helps, you can [support it on 4Fund](https://4fund.com/z/FrDevSpeefe).

Found a bug? Use the **Bug report** form on the Issues page and paste the result of
**Settings → Check everything**.
