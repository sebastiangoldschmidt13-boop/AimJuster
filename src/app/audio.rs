// SPDX-License-Identifier: MIT
//! The audio engine (Windows): your microphone → the voice chain (core::voice) → a chosen output
//! (a virtual cable such as VB-CABLE, which games and Discord then use as the microphone), plus
//! a monitor output (hear yourself, and the before / after recordings), push-to-talk read from
//! the keyboard's state (works while a game has focus; nothing is sent to the game), the game
//! audio EQ path, and the self-checks: a loop test that plays tones into the cable and listens
//! for them on its other end, and the room / voice measurement for the automatic setup.
//!
//! Every device call returns an error instead of stopping the app (release builds abort on a
//! panic), and the streams keep at most ~60 ms queued so the voice never lags.

use aimjuster::core::voice::{self, Chain, FrameStats, GameEqChain, Ptt, VoicePrefs, FRAME};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

const MAX_QUEUE: usize = 48_000 * 60 / 1000; // 60 ms at 48 kHz
const REC_SECONDS: usize = 5;

/// Device names Windows reports, inputs and outputs. Asking Windows takes milliseconds and the
/// audio pages want the lists every frame, so they are kept for 3 seconds (a device you plug in
/// shows up within that).
pub fn devices() -> (Vec<String>, Vec<String>) {
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    type Lists = (Vec<String>, Vec<String>);
    static CACHE: OnceLock<Mutex<Option<(Instant, Lists)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(c) = cache.lock() {
        if let Some((at, lists)) = c.as_ref() {
            if at.elapsed() < Duration::from_secs(3) {
                return lists.clone();
            }
        }
    }
    let host = cpal::default_host();
    let ins: Vec<String> = host.input_devices().map(|d| d.filter_map(|x| x.name().ok()).collect()).unwrap_or_default();
    let outs: Vec<String> = host.output_devices().map(|d| d.filter_map(|x| x.name().ok()).collect()).unwrap_or_default();
    if let Ok(mut c) = cache.lock() {
        *c = Some((Instant::now(), (ins.clone(), outs.clone())));
    }
    (ins, outs)
}

/// The virtual cable's two ends, if one is installed: (its output = the mic games use, its
/// input = where AimJuster sends your voice).
pub fn find_cable(ins: &[String], outs: &[String]) -> Option<(String, String)> {
    cables(ins, outs).into_iter().next()
}

/// Every virtual cable pair found (VB-CABLE, or another driver that names its ends "CABLE
/// Input" / "CABLE Output").
pub fn cables(ins: &[String], outs: &[String]) -> Vec<(String, String)> {
    let mut found = vec![];
    let is_cable = |n: &str| n.to_lowercase().contains("cable");
    if let (Some(mic), Some(sink)) = (ins.iter().find(|n| is_cable(n) && n.to_lowercase().contains("output")), outs.iter().find(|n| is_cable(n) && n.to_lowercase().contains("input"))) {
        found.push((mic.clone(), sink.clone()));
    }
    // (Steam's "Steam Streaming Microphone" pair looks like one but only carries sound during a
    // Remote Play session: the loop test showed nothing comes through, so it isn't offered.)
    found
}

fn pick(name: &str, input: bool) -> Result<cpal::Device, String> {
    let host = cpal::default_host();
    if name.is_empty() {
        return if input { host.default_input_device() } else { host.default_output_device() }.ok_or_else(|| "No default device".to_string());
    }
    let mut list = if input { host.input_devices() } else { host.output_devices() }.map_err(|e| e.to_string())?;
    list.find(|d| d.name().map(|n| n == name).unwrap_or(false)).ok_or_else(|| format!("Device not found: {name}"))
}

/// Linear resampler between a device rate and 48 kHz (good enough for voice; no extra latency).
struct Resample {
    step: f64,
    pos: f64,
    prev: f32,
}

impl Resample {
    fn new(from: u32, to: u32) -> Resample {
        Resample { step: from as f64 / to as f64, pos: 0.0, prev: 0.0 }
    }
    fn push(&mut self, x: &[f32], out: &mut Vec<f32>) {
        if (self.step - 1.0).abs() < 1e-9 {
            out.extend_from_slice(x);
            return;
        }
        for &s in x {
            while self.pos < 1.0 {
                out.push(self.prev + (s - self.prev) * self.pos as f32);
                self.pos += self.step;
            }
            self.pos -= 1.0;
            self.prev = s;
        }
    }
}

#[derive(Default)]
pub struct Recording {
    pub raw: Vec<f32>,
    pub clean: Vec<f32>,
    pub active: bool,
}

/// What the streams share with the window.
#[derive(Default)]
pub struct Shared {
    pub prefs: Mutex<VoicePrefs>,
    pub stats: Mutex<FrameStats>,
    /// Cleaned voice waiting for the virtual-mic output, and for the monitor.
    out_q: Mutex<VecDeque<f32>>,
    mon_q: Mutex<VecDeque<f32>>,
    /// The before / after recordings, and something queued to play on the monitor.
    pub rec: Mutex<Recording>,
    play_q: Mutex<VecDeque<f32>>,
    /// For the automatic setup: per frame (voice probability, rms dB) while measuring.
    pub measure: Mutex<Option<Vec<(f32, f32)>>>,
    pub talking_key: Mutex<bool>,
    /// A room noise print the isolator just learned (the window saves it in the settings).
    pub learned_print: Mutex<Option<Vec<f32>>>,
}

pub struct VoiceEngine {
    pub shared: Arc<Shared>,
    _streams: Vec<cpal::Stream>,
    pub input_name: String,
    pub output_name: String,
}

fn key_down(vk: u32) -> bool {
    // SAFETY: GetAsyncKeyState only reads the keyboard state.
    unsafe { (windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

fn push_capped(q: &Mutex<VecDeque<f32>>, data: &[f32]) {
    if let Ok(mut q) = q.lock() {
        q.extend(data.iter().copied());
        let over = q.len().saturating_sub(MAX_QUEUE);
        q.drain(..over);
    }
}

/// An output stream on `dev` that pulls mono 48 kHz samples from `src` (and `extra`, mixed in).
fn output_stream(dev: &cpal::Device, shared: Arc<Shared>, monitor: bool) -> Result<cpal::Stream, String> {
    let sup = dev.default_output_config().map_err(|e| e.to_string())?;
    let ch = sup.channels() as usize;
    let rate = sup.sample_rate().0;
    let fmt = sup.sample_format();
    let cfg: cpal::StreamConfig = sup.into();
    let step = 48_000.0 / rate as f64;
    let mut pos = 0.0f64;
    let (mut a, mut b) = (0.0f32, 0.0f32);
    let mut next = move |sh: &Shared| -> f32 {
        // 48 kHz queue → device rate (linear).
        pos += step;
        while pos >= 1.0 {
            pos -= 1.0;
            a = b;
            let q = if monitor { &sh.mon_q } else { &sh.out_q };
            b = q.lock().ok().and_then(|mut q| q.pop_front()).unwrap_or(0.0);
            if monitor {
                b += sh.play_q.lock().ok().and_then(|mut q| q.pop_front()).unwrap_or(0.0);
            }
        }
        a + (b - a) * pos as f32
    };
    let err = |e| eprintln!("audio output: {e}");
    let s = match fmt {
        cpal::SampleFormat::F32 => dev.build_output_stream(&cfg, move |data: &mut [f32], _| {
            for f in data.chunks_mut(ch) {
                let v = next(&shared).clamp(-1.0, 1.0);
                f.iter_mut().for_each(|x| *x = v);
            }
        }, err, None),
        cpal::SampleFormat::I16 => dev.build_output_stream(&cfg, move |data: &mut [i16], _| {
            for f in data.chunks_mut(ch) {
                let v = (next(&shared).clamp(-1.0, 1.0) * 32767.0) as i16;
                f.iter_mut().for_each(|x| *x = v);
            }
        }, err, None),
        other => return Err(format!("Unsupported output format {other:?}")),
    }
    .map_err(|e| e.to_string())?;
    s.play().map_err(|e| e.to_string())?;
    Ok(s)
}

impl VoiceEngine {
    /// Start: microphone → chain → output (and the monitor device, always running so the
    /// before / after playback and "hear yourself" work).
    pub fn start(prefs: VoicePrefs) -> Result<VoiceEngine, String> {
        if prefs.output.is_empty() {
            // The default output is usually your speakers: your voice would loop into the mic.
            return Err("Pick where your clean voice goes (the virtual cable's input) first.".into());
        }
        let shared = Arc::new(Shared { prefs: Mutex::new(prefs.clone()), ..Default::default() });
        let in_dev = pick(&prefs.input, true)?;
        let out_dev = pick(&prefs.output, false)?;
        let mon_dev = pick(&prefs.monitor_device, false)?;
        let input_name = in_dev.name().unwrap_or_default();
        let output_name = out_dev.name().unwrap_or_default();
        if !prefs.output.is_empty() && prefs.output == prefs.monitor_device {
            return Err("The voice output and the monitor are the same device; pick headphones for the monitor.".into());
        }
        let sup = in_dev.default_input_config().map_err(|e| e.to_string())?;
        let ch = sup.channels() as usize;
        let rate = sup.sample_rate().0;
        let fmt = sup.sample_format();
        let cfg: cpal::StreamConfig = sup.into();
        let sh = shared.clone();
        let mut chain = Chain::new();
        let mut rs = Resample::new(rate, 48_000);
        let mut buf: Vec<f32> = Vec::with_capacity(FRAME * 4);
        let mut mono: Vec<f32> = Vec::with_capacity(4096);
        let mut handle = move |samples: &mut dyn Iterator<Item = f32>| {
            // Downmix to mono, resample to 48 kHz, then work in 10 ms frames.
            mono.clear();
            let all: Vec<f32> = samples.collect();
            for f in all.chunks(ch) {
                mono.push(f.iter().sum::<f32>() / ch as f32);
            }
            rs.push(&mono, &mut buf);
            let p = match sh.prefs.lock() {
                Ok(p) => p.clone(),
                Err(_) => return,
            };
            while buf.len() >= FRAME {
                let mut frame = [0.0f32; FRAME];
                frame.copy_from_slice(&buf[..FRAME]);
                buf.drain(..FRAME);
                let raw = frame;
                let held = key_down(p.ptt_key);
                if let Ok(mut t) = sh.talking_key.lock() {
                    *t = held;
                }
                let open = match p.ptt {
                    Ptt::Off => true,
                    Ptt::PushToTalk => held,
                    Ptt::PushToMute => !held,
                };
                let st = chain.process(&mut frame, &p, open);
                if let Some(np) = chain.take_learned() {
                    if let Ok(mut l) = sh.learned_print.lock() {
                        *l = Some(np);
                    }
                }
                if let Ok(mut s) = sh.stats.lock() {
                    *s = st;
                }
                if let Ok(mut m) = sh.measure.lock() {
                    if let Some(v) = m.as_mut() {
                        let rms = (raw.iter().map(|s| s * s).sum::<f32>() / FRAME as f32).sqrt();
                        v.push((st.voice, voice::db(rms)));
                    }
                }
                if let Ok(mut r) = sh.rec.lock() {
                    if r.active {
                        r.raw.extend_from_slice(&raw);
                        r.clean.extend_from_slice(&frame);
                        if r.raw.len() >= 48_000 * REC_SECONDS {
                            r.active = false;
                        }
                    }
                }
                push_capped(&sh.out_q, &frame);
                if p.monitor {
                    let g = voice::from_db(p.monitor_db.clamp(-40.0, 6.0));
                    let m: Vec<f32> = frame.iter().map(|s| s * g).collect();
                    push_capped(&sh.mon_q, &m);
                }
            }
        };
        let err = |e| eprintln!("audio input: {e}");
        let input = match fmt {
            cpal::SampleFormat::F32 => in_dev.build_input_stream(&cfg, move |d: &[f32], _| handle(&mut d.iter().copied()), err, None),
            cpal::SampleFormat::I16 => in_dev.build_input_stream(&cfg, move |d: &[i16], _| handle(&mut d.iter().map(|&s| s as f32 / 32768.0)), err, None),
            other => return Err(format!("Unsupported microphone format {other:?}")),
        }
        .map_err(|e| e.to_string())?;
        input.play().map_err(|e| e.to_string())?;
        let out = output_stream(&out_dev, shared.clone(), false)?;
        let mon = output_stream(&mon_dev, shared.clone(), true)?;
        Ok(VoiceEngine { shared, _streams: vec![input, out, mon], input_name, output_name })
    }

    pub fn set_prefs(&self, p: &VoicePrefs) {
        if let Ok(mut x) = self.shared.prefs.lock() {
            *x = p.clone();
        }
    }

    pub fn stats(&self) -> FrameStats {
        self.shared.stats.lock().map(|s| *s).unwrap_or_default()
    }

    pub fn start_recording(&self) {
        if let Ok(mut r) = self.shared.rec.lock() {
            *r = Recording { active: true, ..Default::default() };
        }
    }

    /// Play the raw (false) or cleaned (true) recording on the monitor device.
    pub fn play_recording(&self, clean: bool) {
        let data = self.shared.rec.lock().map(|r| if clean { r.clean.clone() } else { r.raw.clone() }).unwrap_or_default();
        if let Ok(mut q) = self.shared.play_q.lock() {
            q.clear();
            q.extend(data);
        }
    }

    pub fn begin_measure(&self) {
        if let Ok(mut m) = self.shared.measure.lock() {
            *m = Some(Vec::new());
        }
    }

    pub fn end_measure(&self) -> Vec<(f32, f32)> {
        self.shared.measure.lock().ok().and_then(|mut m| m.take()).unwrap_or_default()
    }
}

/// Stereo linear resampler (keeps its place between callbacks).
struct StereoResample {
    step: f64,
    pos: f64,
    prev: (f32, f32),
}

impl StereoResample {
    fn new(from: u32, to: u32) -> StereoResample {
        StereoResample { step: from as f64 / to as f64, pos: 0.0, prev: (0.0, 0.0) }
    }
    /// Frames (l, r) in → interleaved l, r out at the new rate.
    fn push(&mut self, x: &[(f32, f32)], out: &mut Vec<f32>) {
        if (self.step - 1.0).abs() < 1e-9 {
            for (l, r) in x {
                out.push(*l);
                out.push(*r);
            }
            return;
        }
        for &(l, r) in x {
            while self.pos < 1.0 {
                let k = self.pos as f32;
                out.push(self.prev.0 + (l - self.prev.0) * k);
                out.push(self.prev.1 + (r - self.prev.1) * k);
                self.pos += self.step;
            }
            self.pos -= 1.0;
            self.prev = (l, r);
        }
    }
}

/// The game audio path: a capture device (where the game's sound is routed) → EQ → your
/// headphones, stereo. Any sample format and rate on either side (Bluetooth headsets are usually
/// 16-bit and often not 48 kHz): sound is converted to 48 kHz for the EQ and back to the
/// headphones' own rate.
pub struct GameEqEngine {
    _streams: Vec<cpal::Stream>,
}

impl GameEqEngine {
    pub fn start(input: &str, output: &str, prefs: Arc<Mutex<VoicePrefs>>) -> Result<GameEqEngine, String> {
        if input.is_empty() || output.is_empty() || input == output {
            return Err("Pick where the game's sound comes in and your headphones.".into());
        }
        let in_dev = pick(input, true)?;
        let out_dev = pick(output, false)?;
        let isup = in_dev.default_input_config().map_err(|e| e.to_string())?;
        let osup = out_dev.default_output_config().map_err(|e| e.to_string())?;
        let (ich, och) = (isup.channels() as usize, osup.channels() as usize);
        let (irate, orate) = (isup.sample_rate().0, osup.sample_rate().0);
        let (ifmt, ofmt) = (isup.sample_format(), osup.sample_format());
        let q: Arc<Mutex<VecDeque<f32>>> = Arc::new(Mutex::new(VecDeque::new()));
        // In: any format → stereo frames → 48 kHz → EQ → queue (interleaved l, r).
        let q_in = q.clone();
        let mut eq = GameEqChain::default();
        let mut up = StereoResample::new(irate, 48_000);
        let mut st: Vec<f32> = Vec::with_capacity(8192);
        let mut frames: Vec<(f32, f32)> = Vec::with_capacity(4096);
        let mut take = move |samples: &mut dyn Iterator<Item = f32>| {
            frames.clear();
            let all: Vec<f32> = samples.collect();
            for f in all.chunks(ich.max(1)) {
                frames.push((f[0], *f.get(1).unwrap_or(&f[0])));
            }
            st.clear();
            up.push(&frames, &mut st);
            let preset = prefs.lock().map(|p| if p.game_eq_on { p.game_eq } else { voice::GameEq::Flat }).unwrap_or_default();
            eq.process(&mut st, preset);
            if let Ok(mut q) = q_in.lock() {
                q.extend(st.iter().copied());
                let over = q.len().saturating_sub(MAX_QUEUE * 2);
                q.drain(..over);
            }
        };
        let ierr = |e| eprintln!("game eq in: {e}");
        let icfg: cpal::StreamConfig = isup.into();
        let input_s = match ifmt {
            cpal::SampleFormat::F32 => in_dev.build_input_stream(&icfg, move |d: &[f32], _| take(&mut d.iter().copied()), ierr, None),
            cpal::SampleFormat::I16 => in_dev.build_input_stream(&icfg, move |d: &[i16], _| take(&mut d.iter().map(|&x| x as f32 / 32768.0)), ierr, None),
            cpal::SampleFormat::U16 => in_dev.build_input_stream(&icfg, move |d: &[u16], _| take(&mut d.iter().map(|&x| (x as f32 - 32768.0) / 32768.0)), ierr, None),
            cpal::SampleFormat::I32 => in_dev.build_input_stream(&icfg, move |d: &[i32], _| take(&mut d.iter().map(|&x| x as f32 / 2_147_483_648.0)), ierr, None),
            other => return Err(format!("The game sound device uses {other:?} samples, which AimJuster can't read yet.")),
        }
        .map_err(|e| e.to_string())?;
        // Out: queue (48 kHz) → the headphones' rate → their format and channels.
        let step = 48_000.0 / orate as f64;
        let mut pos = 0.0f64;
        let (mut a, mut b) = ((0.0f32, 0.0f32), (0.0f32, 0.0f32));
        let mut next = move || -> (f32, f32) {
            pos += step;
            while pos >= 1.0 {
                pos -= 1.0;
                a = b;
                b = q.lock().ok().map(|mut q| (q.pop_front().unwrap_or(0.0), q.pop_front().unwrap_or(0.0))).unwrap_or((0.0, 0.0));
            }
            let k = pos as f32;
            (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)
        };
        let oerr = |e| eprintln!("game eq out: {e}");
        let ocfg: cpal::StreamConfig = osup.into();
        let output_s = match ofmt {
            cpal::SampleFormat::F32 => out_dev.build_output_stream(&ocfg, move |d: &mut [f32], _| {
                for f in d.chunks_mut(och.max(1)) {
                    let (l, r) = next();
                    for (i, x) in f.iter_mut().enumerate() {
                        *x = if i % 2 == 0 { l } else { r };
                    }
                }
            }, oerr, None),
            cpal::SampleFormat::I16 => out_dev.build_output_stream(&ocfg, move |d: &mut [i16], _| {
                for f in d.chunks_mut(och.max(1)) {
                    let (l, r) = next();
                    for (i, x) in f.iter_mut().enumerate() {
                        *x = ((if i % 2 == 0 { l } else { r }).clamp(-1.0, 1.0) * 32767.0) as i16;
                    }
                }
            }, oerr, None),
            cpal::SampleFormat::U16 => out_dev.build_output_stream(&ocfg, move |d: &mut [u16], _| {
                for f in d.chunks_mut(och.max(1)) {
                    let (l, r) = next();
                    for (i, x) in f.iter_mut().enumerate() {
                        *x = ((if i % 2 == 0 { l } else { r }).clamp(-1.0, 1.0) * 32767.0 + 32768.0) as u16;
                    }
                }
            }, oerr, None),
            other => return Err(format!("Your headphones use {other:?} samples, which AimJuster can't write yet.")),
        }
        .map_err(|e| e.to_string())?;
        input_s.play().map_err(|e| e.to_string())?;
        output_s.play().map_err(|e| e.to_string())?;
        Ok(GameEqEngine { _streams: vec![input_s, output_s] })
    }
}

#[cfg(test)]
mod stereo_tests {
    use super::StereoResample;

    #[test]
    fn stereo_resampling_keeps_channels_apart_and_the_rate() {
        // 44.1 kHz in → 48 kHz out: about 48000 frames from 44100, left and right kept apart.
        let x: Vec<(f32, f32)> = (0..44_100).map(|_| (0.5, -0.25)).collect();
        let mut r = StereoResample::new(44_100, 48_000);
        let mut out = vec![];
        r.push(&x, &mut out);
        let frames = out.len() / 2;
        assert!((frames as i64 - 48_000).abs() <= 2, "{frames}");
        assert!(out.chunks(2).skip(2).all(|f| (f[0] - 0.5).abs() < 1e-6 && (f[1] + 0.25).abs() < 1e-6));
        let mut same = StereoResample::new(48_000, 48_000);
        let mut o2 = vec![];
        same.push(&[(1.0, 2.0)], &mut o2);
        assert_eq!(o2, vec![1.0, 2.0]);
    }
}

/// Energy of one frequency in a block (Goertzel), 0-1 scale.
pub fn goertzel(x: &[f32], f: f32, rate: f32) -> f32 {
    let w = std::f32::consts::TAU * f / rate;
    let c = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for &v in x {
        let s0 = v + c * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    ((s1 * s1 + s2 * s2 - c * s1 * s2).max(0.0)).sqrt() / x.len().max(1) as f32 * 2.0
}

/// The loop test: play a 1 kHz tone into `sink` (the cable's input) and listen on `source`
/// (the cable's output, the mic games use). Ok(level in dB) when the tone comes through.
pub fn verify_route(sink: &str, source: &str) -> Result<f32, String> {
    let out_dev = pick(sink, false)?;
    let in_dev = pick(source, true)?;
    let osup = out_dev.default_output_config().map_err(|e| e.to_string())?;
    let isup = in_dev.default_input_config().map_err(|e| e.to_string())?;
    let (orate, och, ofmt) = (osup.sample_rate().0 as f32, osup.channels() as usize, osup.sample_format());
    let (irate, ich, ifmt) = (isup.sample_rate().0 as f32, isup.channels() as usize, isup.sample_format());
    let heard: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));
    let h2 = heard.clone();
    let mut t = 0.0f32;
    let mut tone = move || {
        t += 1.0 / orate;
        (std::f32::consts::TAU * 1000.0 * t).sin() * 0.25
    };
    let out = match ofmt {
        cpal::SampleFormat::F32 => out_dev.build_output_stream(&osup.into(), move |d: &mut [f32], _| {
            for f in d.chunks_mut(och) {
                let v = tone();
                f.iter_mut().for_each(|x| *x = v);
            }
        }, |e| eprintln!("verify out: {e}"), None),
        cpal::SampleFormat::I16 => out_dev.build_output_stream(&osup.into(), move |d: &mut [i16], _| {
            for f in d.chunks_mut(och) {
                let v = (tone() * 32767.0) as i16;
                f.iter_mut().for_each(|x| *x = v);
            }
        }, |e| eprintln!("verify out: {e}"), None),
        other => return Err(format!("Unsupported format {other:?}")),
    }
    .map_err(|e| e.to_string())?;
    let inp = match ifmt {
        cpal::SampleFormat::F32 => in_dev.build_input_stream(&isup.into(), move |d: &[f32], _| {
            if let Ok(mut h) = h2.lock() {
                h.extend(d.chunks(ich).map(|f| f[0]));
            }
        }, |e| eprintln!("verify in: {e}"), None),
        cpal::SampleFormat::I16 => in_dev.build_input_stream(&isup.into(), move |d: &[i16], _| {
            if let Ok(mut h) = h2.lock() {
                h.extend(d.chunks(ich).map(|f| f[0] as f32 / 32768.0));
            }
        }, |e| eprintln!("verify in: {e}"), None),
        other => return Err(format!("Unsupported format {other:?}")),
    }
    .map_err(|e| e.to_string())?;
    out.play().map_err(|e| e.to_string())?;
    inp.play().map_err(|e| e.to_string())?;
    std::thread::sleep(std::time::Duration::from_millis(1200));
    drop(out);
    drop(inp);
    let h = heard.lock().map(|h| h.clone()).unwrap_or_default();
    if h.len() < (irate * 0.4) as usize {
        return Err("Nothing came back from the cable (is it enabled in Windows sound settings?).".into());
    }
    let tail = &h[h.len() / 3..];
    let at = goertzel(tail, 1000.0, irate);
    let off = goertzel(tail, 1370.0, irate).max(1e-6);
    let level = voice::db(at);
    if at > 0.02 && at / off > 8.0 {
        Ok(level)
    } else {
        Err(format!("The test tone didn't come through (level {level:.0} dB). Check that \"{sink}\" and \"{source}\" are the two ends of the same cable."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampler_keeps_the_frequency_and_finds_cables() {
        let mut r = Resample::new(44_100, 48_000);
        let x: Vec<f32> = (0..44_100).map(|i| (std::f32::consts::TAU * 1000.0 * i as f32 / 44_100.0).sin()).collect();
        let mut y = Vec::new();
        r.push(&x, &mut y);
        assert!((y.len() as i64 - 48_000).abs() < 10, "{}", y.len());
        assert!(goertzel(&y[4800..], 1000.0, 48_000.0) > 0.8, "1 kHz survives");
        let ins = vec!["Microphone (USB)".to_string(), "CABLE Output (VB-Audio Virtual Cable)".to_string()];
        let outs = vec!["Speakers".to_string(), "CABLE Input (VB-Audio Virtual Cable)".to_string()];
        assert_eq!(find_cable(&ins, &outs).unwrap().1, "CABLE Input (VB-Audio Virtual Cable)");
        assert!(find_cable(&ins[..1], &outs[..1]).is_none());
    }
}
