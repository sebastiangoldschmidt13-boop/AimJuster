# AimJuster Driver (`ajdrv.sys`)

AimJuster's own mouse filter driver. It applies your AimJuster profile (overall, vertical, left,
up, rotation) and the automatic distance correction to every mouse **below Windows Raw Input**, so
the desktop cursor and every game get the corrected movement and nothing has to keep running.

> **Status: beta.** The driver is built; its maths is proven bit-identical to the tested Rust
> mirror, and its dispatch code passes a 34-check harness (connect hook, packet callback, distance
> curve with timing, admin-only control, set/get, removal, unload). It has not been loaded by a real
> Windows kernel yet: Windows only loads signed drivers; see "Signing" below before installing.

## How it works

- WDM upper filter on the mouse class, listed **first** in the mouse class `UpperFilters` (below
  `mouclass` in every mouse stack â€” the same place Raw Accel uses).
- When `mouclass` connects to the port driver it swaps in its own service callback and transforms
  each relative `MOUSE_INPUT_DATA` packet: rotate â†’ distance gain â†’ overall / vertical scale â†’ left
  multiplier when moving left â†’ up multiplier when moving up. Same order as AimJuster and Raw Accel.
- **Distance correction:** the profile (v2, 576 bytes) carries a 32-point table of gain against
  speed (counts per ms, log-spaced 0.02â€“400) sampled from the fitted curve. Speed is measured per
  batch with `KeQueryPerformanceCounter` (time step clamped to 0.0625â€“100 ms) and the gain is
  interpolated from the table. No table means no distance correction, exactly as before.
- Integer-only fixed point (no floating-point state in the kernel). Per-device remainders, so no
  sub-count movement is lost; output stays within one count of exact maths (plus a 0.003%
  quantisation bound over very long movements).
- **Straight lines (angle snapping):** with an angle set (up to 30°), reports within it of horizontal or vertical are turned onto the axis, keeping their length (integer square root, sub-count precise), after rotation and before the speed gain, like Raw Accel. Stored in the profile's spare 32-bit field, so the layout stays 576 bytes and 0 means off.
- Absolute packets (tablets, touch) pass through untouched. A neutral profile passes every count
  through bit-for-bit.
- Control device `\\.\AimJusterDriver`, **administrators only**. The profile is also stored in
  `HKLM\SYSTEM\CurrentControlSet\Services\ajdrv\Parameters\Profile` and loaded at boot.

## Speed

Measured by `test/bench.c` (part of `build.ps1`), one core, user mode: **~10 ns per packet** for
the directional profile, **~30 ns** with the 32-point distance curve (an integer square root that
starts at the right bit and a binary search over the curve; before those two changes it was
~34 ns, with bit-identical output). At 8000 Hz polling that is under 0.03% of one core, and it
adds no buffering: each packet is transformed in place inside mouclass's own callback.

## Files

| File | |
|---|---|
| `src/ajdrv.c` | the driver |
| `src/aj_transform.h` | the transform (mirrored bit-for-bit by `src/core/ajdriver.rs`) |
| `test/transform_test.c` | runs the real transform plain, with a curve and with straight lines; the Rust test must print the same three digests |
| `test/harness.c` | runs the real `ajdrv.c` against fakes of its kernel imports (34 checks) |
| `test/bench.c` | per-packet speed of the transform |
| `build.ps1` | builds with MinGW-w64 (`-Werror`), checks all three digests, runs the harness, and checks it imports only `ntoskrnl.exe` and `HAL.dll` |
| `sign-test.ps1` | self-signed **test** signature for your own PC |
| `install.ps1` / `uninstall.ps1` | install / remove (administrator, then restart) |

## Signing (read this first)

64-bit Windows only loads drivers signed through Microsoft.

- **For everyone (release):** attestation signing through a Microsoft Partner Center hardware
  account with an EV code-signing certificate. Once signed, `install.ps1` works on any Windows
  10/11 PC with no test mode. See `../docs/DRIVER-PLAN.md`.
- **For testing on your own PC:** `sign-test.ps1` makes a self-signed certificate and signs the
  driver. That signature only loads in Windows **test-signing mode**:
  `bcdedit /set testsigning on`, restart. Test mode shows a watermark, lowers driver security, and
  anti-cheats such as Vanguard, FACEIT and EasyAntiCheat refuse to run while it's on.
  Turn it off with `bcdedit /set testsigning off` (uninstall the driver first).

`install.ps1` refuses an unsigned driver, and refuses a test-signed one while test mode is off:
a mouse filter that Windows won't load would leave **every mouse dead** after the restart.

If something goes wrong anyway: the keyboard still works. Open an admin PowerShell and run
`uninstall.ps1`, then restart.

## Use it

1. Install (admin): `powershell -ExecutionPolicy Bypass -File install.ps1`, then restart.
2. In AimJuster â†’ **Apply** â†’ *AimJuster Driver* â†’ **Send profile to driver**
   (or `AimJuster.exe --driver-apply-values 1 0.95 1.04 0.98 0` as administrator; add
   `--curve <exponent> <scale> <floor> <cap>` for the distance correction).
3. `AimJuster.exe --driver-status` shows the live profile. **Set driver neutral** turns it off.

Use either AimJuster Driver or Raw Accel, not both: two drivers would both apply the profile.

Licence: MIT © 2026 FrDevSpeefe
