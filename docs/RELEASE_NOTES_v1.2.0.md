<p align="center">
  <img src="https://raw.githubusercontent.com/sebastiangoldschmidt13-boop/AimJuster/v1.2.0/docs/banner.png" alt="AimJuster v1.2.0" width="100%">
</p>

<h3 align="center">Train your aim. Fix your mouse. Clean your voice.</h3>

<p align="center">
  <b>The training update: a full aim trainer in a 3D room, Minecraft practice, an AI-cleaned microphone, accounts, 25 languages and a new look from the first start.</b>
</p>

<p align="center">
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/download/v1.2.0/AimJuster-v1.2.0-windows-x64.exe"><img alt="Download for Windows" src="https://img.shields.io/badge/Download-Windows%2010%20%2F%2011-0078d4?style=for-the-badge&logo=windows&logoColor=white"></a>
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/download/v1.2.0/aimjuster_1.2.0_amd64.deb"><img alt="Download for Linux" src="https://img.shields.io/badge/Download-Linux%20.deb-e95420?style=for-the-badge&logo=linux&logoColor=white"></a>
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/download/v1.2.0/AimJuster-v1.2.0-macos-universal.dmg"><img alt="Download for macOS" src="https://img.shields.io/badge/Download-macOS%20.dmg-111111?style=for-the-badge&logo=apple&logoColor=white"></a>
</p>
<p align="center">
  <img alt="Version" src="https://img.shields.io/badge/version-1.2.0-40e0d0?style=flat-square">
  <img alt="Released" src="https://img.shields.io/badge/released-2026--11--30-555?style=flat-square">
  <img alt="Changes" src="https://img.shields.io/badge/changes-42-9674ff?style=flat-square">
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
| **Windows 10 / 11** | `AimJuster-v1.2.0-windows-x64.exe` (or the `.zip`) | Start it and press **Install**. It installs, opens and sets up Raw Accel if you leave that ticked. For the clean microphone, also install [VB-CABLE](https://vb-audio.com/Cable/) (free) and use **Audio → Set it up for me**. |
| **Linux x64** · preview | `aimjuster_1.2.0_amd64.deb` (or the `.tar.gz`) | Double-click → **Install**. For exact counts: `sudo usermod -aG input $USER`, then log out and in. |
| **macOS 11+** · preview | `AimJuster-v1.2.0-macos-universal.dmg` (or the `.zip`) | Drag to Applications, first start with right-click → **Open**, allow Input Monitoring. |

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

## Update log · v1.2.0

<sub>Released 2026-11-30 · 42 changes · <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/blob/v1.2.0/CHANGELOG.md">every version's log</a></sub>

#### Training

1. **Training path**: 6 chapters of 7 levels from first flicks to mastery, 1 to 3 stars per level, each star opening the next.
2. **Skills training**: 23 skills with three difficulties each: flicking, clicking, switching, tracking, precision, wide flicks, vertical, reflex, laser tracking, health targets, quickscope, strafe & shoot, strafe tracking, hold the zone, moving targets, both moving, six game cards and Minecraft PvP. Point at a card to see how the exercise moves.
3. **Training for your game**: VALORANT (head level, counter-strafe peeks), CS2 (crosshair placement, stop and shoot), Overwatch 2 and Apex Legends (tracking, health targets, strafe tracking), Fortnite (wide and vertical) and Rainbow Six Siege (precision).
4. **Every round turns like your game**: your game, DPI and sensitivity set the exact turn per mouse count and the field of view.
5. **Laser tracking**: hold the trigger and keep the beam on a moving target; only beam time on target counts. The beam leaves the gun's barrel.
6. **Health targets**: burn a target down with the beam; it breaks and a new one appears elsewhere (track, flick, track).
7. **Quickscope**: right-click to scope, then shoot; only scoped shots count.
8. **Movement training**: strafe with A and D; shots only count once you've stopped (counter-strafe), with a speed meter. Hold the zone: walk into a ring on the floor with WASD, shoot only from inside it, and it moves every 3 hits. Moving targets slide while you aim, and in Both moving you strafe too.
9. **Daily challenge, Aim rank and League**: one seeded round for everyone each day with a streak, a rank from four fixed rounds (Novice to Grandmaster), and a weekly league (rivals are labelled bots until online play opens).
10. **Scores that mean the same everywhere**: 100 points is par for the target's size and distance (Fitts's law), 3 stars means you beat it.
11. **Guns modelled in Blender**: pistol, rifle, SMG, sniper, shotgun, laser, revolver, marksman and LMG with recoil and muzzle flash, in your left or right hand.
12. **3D world look**: six room presets (night grid, daylight, void, neon, concrete, meadow), light or dark, every colour, and targets as orbs, cubes, voxels or rings.
13. **Feel**: hit marker, target pop, combo counter, synth sounds for hits, misses, stars and bests (7 hit sounds, a level for each, presets), controller rumble.

#### Results and progress

14. **Results screen after every round**: points counting up, stars, new best, hits, accuracy, time to hit, first-click hits, overshoot and undershoot (time on target for tracking), your rank on ranked rounds and a leaderboard of your best runs. R plays again, N goes to the next level.
15. **Stats & progress**: best and last plays, trends, where your first clicks land.

#### Minecraft

16. **Bridging**: Bridge 30, Speed bridge 50 and Free build on Minecraft Java's movement rules (walking, sprinting, sneaking, jumping, sneak stops at edges, 4.5-block reach, placing every 4 ticks), with your best times.
17. **1v1 against a bot**: Minecraft 1.8's reach, knockback, sprint-hits and w-taps; Shift sneaks and Space jumps; knock the bot off the platform. Easy, Normal or Hard.
18. **A real 3D player model**: the gray dummy, your own uploaded skin (64×64 or legacy 64×32, with its outer layer) or the AimJuster character, with walking, Minecraft's sneak pose, punches and a jump pose.

#### Audio and microphone (Windows)

19. **Clean microphone for every game and Discord**: AI noise removal (RNNoise's neural network), AimJuster's own voice isolation that learns your room's noise print, a keyboard-click remover, a voice gate, auto-gain that makes you louder and steady, a 3-band EQ, a compressor and a limiter, sent to a virtual microphone (VB-CABLE).
20. **Set it up for me**: finds your devices, checks the virtual cable end to end with test tones, measures your room and your voice and tunes everything.
21. **Voice changer**: Deep, High, Robot, Radio, Echo, Monster or your own pitch, robot and echo.
22. **Mic check**: hear yourself, record 5 seconds and play it before and after the cleanup.
23. **Push to talk / push to mute**: any key or a mouse side button; works while a game has focus without sending anything to it.
24. **App volume mixer**: volume, mute and a live level for every app, and ducking that turns other apps down while Discord plays sound.
25. **Output switch and game EQ**: swap headphones and speakers with one click or a shortcut, and a footsteps / voices / bass EQ for game sound.

#### Accounts and profile

26. **Optional account**: sign in with email and password, create one (username, email, password) or stay a guest; you stay signed in safely (Windows encryption).
27. **Profile**: banner, avatar, name, bio, joined date and your training stats; guests keep a local profile.

#### App and looks

28. **Sidebar**: slides shut to icons (button or Ctrl+B) and sits left, right or on top; custom icons for every page.
29. **Fifteen designs**: eight new (Arctic, Forest, Ember, Mono, Pixel, Hacker, Decomposed, Synthwave), each with its own motion.
30. **Fonts**: five built in, or drop your own .ttf or .otf on the window.
31. **Home banner**: rotating slides with the Discord server, game training, FrSpeefe's links, the low-delay check and support.
32. **Rebindable shortcuts**: twelve actions (pages, replay, mute, zoom, audio switch) you can change in Settings.
33. **Use everything with a controller**: stick pointer, A to click, B back, bumpers change page, only while AimJuster is the active window.
34. **Your devices**: names your mouse, keyboard and controller with their real polling rate, and an A–Z device list.
35. **Low delay**: checks the power plan, Game Mode, GPU scheduling, mouse acceleration and USB sleep, with one-click fixes, plus a ping, jitter and packet-loss test. No placebo tweaks.
36. **Save and share your settings**: export and import everything, or just the settings.

#### First start and help

37. **Welcome and quick setup**: sign in or play as a guest, then language, look, your game, your devices and how it should feel, with smooth steps, a progress track and keyboard control.
38. **Follow-along tour**: a spotlight that zooms onto each part of the app, skippable and replayable.
39. **Help & support**: searchable answers and the Discord server for everything else.

#### Languages

40. **25 languages**: English (UK and US), Portuguese (Portugal and Brazil), German, Spanish (Spain and Latin America), French, Italian, Dutch, Polish, Turkish, Russian, Ukrainian, Czech, Swedish, Norwegian, Danish, Finnish, Japanese, Korean, Chinese (simplified and traditional), Indonesian and Vietnamese. Machine-translated; corrections are welcome.

#### Speed and safety

41. **Light on your PC**: under 1% of one core while the window sits open, about 70 MB of memory, the window open in under 0.2 s.
42. **Safer imports**: a shared settings file can't point AimJuster at programs or folders, and session names, fonts and skins from files are checked. Chat and accounts keep their own server-side rules.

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
  <a href="https://github.com/sebastiangoldschmidt13-boop/AimJuster/issues/new?template=bug_report.yml"><img alt="Report a bug" src="https://img.shields.io/badge/Report-a%20bug-d73a4a?style=for-the-badge&logo=github&logoColor=white"></a>
</p>
<p align="center"><sub>Made by <b>FrDevSpeefe</b> · AimJuster is free; if it helps you, you can support it on 4Fund.<br>Found a bug? Use the bug report form and paste the result of <b>Settings → Check everything</b>.</sub></p>
