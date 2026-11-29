# Everything that was asked for, and what proves it

Each request from the build, where it lives in the app, and the check that shows it works.
"Done" means built and checked on the real PC. "Partly" and "Not possible" say exactly what is
missing and why. Last full run: 2026-11-29, `AimJuster.exe --check-everything` PASS, 82 + 2 unit
tests pass, driver harness 34/34.

Proven on the test PC with Raw Accel 1.7.1: the driver changes real mouse movement through both the
direction values and the flick-curve table (two-phase hand test passed). Games read the same mouse
data, so they get the same values. Not tried yet: a full game session with learning switched on,
and AimJuster Driver (needs test signing or a signed release).

## Mouse and aim

| Asked for | Where | Proof | State |
|---|---|---|---|
| Per-direction sensitivity calibration (the core, like PureVector) | Calibrate, Results, Verify pages | Self-test: three simulated players, hidden biases recovered through the real trainer, parser and fit (`--selftest`) | Done |
| Our own Raw Accel replacement, in Rust, faster | `driver/` (ajdrv.sys, C kernel filter, profile v2) and `src/core/ajdriver.rs` | Bit-for-bit digests between driver C and Rust (3 streams), harness 34/34, 11.7 ns per packet directional, 34.9 ns with the curve | Partly: built and tested, but Windows only loads it with test signing (needs Secure Boot off) or once it is signed. Raw Accel is the working route meanwhile |
| Flick curve: faster when you move fast, slower when slow (Raw Accel style acceleration) | Flick curve page, `src/core/flick.rs`; saving sends it to Raw Accel at once | 6 unit tests; `--rawaccel-check` on a real Raw Accel 1.7.1: the table is accepted and sent to the driver (it was rejected before: AimJuster wrote the mode as "lookup", Raw Accel calls it "lut"). The in-app driver test's second phase runs real hand movement through the same table | Done; the two-phase driver test passed by hand on the test PC (2026-11-29), and a saved curve (x0.86 slow, x1.18 fast) was live in Raw Accel right after saving |
| Enable / disable switches for the flick curve | Flick curve page, master switches (and Ctrl+Alt+F10 / tray "Correction off") | Screenshot `15_flick_curve.jpg`; the game mode check presses the hotkeys | Done |
| Test that measures your errors and sets the curve itself | Flick curve page, "Test & set up automatically" | `flick::suggest` tests; the curve is only kept if it beats a plain sensitivity (round 9, `docs/tuning/round9_curve_vs_constant.txt`) | Done |
| Custom curve (Custom Curve style) | Flick curve sliders plus the distance curve on Results | Results card shows the plain-sensitivity rival so a curve that doesn't help is not used | Done |
| Aim-assist-like feel (like a controller) | "Assist feel" flick preset: 0.60x on slow, small corrections, 1.10x on flicks | `presets_are_valid_and_neutral_is_skipped` checks the preset is valid; the feel itself is yours to judge in Practice | Done, target-free. Real aim assist (pulling toward enemies) is not built: it needs reading the game and is a cheat |
| Straight lines when your hand can't draw one | Flick curve page, "Straight lines" (angle snapping) | 5 harness checks in the driver, mirrored in Rust, digest stream 3 | Done |
| Smoothing | Not built, on purpose | Smoothing averages movement over time and always adds delay; the checklist itself says it is best off for aiming. Straight lines covers the wobble case with no delay. The page says this | Left out, explained in the app |
| Error correction in real time while you play, learning from your own games, all local | Game mode page, "Learn while you play"; `src/core/ingame.rs`, `src/core/tune.rs` | `learns_a_hidden_bias_from_game_flicks_alone` (4/4 sessions within 3.5%), convergence test that never drifts from the truth, false-change gates (48 flicks minimum, 3% margin). `--learn-check` (also in Check everything) runs a simulated player's raw reports through the real learning path: detected 48/48 flicks, saved a preset within 2.1% of the hidden bias plus the "(before learning)" copy, wrote it to a scratch Raw Accel folder and restored it | Done; only runs while a game rule is active and a driver carries it. Nothing leaves the PC. Not yet tried in a real game with a driver running |
| Install Raw Accel for you (the free acceleration driver) | Extra tools page, "Install Raw Accel" | Downloads the latest official release (RawAccelOfficial on GitHub), refuses it unless the SHA-256 matches GitHub's checksum and the driver is Microsoft-signed, copies it to Programs\RawAccel, runs its installer (Windows asks for administrator permission). Dry run of the script on the test PC: v1.7.1 downloaded, checked and copied. Real install on the test PC: driver registered in the mouse filter stack | Done; the driver starts after one Windows restart |
| Corrections survive a restart | AimJuster re-applies Raw Accel's settings.json each time it starts (Raw Accel's driver forgets settings at boot, per its FAQ) | Runs only when the driver is running and a settings file exists | Done; needs AimJuster to start with Windows (one button on Extra tools) |
| Proof that the driver really changes your mouse | Extra tools, "Test the driver": you circle the mouse; vertical speed is set to x0.4 through Raw Accel for 3 s and compared with 3 s before; your settings go back afterwards (also if the window closes mid-test) | Decision logic unit-tested (works / no effect / unclear). Software-sent moves don't pass the driver, so only a real hand can run it | Passed by hand on the test PC (2026-11-29): both phases changed real mouse movement as expected |
| Custom Curve | Extra tools: link and explanation | Paid, has its own driver, its makers say not to run it next to another mouse driver; AimJuster's flick curve covers the same idea | Link only, by design |
| Change DPI | Extra tools explains: the sensor's DPI is only changed by the mouse's own software; Raw Accel's Output DPI scales every movement like a DPI change, and AimJuster's overall sensitivity goes there | | Done as far as software allows |
| Per-game sensitivity profiles | Game mode: rules per game, automatic switch when the game is in front | `--game-mode-check` (fake game in front -> its preset in the driver, hotkeys pressed) | Done |
| Aim trainer | Calibrate trainer, Coach drills, Practice | Tour screenshots 03, 12, 13; self-test uses the same trainer | Done |
| DPI | Settings (DPI used for cm/360 and Raw Accel's speed scale) | Shown on the Keyboard & mouse page | Done for AimJuster's maths. The mouse's hardware DPI can only be set in its own software (no common Windows interface) |
| Polling rate | Keyboard & mouse page, mouse check (measures the real report rate) | Live measurement, screenshot `17_keyboard_mouse.jpg` | Measured. Setting it is only possible in the mouse's software |
| Windows "Enhance pointer precision" | Keyboard & mouse page, Windows checks, "Turn it off" | `--check-everything` reads the real setting; the fix calls SystemParametersInfo (not clicked in testing, to leave the owner's settings alone) | Done |
| Mouse button assignments | Remap: Mouse 4, Mouse 5 and middle button can act as any key | `--keyboard-check`: Mouse 5 through the real low-level mouse hook, click swallowed, F16 sent down and up; the mouse hook is only added when a mouse button is remapped | Done (left/right click are not offered, to keep the PC usable) |

## Keyboard

| Asked for | Where | Proof | State |
|---|---|---|---|
| Change what a key does (remap), any keyboard | Keyboard & mouse page | `--keyboard-check`: real hook + SendInput with F13-F24, remap F24 -> F23 down and up | Done |
| Game-specific binds (per-game keys) | Same card, "only in <game>" picker | `game_binds_only_in_their_game` test (any of a game's .exe names, e.g. both Apex builds; old settings files still load) and `--keyboard-check` through the real hook: the bind for the program in front fired, the bind for another game stayed off. Games with kernel anti-cheat are not offered | Done |
| Last input wins: hold A, press D, D takes over | "Last input wins" card | `last_input_wins_like_snap_tap` test plus the live hook check | Done; always off in CS2 (Valve kicks for it) and in kernel anti-cheat games |
| Macros | "Text macros" card | `macros_only_on_the_desktop` test, live hook check | Done, desktop only: gameplay macros are banned in almost every game |
| Sticky Keys / Filter Keys | Windows checks, "Turn the shortcuts off" | `--check-everything` reads the real settings; fix not clicked in testing, as above | Done |
| Keyboard polling rate | Explained in the app | A keyboard only reports when a key changes, so Windows can't measure it reliably | Not possible from Windows: set it in the keyboard's software |
| Rapid Trigger, its reset distance, adjustable actuation, per-key / WASD actuation | Explained in the app | Need magnetic or analog switches; the setting lives in the keyboard's firmware | Not possible from software for every keyboard |
| Works in all games, every keyboard and mouse, everywhere on the desktop | Raw input (any HID mouse), low-level keyboard hook (any keyboard) | Live input test passes 4 of 4 while the PC is in use; keyboard check | Done, with each game's rules: nothing in VALORANT/FACEIT, no last-input-wins in CS2, no macros in games |

## Keys, controller, updates

| Asked for | Where | Proof | State |
|---|---|---|---|
| Our own custom curve ("like Custom Curve"), open source | Flick curve page, "AimJuster Curve (drag points)" | 2 unit tests (goes through every point, never overshoots, flat outside, old curves load); written as Raw Accel's table, which `--rawaccel-check` sends to a real Raw Accel 1.7.1 | Done |
| Any feature on any key, any keyboard and mouse | Key layout page: another key, nothing, text, shortcut, AimJuster function; everywhere or per game | `any_action_on_any_key` unit test; `--keyboard-check` covers a disabled key, a shortcut and a function key through the real hook | Done; live check to rerun with no anti-cheat game open |
| Safety for key settings | Ctrl+Alt+End pauses everything (checked on physical keys before any binding); texts/shortcuts blocked in listed games and anything full-screen; nothing in kernel anti-cheat games | `emergency_chord_is_ctrl_alt_end` unit test | Done |
| Xbox and PlayStation controller support | Controller page: live view, drift and range checks with deadzone advice, battery, rumble | Report parsing unit-tested (DS4 USB/Bluetooth, DualSense USB, XInput); `--pad-check` starts and stops both readers (XInput found on the test PC) | Built; no controller connected on the test PC yet, PlayStation reading marked untested |
| Controller "settings and functions" | Deadzone and outer-range numbers to set in each game | Unit tests for drift and range | Done for measuring; AimJuster doesn't rewrite controller input for games (needs a virtual-controller driver that anti-cheats flag) |
| Aim assist for mouse, keyboard and controller | Mouse: "Assist feel" flick preset (calmer small corrections, no targets). Controller: the game's own aim-assist setting | | Target-based aim assist not built: it reads the game and is a cheat |
| Input overlay, also for OBS | Key layout page, "Input overlay" card | Checked on screen on the test PC: drawn see-through over a borderless game | Done |
| Mousepad measuring | Settings, "Mousepad" | `core::mousepad` test (pad size, true DPI, fit) | Done; not yet swept by hand |
| Faster, more accurate settings research | Calibrate, "Find my best sensitivity" (mixed-sensitivity round, mousepad cap) | `core::sensfind` tests (finds a simulated player's best sensitivity, balanced schedule) | Done; not yet run by hand |
| Flick curve "no difference in games" | Extra tools, "Test your flick curve on your hand" | `measured_gain` test; Raw Accel accepts the test file | Passed by hand on the test PC (2026-11-29): the driver applies the curve; the "no difference" feeling came from a gentle curve (x0.86-x1.18), so the Flick page now has a strength slider |
| Update to a newer version | Start the newer exe: it offers to replace the running installed copy | Built | Live test pending (needs one click) |
| Stats overlay (Hz, ping, CPU / GPU / RAM, temperature) | Key layout page, "Stats overlay": drag it anywhere, pick what shows | `--stats-check` on the test PC: GPU 85 °C / 49 % (nvidia-smi said 85 / 48 %), display 240 Hz, ping 27 ms, CPU-area 90 °C | Done; a game's FPS and exact CPU core temperatures aren't offered (need hooking or a kernel driver) |
| Input overlay background really transparent | "Transparent" background draws nothing behind the keys; "Soft panel" keeps a dark plate | Seen over a game on the test PC | Done |
| Update log with numbers and descriptions | About page, "Update log"; "What's new" once after each update | Built from `CHANGELOG.md` inside the exe; screenshot `24_about_update_log.jpg` | Done |
| Update check button | About page, "Check for updates" (GitHub's releases API), optional check at start | Version compare unit-tested | Built; the real check answers "no release yet" until the GitHub page exists |
| Release banner and app icon | `docs/banner.png` (drawn by the app itself), `assets/icon-256.png` | Tour step 22 | Done |
| 3D flick test | Calibrate page, "3D flick test": your game sensitivity, preset and curve | Tour screenshot `23_arena3d.jpg`; driver held neutral while it runs | Done; not yet played by hand |
| GitHub post package | README, update log, release notes, post texts, bug report and idea forms, contributing, security, third-party notices | Files in the repo | Ready; not published (needs the GitHub account and your OK) |
| Linux and macOS versions | Linux x64 tar.gz with installer; macOS universal .app. Calibration, results, coach, blind check, sensitivity finder, 3D test, mousepad, DPI and game numbers; Windows-only pages hidden | Type-checked locally for both; GitHub Actions builds, unit-tests, self-tests and runs the screenshot tour on Linux and macOS | Preview: not tried by hand on a real Linux PC or Mac. Mouse reading: Linux evdev (exact counts) or window fallback; macOS IOKit (exact counts) or window fallback |
| Credits and licence | MIT, "Copyright (c) 2026 FrDevSpeefe", SPDX line in every source file, About page credits | | Done |

## Sound and lighting

| Asked for | Where | Proof | State |
|---|---|---|---|
| Turn off distracting sounds | Keyboard & mouse page, "Sound and lighting": checks the Windows sound scheme, opens the "No Sounds" picker and Do not disturb | Registry read of the sound scheme (unreadable shows as unknown, never as fine); screenshot `18_sound_lighting.jpg`. The buttons open Windows' own pages; not clicked in a test run yet | Done |
| Simple static lighting colour | Same card, opens Windows 11 Dynamic Lighting (one colour or off for compatible RGB devices of any brand) | Screenshot; button not clicked in a test run yet | Partly: devices Windows doesn't list keep their lighting in their own software |

## App, setup and speed

| Asked for | Where | Proof | State |
|---|---|---|---|
| A real .exe with a high-end setup (desktop shortcut and so on) | First start shows the setup screen: Install / Just run it; Start menu and desktop shortcuts, uninstaller entry | `--setup-check`: installs into a scratch folder, checks shortcuts and the uninstall key, uninstalls | Done |
| Animations | Page fade and slide, gliding navigation bar, animated setup glow, live flick graph | Visible in every screenshot run | Done |
| Light and fast | Window open 0.007% of all cores, in the tray 0.013%, game mode in the tray 0.007%; about 85 MB RAM; 6.8 MB exe; window in 0.5 s (v1.0.0 build, 2026-11-29) | `scripts\perf-test.ps1` on the shipped exe | Done |
| Runs in the background, everywhere on the desktop | Tray icon, starts with Windows (optional), single copy, a second start opens the first | `scripts\tray-test.ps1`: 5/5 steps (close hides to tray, reopen, quit) | Done |
| Test function for everything | Settings, "Check everything" (also `--check-everything`) | Runs self-test, live input, keyboard and mouse hooks, game mode, learning while you play, setup and uninstall, Windows settings, driver status | Done |
| Saving | Presets, settings, learned pools in the data folder; the version before any automatic change is kept as "<name> (before learning)" | Game mode and setup checks save and reload settings on every run; Raw Accel writes keep a backup (`rawaccel_switch_restores_the_players_own_accel`). No separate unit test for the "before learning" copy | Done |
| One research agent for extra features | `docs/KEYBOARD.md` | Research notes with sources | Done |
