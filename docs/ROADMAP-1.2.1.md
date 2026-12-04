# AimJuster 1.2.1: the owner's wishes and their status

Everything Sebastian asked for on 2026-12-01 to 2026-12-04 for the next update.
Status: [x] done and seen running (tests, screenshots) · [~] partly done · [ ] to do ·
[blocked] waits on something named. Release order stays the same as 1.2.0: I build and test, he
reviews and tests, I fix, and only on his go is it released.

## Accounts and sign-up (server, live)
- [x] Email links no longer go to localhost: docs/account/ on GitHub Pages is the landing page for
      confirmed email, new password and link errors.
- [blocked] Site URL and redirect list in Supabase point at that page: a dashboard setting; needs
      his Supabase sign-in in Chrome (or he sets it).
- [blocked] Confirmation and password-reset emails for everyone: needs a mail service. Free route:
      a dedicated Gmail with an App password in Supabase → SMTP (he creates the account and enters
      the password). Until then Supabase only emails his own address.
- Update / promo emails: same mail service, opt-in only.

## Owner tools (private, only on his laptop)
- [x] Server: admin list by user id, admin_* functions (overview, players, sign out, time out,
      reports, clear media); each refused for everyone else (26 checks over HTTPS).
- [x] AimJuster Admin (projects/Rea/AimJuster-Admin, never on GitHub; Start menu): overview,
      players, time-outs, sign-outs, reports, GitHub stars / downloads / star history.
- [x] "Admin" in AimJuster's sidebar only for admin accounts; opens AimJuster Admin.
- Passwords can't be shown to anyone: Supabase keeps only a one-way hash.

## Home banner
- [x] Arrows always visible and working (bigger click areas, arrow keys); the art keeps moving
      whenever the window is visible; parallax with 3D hover.

## Ranked, levels and rewards
- [x] Ranked: Iron 1 to Grandmaster 5 (9 tiers × 5 divisions), 5 placements, rank points, shield,
      win-streak bonus, emblems, match history, ladder.
- [x] XP and levels, day streak with freezes, 3 daily quests, 16 badges; the results screen
      reveals them in turn with new sounds and rumble.
- [x] Challenge a friend (AJ1- codes, same targets, who won) and the Aim DNA card (Save image).
- [ ] Ghost crosshair in challenges (the friend's path drawn while you play).

## Profile
- [x] Own avatar and banner (PNG, JPEG, GIF, WebP; animated GIF/WebP play), picked or dropped,
      uploaded to your own folder when signed in (server checks: 19 over HTTPS).
- [x] Up to 6 clickable links, up to 5 favourite games with hours (own drawn badges), the stats
      the profile shows and their order, name change every 30 days.
- [ ] Video as avatar: not possible without bundling a video decoder; GIF / animated WebP instead.
- [blocked] Connect Discord / "Playing AimJuster" status: needs his Discord application.

## Sign-in
- [blocked] Sign in with Google: needs his Google OAuth client (Google Cloud Console).
- [blocked] Sign in with Discord: needs his Discord application (Developer Portal).

## Training
- [x] 7 new skill sets (21 levels): Micro-adjust, Switch flow, Smoothness, Marvel Rivals, Call of
      Duty, PUBG, The Finals.
- [ ] Coach while you train (live tips during a round).

## Audio (Windows)
- [x] Soundboard: boards, MP3/WAV/OGG/FLAC and video sound tracks, trim, volume, keys that work in
      games, into the virtual microphone and headphones.
- [x] VB-CABLE in one click (Downloads copy or vb-audio.com, signature checked, VB's installer);
      the cable is picked automatically once it appears.
- [x] Footsteps EQ works with any headphones (Bluetooth: any format and rate).
- [x] 9 new voices (17 in all), grit and radio for Custom, your own saved voices.
- [ ] Simpler first screen on the Audio page.

## Feel and look
- [x] 3D hover (cards lift, the direction chart turns in 3D, banner and intro parallax), with a
      setting.
- [~] More motion and sound: rewards, ranked, level-up, unlock sounds and rumble added; more pages
      to go.
- [ ] Game mode page made simpler.

## Help and tutorials
- [x] Tutorials page (10 guides with buttons) and 16 new FAQ answers.
- [ ] The narrated video tour (male English voice, subtitles) for the intro and Tutorials: made
      last, once 1.2.1 is final. Voice: Windows' built-in voice (free, sounds computer-made) or a
      voice service account (natural).

## Languages
- [ ] The new 1.2.1 text in the other 24 languages (English shows until then).

## Everywhere
- [~] Bug fixes found while testing: streak counted earlier-dated rounds (fixed), placement rows
      showed Iron 1 (fixed), banner text under the arrow (fixed).
