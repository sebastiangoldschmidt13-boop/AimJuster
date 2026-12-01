# AimJuster 1.2.0: the owner's wishes and their status

Everything Sebastian asked for 1.2.0 (2026-11-30), in build order. Status: [x] done and seen running
(tour screenshots or checks) / [built] written and compiled but not run yet (needs his hardware or a
hand test) / building / planned / later (1.3+) / out (breaks the fair-play rules, with the reason).

## 1. Training (local, no account needed)
- [x] Scenario engine in the 3D room: targets, size, distance, sideways/every direction, moving targets (tracking), first-click overshoot/undershoot along the flick
- [x] Scores and stars from target size and distance (Fitts's law par), unit-tested so the path is neither trivial nor impossible
- [x] Progress file (training.json, safe save, in backups)
- [x] Training path: 6 chapters × 7 levels, 1–3 stars, overall progress, unlocks, daily / league / rank side cards (tour shot 40)
- [x] Skills training: 9 categories × 3 difficulties with a moving preview each (moves on hover; a faded path shows at rest) (shot 41)
- [x] Daily challenge, Aim rank, League (labelled bots until online), Stats & progress (shots 43–46)
- [x] Game training: VALORANT (head level, tight heads, counter-strafe peeks), CS2 (placement, small corrections, stop and shoot), Overwatch 2 (tracking, fast tracking, health targets), Apex Legends (tracking, strafe tracking, health targets), Fortnite (wide, tracking, above and below), Rainbow Six Siege (precision ×3), Minecraft PvP; Apex strafe tracking played by the simulated player (tour shot 76)
- [x] Movement training: Strafe & shoot (A/D, shots count only once you're nearly still: counter-strafe) and Strafe tracking, with a speed meter; played by the simulated player, 12/12 hits, saved (tour shot 72). Your own keys only; AimJuster never presses keys for you
- [x] Exercise window: description, do this / avoid this, my best vs my last, stat tiles, progress chart (shot 42). Still to add: similar exercises, "x points to the next star"
- [x] Minecraft rounds look blocky (sky, grass, block targets, a block sword): played by the simulated player (shot 55)
- [x] Rounds are saved: the tour plays 3 rounds (flick, Minecraft, tracking) and checks training.json gained 3 (PASS); training rounds now return to their page with the result 0.8 s after "Done"

## 2. Accounts and online (Supabase, chosen 2026-11-30)
- [x] Supabase project "AimJuster" (Frankfurt, free) with tables and row rules for profiles, friends, blocks, server-only scores, leaderboards, groups/teams, chat, reports; every rule tested on the live database (rolled-back test)
- [x] First start: welcome screen with sign in (email + password), create account (username + email + password, confirmation email) or continue as guest; forgot password; stays signed in (refresh token encrypted with Windows DPAPI); Account card in Settings (shots 57-58)
- [x] `--online-check`: the app's own account code against the live server: sign in, refresh, read profile, can't change counters, can't write scores, edit bio, sign out (PASS 2026-11-30, test player deleted after)
- [built] Creating an account through the screen: not done by hand yet (it sends a real email; Sebastian's first sign-up is the test)
- Sign-in is by email, not username: username sign-in would route every login through one server address and weaken Supabase's per-player lockout
- [planned] Profile: picture, banner, background, joined date, training time, profile views, edit profile
- [planned] Friends (requests, list), global aim rank, leaderboards per exercise (today, this week, this month, all time)
- [planned] Score protection beyond basic checks: the server rebuilds each round from its seed and the recorded view path and click times, recomputes the score, rejects inhuman input (reaction, speed, straightness, timing); rate limits; one score per round id. Tested against tampering with the REA tools (06-Projects/REA). Limit: an open-source client can always be modified; the server check is what makes faked numbers fail
- Passwords are handled by Supabase Auth (hashed), never stored by AimJuster
- [planned] Teams and groups with friends, with a text chat (asked 2026-11-30). Needs: block and report, rate limits, a word filter, and chat only between accepted friends or group members

## 3. App structure and looks
- [x] Sidebar groups that open and close (remembered)
- [x] Eight more designs (Arctic, Forest, Ember, Mono, Pixel, Hacker, Decomposed, Synthwave): fifteen in total, each with its own background motion and card look (shots 77-81 of the design steps)
- [x] Custom minimal icons (drawn in code), now in the sidebar for every page
- [planned] Settings holds everything you configure: Design, overlays, keyboard, mouse, controller, game mode, extra tools
- [planned] New "Credits & update log" page (About)
- [planned] Discord server card with icon (needs the invite link from Sebastian)
- [planned] More overlay, keyboard, controller and mouse settings
- [x] Target look: orb, cube, voxel or ring, colour, in the 3D world card; settings export and import (whole backup or settings only, .json dropped on the window)
- [later] Import your own gun or target 3D model (OBJ) as a plugin
- [x] Sidebar that slides shut to icons (button or Ctrl+B) and sits left, right or top (shots 49–51)
- [x] Fonts: 5 built in (from Windows, nothing downloaded), seen in shot 50
- [built] Your own .ttf/.otf dropped on the window (checked with a font parser first; a font that still crashes is skipped on the next start; only a bare file name is accepted): not dropped by hand yet
- [x] Gun in the left or right hand, 9 guns modelled in Blender (pistol, rifle, SMG, sniper, shotgun, laser, revolver, marksman, LMG) plus the block sword and held block, recoil frames and muzzle flash, preview in Settings

## 4. Feel (asked 2026-11-30)
- [x] Synth sounds (no files): hit (Pop / Click / Chime), miss, round done, stars, new best, page tick; volume; pitch climbs with your streak. Unit-tested (valid WAVs, never clip, Windows accepts the format); not listened to yet
- [x] Hit effects in the 3D room: hit marker, target pop with sparks, combo counter from 3 in a row (shot 53)
- [built] Controller rumble on hits and finished rounds, strength setting and a test button: needs a controller to test
- [built] Use the whole app with a controller: stick pointer, A click, right stick scroll, D-pad focus, B back, LB/RB pages, Y sidebar, Start Settings. Only while AimJuster is the active window (so it never acts behind a game). Needs a controller to test
- [planned] Aim with a controller in the 3D room (right stick look, with its own sensitivity and deadzone)
- [planned] Small motion details across pages (card hover lift, number count-ups, star burst when a star is earned)
- Reward design kept honest: instant feedback, clear progress, celebrated bests; no fake scarcity, no guilt for missed days, nothing pushing spending

## 5. Tutorial
- [x] Follow-along tutorial: dimmed screen, spotlight that zooms onto the real button, pulse, note with an arrow, soft sounds, skippable, replayable, settings (sounds, dimming) (shot 65)

## 6. Speed and lightness
- [x] Moving backgrounds rest after 12 s without input (0% CPU while you leave the window open), crosshair drawn once, bundled saving; measured in docs/REPORT-1.2.md
- [planned] Performance mode: no animations or moving backgrounds, fewer redraws, simplest drawing; for old PCs
- Note: AimJuster is a desktop app (Windows, Linux, macOS); phones aren't a target

## 7. Aim help tools (fair play only)
- [planned] Click-chatter filter for worn mouse switches (drops impossible double clicks)
- [planned] Mouse jitter / polling check with a before/after test of mouse settings
- [planned] Controller: deadzone and drift correction suggestions per game (changing the live controller signal needs a virtual-controller driver: later)
- [planned] Better calculations: re-check calibration fitting, distance correction and sensitivity finder against the new training data
- [out] Automatic counter-strafing or any input the app sends into a game: that's gameplay automation (CS2 bans the similar last-input-wins already)

## 8. Asked 2026-11-30 (evening)
- [x] Guns modelled in Blender (pistol, rifle, SMG, sniper, shotgun, block sword), rendered as 9-frame recoil animations plus muzzle flash, played in the 3D room and the Settings preview (assets/guns, rebuild with build_guns.py)
- [x] Device identifier: Settings → Your devices names the plugged-in mouse, keyboard and controller from Windows (USB IDs, the device's own name and maker; finds the 2.4G Dual Mode Mouse and Apex Pro TKL Wireless on the test PC) and shows the measured polling rate
- [x] Device finder: search box and A–Z list with specs and the source link; matches plugged-in devices by USB ID or name. Database: 15 verified devices so far (sites rate-limited the collecting agent); to grow
- [x] 3D world look on the Design page: 6 presets with live pictures, light/dark, every colour, targets as orbs, cubes, voxels or rings (shots 59-60)
- [x] Setup flow: welcome (account or guest) → quick setup (language, look, your game and sensitivity, your devices, done → tour), sliding steps, every step skippable, run again from Settings (shots 84-86)
- [x] Movement training (see section 1)
- [x] Minecraft bridging (own code, Minecraft Java's published movement rules, unit-tested: walk 4.317, sprint 5.612, sneak 1.295 blocks/s, 1.25-block jump, sneak stops at edges, place within 4.5 blocks, hold repeats every 4 ticks): Bridge 30, Speed bridge 50, Free build; voxel world with pixel-textured near blocks; best times saved (shot 61). Not played by hand yet
- [x] Minecraft 1v1 with 1.8 knockback, sprint-hit and w-tap, a real 3D player model drawn from a skin: your own uploaded skin, a gray dummy, or Sebastian's character (skin taken from his Blender file) (shots 73-76 of the duel steps). Not played by hand yet
- [x] Laser tracking (hold to fire), health targets that break and move on, quickscope (right-click scope); all three played by the simulated player and saved (tour shots 73-75); laser, revolver, marksman and LMG guns
- [x] Settings → Low delay: power plan (one-click High performance and back), Game Mode, GPU scheduling, pointer precision (one click), USB selective suspend, a ping / jitter / packet-loss test, in-game tips; no "internet booster" placebo (shot 77). Ping test not yet run on another network
- [x] Release page: a product-launch page (at a glance, start in 60 seconds, what it does, updating from an older version, install, requirements and best settings) with the full update log at the bottom; minimal banner

- [x] Simpler app: one guided quick setup; settings export and import buttons in Settings (whole backup or settings only)
- [x] 25 languages (English UK/US, Portuguese PT/BR, German, Spanish ES/LatAm, French, Italian, Dutch, Polish, Turkish, Russian, Ukrainian, Czech, Swedish, Norwegian, Danish, Finnish, Japanese, Korean, Chinese simplified/traditional, Indonesian, Vietnamese), translated by two Haiku agents, not yet checked by native speakers
- [x] Device identifier and A–Z device database (15 verified entries)
- [x] Security review and fixes, from-zero checks, benchmark and report: docs/REPORT-1.2.md

## 9. Asked 2026-11-30 (night)
- [x] Home banner that rotates like SteelSeries GG's: 5 slides drawn in code (Discord, game training, FrSpeefe's links, Low delay, 4Fund), 7 s each, glide, dots and arrows, pauses on hover / in the background / when idle; switch in Settings (shots 78-79)
- [x] Help & support page: searchable FAQ (21 answers in 6 groups), Discord, bug report, "copy my system info" (shot 80)
- [x] Rebindable app shortcuts (12 actions, conflicts move, reset) (shot 82); more sound settings: 7 hit sounds, a level per sound with a test button, presets Arcade / Soft / Focus / Silent
- [x] Profile page: banner, avatar, name, bio, joined date, stats from your training; guests local, signed in saved to the server (only bio, avatar, banner) (shot 81)
- [x] Onboarding polish: soft moving light, staggered entrances, sliding tab underline, spinner, labelled progress track, Enter / arrow keys, Feel step (sounds), animated check at the end (shots 83-84)
- [x] Laser beam starts at the gun's measured barrel tip (shot 73)
- [x] Minecraft 1v1: sneak (Shift) and jump (Space) on Minecraft's movement rules, Minecraft 1.8's sneak pose on the shared rig (dummy, your skin, your character), punch swing, a small air pose; the bot sneaks when backing up near the edge (shot 85)
- [x] Results screen after every round, GG style: points counting up, stars, new best, stat tiles, rank (ranked rounds), your best runs leaderboard; online board waits for server-checked scores (shot 88)
- [x] New training: Hold the zone (WASD into a ring, shots count only inside, ring moves every 3 hits), Moving targets, Both moving (shots 86-87)
- [x] AI microphone cleanup + own voice isolation + virtual microphone (VB-CABLE) + app mixer, mic check, push to talk, device switcher, footsteps EQ, voice changer (asked for 1.3.0, pulled into 1.2.0)

## Keeping the project safe
- [x] docs/PROJECT-MAP.md: the whole app mapped (every page, feature, file, decision, rule, release step), so it can be rebuilt after a crash, a lost PC or a hacked account. Kept up to date with every change, copied to the vault
- The code itself is on GitHub (the main backup); the update log is CHANGELOG.md and the in-app log

## Release
- Order (Sebastian, 2026-11-30): I test everything I built against this list, polish, then Sebastian tests it and tells me what to fix, I fix and test again, and only when he says so do I upload 1.2.0 (repo release, banner, update log)
- 1.2.0 ships when sections 1–3 work end to end and are tested; anything unfinished is listed here and in the release notes, not dropped silently
- **Released 2026-12-01** (tag v1.2.0 on 959a544, Latest, 6 downloads + SHA256SUMS). Updating from 1.1.x was tested: the old version finds 1.2.0, the one-click update installs the checked exe, and the new quick setup is skipped for people updating
- 1.3.0: Sebastian has a new idea to share after 1.2.0
