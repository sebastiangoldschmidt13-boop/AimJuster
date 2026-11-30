# Security

## Reporting a problem

Please don't open a public issue for a security problem. Use GitHub's private reporting instead:
**Security → Report a vulnerability** on the project page
(https://github.com/sebastiangoldschmidt13-boop/AimJuster/security). You'll get an answer as soon as possible.

## What AimJuster does that matters for security

- **Installs Raw Accel only when you press Install**: from its official GitHub release, refused
  unless the download's SHA-256 matches GitHub's checksum and the driver is signed by Microsoft.
  Windows asks for administrator permission.
- **Writes Raw Accel's settings file** in its folder (with a backup the first time) and runs Raw
  Accel's own `writer.exe`.
- **Keyboard and mouse hooks** run only while a key feature is on; they never touch kernel
  anti-cheat games, and Ctrl+Alt+End pauses them.
- **Network:** the update check (GitHub's releases API, at start and every 12 hours; can be turned
  off on the About page), the Raw Accel download and in-app updates when you press their buttons,
  and ping in the stats overlay if you turn it on. Updates are only installed after their SHA-256
  matches the release's SHA256SUMS.txt.
- **Linux and macOS:** the mouse is read only while a round runs: from `/dev/input` on Linux (needs the
  `input` group, which you add yourself) or through IOKit with macOS's Input Monitoring permission.
- **Start with Windows** adds a per-user entry (HKCU Run); the installer writes only to your user
  profile and needs no administrator rights.
- **AimJuster Driver** comes with the Windows install (a `driver` folder beside AimJuster) and the
  `.zip`, but isn't Microsoft-signed yet: it only loads in Windows test-signing mode, which you turn
  on yourself (`driver\README.md`). Copying the files installs nothing; loading it is a separate step
  you start, as administrator.

## Accounts and online (1.2.0)

- **Optional.** Everything works as a guest; nothing is sent until you sign in.
- **Passwords** go only to the account server (Supabase Auth, hashed there); AimJuster never
  stores them. It keeps a refresh token, encrypted with Windows DPAPI (readable only by your
  Windows user); on Linux and macOS the file is readable only by you (mode 0600).
- **Every table has row-level rules**: you read and change only your own rows; scores can't be
  written by the app at all; chat goes only between accepted friends or group members, at most 5
  messages in 10 seconds, with block and report. The server sets every timestamp itself, so the
  limits can't be dodged with a faked time, and a report keeps a copy of the reported message.
- **Requests** go through Windows' own `curl.exe` (System32, with any `.curlrc` ignored); secrets
  travel on its standard input, never on the command line.

## Files you import

- **Settings backups (.json)** never bring folder paths along: the folder AimJuster runs Raw
  Accel's `writer.exe` from, driver state and install answers always stay as they are on this PC.
  A network share (`\\server\...`) or relative folder in a settings file is dropped when it loads.
  Session names from a file can't leave the sessions folder; files over 64 MB are refused.
- **Fonts** must be a bare file name in AimJuster's fonts folder and pass a font parser first; a
  font that still crashes the app is skipped on the next start.
- **Skins (.png)** over 4 MB or 2048 px are refused before decoding.

## Known limits (being worked on)

- Updates are checked by SHA-256 against the release's own checksum file, which proves the
  download wasn't damaged but not who published it (no code signature yet).
- AimJuster Driver isn't Microsoft-signed (see above).

## Supported versions

Only the newest release gets fixes.
