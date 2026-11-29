# Plan: AimJuster's own mouse driver

Status: **built (beta), not yet signed.** The driver lives in [`driver/`](../driver/README.md):
`ajdrv.sys` compiles with MinGW-w64 with zero warnings, imports only `ntoskrnl.exe` and `HAL.dll`,
and its transform (directional profile plus the automatic distance correction) is proven
bit-identical to AimJuster's tested Rust mirror. What remains is the part no
code can do: Microsoft signing. This page explains the design, the cost and the blockers.

## Why a driver at all

A directional profile has to change mouse counts *before* games read them. Games read raw input, so
the only places that work in every game with nothing running are:

1. the mouse firmware (vendor-private protocols — see "Onboard memory" below), or
2. a kernel-mode filter driver below Windows Raw Input.

A normal program can't do it without running in the background and re-sending input, which is
exactly what AimJuster promises not to do (and what anti-cheats watch for).

## What the driver would be

- **Type:** WDM *upper filter* on the mouse class stack (below `mouclass`), the same position Raw
  Accel and Interception use. (WDM instead of KMDF so it builds with MinGW-w64 on any PC.)
- **Job:** in the `MOUSE_INPUT_DATA` service callback, apply the AimJuster transform to `LastX` /
  `LastY` of each relative packet, keeping a sub-count remainder per device so nothing is lost to
  rounding:
  rotate → distance gain → overall and vertical scale → left multiplier when x < 0 → up
  multiplier when y < 0. This is `curve::apply_report` in `src/core/curve.rs` (built on
  `Profile::apply`), already matched to Raw Accel's order. The distance gain comes from a 32-point
  speed table, with speed timed per batch by the performance counter.
- **Profile:** written once by AimJuster through a `DeviceIoControl` on a control device (admin
  only), stored in the registry so it loads at boot. No service, no tray app, no polling.
- **Per device:** optional profile per hardware ID, like Raw Accel's device list.
- **Safety:** absolute packets (tablets, touch) pass through untouched; a profile outside the
  validated limits is rejected; one IOCTL resets to identity.
- **Size:** about 600–900 lines of C, plus an INF and an installer.

## What blocks shipping it

| Blocker | Why it matters | What it takes |
|---|---|---|
| Driver signing | 64-bit Windows 10/11 only loads drivers signed through Microsoft. Unsigned drivers need *test-signing mode*. | An EV code-signing certificate (yearly, paid, identity-verified company or person) and a Microsoft Partner Center hardware account for attestation signing. |
| Anti-cheat | Vanguard, FACEIT, EasyAntiCheat and others refuse to run with test-signing on, and may flag unknown filter drivers. | Proper attestation signing, then time: anti-cheat vendors learn and allow-list known drivers (Raw Accel went through this). |
| Toolchain | Solved: builds with MinGW-w64's DDK headers (`driver/build.ps1`). The WDK is only needed for Microsoft's signing tools. | — |
| Testing | A driver bug is a blue screen, not an error dialog. | A test VM with kernel debugging, Driver Verifier, and a test matrix of mice/polling rates. |

Until all four are solved, a home-made driver would only work in test mode and would **break the
games it's meant for**. That's why AimJuster ships with Raw Accel as its driver tier today: it's
signed, MIT-licensed, widely accepted, and AimJuster mirrors its maths exactly.

## Realistic paths

1. **Today (shipped):** AimJuster writes and activates Raw Accel's settings. Full directional
   profile, every game, nothing running.
2. **Fork Raw Accel (MIT):** rebrand and add AimJuster's IOCTL. Still needs the same signing and
   anti-cheat acceptance; saves the driver-writing work, not the hard part.
3. **Own driver from scratch:** follow the design above once a signing certificate and Partner
   Center account exist. Estimated: 1–2 weeks of driver work plus signing paperwork and testing.

## Onboard memory (mouse firmware)

Writing the profile *into* the mouse needs each brand's private protocol (Logitech HID++, Razer,
Zowie/BenQ, Pulsar, Lamzu…), usually undocumented, and most firmware only supports separate X/Y DPI,
not left/right or rotation. AimJuster gives exact X/Y DPI values to type into the mouse's own
software, which then stores them on the mouse. Adding one vendor's protocol is possible later if
that vendor documents it.
