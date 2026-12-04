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
- [ ] Rank mode and daily challenges reworked: clearer goals, streaks, rewards, progress.
- [ ] Coach while you train: live analysis, calibrates and trains with you, saves as you go.

## Audio (Windows)
- [ ] Build your own voice changer (pitch, formant, effects chain, presets you save and share).
- [ ] More voice modes and settings; push to talk and the virtual microphone checked again.
- [ ] Partner apps installed from inside the app in one click: VB-CABLE, Raw Accel (already),
      others as needed, each from its official source with checks.

## Help
- [ ] More FAQ answers.

## Everywhere
- [ ] Simple, easy to understand, animated, one style across all pages.
- [ ] Bug fixes found while testing.
