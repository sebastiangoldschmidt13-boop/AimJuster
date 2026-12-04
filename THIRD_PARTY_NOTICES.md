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

## RNNoise / nnnoiseless (compiled in: the microphone's noise removal)

AimJuster's clean microphone uses RNNoise's neural network through nnnoiseless, a pure-Rust port
(<https://github.com/jneem/nnnoiseless>, <https://github.com/xiph/rnnoise>), under the BSD 3-Clause
licence:

> Copyright (c) 2020, Joe Neeman
> Copyright (c) 2017, Mozilla
> Copyright (c) 2007-2017, Jean-Marc Valin
> Copyright (c) 2005-2017, Xiph.Org Foundation
> Copyright (c) 2003-2004, Mark Borgerding
>
> Redistribution and use in source and binary forms, with or without
> modification, are permitted provided that the following conditions
> are met:
>
> - Redistributions of source code must retain the above copyright
> notice, this list of conditions and the following disclaimer.
>
> - Redistributions in binary form must reproduce the above copyright
> notice, this list of conditions and the following disclaimer in the
> documentation and/or other materials provided with the distribution.
>
> - Neither the name of the Xiph.Org Foundation nor the names of its
> contributors may be used to endorse or promote products derived from
> this software without specific prior written permission.
>
> THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
> ``AS IS'' AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
> LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
> A PARTICULAR PURPOSE ARE DISCLAIMED.  IN NO EVENT SHALL THE FOUNDATION
> OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
> SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
> LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
> DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
> THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
> (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
> OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

## VB-CABLE (not bundled)

The Audio page links VB-Audio's official VB-CABLE download (<https://vb-audio.com/Cable/>) and sends
audio to it once you have installed it. AimJuster does not ship or install it.

## Rust libraries compiled into AimJuster.exe

| Library | Licence |
|---|---|
| eframe, egui, epaint, emath, egui-winit, egui_glow (emilk/egui) | MIT OR Apache-2.0 |
| winit, glow, glutin and their dependencies | MIT OR Apache-2.0 (some Zlib / ISC) |
| cpal (audio devices, Windows build) | Apache-2.0 |
| rustfft, realfft, num-complex, transpose, strength_reduce, primal-check (FFT for the voice isolation) | MIT OR Apache-2.0 |
| windows (Microsoft's Windows API bindings) | MIT OR Apache-2.0 |
| serde, serde_json | MIT OR Apache-2.0 |
| dirs, dirs-sys | MIT OR Apache-2.0 |
| image, gif, zune-jpeg, zune-core, image-webp, png (profile pictures and animated GIF / WebP) | MIT OR Apache-2.0 (zune-*: also Zlib) |
| symphonia and its codecs (soundboard: MP3, WAV, OGG Vorbis, FLAC, MP4/M4A sound tracks) | MPL-2.0 |

Symphonia is under the Mozilla Public License 2.0 (<https://www.mozilla.org/MPL/2.0/>). AimJuster
uses it unchanged; its source is at <https://github.com/pdeljanov/Symphonia> and on crates.io.

The full list of crates and versions is in `Cargo.lock`; `cargo license` (from the cargo-license
tool) prints each one's licence.

## Not used

Custom Curve (mouseacceleration.com) is a separate paid product. AimJuster contains none of its
code or files; AimJuster Curve is an independent implementation of a point-based speed curve.
