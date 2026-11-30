# AimJuster 1.2.0: tests, speed, security and requirements

Measured on 2026-11-30 with the release build (PC: Intel Core Ultra 9 275HX, RTX 5080 Laptop, Windows 11; raw results in docs/benchmarks/results-2026-11-30_2107.txt; the Hacker design's one high resting sample was re-measured at 0.0–0.6%). Every number below comes from a run you can repeat
(the command is next to it); nothing is estimated. Raw output: `docs/benchmarks/`.

## In one look

| | Result |
|---|---|
| Automated tests | 173 automated tests pass (143 core + 30 app), 0 fail |
| From-zero checks (fresh data folder) | self-test, setup, save and account-server checks: all PASS |
| Accuracy (40 simulated players with hidden biases) | captures 96% of what a perfect correction would; 0 false corrections on 12 unbiased players; 1 of 40 made slightly worse (+4% error) |
| Start-up | window on screen in 115–160 ms |
| Memory | about 70 MB (private), 90–125 MB working set |
| CPU, window open | under 1% of one core at rest (after 12 s without input, any design); 9–20% of one core while you use the window with a moving design (Classic is still) |
| Download | 15 MB single .exe, no runtime to install |
| Security review | 1 critical, 9 medium, 7 low found; all critical and medium fixed in the app or server except the 4 that need a signing key or an installer change (listed below) |
| Licence | MIT (free to use, change and share; keep the copyright notice) |

## What runs where

| | Minimum | Recommended (competitive) |
|---|---|---|
| **Windows** | Windows 10 (64-bit), any graphics with OpenGL 2.1 drivers, 2 CPU cores, 4 GB RAM, 100 MB disk | Windows 11, a 144 Hz+ monitor, a 1000 Hz+ mouse, 8 GB RAM |
| **Linux** *(preview)* | x64, X11 or Wayland, OpenGL 2.1, your user in the `input` group for raw mouse reading | same as Windows |
| **macOS** *(preview)* | macOS 11+, Apple Silicon or Intel, Input Monitoring permission | same as Windows |
| **Mouse** | any USB or wireless mouse; the polling rate is measured in Settings → Your devices | 1000 Hz or more, a fixed DPI you know |
| **Controller** | XInput (Xbox and most PC pads) for menus and rumble | wired, for the lowest delay |
| **Internet** | only for accounts, updates and the connection test; all training works offline | |

Raw Accel (Windows) is optional and installed only when you press Install; AimJuster Driver
(Windows) is optional and loads only in test-signing mode you turn on yourself.

## Best settings

- **In AimJuster:** set your game, DPI and in-game sensitivity in the quick setup so every round
  turns exactly like your game; keep "Reduce motion" off unless you want it static.
- **On Windows (Settings → Low delay checks these for you):** High performance or Best performance
  power mode while playing; Game Mode on; "Enhance pointer precision" off; USB selective suspend
  off; GPU scheduling on (test both).
- **In your game:** NVIDIA Reflex or AMD Anti-Lag on; fullscreen; with G-Sync / FreeSync cap a few
  fps under the refresh rate; mouse at 1000 Hz+.
- **Network:** a cable instead of Wi-Fi is the one change that really lowers jitter and packet
  loss. AimJuster deliberately has no "internet booster": games send UDP, which TCP tweaks don't
  touch.

## How it improves your aim

1. **It measures your hand, not a guess.** Calibration records your flicks and finds the
   directions you over- or under-shoot (left vs right, up vs down, a tilt). On 40 simulated
   players with known hidden biases it captured 96% of what a perfect correction would,
   and made no change to 12 unbiased players (0 false corrections).
2. **Training that follows the research on motor learning:** short, varied rounds (flick,
   tracking, switching, precision, reflex, movement), scored against Fitts's law so a star means
   the same thing at every size and distance, with instant feedback and your best vs your last.
3. **Your game's own conditions:** rounds turn with your game's degrees per count and FOV, and
   six games have their own levels (VALORANT head-level angles and counter-strafe peeks, CS2
   crosshair placement, Overwatch 2 and Apex tracking and health targets, Fortnite wide and
   vertical flicks, Rainbow Six precision), plus Minecraft bridging and a 1v1 with Minecraft's
   knockback rules.
4. **Habits that carry over:** movement rounds only count shots once you've stopped
   (counter-strafing), quickscope rounds only count scoped shots, laser rounds only count time
   with the trigger held.

## Training styles (1.2.0)

| Style | What it trains |
|---|---|
| Flicking, wide flicks, vertical | Fast, accurate first moves in every direction |
| Clicking, reflex, precision | Timing and small targets |
| Switching, health targets | Moving from one target to the next the moment one is done |
| Tracking, laser | Staying on a moving target (time on target, trigger held) |
| Quickscope | Scope, correct, shoot |
| Movement: strafe & shoot, strafe tracking | Counter-strafing; aiming while you move |
| Game paths (6 games) | Each game's typical fights |
| Minecraft: bridging, speed bridging, 1v1 | Block placing, sprint-hits, w-taps, knockback |

## Tests

- 173 automated tests pass (143 core + 30 app), 0 fail (`scripts\cargo.ps1 test --release`): scoring, physics (Minecraft movement and
  knockback match the published rules: walk 4.317, sprint 5.612, sneak 1.295 blocks/s, jump 1.2522
  blocks), saving and crash recovery, imports, translations, ping parsing and more.
- **From zero** (`scripts\bench.ps1`, each in an empty data folder): `--selftest`,
  `--setup-check` (install into a fresh folder), `--save-check` (change settings and quit at
  once), `--online-check` (the app's own account code against the live server).
- **Screenshot tour** (`aimjuster --tour <dir>`): opens every page and plays real rounds with a
  simulated player (flick, Minecraft, tracking, movement, laser, health targets, quickscope, Apex
  strafe-tracking), checks the rounds were saved, and photographs each step.
- **Server rules** were tested on the live database in transactions that were rolled back:
  forged timestamps are replaced by the server's, reserved names are refused, players can't write
  scores or change counters.
- **Not yet tested by hand:** a controller (rumble, menus), dropping your own font, creating an
  account through the screen (it sends a real email), the ping test on another network.

## Security

Reviewed 2026-11-30 (code and database), then fixed:

| Found | Fixed |
|---|---|
| Critical: a shared settings backup could set the folder AimJuster runs Raw Accel's `writer.exe` from | Imports never bring folder paths; network shares and relative folders are dropped when settings load (tested) |
| Medium: a session name in a backup could write outside the sessions folder | Names are reduced to letters, digits and dashes (tested) |
| Medium: an imported font path could point outside the fonts folder | Only a bare file name is accepted |
| Medium: a broken font could crash every start | Checked by a font parser first; a font that still crashes is skipped next start |
| Medium: a faked message time could dodge the chat limit | The server sets every timestamp itself (tested) |
| Medium: the sign-in file on Linux/macOS was readable by other users | Mode 0600 |
| Medium: deleting a message removed it from a report | Reports keep a copy |
| Low: `curl` found through the search path, `.curlrc` read | Windows' own `curl.exe` from System32, `.curlrc` ignored |
| Low: no size limits on imports and skins | 64 MB backups, 4 MB / 2048 px skins |
| Low: names like "admin" or "support" | Refused at sign-up (tested) |
| Low: the profile's server address was built from the user id | Only a real UUID is accepted (tested) |
| Low: a hand-edited settings file could hold a huge name or bio | Capped at load (20 / 160 characters, like the server) |
| Low: the ping test's server name goes on a command line | Only letters, digits, dots, dashes and colons; Windows' own ping.exe (tested) |

Still open (need a decision or a key, not code alone): signing updates and the app (Authenticode
or an Ed25519 key, so updates prove who published them), installing the driver from an
admin-only folder, removing the test certificate on uninstall, pinning the Raw Accel installer's
hash.

Fair play: AimJuster never reads game memory or the screen, never aims or shoots for you, never
presses keys in a game, and its input features stay off while a kernel anti-cheat game runs.
