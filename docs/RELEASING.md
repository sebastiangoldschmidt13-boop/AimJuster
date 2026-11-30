# Releasing a new version

Everything is built, tested and packaged by GitHub Actions
([`.github/workflows/build.yml`](../.github/workflows/build.yml)). A release is a version number, a
notes file and a tag.

## What every push does

| Job | Runs on | Steps | Artifacts |
|---|---|---|---|
| Windows x64 | `windows-latest`, GNU Rust + MSYS2 MinGW (same as the local build) | unit tests, release build, `--selftest`, package | `AimJuster-vX-windows-x64.exe` (one-click), `.zip` |
| Linux x64 | `ubuntu-22.04` (old glibc, so it runs on older distributions) | unit tests, release build, `--selftest`, screenshot tour on a virtual screen, package, install the `.deb` and run it | `aimjuster_X_amd64.deb` (one-click), `.tar.gz` with `install.sh`, tour pictures |
| macOS | `macos-latest`, both architectures | unit tests, both builds, `--selftest`, screenshot tour, universal `.app` (lipo, icon set, ad-hoc signature) | `AimJuster-vX-macos-universal.dmg` (one-click), `.zip`, tour pictures |
| Draft release | only for `v*` tags, after all three pass | checks the tag matches `Cargo.toml`, writes `SHA256SUMS.txt`, creates a **draft** release with the notes file | the release page |

## Steps for a new version (example: 1.1.0)

1. Change `version` in `Cargo.toml` to `1.1.0`.
2. Add a `## v1.1.0 (date)` section at the top of `CHANGELOG.md`: one `- **Title**: what it does.`
   line per change. The app shows it on the About page and as "What's new" after the update.
3. Run `python scripts/release_notes.py v1.1.0`. It builds `docs/RELEASE_NOTES_v1.1.0.md` from
   `docs/release-template.md` (banner, download buttons, the introduction for new users, features,
   install, known limits) and puts that version's update log from `CHANGELOG.md` at the bottom.
   Every link points at the version's own tag, so each release keeps its own banner and log. Change
   the introduction for all future releases in the template, never on a release page by hand.
   GitHub's release build runs the same script, so the page is right even if you forget.
4. Change the version in the README's download buttons and links (`…/latest/download/<file>`)
   and in `docs/POST.md`.
5. Run the tour on Windows to refresh `docs/screenshots/` and the banner
   (`aimjuster --tour <folder>`, then crop `22_release_banner.png` to `docs/banner.png`). Save the
   banner a second time as `docs/banners/v1.1.0.png` and point the README's top image at that file:
   every version has its own banner file, so no browser or GitHub cache can show an older one.
6. Run `aimjuster --save-check <empty folder>` (must print SAVE CHECK PASS: settings changed a moment
   before closing are on disk). Commit and push to `main`. Wait until the Actions run is green on all three systems.
7. Tag and push the tag:
   ```
   git tag -a v1.1.0 -m "AimJuster v1.1.0"
   git push origin v1.1.0
   ```
8. When the run finishes, open **Releases** and edit the draft from its own Edit button (its address
   is `…/releases/edit/untagged-…`; `…/releases/edit/v1.1.0` would start a new, empty release).
   Check the draft (six downloads + `SHA256SUMS.txt`,
   the notes, the banner) and press **Publish release**.
9. Installed copies find the new version by themselves (at start and every 12 hours, GitHub's
   `releases/latest`), show the Update button with the new version's update log (read from that
   tag's `CHANGELOG.md`) and, on Windows, update in one click after checking `SHA256SUMS.txt`.

## Privacy rules for this repository

- Commits use the GitHub no-reply address (set in this repository's git config), never a private
  email.
- The app shows the home folder as `%USERPROFILE%` / `~`, so screenshots carry no account name.
  Check new screenshots for paths before committing them anyway.
- Never commit tokens, `dist/`, `target/`, tour output or the local `data/` folder (all in
  `.gitignore`).

## Not automated (needs money or accounts)

- **Windows code signing**: without it SmartScreen shows "Windows protected your PC" until the
  download has enough reputation. A code-signing certificate removes that.
- **macOS notarization**: needs a paid Apple developer account; until then users open the app the
  first time with right-click → Open.
- **AimJuster Driver**: needs a Microsoft (EV + attestation) signature before it can ship.
