<p align="center">
  <img src="https://raw.githubusercontent.com/sebastiangoldschmidt13-boop/AimJuster/v1.2.1/docs/banner.png" alt="AimJuster v1.2.1" width="100%">
</p>

<h1 align="center">AimJuster v1.2.1</h1>

<p align="center"><b>Train your aim. Fix your mouse. Clean your voice.</b><br>
One free app for aim training, mouse calibration and a clean microphone.</p>

<p align="center">
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/download/v1.2.1/AimJuster-v1.2.1-windows-x64.exe"><img alt="Download for Windows" src="https://img.shields.io/badge/Download-Windows%2010%20%2F%2011-ff3d7f?style=for-the-badge&logo=windows&logoColor=white"></a>
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/download/v1.2.1/aimjuster_1.2.1_amd64.deb"><img alt="Download for Linux" src="https://img.shields.io/badge/Download-Linux%20.deb-2b2235?style=for-the-badge&logo=linux&logoColor=white"></a>
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/download/v1.2.1/AimJuster-v1.2.1-macos-universal.dmg"><img alt="Download for macOS" src="https://img.shields.io/badge/Download-macOS%20.dmg-2b2235?style=for-the-badge&logo=apple&logoColor=white"></a>
</p>
<p align="center">
  <img alt="Version" src="https://img.shields.io/badge/version-1.2.1-ffb347?style=flat-square">
  <img alt="Released" src="https://img.shields.io/badge/released-2026--12--05-2b2235?style=flat-square">
  <img alt="Changes" src="https://img.shields.io/badge/changes-22-ff3d7f?style=flat-square">
  <img alt="Licence" src="https://img.shields.io/badge/licence-MIT-2b2235?style=flat-square">
  <img alt="Price" src="https://img.shields.io/badge/price-free-2b2235?style=flat-square">
</p>

> **The social update: friends and chat, ranked from Iron to Grandmaster, five daily challenges, your Aim DNA card in 3D, a soundboard and a video tour inside the app.**

## At a glance

| Area | Changes | Highlights |
|:--|:-:|:--|
| **Friends and chat** | 5 | Friends, Chat, Online status and 2 more |
| **Ranked, levels and rewards** | 5 | Ranked, XP and levels, Five daily challenges and 2 more |
| **Aim DNA and profile** | 2 | Aim DNA card, Your own profile |
| **Training** | 1 | 7 new skill sets |
| **Audio (Windows)** | 4 | Soundboard, VB-CABLE in one click, More voices |
| **Help and look** | 5 | Video tour inside the app, Tutorials page, 3D hover and 1 more |

<sub>Every change, with what it does, is in the <a href="#update-log">update log</a> at the bottom of this page.</sub>

## Start in 60 seconds

1. **Download** the file for your system above and start it. On Windows, press **Install**.
2. **Quick setup:** pick your game, your mouse DPI and your in-game sensitivity. AimJuster checks
   your PC and suggests the best settings.
3. **Play a round.** The training path tells you what to train next, and the results screen shows
   your hits, accuracy, points and stars after every round.

## What AimJuster does

| | |
|:--|:--|
| **Aim training in 3D**<br>A room that turns exactly like your game: flicks, tracking, laser, quickscope, moving targets and zones. 23 skills × 3 levels, game levels for VALORANT, CS2, Overwatch 2, Apex, Fortnite and Siege. | **Results that mean something**<br>Hits, accuracy, points and stars after every round, a leaderboard of your best runs, an aim rank from four rank rounds, and a training path that adapts to you. |
| **Minecraft practice**<br>Bridging on Minecraft's movement rules (sneak, jump, sprint) and a 1v1 with 1.8 knockback, with your own skin on a real 3D model. | **Calibrate by direction**<br>Measures where your flicks land in every direction and keeps a correction only when it wins on flicks it has never seen. |
| **Fixed in every game**<br>The correction goes into the Raw Accel mouse driver (installed for you, signature checked), so nothing runs while you play. | **A clean microphone** (Windows)<br>AI noise removal, AimJuster's own voice isolation with your room's noise print, a virtual microphone, voice changer, push to talk and an app mixer. |
| **Yours to shape**<br>15 designs, fonts, the sidebar anywhere, your own 3D world, guns modelled in Blender, rebindable shortcuts and sounds. | **25 languages**<br>From English, Portuguese and German to Japanese, Korean and Vietnamese. |

**Fair play, always.** AimJuster never reads or changes a game. No aim assist, no triggerbot, no
recoil control, no macros, no injection. It does not touch your inputs while an anti-cheat game is
running.

## Updating from an older version

- **AimJuster updates itself.** Open it and press **Update** when the banner appears. It downloads
  the new version from this page, checks it against `SHA256SUMS.txt`, installs it and restarts.
- **Everything you made is kept:** settings, designs, calibrations, rounds, personal bests and your
  profile. New settings start at sensible defaults.
- **No setup again.** If you used an older version, the new quick setup is skipped. You see the
  welcome screen and what's new once, and that's it.
- Prefer doing it by hand? Download the file above and install over the old one. Your data stays.

## Install

| System | Download | Then |
|:--|:--|:--|
| **Windows 10 / 11** | `AimJuster-v1.2.1-windows-x64.exe` (or the `.zip`) | Start it and press **Install**. It installs, opens and sets up Raw Accel if you leave that ticked. For the clean microphone, also install [VB-CABLE](https://vb-audio.com/Cable/) (free) and press **Audio → Set it up for me**. |
| **Linux x64** · preview | `aimjuster_1.2.1_amd64.deb` (or the `.tar.gz`) | Double-click → **Install**. For exact counts: `sudo usermod -aG input $USER`, then log out and in. |
| **macOS 11+** · preview | `AimJuster-v1.2.1-macos-universal.dmg` (or the `.zip`) | Drag to Applications, first start with right-click → **Open**, allow Input Monitoring. |

Checksums of every download are in `SHA256SUMS.txt`.

<details>
<summary>Requirements and best settings</summary>

| | Minimum | Recommended |
|:--|:--|:--|
| **Windows** | Windows 10 64-bit, OpenGL 2.1 graphics, 2 cores, 4 GB RAM, 100 MB disk | Windows 11, 144 Hz+ monitor, 1000 Hz+ mouse |
| **Linux** · preview | x64, X11 or Wayland, OpenGL 2.1 | |
| **macOS** · preview | macOS 11+, Apple Silicon or Intel | |

AimJuster uses about 70 MB of memory and under 1% of one CPU core while it sits open. On Windows,
let **Settings → Low delay** check your power plan, Game Mode, mouse acceleration and USB sleep; in
your game, turn on NVIDIA Reflex or AMD Anti-Lag and play fullscreen.
</details>

<details>
<summary>Notes for Windows, Linux and macOS</summary>

- **Windows:** the exe isn't code-signed yet, so SmartScreen may say "Windows protected your PC":
  **More info → Run anyway**. Windows asks once for permission when Raw Accel is installed; restart
  afterwards.
- **Linux and macOS** have the whole aim training, Minecraft practice, calibration and designs, and
  give you the numbers to set (mouse X/Y DPI, game sensitivity and vertical setting). The mouse
  driver, key layout, overlays, controller page, game mode, flick curve and the Audio page need
  Windows. These builds are made and tested on GitHub's machines but haven't been tried by hand yet.
- **macOS 15+:** if right-click → Open isn't offered, use System Settings → Privacy & Security →
  **Open Anyway** (the app isn't notarized).
</details>

---

<a id="update-log"></a>

## Update log · v1.2.1

<sub>Released 2026-12-05 · 22 changes · <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/blob/v1.2.1/CHANGELOG.md">every version's log</a></sub>

#### Friends and chat

1. **Friends**: find players by username, send and accept friend requests, remove or block anyone. Only real players: no bots.
2. **Chat**: talk with your friends; links open in your browser, and you can send pictures (up to 8 MB) and videos (up to 25 MB) that show right in the chat. Right-click a message to report it.
3. **Online status**: a green dot when a friend is online, "seen 2 h ago" when not, and a pop-up (and a Windows notification in the background) when a friend comes online or writes. Choose Online or Invisible in Settings or on your profile.
4. **Invite link**: copy a link to send in Discord or anywhere; it opens AimJuster on your name, or offers the free download to friends who don't have it yet.
5. **Friend profiles**: open a friend's profile to see their picture, banner, bio, links, favourite games and training time.

#### Ranked, levels and rewards

6. **Ranked**: nine tiers from Iron to Grandmaster with five divisions each, five placement matches, rank points, a promotion shield and a rank emblem.
7. **XP and levels**: every round gives XP; a day streak with freezes, three daily quests and 16 badges. The results screen shows what you earned.
8. **Five daily challenges**: five different rounds every day, the same for everyone, and a new five tomorrow; +50 XP each and +100 for all five.
9. **League without bots**: reach the week's goal to move up a league; signed in, a Friends table shows you and your friends' points this week (also on the results screen).
10. **Challenge a friend**: send a code; your friend plays exactly the same round and you see who won.

#### Aim DNA and profile

11. **Aim DNA card**: your aim style as a card to post, with a radar of six traits. It floats in 3D and follows your mouse with a holographic shine; six card styles (Holo, Gold, Neon, Ice, Fire, Accent), also on the Design page. Save image keeps it as a PNG.
12. **Your own profile**: upload your own picture and banner (PNG, JPEG, GIF, WebP; animated GIFs play), up to six clickable links, up to five favourite games with hours, and choose which stats show. Change your name every 30 days.

#### Training

13. **7 new skill sets**: Micro-adjust, Switch flow, Smoothness, Marvel Rivals, Call of Duty and more, 21 new levels.

#### Audio (Windows)

14. **Soundboard**: boards of sounds from MP3, WAV, OGG, FLAC or the sound of a video; drag the handles to choose the part that plays, set a key or key combination that works in games, play and stop each sound, pick which virtual microphone they go into, and save the part that plays as a WAV.
15. **VB-CABLE in one click**: the virtual microphone installs from the Audio page.
16. **More voices**: 17 voices in all, plus grit and radio for your own voice, and voices you save yourself.
17. **Footsteps EQ with any headphones**, Bluetooth included.

#### Help and look

18. **Video tour inside the app**: 76 seconds with an English voice and English subtitles, from Tutorials, the welcome screen and the end of quick setup.
19. **Tutorials page**: ten short guides, each with a button that takes you there, and 16 new answers in Help.
20. **3D hover**: cards lift and the direction chart turns as you move over them (Settings, Layout).
21. **Scrolling** works again on every page, the home banner's arrows always work, and many smaller fixes.
22. **Lighter**: the sound device list is no longer read every frame, and moving backgrounds rest sooner when you're away.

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
  <a href="https://4fund.com/6etmng"><img alt="Support on 4Fund" src="https://img.shields.io/badge/Support-4Fund-ff3d7f?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
  <a href="https://discord.com/invite/4K9pHzcAfx"><img alt="Discord" src="https://img.shields.io/badge/Discord-join-5865f2?style=for-the-badge&logo=discord&logoColor=white"></a>
  <a href="https://linktr.ee/FrSpeefe"><img alt="Socials" src="https://img.shields.io/badge/Socials-Linktree-2b2235?style=for-the-badge&logo=linktree&logoColor=white"></a>
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/issues/new?template=bug_report.yml"><img alt="Report a bug" src="https://img.shields.io/badge/Report-a%20bug-2b2235?style=for-the-badge&logo=github&logoColor=white"></a>
</p>
<p align="center"><sub>Made by <b>FrDevSpeefe</b> · AimJuster is free and open source (MIT). If it helps you, you can support it on 4Fund.<br>Found a bug? Use the bug report form and paste the result of <b>Settings → Check everything</b>.</sub></p>
