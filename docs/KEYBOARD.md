# Keyboard and mouse features: what AimJuster does, and why where

Research done 2026-11-29 (sources below). AimJuster follows the strictest reading where rules are
unclear.

| Feature | Where it runs | Why |
|---|---|---|
| Key / mouse-button remap (one input → one output), everywhere or only in one game (game binds) | Desktop and games, **not** in kernel anti-cheat games (VALORANT) | Tolerated in practice everywhere; how Vanguard treats software-sent keys is unknown, so AimJuster stays out. |
| Last input wins (SOCD, like Razer Snap Tap / Wooting Snappy Tappy) | Off by default; **never in CS2** (or CS:GO), not in kernel anti-cheat games | Valve kicks players for input automation incl. Snap Tap-style SOCD on official CS2 servers (Aug 2024); ESL restricts it at events. |
| Text macros (one key → typed text) | **Desktop only**, never in games from your game list | Macros that automate gameplay are banned or risky in almost every game. |
| Straight lines (angle snapping) | Raw Accel, every game | Purely geometric (Raw Accel's own feature), no game information; considered fair by the community. |
| Windows checks (Enhance pointer precision, Sticky/Filter/Toggle Keys shortcuts) | One click, on request | Windows settings that add hidden acceleration or open dialogs mid-game. |
| Polling-rate meter | While the page is open | Measures real report spacing from raw input. |

Not possible from Windows for every brand (and not faked): hardware DPI and polling-rate settings,
Rapid Trigger, adjustable or per-key actuation (magnetic/analog switches), lift-off distance,
debounce, onboard lighting effects, keyboard polling rate (a keyboard only reports when a key changes, so it can't be measured reliably). Set those in the device's own software. Windows 11 Dynamic Lighting can set one static colour on compatible RGB devices; the Sound and lighting card opens it.

Not built: smoothing (it always adds delay; straight lines covers the wobble with none), turbo / rapid-fire, gameplay macros, anything that reads a game, the Interception
driver (EasyAntiCheat games refuse to start while it is installed).

How it works: a low-level keyboard hook (and a mouse hook only when a mouse button is remapped),
installed only while a feature is on. Keys other programs send are ignored; AimJuster's own are
marked so they are never processed twice; they are sent as hardware scan codes. Changing the
program in front releases every key AimJuster holds, so nothing sticks. Checked on a real PC with
`--keyboard-check` (F13-F24, so nothing is typed anywhere): remap, a game bind, Mouse 5 through the mouse hook, last input wins and a macro.

Sources: Valve "Side-stepping Skill" and CS2 release notes (Aug 19 and Sep 9, 2024); ESL Snap Tap
restriction (Escorenews); Riot third-party-applications policy and Vanguard post (Feb 2025);
Microsoft docs for LowLevelKeyboardProc / KBDLLHOOKSTRUCT; Raw Accel source (rawaccel.hpp) and
FAQ; Interception error reports (Appuals, NoPing). FACEIT's current stance could not be verified.
