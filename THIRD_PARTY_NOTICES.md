# Third-party notices

AimJuster (the app, AimJuster Curve and AimJuster Driver) is MIT-licensed; see [LICENSE](LICENSE).
It builds on the work below. Each keeps its own licence.

## Raw Accel (not bundled; installed on request)

AimJuster's Extra tools page can download and install Raw Accel from its official GitHub release
(<https://github.com/RawAccelOfficial/rawaccel>). AimJuster does not ship Raw Accel's files; it
writes Raw Accel's own `settings.json` and runs its `writer.exe`. AimJuster's direction transform and
AimJuster Driver follow Raw Accel's order of operations (rotate, scale, left/up multipliers) so
values behave the same in both.

Raw Accel is under the MIT License:

> MIT License
>
> Copyright (c) 2020 a1xd
>
> Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
> associated documentation files (the "Software"), to deal in the Software without restriction,
> including without limitation the rights to use, copy, modify, merge, publish, distribute,
> sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all copies or
> substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT
> NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
> NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
> DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT
> OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## Rust libraries compiled into AimJuster.exe

| Library | Licence |
|---|---|
| eframe, egui, epaint, emath, egui-winit, egui_glow (emilk/egui) | MIT OR Apache-2.0 |
| winit, glow, glutin and their dependencies | MIT OR Apache-2.0 (some Zlib / ISC) |
| serde, serde_json | MIT OR Apache-2.0 |
| dirs, dirs-sys | MIT OR Apache-2.0 |

The full list of crates and versions is in `Cargo.lock`; `cargo license` (from the cargo-license
tool) prints each one's licence.

## Not used

Custom Curve (mouseacceleration.com) is a separate paid product. AimJuster contains none of its
code or files; AimJuster Curve is an independent implementation of a point-based speed curve.
