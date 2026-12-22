# Ideas for the next versions

Nothing here is built. Each line says what it is, why it helps, and what it costs. Order = what I
would build first. Pick numbers; the rest stay here.

## 1.3.1: small fixes after the launch (about a week after 1.3.0)

1. **Fix what players report.** Read the comments, Discord and GitHub issues first. This comes
   before anything new.
   Already known: when an antivirus (seen with Avast) holds a new version back, the update window
   freezes for up to a minute and shows a technical error. It should stay usable and say "Your
   antivirus is still checking this version, try again later".
2. **Delete my account button.** Today people have to ask on Discord or GitHub. Privacy law
   expects an easy way. Needs one server function. Small.
3. **Performance mode.** One switch: no moving backgrounds, fewer redraws. For old PCs. Small.
4. **Colour-blind targets.** Three target colour sets checked for the common types, in Design.
   Small.
5. **"What's new" with a try button.** After an update, each new feature has a button that opens
   it. Small.

## 1.4.0: "The rival update" (makes players come back and bring friends)

6. **Rematch chain.** Beat a challenge and send it back: the link remembers the score so far
   ("Nova 2 : 1 You"). Works without an account, like the links today. Small to medium.
   *My first pick: every rematch is one more link sent to a friend.*
7. **Target of the day in the browser.** The same 20 targets for everyone, new each day, one
   scored try, with a small result to paste in Discord. No download needed. Medium.
   *My second pick: a reason to come back tomorrow.*
8. **Streamer overlay.** A window for OBS with live score, rank and streak. The OBS overlay with
   keys and mouse exists already; this adds the training numbers. Medium.
9. **Watch your best round.** Play a round back, slow it down, see where the crosshair went past
   the target. The path is already recorded for the ghost. Medium.
10. **Weekly aim report.** On Home every Monday: what got better, your weakest skill, three
    exercises for it, one picture to share. Uses data the app has. Small to medium.
11. **Clips for tracking rounds.** "Make a video" for moving targets too, not only flicks. Medium.

## 1.5 and later: bigger jobs

12. **Playlists.** Put exercises in your own order and share them as a link. Good for coaches and
    creators ("play my warm-up"). Medium.
13. **Leaderboards with a server check.** The server replays each round, so a faked score fails.
    Needed before any public top list. Large.
14. **Discord status.** "Playing AimJuster: Strafe & shoot". Small, needs a Discord application
    from you.
15. **Your own hit sounds.** Drop in .wav files for hit, miss and star. Small.
16. **Quick search.** Press Ctrl+K, type a page or exercise, jump there. Small to medium.

## Added 2026-12-22 (built, in 1.3.1)

17. **Sensitivity finder in the browser.** The app's finder as a web page, no download.
18. **Reaction test page.** Your time and a card to share.
19. **Mouse test page.** Double-click faults and how often the mouse reports.
20. **Creator links.** A streamer's own page: their name, their round, their channel.
21. **Live duel.** Two friends, same targets, same moment, each sees the other's crosshair.
22. **Then and now.** Your Aim DNA from a month ago beside today's.
23. **Your year in aim.** Rounds, best streak and biggest improvement as cards.
24. **Your best time of day.** From your own rounds, only with enough data.
25. **Miss map.** Every first click around the target in one picture after a round.
26. **Pre-match button.** Offers the 3-minute warm-up when your game starts.

## Needs you, not code

- **Mail for confirmation emails** (Gmail app password in Supabase). Without it only a few people
  an hour can sign up. Do this before the launch posts.
- **Google and Discord sign-in** (create the two apps, paste the keys into Supabase).
- **Code signing certificate**, so Windows stops warning about an unknown publisher. Costs money.
- **Native speakers** for a quick look at the translations.
