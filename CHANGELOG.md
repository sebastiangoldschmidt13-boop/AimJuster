# Update log

Every change has a number, a title and what it does. Newest version first.

## v1.1.1 (2026-11-30)

Bug fixes and speed: lighter on your PC, nothing you change is ever lost, and AimJuster Driver now comes with the Windows install.

### Driver
- **AimJuster Driver in the one-click install**: installing AimJuster on Windows now also puts the driver (ajdrv.sys with its install, removal and test-signing scripts) in a driver folder beside the program, and every update keeps it current. On the Apply page you can open that folder and start the install or removal as administrator, in a window that shows each step and refuses anything that could leave your mouse dead. Windows only; it still loads only in test-signing mode until it has a Microsoft signature.

### Saving
- **Nothing you change is lost**: every setting is still saved the moment you change it. Fast slider drags are bundled into one write every 0.4 seconds, and anything still waiting is written before AimJuster closes, updates or hides in the tray. Settings that didn't change aren't written again.
- **Unsaved flick curve edits are kept**: changes in the flick curve editor and the straight-lines angle that you haven't saved to a preset yet come back after a restart, an update or a crash.

### Speed
- **Lighter moving backgrounds**: designs with a moving background slow to a gentle drift after 15 seconds without input, which cuts the work while AimJuster sits open to about a quarter (measured), and run at 24 instead of 30 frames a second while you use them. Terminal and Carbon draw their lines as one shape. Classic still uses no CPU at rest.
- **Less work in the trainer and on the Design page**: your crosshair is drawn into pixels once instead of on every frame, and the design previews only move while you point at one.

### Fixes
- **Light designs everywhere**: the flick curve graph, key layout, controller page and result charts follow the design you picked instead of staying dark in Paper or on a light background of your own.

## v1.1.0 (2026-11-30)

The design update: make AimJuster look the way you like, and build your own crosshair for your games.

### Design
- **Design page**: a new page in the sidebar (Setup → Design) for how AimJuster looks and for your own crosshair.
- **Seven designs**: Classic, Glass, Aurora, Carbon, Terminal, Paper and Clay. Each has its own colours, corners and moving background, and brings pages in its own way: glide, drift, rise with a glow, snap in from the side, type open, drop in, bounce.
- **Your own background and accent colour**: a colour wheel with a brightness bar, plus hex, R G B and H S V numbers and a key pad for typing a hex code by clicking. Light backgrounds switch the text to dark by themselves.
- **Calm when it matters**: moving backgrounds pause while you train, while the window is in the background, and with "Fewer animations"; Classic looks exactly like 1.0.

### Crosshair
- **Crosshair editor**: colour, outline, centre dot, inner and outer lines (length, thickness, gap, opacity) and a T shape, with a zoomed and a real-size preview over a dark, bright, sky or busy background.
- **Paint your own**: draw a crosshair pixel by pixel on a 15, 21 or 31 grid, with mirroring, an eraser, your own colours and "start from my lines".
- **Import and export for your games**: VALORANT profile codes and CS2 share codes both ways (older CSGO- codes import too), CS2 console lines, a Minecraft resource pack installed with one click, the values to set in Overwatch 2, a PNG picture, and AimJuster's own code that carries everything, painted pixels included.
- **Saved crosshairs**: keep as many as you like and switch with one click; optionally use yours in AimJuster's trainer and 3D flick test.

## v1.0.0 (2026-11-29)

First public release, made by FrDevSpeefe.

### Aim
- **Calibration**: about 100 flicks in 16 directions; AimJuster reads raw mouse counts and finds your steady overshoot per direction (overall, vertical, left, up, rotation), checked on flicks it never saw.
- **Blind check, Coach and practice**: an A/B round that hides which profile is on, drills for what holds you back, and progress over time.
- **Find my best sensitivity**: one round of 60 targets mixes five sensitivities in shuffled order and fits the one you aim best with, within what your mousepad allows.
- **3D flick test**: a 3D room you look around in at your exact game sensitivity, with your preset and curve applied; time to hit, first-click accuracy and error.
- **Mousepad measuring**: one sweep gives your pad size, or your mouse's true DPI when you know the pad's width, and checks that a 180° turn fits.

### Mouse curve
- **Flick curve**: calmer slow movement, normal middle, faster flicks; presets, a flick test that sets it up for you, and a strength slider with undo.
- **AimJuster Curve**: drag up to 12 points on the live graph; smooth, never overshoots your points, applied exactly as drawn.
- **Straight lines and distance correction**: angle snapping for wobbly sweeps, and an automatic correction for short vs long flicks.
- **Hand tests**: Extra tools proves, with your own hand, that the driver applies your direction values and your curve, speed by speed.

### Driver
- **Raw Accel install**: downloads the free, Microsoft-signed driver from its official release, checks checksum and signature, and puts your settings back after every restart.
- **Game mode**: the right preset for the game in front, switched automatically, with optional learning while you play.
- **AimJuster Driver**: our own driver, built and tested, in the Windows .zip (driver folder) with install scripts; until it has a Microsoft signature Windows loads it only in test-signing mode.

### Keyboard, mouse and controller
- **Key layout**: any key or mouse side button can be another key, nothing, a text, a shortcut or an AimJuster function, everywhere or per game; Ctrl+Alt+End pauses everything.
- **Last input wins**: A/D and W/S like Snap Tap, always off in CS2; nothing changes in kernel anti-cheat games.
- **Live input and tests**: every key and button lights up live, plus a heatmap, a switch chatter test and a clicks-per-second test.
- **Controller page**: Xbox and PlayStation live view, drift and range checks with deadzone advice, battery, rumble, button check.

### Overlays
- **Input overlay**: one click for keyboard and mouse, keyboard only, mouse only or cursor movement only; keys, mouse buttons, movement trail, controller and live stats; transparent on screen or as a window for OBS; drag it anywhere.
- **Stats overlay**: mouse polling rate, monitor refresh rate, ping, CPU / GPU / RAM load, GPU and CPU-area temperature, clock, session time.

### App
- **Linux and macOS (preview)**: calibration, results, coach, blind check, sensitivity finder, 3D flick test, mousepad and the game and DPI numbers on Linux (exact counts from /dev/input, or the window's unaccelerated movement) and macOS 11+ (exact counts through IOKit, universal app for Apple Silicon and Intel). Built and tested by GitHub's machines, not yet tried by hand.
- **Setup and background**: one-click install with shortcuts (and Raw Accel in the same step if you want), plus .deb and .dmg packages on Linux and macOS, start with Windows, tray, one copy at a time; a newer version replaces the installed one and keeps your settings.
- **Look and feel**: animations, live status and quick actions on Home, grouped sidebar, interface size, fewer-animations option.
- **Updates and update log**: AimJuster checks for a new version at start and every 12 hours, shows an Update button with the new version's numbered update log, and on Windows updates itself in one click (download checked against its SHA-256); "What's new" after an update, and every earlier version's log stays in the app.
- **Bug reports and ideas**: forms on the project page for bug reports and feature requests, plus contributing and security notes.
- **Check everything**: every end-to-end check in one click.
- **Safe saving**: settings, presets and sessions are written safely with a backup copy, so a crash, a forced exit or a power cut never loses them.
- **Licence**: MIT; credits and third-party notices included.
