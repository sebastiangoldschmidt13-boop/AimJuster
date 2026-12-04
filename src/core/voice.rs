// SPDX-License-Identifier: MIT
//! The voice chain for the microphone, 48 kHz mono in 10 ms frames (480 samples):
//!
//! low cut → AI noise removal (RNNoise's neural network, via nnnoiseless) → AimJuster's own voice
//! isolation (a spectral filter that learns your room's noise print and keeps tracking it) and
//! keyboard-click remover → voice gate (opens on
//! the network's own voice probability, so keyboard clicks and fans stay out) → voice changer
//! (pitch, robot, radio, echo, monster) → auto-gain (brings your voice to a steady level) →
//! 3-band EQ → compressor → limiter (never clips) → output gain.
//!
//! Push-to-talk / push-to-mute and the monitor are applied by the engine around this. Also here:
//! the EQ for game audio (footsteps, voices) and small DSP pieces, all unit-tested.

use serde::{Deserialize, Serialize};

pub const RATE: f32 = 48_000.0;
pub const FRAME: usize = nnnoiseless::FRAME_SIZE;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum VoiceFx {
    #[default]
    Off,
    Deep,
    High,
    Robot,
    Radio,
    Echo,
    Monster,
    Chipmunk,
    Giant,
    Kid,
    Alien,
    Ghost,
    Cave,
    Stadium,
    Demon,
    Cyborg,
    /// Your own pitch / robot / echo values.
    Custom,
}

impl VoiceFx {
    pub const ALL: [VoiceFx; 17] = [
        VoiceFx::Off, VoiceFx::Deep, VoiceFx::High, VoiceFx::Robot, VoiceFx::Radio, VoiceFx::Echo, VoiceFx::Monster, VoiceFx::Chipmunk,
        VoiceFx::Giant, VoiceFx::Kid, VoiceFx::Alien, VoiceFx::Ghost, VoiceFx::Cave, VoiceFx::Stadium, VoiceFx::Demon, VoiceFx::Cyborg, VoiceFx::Custom,
    ];
    pub fn name(self) -> &'static str {
        match self {
            VoiceFx::Off => "Off",
            VoiceFx::Deep => "Deep",
            VoiceFx::High => "High",
            VoiceFx::Robot => "Robot",
            VoiceFx::Radio => "Radio",
            VoiceFx::Echo => "Echo",
            VoiceFx::Monster => "Monster",
            VoiceFx::Chipmunk => "Chipmunk",
            VoiceFx::Giant => "Giant",
            VoiceFx::Kid => "Kid",
            VoiceFx::Alien => "Alien",
            VoiceFx::Ghost => "Ghost",
            VoiceFx::Cave => "Cave",
            VoiceFx::Stadium => "Stadium",
            VoiceFx::Demon => "Demon",
            VoiceFx::Cyborg => "Cyborg",
            VoiceFx::Custom => "Custom",
        }
    }
}

/// A voice you made (the Custom values, saved under a name).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct MyVoice {
    pub name: String,
    pub pitch: f32,
    pub robot_hz: f32,
    pub echo_ms: f32,
    pub echo_feedback: f32,
    pub radio: bool,
    pub grit: f32,
}

impl MyVoice {
    /// Save the current Custom values under `name`.
    pub fn from_prefs(name: &str, p: &VoicePrefs) -> MyVoice {
        MyVoice { name: name.trim().chars().take(24).collect(), pitch: p.pitch, robot_hz: p.robot_hz, echo_ms: p.echo_ms, echo_feedback: p.echo_feedback, radio: p.fx_radio, grit: p.fx_grit }
    }
    /// Put these values into Custom.
    pub fn apply(&self, p: &mut VoicePrefs) {
        p.fx = VoiceFx::Custom;
        p.pitch = self.pitch.clamp(-12.0, 12.0);
        p.robot_hz = self.robot_hz.clamp(0.0, 200.0);
        p.echo_ms = self.echo_ms.clamp(0.0, 900.0);
        p.echo_feedback = self.echo_feedback.clamp(0.0, 0.8);
        p.fx_radio = self.radio;
        p.fx_grit = self.grit.clamp(0.0, 1.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Ptt {
    /// Always on (the gate still keeps silence out).
    #[default]
    Off,
    /// Only while the key is held.
    PushToTalk,
    /// Muted while the key is held.
    PushToMute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum GameEq {
    #[default]
    Flat,
    Footsteps,
    Voices,
    Bass,
}

impl GameEq {
    pub const ALL: [GameEq; 4] = [GameEq::Flat, GameEq::Footsteps, GameEq::Voices, GameEq::Bass];
    pub fn name(self) -> &'static str {
        match self {
            GameEq::Flat => "Flat",
            GameEq::Footsteps => "Footsteps",
            GameEq::Voices => "Voices",
            GameEq::Bass => "Bass",
        }
    }
    /// (low shelf 150 Hz, peak 3.5 kHz, high shelf 9 kHz) in dB.
    pub fn bands(self) -> (f32, f32, f32) {
        match self {
            GameEq::Flat => (0.0, 0.0, 0.0),
            GameEq::Footsteps => (-6.0, 6.0, 2.0),
            GameEq::Voices => (-3.0, 4.0, -2.0),
            GameEq::Bass => (6.0, 0.0, -1.0),
        }
    }
}

/// Everything the microphone page sets (saved in the settings).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoicePrefs {
    pub enabled: bool,
    /// Device names ("" = Windows' default).
    pub input: String,
    pub output: String,
    pub monitor_device: String,
    pub denoise: bool,
    /// 0-1: how much of the noise is removed (1 = all the network removes).
    pub denoise_strength: f32,
    /// AimJuster's own voice isolation (spectral, learns the room's noise print) and its strength.
    pub isolate: bool,
    pub isolate_strength: f32,
    /// The room's noise print (magnitude per frequency band), learned by the setup.
    pub noise_print: Vec<f32>,
    /// Learning it right now (the setup's quiet seconds); not saved.
    #[serde(skip)]
    pub learn_noise: bool,
    /// Take sharp keyboard and mouse clicks out while you aren't speaking.
    pub declick: bool,
    pub gate: bool,
    /// Voice probability (0-1) the gate opens at.
    pub gate_open: f32,
    /// How quiet it gets when closed (dB, e.g. -40).
    pub gate_floor_db: f32,
    pub low_cut_hz: f32,
    pub agc: bool,
    /// Steady speaking level the auto-gain aims for (dBFS RMS).
    pub agc_target_db: f32,
    pub gain_db: f32,
    pub eq_low_db: f32,
    pub eq_presence_db: f32,
    pub eq_high_db: f32,
    pub compressor: bool,
    /// Limiter ceiling (dBFS).
    pub ceiling_db: f32,
    pub fx: VoiceFx,
    /// Custom / fine-tune: semitones (-12..12), robot carrier Hz (0 = off), echo ms, echo
    /// feedback 0-0.8, effect mix 0-1.
    pub pitch: f32,
    pub robot_hz: f32,
    pub echo_ms: f32,
    pub echo_feedback: f32,
    pub fx_mix: f32,
    /// Custom: a radio / walkie-talkie band and grit (warm distortion, 0-1).
    pub fx_radio: bool,
    pub fx_grit: f32,
    /// Voices you made and saved by name.
    pub my_voices: Vec<MyVoice>,
    pub ptt: Ptt,
    /// Windows virtual-key code for push-to-talk / push-to-mute (0x14 = Caps Lock by default
    /// is avoided; 0x56 = V).
    pub ptt_key: u32,
    /// Hear yourself (sidetone) and its level.
    pub monitor: bool,
    pub monitor_db: f32,
    /// Game audio EQ (needs the game's sound routed through a second device).
    pub game_eq: GameEq,
    pub game_eq_on: bool,
    pub game_input: String,
    pub game_output: String,
    /// App mixer: duck other apps while Discord (or the app named here) plays sound.
    pub duck: bool,
    pub duck_app: String,
    pub duck_db: f32,
    /// Device switcher: two output devices to swap between.
    pub swap_a: String,
    pub swap_b: String,
}

impl Default for VoicePrefs {
    fn default() -> Self {
        VoicePrefs {
            enabled: false,
            input: String::new(),
            output: String::new(),
            monitor_device: String::new(),
            denoise: true,
            denoise_strength: 1.0,
            isolate: true,
            isolate_strength: 0.7,
            noise_print: Vec::new(),
            learn_noise: false,
            declick: true,
            gate: true,
            gate_open: 0.7,
            gate_floor_db: -45.0,
            low_cut_hz: 80.0,
            agc: true,
            agc_target_db: -18.0,
            gain_db: 0.0,
            eq_low_db: -2.0,
            eq_presence_db: 3.0,
            eq_high_db: 1.0,
            compressor: true,
            ceiling_db: -1.0,
            fx: VoiceFx::Off,
            pitch: 0.0,
            robot_hz: 0.0,
            echo_ms: 0.0,
            echo_feedback: 0.3,
            fx_mix: 1.0,
            fx_radio: false,
            fx_grit: 0.0,
            my_voices: Vec::new(),
            ptt: Ptt::Off,
            ptt_key: 0x56,
            monitor: false,
            monitor_db: -12.0,
            game_eq: GameEq::Footsteps,
            game_eq_on: false,
            game_input: String::new(),
            game_output: String::new(),
            duck: false,
            duck_app: "Discord".into(),
            duck_db: -12.0,
            swap_a: String::new(),
            swap_b: String::new(),
        }
    }
}

pub fn db(x: f32) -> f32 {
    20.0 * x.abs().max(1e-9).log10()
}

pub fn from_db(d: f32) -> f32 {
    10f32.powf(d / 20.0)
}

// ------------------------------------------------------------------ pieces

/// A biquad filter (RBJ audio EQ cookbook).
#[derive(Debug, Clone, Copy, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn set(&mut self, b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) {
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }
    pub fn highpass(f: f32, q: f32) -> Biquad {
        let mut b = Biquad::default();
        b.set_highpass(f, q);
        b
    }
    pub fn set_highpass(&mut self, f: f32, q: f32) {
        let w = std::f32::consts::TAU * f / RATE;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        self.set((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al);
    }
    pub fn set_lowpass(&mut self, f: f32, q: f32) {
        let w = std::f32::consts::TAU * f / RATE;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        self.set((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al);
    }
    pub fn set_peak(&mut self, f: f32, q: f32, gain_db: f32) {
        let a = 10f32.powf(gain_db / 40.0);
        let w = std::f32::consts::TAU * f / RATE;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        self.set(1.0 + al * a, -2.0 * c, 1.0 - al * a, 1.0 + al / a, -2.0 * c, 1.0 - al / a);
    }
    pub fn set_shelf(&mut self, f: f32, gain_db: f32, high: bool) {
        let a = 10f32.powf(gain_db / 40.0);
        let w = std::f32::consts::TAU * f / RATE;
        let (s, c) = w.sin_cos();
        let al = s / 2.0 * std::f32::consts::SQRT_2;
        let sa = 2.0 * a.sqrt() * al;
        if high {
            self.set(a * ((a + 1.0) + (a - 1.0) * c + sa), -2.0 * a * ((a - 1.0) + (a + 1.0) * c), a * ((a + 1.0) + (a - 1.0) * c - sa), (a + 1.0) - (a - 1.0) * c + sa, 2.0 * ((a - 1.0) - (a + 1.0) * c), (a + 1.0) - (a - 1.0) * c - sa);
        } else {
            self.set(a * ((a + 1.0) - (a - 1.0) * c + sa), 2.0 * a * ((a - 1.0) - (a + 1.0) * c), a * ((a + 1.0) - (a - 1.0) * c - sa), (a + 1.0) + (a - 1.0) * c + sa, -2.0 * ((a - 1.0) + (a + 1.0) * c), (a + 1.0) + (a - 1.0) * c - sa);
        }
    }
    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Run `x` through filters in order.
#[inline]
pub fn run_all(bs: &mut [Biquad], x: f32) -> f32 {
    bs.iter_mut().fold(x, |v, b| b.run(v))
}

/// Pitch shifter: two read heads glide through a short delay line at `ratio` times the
/// writing speed, crossfaded so their jumps are never heard (a "rotating tape head").
pub struct Pitch {
    buf: Vec<f32>,
    w: usize,
    phase: f32,
}

const PITCH_WIN: usize = 2048; // ~43 ms

impl Default for Pitch {
    fn default() -> Self {
        Pitch { buf: vec![0.0; PITCH_WIN * 2], w: 0, phase: 0.0 }
    }
}

impl Pitch {
    pub fn run(&mut self, x: f32, ratio: f32) -> f32 {
        let n = self.buf.len();
        self.buf[self.w] = x;
        // The delay sweeps from a full window down to 0 (pitch up) or up (pitch down).
        self.phase = (self.phase + (1.0 - ratio) / PITCH_WIN as f32).rem_euclid(1.0);
        let mut out = 0.0;
        for k in 0..2 {
            let ph = (self.phase + k as f32 * 0.5).rem_euclid(1.0);
            let delay = ph * PITCH_WIN as f32;
            let pos = self.w as f32 - delay;
            let i0 = pos.floor();
            let frac = pos - i0;
            let a = self.buf[(i0 as isize).rem_euclid(n as isize) as usize];
            let b = self.buf[((i0 as isize) + 1).rem_euclid(n as isize) as usize];
            // Triangle window: silent at the jump, full in the middle.
            let win = 1.0 - (2.0 * ph - 1.0).abs();
            out += (a + (b - a) * frac) * win;
        }
        self.w = (self.w + 1) % n;
        out
    }
}

/// Echo: a delay line with feedback.
pub struct Echo {
    buf: Vec<f32>,
    w: usize,
}

impl Default for Echo {
    fn default() -> Self {
        Echo { buf: vec![0.0; (RATE * 1.0) as usize], w: 0 }
    }
}

impl Echo {
    pub fn run(&mut self, x: f32, ms: f32, fb: f32) -> f32 {
        let n = self.buf.len();
        let d = ((ms / 1000.0 * RATE) as usize).clamp(1, n - 1);
        let y = self.buf[(self.w + n - d) % n];
        self.buf[self.w] = x + y * fb.clamp(0.0, 0.85);
        self.w = (self.w + 1) % n;
        x + y
    }
}

/// AimJuster's voice isolation: a short-time spectral filter (960-sample windows, 480 hop = one
/// frame, square-root Hann analysis and synthesis so it adds back up exactly). Each band's noise
/// level comes from the learned noise print, or is tracked from the quietest moments; each band
/// is turned down by how much of it is noise (with a floor, smoothed over time so it never
/// "warbles"). Adds one frame (10 ms) of delay.
pub struct Isolator {
    fft: std::sync::Arc<dyn rustfft::Fft<f32>>,
    ifft: std::sync::Arc<dyn rustfft::Fft<f32>>,
    win: Vec<f32>,
    prev_in: Vec<f32>,
    tail: Vec<f32>,
    noise: Vec<f32>,
    gain: Vec<f32>,
    learn_sum: Vec<f32>,
    learn_n: u32,
    pub learned: Option<Vec<f32>>,
    buf: Vec<rustfft::num_complex::Complex<f32>>,
}

pub const ISO_N: usize = FRAME * 2;
pub const ISO_BINS: usize = ISO_N / 2 + 1;

impl Default for Isolator {
    fn default() -> Self {
        let mut planner = rustfft::FftPlanner::new();
        let win = (0..ISO_N).map(|i| (std::f32::consts::PI * (i as f32 + 0.5) / ISO_N as f32).sin()).collect();
        Isolator {
            fft: planner.plan_fft_forward(ISO_N),
            ifft: planner.plan_fft_inverse(ISO_N),
            win,
            prev_in: vec![0.0; FRAME],
            tail: vec![0.0; FRAME],
            noise: vec![0.0; ISO_BINS],
            gain: vec![1.0; ISO_BINS],
            learn_sum: vec![0.0; ISO_BINS],
            learn_n: 0,
            learned: None,
            buf: vec![Default::default(); ISO_N],
        }
    }
}

impl Isolator {
    /// One frame in place. `print` is the learned noise print (empty = track it), `strength`
    /// 0-1, `voice` the network's voice probability (tracking only updates on quiet frames).
    pub fn run(&mut self, frame: &mut [f32; FRAME], print: &[f32], strength: f32, voice: f32, learn: bool) {
        use rustfft::num_complex::Complex;
        for i in 0..ISO_N {
            let x = if i < FRAME { self.prev_in[i] } else { frame[i - FRAME] };
            self.buf[i] = Complex::new(x * self.win[i], 0.0);
        }
        self.prev_in.copy_from_slice(frame);
        self.fft.process(&mut self.buf);
        let floor = from_db(-6.0 - 24.0 * strength.clamp(0.0, 1.0));
        let over = 1.0 + 1.5 * strength.clamp(0.0, 1.0);
        let have_print = print.len() == ISO_BINS;
        if learn {
            for k in 0..ISO_BINS {
                self.learn_sum[k] += self.buf[k].norm();
            }
            self.learn_n += 1;
        } else if self.learn_n > 0 {
            let n = self.learn_n as f32;
            self.learned = Some(self.learn_sum.iter().map(|s| s / n).collect());
            self.learn_sum.iter_mut().for_each(|s| *s = 0.0);
            self.learn_n = 0;
        }
        for k in 0..ISO_BINS {
            let mag = self.buf[k].norm();
            // The noise level for this band: the print (kept up to date slowly on quiet frames,
            // so a fan speeding up is followed) or, without one, the tracked quiet level.
            if self.noise[k] == 0.0 {
                self.noise[k] = if have_print { print[k] } else { mag };
            }
            if voice < 0.3 {
                // With a print: follow the average evenly. Without: lean to the quiet readings
                // (so speech never counts as noise) and make up for that bias below.
                let rate = if have_print { 0.01 } else if mag < self.noise[k] { 0.05 } else { 0.02 };
                self.noise[k] += (mag - self.noise[k]) * rate;
            } else if !have_print {
                self.noise[k] *= 1.0005;
            }
            let n = self.noise[k] * over * if have_print { 1.0 } else { 1.4 };
            let g = if mag > 1e-9 { (1.0 - (n * n) / (mag * mag)).max(0.0).sqrt() } else { 0.0 };
            let g = g.max(floor);
            // Smooth over time: quicker to open (speech onsets) than to close.
            let c = if g > self.gain[k] { 0.35 } else { 0.75 };
            self.gain[k] = g + (self.gain[k] - g) * c;
            let gk = self.gain[k];
            self.buf[k] *= gk;
            if k > 0 && k < ISO_N - k {
                self.buf[ISO_N - k] *= gk;
            }
        }
        self.ifft.process(&mut self.buf);
        let norm = 1.0 / ISO_N as f32;
        for i in 0..FRAME {
            frame[i] = self.tail[i] + self.buf[i].re * norm * self.win[i];
            self.tail[i] = self.buf[i + FRAME].re * norm * self.win[i + FRAME];
        }
    }
}

/// Keyboard / mouse click remover: a frame whose high band jumps 12 dB above the recent level
/// while you aren't speaking is turned down (quick to act, quick to recover).
#[derive(Default)]
pub struct Declick {
    hp: [Biquad; 2],
    level: f32,
    g: f32,
    ready: bool,
}

impl Declick {
    pub fn run(&mut self, frame: &mut [f32; FRAME], voice: f32) {
        if !self.ready {
            for h in &mut self.hp {
                h.set_highpass(3500.0, 0.707);
            }
            self.g = 1.0;
            self.ready = true;
        }
        let e: f32 = frame.iter().map(|&s| run_all(&mut self.hp, s).powi(2)).sum::<f32>() / FRAME as f32 + 1e-12;
        let click = self.level > 0.0 && e > self.level * 16.0 && voice < 0.5;
        self.level = if self.level == 0.0 { e } else { self.level * 0.95 + e.min(self.level * 4.0) * 0.05 };
        let target = if click { 0.1 } else { 1.0 };
        for s in frame.iter_mut() {
            let c = if target < self.g { 0.5 } else { 0.995 };
            self.g = target + (self.g - target) * c;
            *s *= self.g;
        }
    }
}

/// One-pole envelope follower coefficient for a time constant in ms.
fn coef(ms: f32) -> f32 {
    (-1.0 / (ms.max(0.1) / 1000.0 * RATE)).exp()
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FrameStats {
    /// Peaks (0-1) before and after the chain.
    pub in_peak: f32,
    pub out_peak: f32,
    /// The network's voice probability for this frame (0-1).
    pub voice: f32,
    /// Gate gain (0-1), auto-gain (dB), compressor reduction (dB).
    pub gate: f32,
    pub agc_db: f32,
    pub comp_db: f32,
}

/// The whole microphone chain. Keep one per stream (it holds the filters' state).
pub struct Chain {
    rnn: Box<nnnoiseless::DenoiseState<'static>>,
    dry_delay: [f32; FRAME],
    hp: [Biquad; 2],
    eq: [Biquad; 3],
    radio: [Biquad; 2],
    pitch: Pitch,
    echo: Echo,
    iso: Isolator,
    declick: Declick,
    robot_phase: f32,
    gate_g: f32,
    hold: f32,
    voice_avg: f32,
    agc_db: f32,
    speech_rms: f32,
    comp_env: f32,
    lim_g: f32,
    last: VoicePrefs,
    tmp: [f32; FRAME],
}

impl Default for Chain {
    fn default() -> Self {
        Chain::new()
    }
}

impl Chain {
    pub fn new() -> Chain {
        let mut c = Chain {
            rnn: nnnoiseless::DenoiseState::new(),
            dry_delay: [0.0; FRAME],
            hp: [Biquad::default(); 2],
            eq: [Biquad::default(); 3],
            radio: [Biquad::default(); 2],
            pitch: Pitch::default(),
            echo: Echo::default(),
            iso: Isolator::default(),
            declick: Declick::default(),
            robot_phase: 0.0,
            gate_g: 0.0,
            hold: 0.0,
            voice_avg: 0.0,
            agc_db: 0.0,
            speech_rms: 0.0,
            comp_env: 0.0,
            lim_g: 1.0,
            last: VoicePrefs { low_cut_hz: -1.0, ..VoicePrefs::default() },
            tmp: [0.0; FRAME],
        };
        c.configure(&VoicePrefs::default());
        c
    }

    fn configure(&mut self, p: &VoicePrefs) {
        if self.last.low_cut_hz != p.low_cut_hz {
            for h in &mut self.hp {
                h.set_highpass(p.low_cut_hz.clamp(20.0, 400.0), 0.707);
            }
        }
        let (fx_low, fx_pres, fx_high) = match p.fx {
            VoiceFx::Monster | VoiceFx::Demon => (5.0, -2.0, -4.0),
            VoiceFx::Deep => (3.0, 0.0, -2.0),
            VoiceFx::Giant => (4.0, 0.0, -3.0),
            VoiceFx::High | VoiceFx::Chipmunk => (-3.0, 1.0, 3.0),
            VoiceFx::Kid => (-2.0, 1.0, 2.0),
            VoiceFx::Stadium => (1.0, 2.0, 0.0),
            _ => (0.0, 0.0, 0.0),
        };
        self.eq[0].set_shelf(150.0, p.eq_low_db + fx_low, false);
        self.eq[1].set_peak(3000.0, 1.0, p.eq_presence_db + fx_pres);
        self.eq[2].set_shelf(8000.0, p.eq_high_db + fx_high, true);
        self.radio[0].set_highpass(400.0, 0.9);
        self.radio[1].set_lowpass(3200.0, 0.9);
        self.last = p.clone();
    }

    /// A noise print the isolator just finished learning (taken once).
    pub fn take_learned(&mut self) -> Option<Vec<f32>> {
        self.iso.learned.take()
    }

    /// The effect values a preset stands for: (semitones, robot Hz, echo ms, echo feedback).
    pub fn fx_values(p: &VoicePrefs) -> (f32, f32, f32, f32) {
        match p.fx {
            VoiceFx::Off | VoiceFx::Radio => (0.0, 0.0, 0.0, 0.0),
            VoiceFx::Deep => (-4.0, 0.0, 0.0, 0.0),
            VoiceFx::High => (7.0, 0.0, 0.0, 0.0),
            VoiceFx::Robot => (0.0, 55.0, 0.0, 0.0),
            VoiceFx::Echo => (0.0, 0.0, 260.0, 0.4),
            VoiceFx::Monster => (-8.0, 0.0, 0.0, 0.0),
            VoiceFx::Chipmunk => (12.0, 0.0, 0.0, 0.0),
            VoiceFx::Giant => (-12.0, 0.0, 0.0, 0.0),
            VoiceFx::Kid => (5.0, 0.0, 0.0, 0.0),
            VoiceFx::Alien => (4.0, 30.0, 0.0, 0.0),
            VoiceFx::Ghost => (-2.0, 0.0, 420.0, 0.55),
            VoiceFx::Cave => (0.0, 0.0, 180.0, 0.6),
            VoiceFx::Stadium => (-1.0, 0.0, 120.0, 0.35),
            VoiceFx::Demon => (-10.0, 20.0, 0.0, 0.0),
            VoiceFx::Cyborg => (-1.0, 90.0, 60.0, 0.2),
            VoiceFx::Custom => (p.pitch.clamp(-12.0, 12.0), p.robot_hz.clamp(0.0, 200.0), p.echo_ms.clamp(0.0, 900.0), p.echo_feedback.clamp(0.0, 0.8)),
        }
    }

    /// Process one 10 ms frame in place (samples in -1..1). `open` is false while push-to-talk
    /// isn't held (or push-to-mute is): the frame fades to silence.
    pub fn process(&mut self, frame: &mut [f32; FRAME], p: &VoicePrefs, open: bool) -> FrameStats {
        if *p != self.last {
            self.configure(p);
        }
        let mut st = FrameStats { in_peak: frame.iter().fold(0.0f32, |a, s| a.max(s.abs())), ..Default::default() };
        // 1. Low cut (rumble, desk bumps).
        for s in frame.iter_mut() {
            *s = run_all(&mut self.hp, *s);
        }
        // 2. AI noise removal (the network wants the 16-bit scale). The dry signal is delayed by
        //    one frame to line up with the network's output for the strength mix.
        let mut voice = 1.0;
        if p.denoise {
            let input: [f32; FRAME] = std::array::from_fn(|i| frame[i] * 32768.0);
            voice = self.rnn.process_frame(&mut self.tmp, &input);
            let k = p.denoise_strength.clamp(0.0, 1.0);
            for i in 0..FRAME {
                let wet = self.tmp[i] / 32768.0;
                let dry = self.dry_delay[i];
                self.dry_delay[i] = frame[i];
                frame[i] = wet * k + dry * (1.0 - k);
            }
        }
        st.voice = voice;
        // 2b. AimJuster's voice isolation (learned noise print) and the click remover.
        if p.isolate || p.learn_noise {
            self.iso.run(frame, &p.noise_print, if p.isolate { p.isolate_strength } else { 0.0 }, voice, p.learn_noise);
        }
        if p.declick {
            self.declick.run(frame, voice);
        }
        // 3. Voice gate on the network's voice probability: quick to open, slower to close,
        //    holding 250 ms after the last voiced frame so word ends aren't cut.
        // Smoothed over ~30 ms: speech stays voiced for many frames, a noise spike doesn't.
        self.voice_avg = self.voice_avg * 0.6 + voice * 0.4;
        let target = if !p.gate || !p.denoise {
            1.0
        } else if self.voice_avg >= p.gate_open {
            self.hold = 0.25;
            1.0
        } else if self.hold > 0.0 {
            self.hold -= FRAME as f32 / RATE;
            1.0
        } else {
            from_db(p.gate_floor_db.clamp(-80.0, 0.0))
        };
        let target = if open { target } else { 0.0 };
        let (att, rel) = (coef(3.0), coef(120.0));
        for s in frame.iter_mut() {
            let c = if target > self.gate_g { att } else { rel };
            self.gate_g = target + (self.gate_g - target) * c;
            *s *= self.gate_g;
        }
        st.gate = self.gate_g;
        // 4. Voice changer.
        let (semi, robot, echo_ms, echo_fb) = Chain::fx_values(p);
        let mix = if p.fx == VoiceFx::Off { 0.0 } else { p.fx_mix.clamp(0.0, 1.0) };
        if mix > 0.0 {
            let ratio = 2f32.powf(semi / 12.0);
            let dphi = std::f32::consts::TAU * robot / RATE;
            for s in frame.iter_mut() {
                let dry = *s;
                let mut y = if semi.abs() > 0.01 { self.pitch.run(dry, ratio) } else { dry };
                if robot > 0.0 {
                    self.robot_phase = (self.robot_phase + dphi) % std::f32::consts::TAU;
                    y *= self.robot_phase.sin() * 1.4;
                }
                if p.fx == VoiceFx::Radio || (p.fx == VoiceFx::Custom && p.fx_radio) {
                    y = run_all(&mut self.radio, y);
                    y = (y * 3.0).tanh() * 0.5;
                }
                if matches!(p.fx, VoiceFx::Monster | VoiceFx::Demon) {
                    y = (y * 2.0).tanh() * 0.7;
                }
                if p.fx == VoiceFx::Custom && p.fx_grit > 0.0 {
                    let k = 1.0 + p.fx_grit.clamp(0.0, 1.0) * 5.0;
                    y = (y * k).tanh() / k.tanh();
                }
                if echo_ms > 0.0 {
                    y = self.echo.run(y, echo_ms, echo_fb) * 0.7;
                }
                *s = y * mix + dry * (1.0 - mix);
            }
        }
        // 5. Auto-gain: follow the speaking level (only on voiced frames) toward the target,
        //    slowly (so it never pumps), between -12 and +24 dB.
        let rms = (frame.iter().map(|s| s * s).sum::<f32>() / FRAME as f32).sqrt();
        if p.agc && voice > 0.6 && rms > 1e-4 {
            self.speech_rms = if self.speech_rms == 0.0 { rms } else { self.speech_rms * 0.97 + rms * 0.03 };
            let want = (p.agc_target_db - db(self.speech_rms)).clamp(-12.0, 24.0);
            self.agc_db += (want - self.agc_db) * 0.05;
        } else if !p.agc {
            self.agc_db = 0.0;
        }
        st.agc_db = self.agc_db;
        let g = from_db(self.agc_db + p.gain_db.clamp(-24.0, 24.0));
        // 6. EQ, 7. compressor (threshold -20 dB, 3:1), 8. limiter.
        let ceiling = from_db(p.ceiling_db.clamp(-12.0, 0.0));
        let (catt, crel) = (coef(5.0), coef(80.0));
        let (latt, lrel) = (coef(0.5), coef(60.0));
        let mut max_red = 0.0f32;
        for s in frame.iter_mut() {
            let mut y = *s * g;
            y = run_all(&mut self.eq, y);
            if p.compressor {
                let lvl = y.abs();
                let c = if lvl > self.comp_env { catt } else { crel };
                self.comp_env = lvl + (self.comp_env - lvl) * c;
                let over = db(self.comp_env) + 20.0;
                if over > 0.0 {
                    let red = over * (1.0 - 1.0 / 3.0);
                    max_red = max_red.max(red);
                    y *= from_db(-red + 2.0);
                } else {
                    y *= from_db(2.0);
                }
            }
            let need = if y.abs() > ceiling { ceiling / y.abs() } else { 1.0 };
            let c = if need < self.lim_g { latt } else { lrel };
            self.lim_g = need + (self.lim_g - need) * c;
            y *= self.lim_g.min(need);
            *s = y.clamp(-ceiling, ceiling);
        }
        st.comp_db = max_red;
        st.out_peak = frame.iter().fold(0.0f32, |a, s| a.max(s.abs()));
        st
    }
}

/// The game-audio EQ for one channel (footsteps, voices, bass presets).
#[derive(Default)]
pub struct GameEqChain {
    bands: [[Biquad; 3]; 2],
    preset: Option<GameEq>,
}

impl GameEqChain {
    /// Stereo interleaved samples, in place.
    pub fn process(&mut self, data: &mut [f32], eq: GameEq) {
        if self.preset != Some(eq) {
            let (l, m, h) = eq.bands();
            for ch in &mut self.bands {
                ch[0].set_shelf(150.0, l, false);
                ch[1].set_peak(3500.0, 0.9, m);
                ch[2].set_shelf(9000.0, h, true);
            }
            self.preset = Some(eq);
        }
        for (i, s) in data.iter_mut().enumerate() {
            let b = &mut self.bands[i % 2];
            *s = run_all(b, *s).clamp(-1.0, 1.0);
        }
    }
}

/// Setup helper: from a few seconds of room noise (voice probabilities and levels per frame)
/// and a few seconds of speech, suggest the gate threshold and the manual gain.
pub fn suggest(noise_voice: &[f32], speech_rms_db: &[f32]) -> (f32, f32) {
    let worst_noise = noise_voice.iter().fold(0.0f32, |a, &v| a.max(v));
    let gate = (worst_noise + 0.15).clamp(0.35, 0.85);
    let mut s: Vec<f32> = speech_rms_db.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let loud = s.get(s.len() * 3 / 4).copied().unwrap_or(-30.0);
    let gain = (-18.0 - loud).clamp(-12.0, 24.0);
    (gate, gain)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(f: f32, n: usize, amp: f32) -> Vec<f32> {
        (0..n).map(|i| (std::f32::consts::TAU * f * i as f32 / RATE).sin() * amp).collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).sqrt()
    }

    #[test]
    fn low_cut_removes_rumble_and_keeps_voice() {
        let mut hp = [Biquad::highpass(80.0, 0.707), Biquad::highpass(80.0, 0.707)];
        let run = |hp: &mut [Biquad; 2], x: Vec<f32>| -> f32 {
            let y: Vec<f32> = x.iter().map(|&s| run_all(hp, s)).collect();
            rms(&y[4800..])
        };
        let rumble = run(&mut hp, tone(25.0, 48000, 0.5));
        let voice = run(&mut hp, tone(300.0, 48000, 0.5));
        assert!(rumble < 0.03, "25 Hz cut: {rumble}");
        assert!(voice > 0.33, "300 Hz kept: {voice}");
    }

    #[test]
    fn pitch_shift_moves_the_frequency_by_the_ratio() {
        let crossings = |x: &[f32]| x.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        let x = tone(200.0, 48000, 0.5);
        for (semi, want) in [(12.0f32, 2.0f32), (-12.0, 0.5), (7.0, 1.498)] {
            let mut p = Pitch::default();
            let y: Vec<f32> = x.iter().map(|&s| p.run(s, 2f32.powf(semi / 12.0))).collect();
            let r = crossings(&y[9600..]) as f32 / crossings(&x[9600..]) as f32;
            assert!((r - want).abs() / want < 0.08, "{semi} st: ratio {r}, want {want}");
        }
    }

    #[test]
    fn the_chain_never_clips_and_removes_steady_noise() {
        let mut c = Chain::new();
        let p = VoicePrefs { agc: false, compressor: true, ceiling_db: -1.0, gain_db: 24.0, ..VoicePrefs::default() };
        let ceiling = from_db(-1.0);
        // A loud square wave pushed +24 dB: the limiter must hold the ceiling.
        let mut peak = 0.0f32;
        for k in 0..200 {
            let mut f: [f32; FRAME] = std::array::from_fn(|i| if ((k * FRAME + i) / 60) % 2 == 0 { 0.9 } else { -0.9 });
            c.process(&mut f, &p, true);
            peak = peak.max(f.iter().fold(0.0, |a, s| a.max(s.abs())));
        }
        assert!(peak <= ceiling + 1e-4, "peak {peak} over the ceiling {ceiling}");
        // Steady white noise: the network plus the gate take it down by at least 20 dB.
        let mut c = Chain::new();
        let p = VoicePrefs { agc: false, compressor: false, eq_low_db: 0.0, eq_presence_db: 0.0, eq_high_db: 0.0, ..VoicePrefs::default() };
        let mut seed = 12345u32;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed as f32 / u32::MAX as f32) * 2.0 - 1.0
        };
        let (mut e_in, mut e_out) = (0.0f32, 0.0f32);
        for k in 0..300 {
            let mut f: [f32; FRAME] = std::array::from_fn(|_| rnd() * 0.05);
            let before = f.iter().map(|s| s * s).sum::<f32>();
            c.process(&mut f, &p, true);
            if k > 50 {
                e_in += before;
                e_out += f.iter().map(|s| s * s).sum::<f32>();
            }
        }
        let reduction = 10.0 * (e_in / e_out.max(1e-12)).log10();
        assert!(reduction > 20.0, "noise only {reduction:.1} dB quieter");
    }

    #[test]
    fn our_isolation_learns_the_room_and_keeps_the_voice() {
        // Coloured "fan" noise plus, later, a 220 Hz voice-like tone with harmonics.
        let mut seed = 777u32;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed as f32 / u32::MAX as f32) * 2.0 - 1.0
        };
        let mut lp = Biquad::default();
        lp.set_lowpass(1500.0, 0.7);
        let mut noise = || lp.run(rnd() * 0.2);
        let mut iso = Isolator::default();
        // Learn 50 frames of room noise (the setup's quiet seconds).
        for _ in 0..50 {
            let mut f: [f32; FRAME] = std::array::from_fn(|_| noise());
            iso.run(&mut f, &[], 0.8, 0.0, true);
        }
        let mut f: [f32; FRAME] = std::array::from_fn(|_| noise());
        iso.run(&mut f, &[], 0.8, 0.0, false);
        let print = iso.learned.take().expect("learned a noise print");
        assert_eq!(print.len(), ISO_BINS);
        let mut iso = Isolator::default();
        let (mut n_in, mut n_out) = (0.0f32, 0.0f32);
        for k in 0..100 {
            let mut f: [f32; FRAME] = std::array::from_fn(|_| noise());
            let before: f32 = f.iter().map(|s| s * s).sum();
            iso.run(&mut f, &print, 0.8, 0.0, false);
            if k > 10 {
                n_in += before;
                n_out += f.iter().map(|s| s * s).sum::<f32>();
            }
        }
        let cut = 10.0 * (n_in / n_out.max(1e-12)).log10();
        assert!(cut > 10.0, "room noise only {cut:.1} dB quieter");
        // The voice: tone alone through the trained isolator keeps most of its energy.
        let (mut v_in, mut v_out) = (0.0f32, 0.0f32);
        for k in 0..100 {
            let mut f: [f32; FRAME] = std::array::from_fn(|i| {
                let t = (k * FRAME + i) as f32 / RATE;
                (1..6).map(|h| (std::f32::consts::TAU * 220.0 * h as f32 * t).sin() * 0.3 / h as f32).sum::<f32>()
            });
            let before: f32 = f.iter().map(|s| s * s).sum();
            iso.run(&mut f, &print, 0.8, 0.95, false);
            if k > 10 {
                v_in += before;
                v_out += f.iter().map(|s| s * s).sum::<f32>();
            }
        }
        let kept = 10.0 * (v_out / v_in).log10();
        assert!(kept > -3.0, "voice lost {kept:.1} dB");
    }

    #[test]
    fn push_to_talk_silences_and_suggestions_are_sane() {
        let mut c = Chain::new();
        let p = VoicePrefs { denoise: false, ..VoicePrefs::default() };
        let mut last = 1.0f32;
        for _ in 0..30 {
            let mut f: [f32; FRAME] = std::array::from_fn(|i| (i as f32 * 0.05).sin() * 0.3);
            c.process(&mut f, &p, false);
            last = f.iter().fold(0.0f32, |a, s| a.max(s.abs()));
        }
        assert!(last < 1e-3, "muted: {last}");
        let (gate, gain) = suggest(&[0.05, 0.1, 0.2], &[-30.0, -28.0, -26.0, -40.0]);
        assert!((0.35..=0.85).contains(&gate) && gain > 5.0, "{gate} {gain}");
    }

    #[test]
    fn game_eq_boosts_footstep_range() {
        let mut g = GameEqChain::default();
        let x: Vec<f32> = tone(3500.0, 48000, 0.2).iter().flat_map(|&s| [s, s]).collect();
        let mut y = x.clone();
        g.process(&mut y, GameEq::Footsteps);
        assert!(rms(&y[9600..]) > rms(&x[9600..]) * 1.6, "3.5 kHz boosted");
    }

    #[test]
    fn every_voice_runs_clean_and_my_voices_round_trip() {
        let names: std::collections::HashSet<&str> = VoiceFx::ALL.iter().map(|f| f.name()).collect();
        assert_eq!(names.len(), VoiceFx::ALL.len(), "names are unique");
        let speech = tone(220.0, 48000, 0.5);
        for fx in VoiceFx::ALL {
            let mut p = VoicePrefs { fx, denoise: false, isolate: false, gate: false, fx_grit: 0.6, fx_radio: true, ..Default::default() };
            p.pitch = 3.0;
            let mut c = Chain::new();
            let mut out_peak = 0.0f32;
            for chunk in speech.chunks(FRAME) {
                let mut f = [0.0f32; FRAME];
                f[..chunk.len()].copy_from_slice(chunk);
                let st = c.process(&mut f, &p, true);
                assert!(f.iter().all(|s| s.is_finite() && s.abs() <= 1.0), "{} stays in range", fx.name());
                out_peak = out_peak.max(st.out_peak);
            }
            assert!(out_peak > 0.01, "{} isn't silent", fx.name());
        }
        // Save the Custom values as a voice, then load them back.
        let p = VoicePrefs { fx: VoiceFx::Custom, pitch: -5.0, robot_hz: 40.0, echo_ms: 200.0, echo_feedback: 0.4, fx_radio: true, fx_grit: 0.3, ..Default::default() };
        let v = MyVoice::from_prefs("  My bot voice  ", &p);
        assert_eq!(v.name, "My bot voice");
        let mut q = VoicePrefs::default();
        v.apply(&mut q);
        assert_eq!((q.fx, q.pitch, q.robot_hz, q.fx_radio), (VoiceFx::Custom, -5.0, 40.0, true));
        // Bad saved values are kept in range.
        let mut r = VoicePrefs::default();
        MyVoice { pitch: 99.0, echo_feedback: 5.0, grit: -1.0, ..Default::default() }.apply(&mut r);
        assert_eq!((r.pitch, r.echo_feedback, r.fx_grit), (12.0, 0.8, 0.0));
    }
}
