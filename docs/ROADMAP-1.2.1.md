# AimJuster 1.2.1: the owner's wishes and their status

Everything Sebastian asked for on 2026-12-01 for the next update, in his words grouped by area.
Status: [x] done and seen running · [~] in progress · [ ] to do · [blocked] waits on something named.
Release order stays the same as 1.2.0: I build and test, he tests, I fix, and only on his go is it
released.

## Accounts and sign-up (server, live since 2026-12-01)
- [x] Email links no longer go to localhost: docs/account/ (GitHub Pages) is the landing page for
      confirmed email, new password and link errors.
- [~] Email confirmation off so anyone can sign up (his choice: no emails at all for now). Needs the
      switch in the Supabase dashboard.
- [ ] App text after sign-up matches (no "check your email" while confirmation is off); sign straight
      in after sign-up.
- Update and promo emails: not possible without a mail service and domain (his choice for now).

## Owner tools (private, only on his laptop)
- [x] Server: admin list by user id, admin_* functions (overview, players, sign out, time out,
      reports), each refused for everyone else (tested as a normal user and anonymous).
- [~] AimJuster Admin: a separate program outside the public repo, so it's never downloaded by
      anyone and app updates don't remove it. Overview stats, players, time-outs, sign-outs,
      reports, GitHub stars / forks / downloads.
- Passwords can't be shown to anyone: Supabase keeps only a one-way hash.

## Profile
- [ ] Avatar and banner: upload an image, GIF or short video (or paste a GIF link), cropped and
      checked for size; stored in Supabase Storage with per-user rules.
- [ ] Change your username (rules and cooldown).
- [ ] Bio, social links (validated), favourite games with playtime.
- [ ] Choose and order what the profile shows: stars, rounds, score, training time, rank, best
      scores, favourite games, Discord.
- [blocked] Connect a real Discord account: needs a Discord application (his Developer Portal) and
      the Discord sign-in provider switched on in Supabase.
- [blocked] Discord "Playing AimJuster" status (Rich Presence): needs the same Discord application id.
- [ ] Game icons: own drawn icons (official logos are trademarks; using them needs care).

## Training
- [ ] More training paths: per game and per skill (tracking, flicking, switching, movement,
      Minecraft), new scenarios and tests.
- [ ] Coach while you train: live analysis, calibrates and trains with you, saves as you go.

## Audio (Windows)
- [ ] Build your own voice changer (pitch, formant, effects chain, presets you save and share).
- [ ] More voice modes and settings; push to talk and the virtual microphone checked again.
- [ ] Partner apps installed from inside the app in one click: VB-CABLE, Raw Accel (already),
      others as needed, each from its official source with checks.

## Home banner
- [x] Arrows always visible and working (bigger click areas, left/right keys while pointing at it);
      an arrow always moves the way it points.
- [x] The art keeps moving whenever the window can be seen (not only on hover); every slide has its
      own calm loop; it rests when the window is hidden or minimised.

## Owner
- [x] "Admin" in the sidebar only for admin accounts (the server decides); opens AimJuster Admin
      if it's on this PC. The admin program is never part of AimJuster.

## Ranked, levels and rewards
- [ ] Rank mode with tiers and divisions: Iron 1-5 and the named tiers (Novice, Apprentice,
      Marksman, Sharpshooter and up), each with divisions.
- [ ] XP and levels from every round, more from ranked; level-up moments.
- [ ] Daily streak that really works (kept, broken, saved), rewards, daily challenges.
- [ ] Reward system that makes you come back (unlocks, badges, goals), never pay-to-win.
- [ ] Aim DNA card (shareable "Wrapped" of your aim style) and Challenge a friend (same round,
      ghost crosshair) — his picks from the 5 ideas.

## Feel and look
- [ ] More animation, motion, feedback, haptics (controller rumble) and sounds, in the same style
      for every design.
- [ ] 3D tilt: cards and charts (like the active-profile direction chart) lean toward the mouse and
      come forward on hover; on everywhere incl. the intro; a setting turns it off.
- [ ] Game mode and every page simple and easy to understand.

## Sign-in
- [blocked] Sign in with Google: needs his Google OAuth client.
- [blocked] Sign in with Discord: needs his Discord application.

## Soundboard (Windows)
- [ ] Many boards, sounds from MP3/WAV/OGG/FLAC and from videos (MP4 sound track), trim start and
      end, a key bind per sound, plays into the virtual microphone and your headphones.
      Uses Symphonia (MIT/Apache; his OK on 2026-12-04).

## Audio (Windows), more
- [ ] Very simple first screen; sets itself up; more settings and voice changers.
- [ ] Game audio EQ for footsteps that really works on the app you pick (sound from which app,
      play on which headphones, Bluetooth included).
- [ ] VB-CABLE button: finds an installed or downloaded copy, or downloads it from the official
      site, installs it and sets everything up. (Our own virtual microphone isn't possible: Windows
      only loads Microsoft-signed audio drivers.)

## Tutorials and video
- [ ] A Tutorials page: guides and guide videos for every part (setup, training, calibration,
      audio, profile, ranked).
- [ ] A main motion video for the intro (optional to watch): title, what it shows, its language;
      male English voice with subtitles that appear as he speaks, sounds and motion graphics in the
      app's style. Made last, once 1.2.1 is built, using the vault and the tour screenshots.
- [ ] After the video: join the Discord, star the repo.

## Help
- [ ] More FAQ answers.

## Everywhere
- [ ] Simple, easy to understand, animated, one style across all pages.
- [ ] Bug fixes found while testing.
