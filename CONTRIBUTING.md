# Contributing to AimJuster

Thanks for wanting to help. AimJuster is made by FrDevSpeefe and is MIT-licensed; by sending a
change you agree it's published under the same licence.

## The one rule

AimJuster only works with the player's own mouse, keyboard and controller input. It never reads or
changes a game: no injection, no memory or screen reading, no aim assist toward targets, no
triggerbots, no recoil control, no gameplay macros. Changes that cross that line won't be merged.

## Getting started

1. Windows 10 / 11 and Rust (the project is built and tested with the GNU toolchain).
2. `cargo build --release` and `cargo test --release`.
3. `target\release\aimjuster.exe --selftest` and `--check-everything`.
4. The screenshot tour (`--tour <folder>`) drives the real window with a simulated player.

## Making a change

- Keep the engine in `src/core/` free of UI and Windows calls, with unit tests; put Windows code
  and pages in `src/app/`.
- Anything that touches the mouse driver needs a check against a real Raw Accel
  (`--rawaccel-check <folder>`): a stand-in writer hides format problems.
- Add a numbered entry to `CHANGELOG.md`: `- **Title**: what it does.`
- Start new source files with `// SPDX-License-Identifier: MIT`.
- Fill in the pull request checklist.

Releasing a version (tag, CI, draft, publish) is described step by step in [docs/RELEASING.md](docs/RELEASING.md).

## Reporting bugs

Use the bug report form. The output of **Settings → Check everything** helps a lot.
