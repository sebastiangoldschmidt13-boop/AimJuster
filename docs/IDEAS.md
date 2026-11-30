# Ideas for Sebastian to review

Nothing here is built. Each line says what it is, why it helps, and what it costs. Tell me which
ones to do (and in which order); the rest stay here.

## Online (the server side is already ready)

1. **Friends, teams and chat screens.** The database with its rules is live (friends, groups,
   messages, block, report, 5 messages / 10 s). Missing: the screens. Medium job.
2. **Leaderboards per exercise** (today, week, month, all time) with a server check that replays
   each round from its seed, so faked scores fail. Needs two small server functions. Medium–large.
3. **Delete my account button** in the app (privacy law expects it). Needs one server function
   with the secret key kept on the server. Small.
4. **Public profile link** (aimjuster profile card you can share in Discord). Small once 1 exists.

## Training and motivation

5. **Weekly aim report** on Home: what improved, your weakest skill, three exercises picked for
   it. Uses data you already have. Small–medium.
6. **Shareable result card**: a picture of a round (score, stars, accuracy, your banner) to post
   on Discord or TikTok, made in the app. Small.
7. **Warm-up routine**: 5 minutes, picked for your game, one button before you play. Small.
8. **Ghost of your best run** in flick rounds (where your best clicks landed, shown faintly).
   Medium.
9. **Controller aim in the 3D room** (right stick look, deadzone, own sensitivity). Medium.

## App feel

10. **Performance mode** for old PCs: no animations or moving backgrounds, fewer redraws, one
    switch. Small.
11. **Command search (Ctrl+K)**: type a page, setting or exercise and jump to it. Small–medium.
12. **Discord "Playing AimJuster: Strafe & shoot · hard" status** (Rich Presence, optional).
    Small; needs a Discord application id from you.
13. **Sound packs you can drop in** (.wav files for hit, miss, star). Small.

## Release

14. **Code signing** (Authenticode certificate, or at least an Ed25519 key for updates), so
    Windows SmartScreen and the updater can prove the files are yours. Needs you to buy or
    create the certificate/key; then small.
15. **Release video and banner in the new style** for 1.2.0 (the showcase video + new screenshots
    from the tour). After your test and go.
