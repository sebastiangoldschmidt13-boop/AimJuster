# Testing AimJuster

Everything here can be re-run: `cargo test --release`, `aimjuster --selftest`,
`aimjuster --bench`, `aimjuster --tour <dir>`, `scripts\tune.ps1 <round>`, `driver\build.ps1`.
Raw outputs of every tuning run are in [`docs/tuning/`](tuning/).

## 1. Unit tests (96 + 8)

| Area | What is proven |
|---|---|
| Profile maths | Transform order equals Raw Accel's (`rotate â†’ scale â†’ left â†’ up`), exact inverse in 720 directions, composition with existing Raw Accel values, balance and strength. |
| Flick parser | Primary-submovement end, overshoot ratio (Â±3%), corrections and reaction time at 125, 500, 1000, 4000 and 8000 Hz; rejects anticipation and no-click trials; applies a test profile per report. |
| Fitter | Recovers a known profile from clean data; unbiased with noise; ignores 10% gross misfires; leaves a balanced player unchanged. |
| Methods | Medians, harmonic and matrix recover clean profiles; Auto prefers Robust on near-ties; held-out error ranks the right model better. |
| Raw Accel | Patching changes only the five directional fields and keeps every other value and key order; backup; default file has every required field; non-Raw-Accel files rejected; **writing the same calibration twice gives the same file as once**. |
| Storage | Settings, presets, share codes (all lengths), full backup â†’ restore into an empty folder. |
| Games | cm/360 maths, DPI rounding, every vertical-setting kind, console line, pitch fallback. |
| Blind check | Balanced A/B order; detects a real improvement. |
| Distance correction | The power curve is continuous at its floor knee and clamped to the cap; a simulated range effect is fitted and lowers held-out error; a player without one gets no curve; the Raw Accel export scales sensitivity and curve correctly for the mouse's DPI setting. |
| Driver maths | Layout (576 bytes, v2 with a 32-point speed-curve table) and IOCTL codes; neutral profile passes counts bit-for-bit; integer output within one count (+3Â·10â»âµ of travel) of exact maths over 20 000 reports at 1â€“400 counts/report for three profiles; the curve table within 1% + 1 count of the exact curve at 125, 1000 and 8000 Hz; **bit-identical to the C driver** (both digests of `driver/test/transform_test.c`, with and without a curve). |
| Trainer | A full calibration with a simulated player through the real trainer event logic recovers the hidden bias; practice applies the profile to every report. |

## 2. End-to-end self-test (`--selftest`)

Three simulated players, each run through the real trainer logic (manual clock), parser and
fitter. All pass: worst ratio error 2.2%, rotation error â‰¤ 0.6Â°.

## 3. Real-window tour (`--tour`), run four times

The real window, driven by a simulated player on a sped-up clock: calibration, results, blind
check, apply, presets, settings, about, tutorial, tutorial practice â€” 12 screenshots per run.
Hidden bias overall âˆ’9%, vertical âˆ’7%, left +5%, up âˆ’3%:

| Run | Vertical error | Left error | Result |
|---|---|---|---|
| 1 | 0.05% | 0.98% | PASS |
| 2 | 0.11% | 0.11% | PASS |
| 3 | 0.17% | 2.95% | PASS (up detected too: 1.4% off) |
| 4 | 0.42% | 0.15% | PASS |

(The 3% "up" is below what 96 flicks can separate from noise, so it is correctly left at "no
change".)

**Tour with the distance correction (v1.0.0 final, 8 runs).** The tour player now also has a
realistic range effect (âˆ’0.15: short flicks long, long flicks short), so the runs exercise the
distance card, the Apply page and the Coach with a curve. Honest results:

- The recovery check (each directional value within 3.5% of the hidden bias) passed in **3 of 8
  runs** (the four runs above, before the range effect, all passed). The misses: the 5% left bias
  left at "no change" (4.76% off) in 5 runs, and vertical 5.2â€“5.7% off in 3. With a range effect
  on top, 96 flicks are near the limit for separating a 5% asymmetry from noise. A Precision round
  (144 flicks) is the remedy the app already suggests when spread is high.
- The distance correction passed its own held-out check in **4 of 8 runs** (14.5% â†’ 5.7%,
  13.3% â†’ 7.6%, 12.9% â†’ 6.8%, 8.6% â†’ 7.5%) and stayed off in the others.

The screenshots in `docs/screenshots` are from run 32 (recovery pass, curve 8.6% â†’ 7.5%).

## 4. Accuracy benchmark and the five tuning rounds

Simulated players have a hidden directional bias, signal-dependent motor noise (6â€“13% along,
3â€“6% sideways), a range effect, 0â€“7% misfires and a polling rate from 125 Hz to 8 kHz. Each goes
through the full pipeline; the resulting profile is scored on 4 000 fresh flicks against doing
nothing and against the perfect profile.

| Round | Question | Outcome |
|---|---|---|
| 1 | Baseline | 93â€“98% of the perfect improvement captured; found a self-test case where a fixed model ladder dropped a real 6% left bias â†’ switched to paired cross-validation. |
| 2 | Confidence level, minimum effect | Neither changed results â†’ the remaining regressions weren't a gating issue. |
| 3 | Prior width, outlier rejection, polling bias | Prior 0.08 lowered parameter error everywhere. Systematic bias < Â±0.3% at 125 / 500 / 1000 / 8000 Hz. Bootstrap coverage checked against truth. |
| 4 | Strength, unbiased players, balance-only mode | Strength 100% best (unbiased estimator). Found false corrections on balanced players; traced to (a) a relaxing multiple-testing bar and (b) dropping the overall-speed parameter, which pushed its offset into a fake asymmetry. Both fixed. |
| 5 | Final validation on fresh seeds | See below. Five methods compared; Robust kept as default. |

### Round 6: held-out check (settings frozen, seeds never used while tuning)

Full output: [`tuning/round6_holdout.txt`](tuning/round6_holdout.txt). Nothing was tuned after it.

| Scenario | None â†’ AimJuster â†’ perfect | Captured | False corrections |
|---|---|---|---|
| Typical players (201) | 11.11 â†’ **8.21** â†’ 7.98 | 96% | 0 / 12 |
| Typical players (202) | 11.24 â†’ **8.66** â†’ 8.34 | 96% | 0 / 9 |
| Quick, 48 flicks (203) | 9.96 â†’ **8.23** â†’ 8.04 | 95% | 1 / 11 |
| Precision, 144 flicks (204) | 11.20 â†’ **8.02** â†’ 7.99 | 97% | 0 / 9 |
| Noisy Ã—1.6 (205) | 14.52 â†’ **13.50** â†’ 13.45 | 89% | 2 / 17 |
| 125 Hz mice (206) | 11.29 â†’ **8.39** â†’ 8.37 | 97% | 3 / 14 |
| All balanced players (207) | 9.25 â†’ **8.40** â†’ 8.30 | 93% | 6 / 60 |
| App default, direction only (208) | 10.58 â†’ **9.83** â†’ 9.83 | 81% | 3 / 12 |

At shipped settings about **1 in 10 perfectly balanced players** gets a small false directional
correction (largest 4â€“6%). That's the price of detecting real 5% asymmetries in one Standard
round; the blind A/B check is there to catch it.

### Method comparison, held out (60 players per run)

| Method | Median error, mixed (209) | Median error, balanced (210) | False corrections mixed / balanced |
|---|---|---|---|
| **Robust** (default) | **7.94** | 8.51 | **1 / 16 Â· 6 / 60** |
| Direction medians | 8.03 | 8.67 | 13 / 16 Â· 50 / 60 |
| Harmonic | 8.00 | 8.61 | 11 / 16 Â· 45 / 60 |
| Linear matrix | 8.01 | 8.60 | 7 / 16 Â· 14 / 60 |
| Auto | 7.99 | **8.44** | 6 / 16 Â· 12 / 60 |

Robust is most accurate on mixed players and by far the most careful. Auto was slightly more
accurate on an all-balanced population (8.44 vs 8.51) at twice the false-correction rate.

## 4b. Real data and the "wouldn't help" guard

The first real calibration (one person, 1000 Hz mouse, 96 flicks, 95 clean) showed the fitted
correction would have made held-out flicks **worse** (14.8% â†’ 16.1%): a strong distance effect and a
17% spread. AimJuster now never recommends a correction (from any method) that doesn't beat "no
change" on held-out flicks; it says so and the Coach takes over. On the held-out benchmark seeds the
guard kept the median error the same or better everywhere and cut players made worse: typical
4 â†’ 0, quick 5 â†’ 2, very noisy 17 â†’ 7, all-balanced 9 â†’ 5 (`tuning/round7_guard.txt`).

## 4b2. Automatic distance correction (round 8)

A one-number-per-direction profile can't fix a range effect (short flicks long, long flicks
short), so AimJuster fits a Raw Accelâ€“style power curve on report speed, together with overall
sensitivity, and checks it by replaying the recorded reports of held-out flicks (5 folds). It is
offered only when it beats "no change". Benchmark, 40 players per row, scored per report on fresh
flicks (`tuning/round8_curve.txt`):

| Players | none | perfect direction-only | AimJuster + curve | curve used | made worse |
|---|---|---|---|---|---|
| Realistic (301) | 10.76 | 10.26 | **9.35** | 22 / 40 | 9 (largest +6.9%) |
| Strong range âˆ’0.2 (302) | 12.35 | 10.53 | **9.24** | 35 / 40 | 2 (largest +6.7%) |
| No range effect (303) | 10.96 | 9.77 | 9.81 | 3 / 40 | 1 (largest +1.5%) |
| All balanced (304) | 8.74 | 8.74 | 8.25 | 18 / 40 | 6 (largest +3.1%) |

**Round 9: the curve must beat a plain sensitivity change** (`tuning/round9_curve_vs_constant.txt`).
Round 8's "made worse" players all had a faint range effect (âˆ’0.02 to âˆ’0.07) and a nearly flat
curve: it beat "no change" only because it acted as an overall sensitivity change, and its speed
dependence added noise. It also bypassed the "change overall sensitivity" switch, which is off by
default. Now each fold also fits the best constant gain, and the curve has to beat that too:

| Default mode (balanced) | none | perfect direction-only | round 8 | **round 9** |
|---|---|---|---|---|
| Realistic (301) | 10.76 | 10.26 | 9.35, 9 worse (+6.9%), curve 22/40 | 10.32, **6 worse (+3.8%)**, curve 4/40 |
| Strong range (302) | 12.35 | 10.53 | 9.24, 2 worse | **10.06**, 2 worse, curve 27/40 |

With overall sensitivity allowed: realistic 8.62 (perfect 8.50, 5 worse, largest +3.8%), strong
range 9.42, no range effect 8.28 (curve 1/40), all balanced 8.02 (2 worse, was 6). The round 8
median in the realistic row came from the curve changing overall speed; round 9 gives up that
median to stop doing it behind the user's back and to halve the worst harm.

Also tried and rejected in round 9: removing the distance effect before the directional fit. It
cut false corrections on balanced players (4 â†’ 2 of 40) but hurt strong-range players (9.42 â†’ 9.55
with the curve) and added a false correction at 125 Hz, so the tuned fitter stays as it was.

Real session (the same 95 flicks as 4b): the curve alone would not have helped (12.87% â†’ 12.96%),
the joint distance + overall fit did (**12.87% â†’ 11.96%**: exponent 0.29, floor 0.75, cap 1.5), so
the app now says "automatic distance correction ready (no direction change needed)".

## 4b3. Game mode and auto-tune

**Game mode, end to end on a real PC** (`--game-mode-check <scratch dir>`, scratch Raw Accel
folder with a stand-in `writer.exe`; refuses a folder with a real Raw Accel install): the real
worker thread read the program in front (`claude.exe`), put that rule's preset into
`settings.json` (vertical 0.9000 plus the distance curve as Raw Accel power acceleration) and ran
the writer; with the rule removed it switched to the desktop preset (left 1.0500) and put the
player's own acceleration back; then Ctrl+Alt+F9, pressed through Windows' keyboard input,
turned the correction off (driver neutral) and on again, and Ctrl+Alt+F10 stepped to the next
preset, each confirmed in the file; on stop the file was restored exactly. One backup for the
whole run. (The key presses are skipped while an anti-cheat game is running.) Unit tests: rule matching by .exe name (case, paths), per-game
then desktop decisions, AimJuster's own window never triggers a switch, driver values identical to
the Apply page, accel restore, hotkey cycle order.

Not yet tested: switching with a real Raw Accel install (its real writer.exe loading the file
into the driver) while a real game is in front, and the hotkeys pressed inside a fullscreen game.
Both need Raw Accel installed (a driver install and a restart) on the player's own PC.

**Auto-tune** (`src/core/tune.rs`, 4 tests): with the active profile only half-fixing the
vertical bias and missing a 7% left bias, it finds both and the next profile is closer to the
truth; with a correct profile it changed nothing in 10 of 10 pools (the first version changed 2
of 5, mostly 1.4% overall nudges, so it now leaves overall sensitivity to the user's switch, needs
a 3% unseen-flick gain and ignores steps under 1.5%); over 14 simulated 60-target practice rounds
from no profile it converged within 3.5% of the truth, and every change it made moved closer to
the truth. Caveat: real players adapt to a profile over days; auto-tune measures what is off
*now*, so give it a few sessions rather than judging one.

## 4b4. Flick curve, learning while you play, background and setup

- **Flick curve** (3 tests + switcher test): slow / 1.0 at the middle / fast, monotonic with no
  step above 1% on a fine grid, presets valid, a neutral curve is skipped; the product with the
  distance correction is exact; Raw Accel gets mode "lookup", "Gain / Velocity" off and 64
  (speed, multiplier) points matching the curve (format checked against Raw Accel's
  accel-lookup.hpp); the driver's 32-point table is unchanged for curve-only profiles (both
  digests still match).
- **Learning from game flicks** (`core::ingame`, 3 tests): from report streams alone (rest, flick,
  settle, click) the detector rebuilt â‰¥ 45 of 60 flicks with the same primary movement as the
  original trial; sprays, tracking, tiny moves and still-moving snap shots are skipped; end to end,
  150 simulated game flicks per session recovered a hidden bias (vertical 0.90, left 1.07) within
  0.1â€“1.9% in 4 of 4 sessions, with no targets known. Not tested yet with a real game.
- **Background mode** (real PC, portable copy): window and tray up in under 0.4 s; a second start
  brought the running copy forward and exited (one copy running); the close button hid it to the
  tray while it kept running; a new start showed it again; quitting removed the tray icon and
  exited. Cold start of the window: 0.1â€“0.2 s.
- **Setup** (`--setup-check <scratch>`, everything pointed into a scratch folder and test-named
  registry entries): installed exe byte-identical, desktop and Start-menu shortcuts point to it,
  Installed-apps entry has name, version, icon and uninstall command, start with Windows starts
  hidden; uninstall removed the folder, both shortcuts and both registry entries.

## 4b5. Flick test, straight lines, keyboard & mouse

- **Flick test** (unit test + tour): a player with a range effect gets slow < 1 < fast, one
  without gets a flat curve; in the tour the real test round found short +16%, long −4% and a
  curve that cut unseen-flick error 8.7% → 6.1%.
- **Straight lines**: snapping only within the set angle of an axis, both directions, length
  kept, diagonals untouched; written to Raw Accel as "Degrees of angle snapping".
- **Keyboard engine** (6 tests): game binds apply only while their game is in front (any of its .exe names) and win over an everywhere-remap of the same key there; old settings files load unchanged; last input wins exactly like Snap Tap (newer key wins, the
  older one comes back on release, auto-repeat of the overridden key is swallowed), off by
  default, off in CS2, nothing in VALORANT; remap sends the other key both ways; macros only on
  the desktop; a reset releases every key held.
- **Keyboard and mouse hooks on a real PC** (`--keyboard-check`, F13-F24 so nothing is typed):
  remap, a game bind for the program in front (fired) and one for another game (stayed off),
  Mouse 5 through the low-level mouse hook (click swallowed, F16 sent), last input wins and
  macro all behaved as in the unit tests through the real hooks and SendInput; the hooks were
  removed with no key left down.
- **Learning while you play, end to end without a game** (`--learn-check`, also in Check everything):
  a simulated player with a hidden bias (vertical 0.90, left 1.07) plays rest-flick-settle-click;
  its raw reports go through the live loop's own code (detector, pool, auto-tune, saving). After
  48 flicks it saved vertical 0.919, left 1.088 (2.1% off at most), kept the "(before learning)"
  copy, wrote the values to a scratch Raw Accel folder with a stand-in writer and restored the file
  exactly. It does not show that a real game and hand behave like the simulation.
- **Raw Accel install** (Extra tools): the in-app script was dry-run on the test PC up to the
  installer launch: v1.7.1 from RawAccelOfficial, SHA-256 equal to GitHub's digest, rawaccel.sys
  signed by Microsoft Windows Hardware Compatibility Publisher, files copied, result parsed. The real
  install (administrator prompt accepted) registered the driver as an upper filter of the mouse class;
  it starts after a restart. A guard refuses to copy while a Raw Accel window is still open.
- **Driver test** (Extra tools): the works / no effect / unclear decision is unit-tested; the live
  test needs the running driver and a real hand (software moves bypass the driver).
- **Real Raw Accel accepts everything AimJuster writes** (`--rawaccel-check`, also in Check
  everything while the driver runs): direction values with straight lines, the distance correction
  (power) and a flick curve (look-up table), each written by AimJuster's own code to Raw Accel 1.7.1
  on the test PC and activated by its writer; the player's file is restored byte for byte. This found
  a real bug: the table mode was written as "lookup", which Raw Accel's writer rejects (it names it
  "lut"), so flick curves never reached the driver before. Fixed; the writer call now also gives up
  after 10 s instead of hanging on Raw Accel's error box.
- **Turning the flick curve off really removes it**: with no saved acceleration of the player's,
  AimJuster's table is replaced by no acceleration (unit test); the player's own Raw Accel
  acceleration is saved at AimJuster's first write and put back otherwise.
- **Driver test by hand on the test PC** (Extra tools, 2026-11-29, Raw Accel 1.7.1 started by restarting
  the mouse devices, no reboot): passed. Phase 1 (vertical x0.4 through direction values) and phase 2
  (horizontal x0.4 through the flick-curve table) both changed real mouse movement as expected; the
  player's settings came back. Saving a flick curve afterwards put it live in Raw Accel at once.
- **AimJuster Curve**: passes through every point, stays within neighbouring points (no overshoot), flat
  outside, follows the slider curve it starts from within 0.06x, flows through Gain like any flick curve.
- **Key layout** (3 tests): disable, function (once per press), shortcut (down in order, up in reverse),
  text, mouse button, per-game; nothing in kernel anti-cheat games; Ctrl+Alt+End chord; every layout key
  named and listed once. `--keyboard-check` gained a disabled key, a shortcut and a function key; its
  last full run was refused because Fortnite (Easy Anti-Cheat) was running, as designed.
- **Training rounds and the live driver**: rounds activate a separate neutral file in Raw Accel and pause
  game mode; `--rawaccel-check` confirms Raw Accel accepts that file and settings.json stays untouched.
- **Controller** (4 tests): DualShock 4 USB and Bluetooth, DualSense USB, XInput mapping, drift deadzone,
  range per direction. `--pad-check` on the test PC: XInput available, no controller connected, readers
  stopped cleanly.
- **Sound and lighting**: the sound-scheme check reads the registry directly (an unreadable value
  shows as unknown, never as fine); on the test PC it reported sound effects on. The three
  buttons open Windows' own pages (Sounds tab, notifications, Dynamic Lighting); they were not
  clicked in a test run, since a game was open in front.
- **Windows checks**: read the real settings on the test PC (it had "Enhance pointer
  precision" and the Sticky/Filter/Toggle Keys shortcuts on). The one-click fixes call
  SystemParametersInfo; not clicked during testing, to leave the owner's settings alone.

**Live input test, now immune to real mouse use**: Windows tags each raw-input event with its source device, and software-sent moves have none (verified on the test PC). The test now counts only those, so a real mouse moving during it no longer spoils it: 4 of 4 runs passed (all 40 moves, sum 200/120) while the PC was in use, where 2 of 6 had failed before.

**Idle cost (real PC, 10 s each):** window open 0.01% of all cores, hidden in the tray 0.00%, game mode running in the tray 0.02%; about 80 MB RAM; exe 5.8 MB. The first measurement found the tray state at about 4% (a full core): hiding a shown window left the UI library waiting for a redraw Windows never sends, so it spun. The window is now cloaked instead of hidden (invisible, off the taskbar, no input, still counted as visible), measured 0 ms CPU in 10 s; a second start asks the running copy's tray to uncloak it, since only that process may.

## 4c. Coach (6 tests)

Simulated players with one known problem each: a range effect is found and, when the distance
correction fixes it, handed to the profile (otherwise it gets a distance drill);
high spread is found as inconsistency; a steady directional bias is handed to the profile; a clean
player gets no serious findings; drill targets follow their weights; direction names are exact. On
the real session the Coach ranked: distance (short +4%, long âˆ’15%, auto-corrected 12.9% â†’ 12.0%), up-right flicks 20%
short (too variable for a profile yet), 1.40 corrections per flick, 16.9% spread, 83% hit rate.

## 5. Driver build checks (`driver\build.ps1`)

- **Dispatch harness, 34/34 checks:** the real `ajdrv.c`, compiled against fakes of its kernel
  imports (`driver/test/harness.c`): boot profile read from the registry; control device and link
  created; admin can open it, non-admin gets ACCESS_DENIED; out-of-range and wrong-size profiles
  rejected; AddDevice attaches and initialises; mouse CONNECT is hooked and forwarded; a second
  CONNECT is refused; packets are transformed exactly with the remainder carried and handed to
  mouclass; absolute packets untouched; neutral passes counts bit-for-bit; other and power IRPs
  forwarded; PnP removal detaches and deletes; unload removes the control device and link; a
  profile with a distance curve is accepted, a fast report gets more gain, and the packet callback
  applies it with the time measured by the (faked) performance counter.
- Compiles with `-Wall -Wextra -Werror`: zero warnings.
- Links as a native kernel image (19.4 KB) importing only `ntoskrnl.exe` and `HAL.dll`
  (`KeQueryPerformanceCounter`).
- PE checksum valid, relocations present, NX and dynamic base set.
- All three transform digests (plain, speed curve, straight lines) match the Rust mirror bit-for-bit, 100 000 reports each.
- Straight lines in the driver: a near-horizontal report (40, 3) comes out (40, 0), a near-vertical one (−2, −30) comes out (0, −30), a diagonal (20, 20) is untouched, 45° is refused.

**Not yet tested:** loading the driver on a real Windows install. That needs a Microsoft signature,
or Windows test-signing mode on your own PC (see `driver/README.md`).

## 6. Command line

`--apply` tested against a Raw Accel folder with a stand-in `writer.exe`: preset stacked on the
existing value (0.9 Ã— 0.95 = 0.855), backup written first, writer called with `settings.json`.
`--list-presets`, `--help`, `--export-backup`, `--import-backup`, `--driver-status` all run.

## What only a human can test

Every calibration above used the simulated input source. About the live path:

- The raw-input thread **did** capture real reports from the real mouse during a
  `--live-input-test` run (7 reports, sane deltas, timestamps in order).
- **`--live-input-test` passes, twice in a row** (release build, games closed): 40 movements
  injected through Windows arrived through the real raw-input thread into the real trainer, every
  count accounted for (sum 200, 120), timestamps in order, and the trainer view moved exactly as the
  1.5x test profile predicts (9.0000Â°, 5.4000Â°). Windows merged the 40 moves into 13â€“14 reports,
  as it does with input landing in the same instant. The test refuses to run while a game with
  anti-cheat is open (it did, while VALORANT was running).
- Still only a human can check: cursor confinement and real clicks during a real calibration. First
  thing to try: the 10-target tutorial practice.
- Calibrating with a real hand (the simulator is realistic, not real).
- ~~Raw Accel's real `writer.exe` loading AimJuster's file into the installed driver.~~ Done:
  `--rawaccel-check` against Raw Accel 1.7.1, and both hand tests in Extra tools passed on the
  test PC (2026-11-29).
- A real Xbox or PlayStation controller on the Controller page.
- The update check against a real GitHub release (none exists yet).
- The mousepad sweep, "Find my best sensitivity" and the 3D flick test with a real hand.
- The Windows file/folder dialogs and the "Run as administrator" prompt for the driver.
- Loading `ajdrv.sys` (after signing, or in test mode on your own PC).
