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
- **Network** only when you ask: the Raw Accel download, the update check (GitHub's releases API),
  and ping in the stats overlay.
- **Linux and macOS:** the mouse is read only while a round runs: from `/dev/input` on Linux (needs the
  `input` group, which you add yourself) or through IOKit with macOS's Input Monitoring permission.
- **Start with Windows** adds a per-user entry (HKCU Run); the installer writes only to your user
  profile and needs no administrator rights.
- **AimJuster Driver** (in `driver/`) is not shipped in the download until it has a Microsoft
  signature.

## Supported versions

Only the newest release gets fixes.
