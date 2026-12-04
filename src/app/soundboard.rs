// SPDX-License-Identifier: MIT
//! The soundboard (Windows): add sounds from MP3, WAV, OGG, FLAC or a video's sound track (MP4,
//! MOV, M4A), trim them, set a volume and a key each, keep as many boards as you like, and play
//! them into your virtual microphone (so others hear them in Discord and games) and on your
//! headphones. Keys work while a game is in front: they are Windows hot keys (RegisterHotKey),
//! not a keyboard hook, so nothing reads or changes the game — but a bound key goes to the
//! soundboard instead of the game, so pick keys you don't play with (Ctrl+Numpad, F13-F24).
//!
//! Sounds are decoded once (Symphonia) and kept as 48 kHz mono WAV in <data>/sounds; the engine
//! is two output streams of its own (Windows mixes them with your clean microphone), so the voice
//! path is never touched.

use super::theme::*;
use super::App;
use aimjuster::core::soundboard::{Board, Hotkey, Sound, SoundboardPrefs, MAX_SECONDS, MAX_SOUNDS};
use egui::{vec2, Color32, Rect, RichText, Sense, Stroke};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};

pub const RATE: u32 = 48_000;
const SOUND_FILES: [(&str, &str); 3] = [
    ("Sounds and videos (MP3, WAV, OGG, FLAC, MP4, MOV, M4A)", "*.mp3;*.wav;*.ogg;*.oga;*.flac;*.mp4;*.m4a;*.mov;*.aac"),
    ("Sounds (MP3, WAV, OGG, FLAC)", "*.mp3;*.wav;*.ogg;*.oga;*.flac"),
    ("All files", "*.*"),
];

// ------------------------------------------------------------------ decoding and files

/// Any supported file → 48 kHz mono samples.
pub fn decode(path: &Path) -> Result<Vec<f32>, String> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
    use symphonia::core::errors::Error;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|_| "AimJuster can't read that file. MP3, WAV, OGG, FLAC and videos with AAC sound (MP4, MOV, M4A) work; save other files as MP3 first.".to_string())?;
    let mut format = probed.format;
    let track = format.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL).ok_or("That file has no sound track.")?;
    let (track_id, rate) = (track.id, track.codec_params.sample_rate.unwrap_or(RATE));
    let mut decoder = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()).map_err(|_| "That file's sound can't be decoded (unsupported codec).".to_string())?;
    let mut mono: Vec<f32> = Vec::new();
    let limit = (MAX_SECONDS as usize + 1) * rate as usize;
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(Error::ResetRequired) => break,
            Err(e) => return Err(e.to_string()),
        };
        if packet.track_id() != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(buf) => {
                let spec = *buf.spec();
                let ch = spec.channels.count().max(1);
                let mut sb = SampleBuffer::<f32>::new(buf.capacity() as u64, spec);
                sb.copy_interleaved_ref(buf);
                for f in sb.samples().chunks(ch) {
                    mono.push(f.iter().sum::<f32>() / ch as f32);
                }
            }
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(e.to_string()),
        }
        if mono.len() > limit {
            return Err(format!("Sounds can be up to {} minutes long; trim the file first.", MAX_SECONDS as u32 / 60));
        }
    }
    if mono.is_empty() {
        return Err("That file has no sound.".into());
    }
    Ok(resample(&mono, rate, RATE))
}

/// Linear resampling (plenty for a soundboard).
pub fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || x.is_empty() {
        return x.to_vec();
    }
    let step = from as f64 / to as f64;
    let n = ((x.len() as f64) / step).floor() as usize;
    (0..n)
        .map(|i| {
            let p = i as f64 * step;
            let j = p as usize;
            let f = (p - j as f64) as f32;
            let a = x[j.min(x.len() - 1)];
            let b = x[(j + 1).min(x.len() - 1)];
            a + (b - a) * f
        })
        .collect()
}

/// 48 kHz mono 16-bit WAV.
pub fn wav_bytes(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut v = Vec::with_capacity(44 + data_len as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&RATE.to_le_bytes());
    v.extend_from_slice(&(RATE * 2).to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        v.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    v
}

pub fn sounds_dir(dir: &Path) -> PathBuf {
    dir.join("sounds")
}

/// A sound's waveform for drawing: `n` peak values (0-1).
pub fn peaks(x: &[f32], n: usize) -> Vec<f32> {
    if x.is_empty() || n == 0 {
        return vec![0.0; n];
    }
    let per = (x.len() as f64 / n as f64).max(1.0);
    (0..n)
        .map(|i| {
            let a = (i as f64 * per) as usize;
            let b = (((i + 1) as f64 * per) as usize).min(x.len()).max(a + 1).min(x.len());
            x[a.min(x.len() - 1)..b].iter().fold(0.0f32, |m, s| m.max(s.abs()))
        })
        .collect()
}

/// Bring a file in as a new sound: decode it, keep it as WAV, measure it.
pub fn import(dir: &Path, path: &Path) -> Result<(Sound, Arc<Vec<f32>>), String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > 1024 * 1024 * 1024 {
        return Err("That file is over 1 GB.".into());
    }
    let samples = decode(path)?;
    let length = samples.len() as f32 / RATE as f32;
    let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
    let folder = sounds_dir(dir);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    std::fs::write(folder.join(format!("{id}.wav")), wav_bytes(&samples)).map_err(|e| e.to_string())?;
    let name: String = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Sound".into()).chars().take(40).collect();
    Ok((Sound { id, name, length, start: 0.0, end: 0.0, volume: 1.0, key: Hotkey::default() }, Arc::new(samples)))
}

/// A kept sound back into memory.
pub fn load(dir: &Path, s: &Sound) -> Option<Arc<Vec<f32>>> {
    decode(&sounds_dir(dir).join(s.file_name())).ok().map(Arc::new)
}

/// Save the part of a sound that plays as a WAV file in Music\AimJuster (a free name).
pub fn save_part(s: &Sound, data: &[f32]) -> Result<PathBuf, String> {
    let (a, b) = s.sample_span(RATE, data.len());
    let folder = dirs::audio_dir().or_else(dirs::home_dir).ok_or("No Music folder found.")?.join("AimJuster");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let clean: String = s.name.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' }).collect();
    let base = if clean.trim().is_empty() { "sound".to_string() } else { clean.trim().to_string() };
    let mut path = folder.join(format!("{base}.wav"));
    let mut n = 2;
    while path.exists() {
        path = folder.join(format!("{base} ({n}).wav"));
        n += 1;
    }
    std::fs::write(&path, wav_bytes(&data[a.min(data.len())..b.min(data.len())])).map_err(|e| e.to_string())?;
    Ok(path)
}

// ------------------------------------------------------------------ engine

struct Voice {
    id: u64,
    data: Arc<Vec<f32>>,
    start: usize,
    pos: f64,
    end: usize,
    gain: f32,
}

#[derive(Default)]
struct Bus {
    voices: Mutex<Vec<Voice>>,
    volume: Mutex<f32>,
}

#[derive(Clone)]
struct Clip {
    data: Arc<Vec<f32>>,
    start: usize,
    end: usize,
    volume: f32,
}

/// What the window and the hot-key thread share.
#[derive(Default)]
pub struct Inner {
    mic: Option<Bus>,
    phones: Option<Bus>,
    clips: Mutex<HashMap<u64, Clip>>,
    overlap: Mutex<bool>,
}

impl Inner {
    /// Play a sound on every running output (headphones only with `preview`).
    pub fn play(&self, id: u64, preview: bool) {
        let Some(c) = self.clips.lock().ok().and_then(|m| m.get(&id).cloned()) else { return };
        let overlap = self.overlap.lock().map(|o| *o).unwrap_or(true);
        let buses: Vec<&Bus> = [if preview { None } else { self.mic.as_ref() }, self.phones.as_ref()].into_iter().flatten().collect();
        for b in buses {
            if let Ok(mut v) = b.voices.lock() {
                if !overlap {
                    v.clear();
                } else {
                    v.retain(|x| x.id != id); // pressing again restarts it
                }
                if v.len() < 16 {
                    v.push(Voice { id, data: c.data.clone(), start: c.start, pos: c.start as f64, end: c.end, gain: c.volume });
                }
            }
        }
    }

    /// Stop one sound everywhere it plays.
    pub fn stop(&self, id: u64) {
        for b in [&self.mic, &self.phones].into_iter().flatten() {
            if let Ok(mut v) = b.voices.lock() {
                v.retain(|x| x.id != id);
            }
        }
    }

    pub fn stop_all(&self) {
        for b in [&self.mic, &self.phones].into_iter().flatten() {
            if let Ok(mut v) = b.voices.lock() {
                v.clear();
            }
        }
    }

    /// Sounds playing now, with how far along they are (0-1).
    pub fn playing(&self) -> Vec<(u64, f32)> {
        let b = self.phones.as_ref().or(self.mic.as_ref());
        b.and_then(|b| b.voices.lock().ok().map(|v| v.iter().map(|x| (x.id, ((x.pos as f32 - x.start as f32) / (x.end.saturating_sub(x.start)).max(1) as f32).clamp(0.0, 1.0))).collect())).unwrap_or_default()
    }

    fn set_clip(&self, s: &Sound, data: Arc<Vec<f32>>) {
        let (start, end) = s.sample_span(RATE, data.len());
        if let Ok(mut m) = self.clips.lock() {
            m.insert(s.id, Clip { data, start, end, volume: s.volume });
        }
    }

    fn update_clip(&self, s: &Sound) {
        if let Ok(mut m) = self.clips.lock() {
            if let Some(c) = m.get_mut(&s.id) {
                let (start, end) = s.sample_span(RATE, c.data.len());
                c.start = start;
                c.end = end;
                c.volume = s.volume;
            }
        }
    }
}

fn soft_clip(x: f32) -> f32 {
    if x.abs() <= 0.8 {
        x
    } else {
        x.signum() * (0.8 + 0.2 * ((x.abs() - 0.8) / 0.2).tanh())
    }
}

fn find_device(name: &str) -> Result<cpal::Device, String> {
    use cpal::traits::{DeviceTrait, HostTrait};
    let host = cpal::default_host();
    if name.is_empty() {
        return host.default_output_device().ok_or_else(|| "No sound output found.".to_string());
    }
    host.output_devices().map_err(|e| e.to_string())?.find(|d| d.name().map(|n| n == name).unwrap_or(false)).ok_or_else(|| format!("Device not found: {name}"))
}

/// An output stream that mixes the bus's voices (48 kHz) into the device's own rate.
fn bus_stream(dev: &cpal::Device, inner: Arc<Inner>, which_mic: bool) -> Result<cpal::Stream, String> {
    use cpal::traits::{DeviceTrait, StreamTrait};
    let sup = dev.default_output_config().map_err(|e| e.to_string())?;
    let ch = sup.channels() as usize;
    let step = RATE as f64 / sup.sample_rate().0 as f64;
    let fmt = sup.sample_format();
    let cfg: cpal::StreamConfig = sup.into();
    let next = move |inner: &Inner, out: &mut dyn FnMut(f32)| {
        let bus = if which_mic { inner.mic.as_ref() } else { inner.phones.as_ref() };
        let Some(bus) = bus else { return };
        let vol = bus.volume.lock().map(|v| *v).unwrap_or(1.0);
        let Ok(mut voices) = bus.voices.lock() else { return };
        let mut s = 0.0f32;
        for v in voices.iter_mut() {
            let j = v.pos as usize;
            if j + 1 < v.end {
                let f = (v.pos - j as f64) as f32;
                s += (v.data[j] + (v.data[j + 1] - v.data[j]) * f) * v.gain;
            }
            v.pos += step;
        }
        voices.retain(|v| (v.pos as usize) + 1 < v.end);
        out(soft_clip(s * vol));
    };
    let err = |e| eprintln!("soundboard output: {e}");
    let stream = match fmt {
        cpal::SampleFormat::F32 => dev.build_output_stream(&cfg, move |data: &mut [f32], _| {
            for f in data.chunks_mut(ch) {
                let mut v = 0.0;
                next(&inner, &mut |x| v = x);
                f.iter_mut().for_each(|o| *o = v);
            }
        }, err, None),
        cpal::SampleFormat::I16 => dev.build_output_stream(&cfg, move |data: &mut [i16], _| {
            for f in data.chunks_mut(ch) {
                let mut v = 0.0;
                next(&inner, &mut |x| v = x);
                let i = (v.clamp(-1.0, 1.0) * 32767.0) as i16;
                f.iter_mut().for_each(|o| *o = i);
            }
        }, err, None),
        other => return Err(format!("Unsupported output format {other:?}")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

pub struct SoundEngine {
    pub inner: Arc<Inner>,
    _streams: Vec<cpal::Stream>,
    pub mic_name: String,
    pub phones_name: String,
}

impl SoundEngine {
    /// `mic` = the virtual cable's input ("" = none); `phones` = headphones ("" = Windows default).
    pub fn start(p: &SoundboardPrefs, mic: &str) -> Result<SoundEngine, String> {
        use cpal::traits::DeviceTrait;
        let use_mic = p.to_mic && !mic.is_empty();
        let mic_dev = if use_mic { Some(find_device(mic)?) } else { None };
        let ph_dev = if p.to_headphones { Some(find_device(&p.headphones_device)?) } else { None };
        if mic_dev.is_none() && ph_dev.is_none() {
            return Err("Turn on at least one place to play sounds.".into());
        }
        let mic_name = mic_dev.as_ref().and_then(|d| d.name().ok()).unwrap_or_default();
        let phones_name = ph_dev.as_ref().and_then(|d| d.name().ok()).unwrap_or_default();
        if !mic_name.is_empty() && mic_name == phones_name {
            return Err("The virtual microphone and your headphones are the same device.".into());
        }
        let inner = Arc::new(Inner {
            mic: mic_dev.as_ref().map(|_| Bus { volume: Mutex::new(p.mic_volume), ..Default::default() }),
            phones: ph_dev.as_ref().map(|_| Bus { volume: Mutex::new(p.headphones_volume), ..Default::default() }),
            clips: Mutex::new(HashMap::new()),
            overlap: Mutex::new(p.overlap),
        });
        let mut streams = vec![];
        if let Some(d) = &mic_dev {
            streams.push(bus_stream(d, inner.clone(), true)?);
        }
        if let Some(d) = &ph_dev {
            streams.push(bus_stream(d, inner.clone(), false)?);
        }
        Ok(SoundEngine { inner, _streams: streams, mic_name, phones_name })
    }

    pub fn set_levels(&self, p: &SoundboardPrefs) {
        if let Some(b) = &self.inner.mic {
            if let Ok(mut v) = b.volume.lock() {
                *v = p.mic_volume;
            }
        }
        if let Some(b) = &self.inner.phones {
            if let Ok(mut v) = b.volume.lock() {
                *v = p.headphones_volume;
            }
        }
        if let Ok(mut o) = self.inner.overlap.lock() {
            *o = p.overlap;
        }
    }
}

// ------------------------------------------------------------------ hot keys

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Play(u64),
    Stop,
}

/// Windows hot keys on a thread of their own (they work while a game is in front).
pub struct Hotkeys {
    #[cfg(windows)]
    tid: u32,
    handle: Option<std::thread::JoinHandle<()>>,
    /// Keys Windows refused (taken by another program).
    pub refused: Vec<String>,
}

#[cfg(windows)]
mod win {
    // The message type and GetMessageW come from the raw-input module (one declaration each).
    pub use super::super::rawinput::ffi::{GetMessageW, MSG as Msg};
    #[link(name = "user32")]
    extern "system" {
        pub fn RegisterHotKey(hwnd: isize, id: i32, mods: u32, vk: u32) -> i32;
        pub fn UnregisterHotKey(hwnd: isize, id: i32) -> i32;
        pub fn PostThreadMessageW(tid: u32, msg: u32, w: usize, l: isize) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetCurrentThreadId() -> u32;
    }
    pub const WM_HOTKEY: u32 = 0x0312;
    pub const WM_QUIT: u32 = 0x0012;
    pub const MOD_ALT: u32 = 0x1;
    pub const MOD_CONTROL: u32 = 0x2;
    pub const MOD_SHIFT: u32 = 0x4;
    pub const MOD_NOREPEAT: u32 = 0x4000;
}

impl Hotkeys {
    pub fn start(binds: Vec<(Hotkey, Action)>, inner: Arc<Inner>) -> Hotkeys {
        #[cfg(windows)]
        {
            let (tx, rx) = channel::<(u32, Vec<String>)>();
            let handle = std::thread::spawn(move || {
                use win::*;
                // SAFETY: plain Win32 calls on this thread's own message queue.
                unsafe {
                    let mut m: Msg = std::mem::zeroed();
                    UnregisterHotKey(0, 0); // any user32 call makes this thread's message queue
                    let mut refused = vec![];
                    for (i, (k, _)) in binds.iter().enumerate() {
                        let mods = MOD_NOREPEAT | if k.ctrl { MOD_CONTROL } else { 0 } | if k.alt { MOD_ALT } else { 0 } | if k.shift { MOD_SHIFT } else { 0 };
                        if RegisterHotKey(0, i as i32 + 1, mods, k.vk) == 0 {
                            refused.push(k.label());
                        }
                    }
                    let _ = tx.send((GetCurrentThreadId(), refused));
                    while GetMessageW(&mut m, 0, 0, 0) > 0 {
                        if m.message == WM_HOTKEY {
                            match binds.get(m.wParam.wrapping_sub(1)).map(|b| b.1) {
                                Some(Action::Play(id)) => inner.play(id, false),
                                Some(Action::Stop) => inner.stop_all(),
                                None => {}
                            }
                        }
                    }
                    for i in 0..binds.len() {
                        UnregisterHotKey(0, i as i32 + 1);
                    }
                }
            });
            let (tid, refused) = rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap_or((0, vec![]));
            Hotkeys { tid, handle: Some(handle), refused }
        }
        #[cfg(not(windows))]
        {
            let _ = (binds, inner);
            Hotkeys { handle: None, refused: vec![] }
        }
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        #[cfg(windows)]
        if self.tid != 0 {
            // SAFETY: asks the hot-key thread's loop to end.
            unsafe {
                win::PostThreadMessageW(self.tid, win::WM_QUIT, 0, 0);
            }
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

// ------------------------------------------------------------------ page

#[derive(Clone, Copy, PartialEq)]
enum Capture {
    Sound(u64),
    Stop,
}

#[derive(Default)]
pub struct SoundboardUi {
    pub engine: Option<SoundEngine>,
    hotkeys: Option<Hotkeys>,
    hot_sig: Vec<(Hotkey, Action)>,
    loaded: HashMap<u64, Arc<Vec<f32>>>,
    waves: HashMap<u64, Vec<f32>>,
    selected: Option<u64>,
    importing: Option<Receiver<Result<(Sound, Arc<Vec<f32>>), String>>>,
    pick: Option<Receiver<Option<PathBuf>>>,
    capture: Option<Capture>,
    msg: Option<(String, Color32)>,
    new_board: String,
    autostart_tried: bool,
    confirm_delete_board: bool,
}

/// egui key → Windows virtual-key code.
fn vk_of(k: egui::Key) -> Option<u32> {
    use egui::Key::*;
    let n = k.name();
    if n.len() == 1 {
        let c = n.chars().next()?;
        if c.is_ascii_alphanumeric() {
            return Some(c.to_ascii_uppercase() as u32);
        }
    }
    if let Some(f) = n.strip_prefix('F').and_then(|d| d.parse::<u32>().ok()) {
        if (1..=24).contains(&f) {
            return Some(0x6F + f);
        }
    }
    Some(match k {
        Space => 0x20,
        Tab => 0x09,
        Backspace => 0x08,
        Insert => 0x2D,
        Delete => 0x2E,
        Home => 0x24,
        End => 0x23,
        PageUp => 0x21,
        PageDown => 0x22,
        ArrowLeft => 0x25,
        ArrowUp => 0x26,
        ArrowRight => 0x27,
        ArrowDown => 0x28,
        Minus => 0xBD,
        Equals => 0xBB,
        Comma => 0xBC,
        Period => 0xBE,
        Slash => 0xBF,
        Semicolon => 0xBA,
        Backtick => 0xC0,
        OpenBracket => 0xDB,
        CloseBracket => 0xDD,
        Backslash => 0xDC,
        Quote => 0xDE,
        _ => return None,
    })
}

fn secs(x: f32) -> String {
    if x < 60.0 {
        format!("{x:.1} s")
    } else {
        format!("{}:{:02}", (x / 60.0) as u32, (x % 60.0) as u32)
    }
}

impl App {
    fn soundboard_cable(&self) -> String {
        let p = &self.settings.soundboard;
        if !p.mic_device.is_empty() {
            return p.mic_device.clone();
        }
        let (ins, outs) = super::audio::devices();
        super::audio::find_cable(&ins, &outs).map(|c| c.1).unwrap_or_default()
    }

    fn soundboard_start(&mut self) {
        self.soundboard.engine = None;
        self.soundboard.hotkeys = None;
        self.soundboard.hot_sig.clear();
        let cable = self.soundboard_cable();
        match SoundEngine::start(&self.settings.soundboard, &cable) {
            Ok(e) => {
                // Every sound into the engine (kept ones loaded from disk once).
                for s in self.settings.soundboard.boards.iter().flat_map(|b| b.sounds.iter()) {
                    let data = match self.soundboard.loaded.get(&s.id) {
                        Some(d) => Some(d.clone()),
                        None => load(&self.dir, s),
                    };
                    if let Some(d) = data {
                        self.soundboard.waves.entry(s.id).or_insert_with(|| peaks(&d, 160));
                        self.soundboard.loaded.insert(s.id, d.clone());
                        e.inner.set_clip(s, d);
                    }
                }
                let to = match (e.mic_name.is_empty(), e.phones_name.is_empty()) {
                    (false, false) => format!("{} + {}", e.mic_name, e.phones_name),
                    (false, true) => e.mic_name.clone(),
                    _ => e.phones_name.clone(),
                };
                self.soundboard.msg = Some((format!("{} {to}", super::i18n::t("Playing to:")), GOOD));
                self.soundboard.engine = Some(e);
                self.settings.soundboard.enabled = true;
            }
            Err(e) => {
                self.soundboard.msg = Some((e, BAD));
                self.settings.soundboard.enabled = false;
            }
        }
        self.save_settings();
    }

    /// Start the soundboard with the app if it was on; keep the hot keys in step with the
    /// settings. Called every frame.
    pub fn soundboard_tick(&mut self) {
        if !self.soundboard.autostart_tried && self.tour.is_none() {
            self.soundboard.autostart_tried = true;
            if self.settings.soundboard.enabled && cfg!(windows) {
                self.soundboard_start();
            }
        }
        let Some(e) = &self.soundboard.engine else { return };
        let p = &self.settings.soundboard;
        let mut sig: Vec<(Hotkey, Action)> = p.bindings().into_iter().map(|(k, id)| (k, Action::Play(id))).collect();
        if p.stop_key.is_set() {
            sig.push((p.stop_key, Action::Stop));
        }
        if sig != self.soundboard.hot_sig && self.soundboard.capture.is_none() {
            self.soundboard.hotkeys = None; // unregister first
            let hk = Hotkeys::start(sig.clone(), e.inner.clone());
            if !hk.refused.is_empty() {
                self.soundboard.msg = Some((format!("{} {}", super::i18n::t("Another program already uses:"), hk.refused.join(", ")), WARN));
            }
            self.soundboard.hotkeys = Some(hk);
            self.soundboard.hot_sig = sig;
        }
    }

    /// Select a sound (opens its editor; the screenshot tour uses it).
    pub fn soundboard_select(&mut self, id: u64) {
        self.soundboard.selected = Some(id);
    }

    fn soundboard_play(&mut self, id: u64, preview: bool) {
        if self.soundboard.engine.is_none() {
            self.soundboard_start();
        }
        if let Some(e) = &self.soundboard.engine {
            e.inner.play(id, preview);
        }
    }

    pub fn page_soundboard(&mut self, ui: &mut egui::Ui) {
        let acc = self.acc();
        heading(ui, "Soundboard", "Play sounds into your microphone (others hear them in Discord and games) and on your headphones, each with its own key that works while you play.");
        let ctx = ui.ctx().clone();
        // Background work finishing.
        if let Some(rx) = &self.soundboard.pick {
            match rx.try_recv() {
                Ok(Some(path)) => {
                    self.soundboard.pick = None;
                    let dir = self.dir.clone();
                    let (tx, rx) = channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(import(&dir, &path));
                    });
                    self.soundboard.importing = Some(rx);
                }
                Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => self.soundboard.pick = None,
                Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(150)),
            }
        }
        if let Some(rx) = &self.soundboard.importing {
            match rx.try_recv() {
                Ok(Ok((s, data))) => {
                    self.soundboard.importing = None;
                    self.soundboard.waves.insert(s.id, peaks(&data, 160));
                    if let Some(e) = &self.soundboard.engine {
                        e.inner.set_clip(&s, data.clone());
                    }
                    self.soundboard.loaded.insert(s.id, data);
                    self.soundboard.selected = Some(s.id);
                    let p = &mut self.settings.soundboard;
                    let b = p.active.min(p.boards.len() - 1);
                    self.soundboard.msg = Some((format!("{} {} ({})", super::i18n::t("Added"), s.name, secs(s.length)), GOOD));
                    p.boards[b].sounds.push(s);
                    self.save_settings();
                    super::feedback::play(&self.settings.feedback, super::feedback::Sfx::Unlock);
                }
                Ok(Err(e)) => {
                    self.soundboard.importing = None;
                    self.soundboard.msg = Some((e, BAD));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.soundboard.importing = None,
                Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(150)),
            }
        }
        // A key being set.
        if let Some(cap) = self.soundboard.capture {
            let got = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                    _ => None,
                })
            });
            if let Some((key, m)) = got {
                if key == egui::Key::Escape {
                    self.soundboard.capture = None;
                } else if let Some(vk) = vk_of(key) {
                    let hk = Hotkey { vk, ctrl: m.ctrl, alt: m.alt, shift: m.shift };
                    let except = if let Capture::Sound(id) = cap { id } else { 0 };
                    if self.settings.soundboard.key_taken(hk, except) {
                        self.soundboard.msg = Some((format!("{} {}", hk.label(), super::i18n::t("is already used by another sound.")), WARN));
                    } else {
                        match cap {
                            Capture::Stop => self.settings.soundboard.stop_key = hk,
                            Capture::Sound(id) => {
                                for s in self.settings.soundboard.boards.iter_mut().flat_map(|b| b.sounds.iter_mut()) {
                                    if s.id == id {
                                        s.key = hk;
                                    }
                                }
                            }
                        }
                        self.save_settings();
                    }
                    self.soundboard.capture = None;
                }
            }
        }
        let playing: HashMap<u64, f32> = self.soundboard.engine.as_ref().map(|e| e.inner.playing().into_iter().collect()).unwrap_or_default();
        if !playing.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
        let mut p = self.settings.soundboard.clone();
        let running = self.soundboard.engine.is_some();
        let cable = self.soundboard_cable();

        // ------------------------------------------------------------ where sounds play
        card(ui, "Where sounds play", |ui| {
            ui.horizontal(|ui| {
                if !running {
                    if primary(ui, "Start the soundboard", acc).clicked() {
                        self.settings.soundboard = p.clone();
                        self.soundboard_start();
                    }
                } else if secondary(ui, "Stop the soundboard").clicked() {
                    self.soundboard.engine = None;
                    self.soundboard.hotkeys = None;
                    self.soundboard.hot_sig.clear();
                    p.enabled = false;
                    self.soundboard.msg = Some((super::i18n::s("Soundboard stopped; its keys are free again."), DIM()));
                }
                if running && secondary(ui, "Stop all sounds").clicked() {
                    if let Some(e) = &self.soundboard.engine {
                        e.inner.stop_all();
                    }
                }
            });
            if let Some((m, c)) = &self.soundboard.msg {
                ui.label(RichText::new(m).size(12.5).color(*c));
            }
            ui.add_space(6.0);
            let mut restart = false;
            ui.horizontal(|ui| {
                restart |= ui.checkbox(&mut p.to_mic, super::i18n::s("Into my microphone (others hear it)")).changed();
                // Which virtual microphone the sounds go into: automatic (VB-CABLE) or any
                // output you pick (VoiceMeeter and other virtual cables show up here too).
                let (_, outs) = super::audio::devices();
                let auto = super::i18n::s("Automatic (VB-CABLE)");
                let shown = if p.mic_device.is_empty() { if cable.is_empty() { auto.clone() } else { format!("{auto}: {cable}") } } else { p.mic_device.clone() };
                egui::ComboBox::from_id_salt("sb-mic").width(300.0).selected_text(shown).show_ui(ui, |ui| {
                    if ui.selectable_label(p.mic_device.is_empty(), &auto).clicked() {
                        p.mic_device.clear();
                        restart = true;
                    }
                    let mut list: Vec<&String> = outs.iter().collect();
                    // Virtual cables first: those are what Discord and games hear as a microphone.
                    list.sort_by_key(|o| { let l = o.to_lowercase(); !(l.contains("cable") || l.contains("voicemeeter") || l.contains("virtual")) });
                    for o in list {
                        if ui.selectable_label(&p.mic_device == o, o.as_str()).clicked() {
                            p.mic_device = o.clone();
                            restart = true;
                        }
                    }
                });
            });
            if p.to_mic && cable.is_empty() {
                ui.label(RichText::new(super::i18n::t("No virtual microphone found: install VB-CABLE on the Audio page (one click), then choose \"CABLE Output\" as your microphone in Discord or your game.")).size(12.0).color(WARN));
            } else if p.to_mic {
                ui.label(RichText::new(super::i18n::t("In Discord or your game, choose \"CABLE Output\" as your microphone so others hear these sounds.")).size(12.0).color(FAINT()));
            }
            ui.horizontal(|ui| {
                restart |= ui.checkbox(&mut p.to_headphones, super::i18n::s("On my headphones")).changed();
                let (_, outs) = super::audio::devices();
                let shown = if p.headphones_device.is_empty() { super::i18n::s("Windows default") } else { p.headphones_device.clone() };
                egui::ComboBox::from_id_salt("sb-phones").width(280.0).selected_text(shown).show_ui(ui, |ui| {
                    if ui.selectable_label(p.headphones_device.is_empty(), super::i18n::s("Windows default")).clicked() {
                        p.headphones_device.clear();
                        restart = true;
                    }
                    for o in outs.iter().filter(|o| !o.to_lowercase().contains("cable")) {
                        if ui.selectable_label(&p.headphones_device == o, o).clicked() {
                            p.headphones_device = o.clone();
                            restart = true;
                        }
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new(super::i18n::s("Microphone volume")).color(DIM()));
                let mut v = p.mic_volume * 100.0;
                if ui.add(egui::Slider::new(&mut v, 0.0..=200.0).suffix("%")).changed() {
                    p.mic_volume = v / 100.0;
                }
                ui.label(RichText::new(super::i18n::s("Headphones volume")).color(DIM()));
                let mut h = p.headphones_volume * 100.0;
                if ui.add(egui::Slider::new(&mut h, 0.0..=200.0).suffix("%")).changed() {
                    p.headphones_volume = h / 100.0;
                }
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut p.overlap, super::i18n::s("Sounds can play over each other"));
                ui.label(RichText::new(super::i18n::s("Stop-all key:")).color(DIM()));
                let label = if self.soundboard.capture == Some(Capture::Stop) { super::i18n::s("press a key… (Esc cancels)") } else if p.stop_key.is_set() { p.stop_key.label() } else { super::i18n::s("none") };
                if ui.button(label).clicked() {
                    self.soundboard.capture = Some(Capture::Stop);
                }
                if p.stop_key.is_set() && ui.small_button("✕").clicked() {
                    p.stop_key = Hotkey::default();
                }
            });
            ui.label(RichText::new(super::i18n::t("Keys work while a game is in front. A key you bind goes to the soundboard instead of the game, so use keys you don't play with (Ctrl + a number, the numpad, or F13-F24).")).size(11.5).color(FAINT()));
            if restart && running {
                self.settings.soundboard = p.clone();
                self.soundboard_start();
                p = self.settings.soundboard.clone();
            }
        });
        ui.add_space(10.0);

        // ------------------------------------------------------------ boards
        card(ui, "Boards", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (i, b) in p.boards.iter().enumerate() {
                    if ui.selectable_label(p.active == i, format!("{}  ({})", b.name, b.sounds.len())).clicked() {
                        p.active = i;
                        self.soundboard.selected = None;
                        self.soundboard.confirm_delete_board = false;
                    }
                }
                ui.add(egui::TextEdit::singleline(&mut self.soundboard.new_board).hint_text(super::i18n::s("New board name")).desired_width(150.0));
                if ui.button(super::i18n::s("+ New board")).clicked() && p.boards.len() < 30 {
                    let name = if self.soundboard.new_board.trim().is_empty() { format!("Board {}", p.boards.len() + 1) } else { self.soundboard.new_board.trim().chars().take(30).collect() };
                    p.boards.push(Board { name, sounds: vec![] });
                    p.active = p.boards.len() - 1;
                    self.soundboard.new_board.clear();
                }
            });
            let a = p.active.min(p.boards.len() - 1);
            ui.horizontal(|ui| {
                ui.label(RichText::new(super::i18n::s("Name")).color(DIM()));
                ui.add(egui::TextEdit::singleline(&mut p.boards[a].name).char_limit(30).desired_width(200.0));
                if p.boards.len() > 1 {
                    if !self.soundboard.confirm_delete_board {
                        if ui.button(super::i18n::s("Delete this board")).clicked() {
                            self.soundboard.confirm_delete_board = true;
                        }
                    } else {
                        ui.label(RichText::new(format!("{} {} {}", super::i18n::t("Delete it and its"), p.boards[a].sounds.len(), super::i18n::t("sounds?"))).color(WARN));
                        if ui.button(RichText::new(super::i18n::s("Delete")).color(BAD)).clicked() {
                            let gone = p.boards.remove(a);
                            for s in gone.sounds {
                                let _ = std::fs::remove_file(sounds_dir(&self.dir).join(s.file_name()));
                            }
                            p.active = 0;
                            self.soundboard.confirm_delete_board = false;
                        }
                        if ui.button(super::i18n::s("Keep it")).clicked() {
                            self.soundboard.confirm_delete_board = false;
                        }
                    }
                }
            });
            ui.add_space(8.0);
            // The sound tiles.
            let a = p.active.min(p.boards.len() - 1);
            let total: usize = p.boards.iter().map(|b| b.sounds.len()).sum();
            let tile = vec2(170.0, 74.0);
            let mut play: Option<u64> = None;
            let mut stop: Option<u64> = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
                for s in &p.boards[a].sounds {
                    let (r, resp) = ui.allocate_exact_size(tile, Sense::click());
                    let pp = ui.painter();
                    let sel = self.soundboard.selected == Some(s.id);
                    let prog = playing.get(&s.id).copied();
                    let hover = ui.ctx().animate_bool(egui::Id::new(("sb-tile", s.id)), resp.hovered());
                    let lift = if prog.is_some() { 1.0 } else { hover };
                    let rr = r.translate(vec2(0.0, -2.0 * lift));
                    pp.rect_filled(rr, 12.0, if prog.is_some() { see_through(acc, 0.22) } else { card_fill() });
                    pp.rect_stroke(rr, 12.0, Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { acc } else { LINE() }));
                    if let Some(k) = prog {
                        let bar = Rect::from_min_size(rr.left_bottom() - vec2(0.0, 4.0), vec2(rr.width() * k, 4.0));
                        pp.rect_filled(bar, 2.0, acc);
                    }
                    pp.text(rr.left_top() + vec2(12.0, 10.0), egui::Align2::LEFT_TOP, &s.name, strong_font(14.0), TEXT());
                    let (st, en) = s.span();
                    pp.text(rr.left_bottom() + vec2(12.0, -12.0), egui::Align2::LEFT_BOTTOM, secs(en - st), egui::FontId::proportional(12.0), DIM());
                    if s.key.is_set() {
                        let g = pp.layout_no_wrap(s.key.label(), egui::FontId::proportional(11.0), acc);
                        let kr = Rect::from_min_size(rr.right_bottom() - g.size() - vec2(20.0, 16.0), g.size() + vec2(10.0, 4.0));
                        pp.rect_filled(kr, 5.0, see_through(acc, 0.16));
                        pp.galley(kr.min + vec2(5.0, 2.0), g, acc);
                    }
                    // ▶ or ■ in the corner: click a playing sound to stop it.
                    let mark = rr.right_top() + vec2(-18.0, 18.0);
                    pp.circle_filled(mark, 11.0, if prog.is_some() { acc } else { see_through(TEXT(), 0.08) });
                    if prog.is_some() {
                        pp.rect_filled(Rect::from_center_size(mark, vec2(8.0, 8.0)), 1.5, on_color(acc));
                    } else {
                        pp.add(egui::Shape::convex_polygon(vec![mark + vec2(-3.0, -5.0), mark + vec2(5.0, 0.0), mark + vec2(-3.0, 5.0)], TEXT(), Stroke::NONE));
                    }
                    if resp.clicked() {
                        if prog.is_some() {
                            stop = Some(s.id);
                        } else {
                            play = Some(s.id);
                        }
                        self.soundboard.selected = Some(s.id);
                    }
                    if resp.secondary_clicked() {
                        self.soundboard.selected = Some(s.id);
                    }
                }
                // Add a sound.
                let busy = self.soundboard.importing.is_some() || self.soundboard.pick.is_some();
                let (r, resp) = ui.allocate_exact_size(tile, Sense::click());
                let pp = ui.painter();
                pp.rect_stroke(r, 12.0, Stroke::new(1.5, if resp.hovered() { acc } else { LINE() }));
                pp.text(r.center(), egui::Align2::CENTER_CENTER, if busy { super::i18n::s("Adding…") } else { super::i18n::s("+ Add a sound") }, strong_font(14.0), if busy { DIM() } else { acc });
                if resp.on_hover_text(super::i18n::s("MP3, WAV, OGG, FLAC, or a video (MP4, MOV, M4A)")).clicked() && !busy && total < MAX_SOUNDS {
                    self.soundboard.pick = Some(super::filepick::open("Add a sound", &SOUND_FILES));
                }
            });
            if p.boards[a].sounds.is_empty() {
                ui.label(RichText::new(super::i18n::t("No sounds yet. Add MP3s, sound effects, or the sound from a video; then give each one a key.")).color(DIM()));
            }
            if let Some(id) = play {
                self.settings.soundboard = p.clone();
                self.soundboard_play(id, false);
                p.enabled = self.settings.soundboard.enabled;
            }
            if let (Some(id), Some(e)) = (stop, &self.soundboard.engine) {
                e.inner.stop(id);
            }
        });
        ui.add_space(10.0);

        // ------------------------------------------------------------ the selected sound
        let a = p.active.min(p.boards.len() - 1);
        if let Some(i) = self.soundboard.selected.and_then(|id| p.boards[a].sounds.iter().position(|s| s.id == id)) {
            let mut delete = false;
            let mut play_all = false;
            let mut hear_self = false;
            let mut stop_this = false;
            let mut save_wav = false;
            let wave = self.soundboard.waves.get(&p.boards[a].sounds[i].id).cloned().unwrap_or_default();
            card(ui, "Edit sound", |ui| {
                let s = &mut p.boards[a].sounds[i];
                ui.horizontal(|ui| {
                    ui.label(RichText::new(super::i18n::s("Name")).color(DIM()));
                    ui.add(egui::TextEdit::singleline(&mut s.name).char_limit(40).desired_width(260.0));
                    ui.label(RichText::new(format!("{} {}", super::i18n::t("whole sound"), secs(s.length))).size(12.0).color(FAINT()));
                });
                // Waveform with the part that plays highlighted; drag the two handles to choose
                // which part plays (or use the sliders below for exact times).
                ui.label(RichText::new(super::i18n::t("CHOOSE THE PART THAT PLAYS: drag the handles")).size(11.0).strong().color(FAINT()));
                let (r, wresp) = ui.allocate_exact_size(vec2(ui.available_width(), 84.0), Sense::click_and_drag());
                let pp = ui.painter_at(r.expand(2.0));
                pp.rect_filled(r, 8.0, see_through(TEXT(), 0.05));
                let len = s.length.max(0.01);
                let to_t = |x: f32| ((x - r.left()) / r.width()).clamp(0.0, 1.0) * len;
                let drag_id = egui::Id::new(("sb-trim-drag", s.id));
                if wresp.drag_started() {
                    if let Some(pos) = wresp.interact_pointer_pos() {
                        let (a, b) = s.span();
                        let xa = r.left() + r.width() * a / len;
                        let xb = r.left() + r.width() * b / len;
                        // Grab whichever handle is nearer.
                        let which: u8 = if (pos.x - xa).abs() <= (pos.x - xb).abs() { 1 } else { 2 };
                        ui.ctx().data_mut(|d| d.insert_temp(drag_id, which));
                    }
                }
                if wresp.dragged() {
                    if let (Some(pos), Some(which)) = (wresp.interact_pointer_pos(), ui.ctx().data(|d| d.get_temp::<u8>(drag_id))) {
                        let t = to_t(pos.x);
                        let (a, b) = s.span();
                        if which == 1 {
                            s.start = t.min(b - 0.05).max(0.0);
                        } else {
                            s.end = t.max(a + 0.05).min(len);
                        }
                    }
                }
                if wresp.drag_stopped() {
                    ui.ctx().data_mut(|d| d.remove::<u8>(drag_id));
                }
                if wresp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                let (st, en) = s.span();
                let x0 = r.left() + r.width() * st / len;
                let x1 = r.left() + r.width() * en / len;
                pp.rect_filled(Rect::from_min_max(egui::pos2(x0, r.top()), egui::pos2(x1, r.bottom())), 6.0, see_through(acc, 0.14));
                let n = wave.len().max(1);
                for (k, v) in wave.iter().enumerate() {
                    let x = r.left() + (k as f32 + 0.5) / n as f32 * r.width();
                    let h = (v * r.height() * 0.9).max(1.0);
                    let inside = x >= x0 && x <= x1;
                    pp.line_segment([egui::pos2(x, r.center().y - h / 2.0), egui::pos2(x, r.center().y + h / 2.0)], Stroke::new(1.5, if inside { acc } else { see_through(TEXT(), 0.25) }));
                }
                if let Some(k) = playing.get(&s.id) {
                    let x = x0 + (x1 - x0) * k;
                    pp.line_segment([egui::pos2(x, r.top()), egui::pos2(x, r.bottom())], Stroke::new(2.0, TEXT()));
                }
                // The two handles: a bar with a grip and its time.
                for (x, t) in [(x0, st), (x1, en)] {
                    pp.line_segment([egui::pos2(x, r.top()), egui::pos2(x, r.bottom())], Stroke::new(3.0, acc));
                    let grip = Rect::from_center_size(egui::pos2(x, r.center().y), vec2(12.0, 26.0));
                    pp.rect_filled(grip, 4.0, acc);
                    for dy in [-6.0f32, 0.0, 6.0] {
                        pp.line_segment([egui::pos2(x - 3.0, r.center().y + dy), egui::pos2(x + 3.0, r.center().y + dy)], Stroke::new(1.2, Color32::BLACK));
                    }
                    pp.text(egui::pos2(x, r.top() + 2.0), egui::Align2::CENTER_TOP, secs(t), egui::FontId::proportional(11.0), TEXT());
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new(super::i18n::s("Start")).color(DIM()));
                    let mut a0 = st;
                    if ui.add(egui::Slider::new(&mut a0, 0.0..=len).suffix(" s").max_decimals(2)).changed() {
                        s.start = a0.min(en - 0.05).max(0.0);
                    }
                    ui.label(RichText::new(super::i18n::s("End")).color(DIM()));
                    let mut b0 = en;
                    if ui.add(egui::Slider::new(&mut b0, 0.0..=len).suffix(" s").max_decimals(2)).changed() {
                        s.end = b0.max(s.start + 0.05).min(len);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(super::i18n::s("Volume")).color(DIM()));
                    let mut v = s.volume * 100.0;
                    if ui.add(egui::Slider::new(&mut v, 0.0..=200.0).suffix("%")).changed() {
                        s.volume = v / 100.0;
                    }
                    ui.label(RichText::new(super::i18n::s("Key")).color(DIM()));
                    let label = if self.soundboard.capture == Some(Capture::Sound(s.id)) { super::i18n::s("press the keys together, e.g. Ctrl+Shift+1… (Esc cancels)") } else if s.key.is_set() { s.key.label() } else { super::i18n::s("Set a key or combination") };
                    if ui.button(label).clicked() {
                        self.soundboard.capture = Some(Capture::Sound(s.id));
                    }
                    if s.key.is_set() && ui.small_button("✕").clicked() {
                        s.key = Hotkey::default();
                    }
                });
                ui.horizontal(|ui| {
                    if playing.contains_key(&s.id) {
                        stop_this = primary(ui, "■  Stop", acc).clicked();
                    } else {
                        play_all = primary(ui, "▶  Play (everywhere)", acc).clicked();
                    }
                    hear_self = secondary(ui, "Hear it only myself").clicked();
                    save_wav = secondary(ui, "Save as WAV").on_hover_text(super::i18n::s("Saves the part that plays to Music\\AimJuster")).clicked();
                    delete = ui.button(RichText::new(super::i18n::s("Delete sound")).color(BAD)).clicked();
                });
            });
            let id = p.boards[a].sounds[i].id;
            if let Some(e) = &self.soundboard.engine {
                e.inner.update_clip(&p.boards[a].sounds[i]);
            }
            if play_all || hear_self {
                self.settings.soundboard = p.clone();
                self.soundboard_play(id, hear_self);
                p.enabled = self.settings.soundboard.enabled;
            }
            if stop_this {
                if let Some(e) = &self.soundboard.engine {
                    e.inner.stop(id);
                }
            }
            if save_wav {
                let snd = p.boards[a].sounds[i].clone();
                let data = self.soundboard.loaded.get(&id).cloned().or_else(|| load(&self.dir, &snd));
                self.soundboard.msg = Some(match data {
                    Some(d) => match save_part(&snd, &d) {
                        Ok(path) => {
                            let _ = std::process::Command::new("explorer").arg(format!("/select,{}", path.display())).spawn();
                            (format!("{} {}", super::i18n::t("Saved"), path.display()), GOOD)
                        }
                        Err(e) => (e, BAD),
                    },
                    None => (super::i18n::s("This sound's file is missing; add it again."), BAD),
                });
            }
            if delete {
                let s = p.boards[a].sounds.remove(i);
                let _ = std::fs::remove_file(sounds_dir(&self.dir).join(s.file_name()));
                self.soundboard.loaded.remove(&s.id);
                self.soundboard.waves.remove(&s.id);
                self.soundboard.selected = None;
            }
        }
        p.enabled = self.soundboard.engine.is_some();
        if p != self.settings.soundboard {
            if let Some(e) = &self.soundboard.engine {
                e.set_levels(&p);
            }
            self.settings.soundboard = p;
            self.save_settings();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampling_keeps_length_and_shape() {
        let x: Vec<f32> = (0..44_100).map(|i| (i as f32 / 44_100.0 * 440.0 * std::f32::consts::TAU).sin()).collect();
        let y = resample(&x, 44_100, 48_000);
        assert!((y.len() as i64 - 48_000).abs() <= 2);
        let peak = y.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.95 && peak <= 1.0);
        assert_eq!(resample(&x, 48_000, 48_000).len(), x.len());
    }

    #[test]
    fn a_kept_wav_decodes_back() {
        let x: Vec<f32> = (0..4800).map(|i| ((i % 100) as f32 / 100.0 - 0.5) * 0.8).collect();
        let d = std::env::temp_dir().join(format!("aj-sb-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("t.wav");
        std::fs::write(&f, wav_bytes(&x)).unwrap();
        let back = decode(&f).unwrap();
        assert_eq!(back.len(), x.len());
        assert!(back.iter().zip(&x).all(|(a, b)| (a - b).abs() < 0.001));
        let (s, data) = import(&d, &f).unwrap();
        assert!((s.length - 0.1).abs() < 0.001 && data.len() == 4800 && s.name == "t");
        assert!(sounds_dir(&d).join(s.file_name()).exists());
        assert!(decode(&d.join("missing.wav")).is_err());
        std::fs::write(d.join("bad.mp3"), b"not audio at all").unwrap();
        assert!(decode(&d.join("bad.mp3")).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn peaks_and_clipping() {
        assert_eq!(peaks(&[0.1, -0.9, 0.2, 0.3], 2), vec![0.9, 0.3]);
        assert_eq!(peaks(&[], 3), vec![0.0; 3]);
        assert_eq!(soft_clip(0.5), 0.5);
        assert!(soft_clip(5.0) <= 1.0 && soft_clip(-5.0) >= -1.0);
    }

    #[test]
    fn engine_mixes_and_stops_without_devices() {
        // The mixing logic runs on the shared state alone.
        let inner = Inner { phones: Some(Bus { volume: Mutex::new(1.0), ..Default::default() }), overlap: Mutex::new(true), ..Default::default() };
        let s = Sound { id: 7, length: 0.01, volume: 1.0, ..Default::default() };
        inner.set_clip(&s, Arc::new(vec![0.5; 480]));
        inner.play(7, true);
        assert_eq!(inner.playing().len(), 1);
        inner.play(7, true);
        assert_eq!(inner.playing().len(), 1, "pressing again restarts, doesn't stack");
        inner.stop_all();
        assert!(inner.playing().is_empty());
        inner.play(999, false);
        assert!(inner.playing().is_empty(), "unknown sound does nothing");
    }
}
