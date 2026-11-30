// SPDX-License-Identifier: MIT
//! The app mixer (Windows): every program playing sound on your default output, its volume, mute
//! and live level, set through Windows' own audio-session API (the same one the Windows volume
//! mixer uses). Ducking turns the other apps down while Discord (or an app you name) plays sound,
//! and restores them afterwards. The device switcher changes the default output device (the
//! interface tools like SoundSwitch use).
//!
//! Every call returns an error instead of stopping the app.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use windows::core::{Interface, GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};

#[derive(Debug, Clone, PartialEq)]
pub struct AppSound {
    pub pid: u32,
    pub name: String,
    pub volume: f32,
    pub muted: bool,
    pub peak: f32,
}

fn com() {
    // SAFETY: initialising COM on this thread (multithreaded); a second call is harmless.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

fn process_name(pid: u32) -> String {
    if pid == 0 {
        return "System sounds".into();
    }
    // SAFETY: a query-only handle, closed below; the buffer is sized and its length passed.
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return format!("Process {pid}") };
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return format!("Process {pid}");
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        let file = full.rsplit(['\\', '/']).next().unwrap_or(&full).to_string();
        file.trim_end_matches(".exe").trim_end_matches(".EXE").to_string()
    }
}

/// Run `f` on every session of the default output.
fn each_session(mut f: impl FnMut(u32, &IAudioSessionControl) -> windows::core::Result<()>) -> Result<(), String> {
    com();
    // SAFETY: COM calls on interfaces we own; errors are returned, nothing is unwrapped.
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let dev = en.GetDefaultAudioEndpoint(eRender, eConsole).map_err(|e| e.to_string())?;
        let mgr: IAudioSessionManager2 = dev.Activate(CLSCTX_ALL, None).map_err(|e| e.to_string())?;
        let list = mgr.GetSessionEnumerator().map_err(|e| e.to_string())?;
        let n = list.GetCount().map_err(|e| e.to_string())?;
        for i in 0..n {
            let Ok(ctl) = list.GetSession(i) else { continue };
            let pid = ctl.cast::<IAudioSessionControl2>().and_then(|c| c.GetProcessId()).unwrap_or(0);
            let _ = f(pid, &ctl);
        }
    }
    Ok(())
}

/// The apps playing (or able to play) sound right now, one row per program.
pub fn list() -> Result<Vec<AppSound>, String> {
    let mut rows: Vec<AppSound> = Vec::new();
    each_session(|pid, ctl| {
        // SAFETY: interface casts and getters on a live session.
        unsafe {
            let state = ctl.GetState()?;
            if state == AudioSessionStateExpired {
                return Ok(());
            }
            let vol: ISimpleAudioVolume = ctl.cast()?;
            let meter: windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation = ctl.cast()?;
            let row = AppSound { pid, name: process_name(pid), volume: vol.GetMasterVolume()?, muted: vol.GetMute()?.as_bool(), peak: meter.GetPeakValue().unwrap_or(0.0) };
            if let Some(r) = rows.iter_mut().find(|r| r.name == row.name) {
                r.peak = r.peak.max(row.peak);
            } else {
                rows.push(row);
            }
        }
        Ok(())
    })?;
    rows.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(rows)
}

/// Set every session of the program called `name` (volume 0-1, or mute).
pub fn set(name: &str, volume: Option<f32>, mute: Option<bool>) -> Result<(), String> {
    each_session(|pid, ctl| {
        if process_name(pid) != name {
            return Ok(());
        }
        // SAFETY: setters on a live session.
        unsafe {
            let vol: ISimpleAudioVolume = ctl.cast()?;
            if let Some(v) = volume {
                vol.SetMasterVolume(v.clamp(0.0, 1.0), std::ptr::null())?;
            }
            if let Some(m) = mute {
                vol.SetMute(m, std::ptr::null())?;
            }
        }
        Ok(())
    })
}

/// Ducking: a background check (10 times a second) that lowers every other app while the
/// chosen app plays sound, and restores the volumes 0.6 s after it goes quiet (and on stop).
pub struct Ducker {
    stop: Arc<AtomicBool>,
    pub active: Arc<AtomicBool>,
}

impl Ducker {
    pub fn start(app: String, duck_db: f32) -> Ducker {
        let stop = Arc::new(AtomicBool::new(false));
        let active = Arc::new(AtomicBool::new(false));
        let (s2, a2) = (stop.clone(), active.clone());
        std::thread::spawn(move || {
            com();
            let me = std::env::current_exe().ok().and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_string())).unwrap_or_default();
            let factor = 10f32.powf(duck_db.clamp(-40.0, 0.0) / 20.0);
            let saved: Mutex<HashMap<String, f32>> = Mutex::new(HashMap::new());
            let mut quiet_since = std::time::Instant::now();
            let restore = |saved: &Mutex<HashMap<String, f32>>| {
                if let Ok(mut s) = saved.lock() {
                    for (n, v) in s.drain() {
                        let _ = set(&n, Some(v), None);
                    }
                }
            };
            while !s2.load(Ordering::Relaxed) {
                if let Ok(rows) = list() {
                    let key = app.to_lowercase();
                    let talking = rows.iter().any(|r| r.name.to_lowercase().contains(&key) && r.peak > 0.02);
                    if talking {
                        quiet_since = std::time::Instant::now();
                        if !a2.swap(true, Ordering::Relaxed) {
                            if let Ok(mut s) = saved.lock() {
                                for r in &rows {
                                    if !r.name.to_lowercase().contains(&key) && r.name != me && r.pid != 0 {
                                        s.insert(r.name.clone(), r.volume);
                                        let _ = set(&r.name, Some(r.volume * factor), None);
                                    }
                                }
                            }
                        }
                    } else if a2.load(Ordering::Relaxed) && quiet_since.elapsed().as_millis() > 600 {
                        restore(&saved);
                        a2.store(false, Ordering::Relaxed);
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            restore(&saved);
            a2.store(false, Ordering::Relaxed);
        });
        Ducker { stop, active }
    }
}

impl Drop for Ducker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Output devices: (Windows id, friendly name).
pub fn outputs() -> Result<Vec<(String, String)>, String> {
    com();
    let mut out = Vec::new();
    // SAFETY: COM enumeration; strings Windows allocates are freed with CoTaskMemFree.
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let col = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).map_err(|e| e.to_string())?;
        let n = col.GetCount().map_err(|e| e.to_string())?;
        for i in 0..n {
            let Ok(dev) = col.Item(i) else { continue };
            let Ok(idp) = dev.GetId() else { continue };
            let id = idp.to_string().unwrap_or_default();
            CoTaskMemFree(Some(idp.0 as *const _));
            let name = dev
                .OpenPropertyStore(STGM_READ)
                .and_then(|st| st.GetValue(&windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName))
                .ok()
                .and_then(|v| windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc(&v).ok())
                .map(|p| {
                    let s = p.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(p.0 as *const _));
                    s
                })
                .unwrap_or_else(|| id.clone());
            out.push((id, name));
        }
    }
    Ok(out)
}

/// Make the device with this friendly name the default output (for every role).
pub fn set_default_output(name: &str) -> Result<(), String> {
    let id = outputs()?.into_iter().find(|(_, n)| n == name).map(|(i, _)| i).ok_or_else(|| format!("Not found: {name}"))?;
    com();
    let clsid = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    let iid = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    let wide: Vec<u16> = id.encode_utf16().chain([0]).collect();
    // SAFETY: IPolicyConfig (undocumented but stable since Windows 7, used by the Windows sound
    // panel itself). Method 13 is SetDefaultEndpoint(id, role); 2 is Release.
    unsafe {
        let unk: windows::core::IUnknown = CoCreateInstance(&clsid, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let mut p: *mut std::ffi::c_void = std::ptr::null_mut();
        unk.query(&iid, &mut p).ok().map_err(|e| e.to_string())?;
        if p.is_null() {
            return Err("Windows didn't offer the device switch.".into());
        }
        let vtbl = *(p as *const *const usize);
        let set: extern "system" fn(*mut std::ffi::c_void, PCWSTR, i32) -> windows::core::HRESULT = std::mem::transmute(*vtbl.add(13));
        let release: extern "system" fn(*mut std::ffi::c_void) -> u32 = std::mem::transmute(*vtbl.add(2));
        let mut res = Ok(());
        for role in [0, 1, 2] {
            let hr = set(p, PCWSTR(wide.as_ptr()), role);
            if hr.is_err() {
                res = Err(format!("Windows refused: {hr:?}"));
            }
        }
        release(p);
        res
    }
}

/// The current default output's friendly name.
pub fn default_output() -> Option<String> {
    com();
    // SAFETY: as in `outputs`.
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let dev = en.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let idp = dev.GetId().ok()?;
        let id = idp.to_string().unwrap_or_default();
        CoTaskMemFree(Some(idp.0 as *const _));
        outputs().ok()?.into_iter().find(|(i, _)| *i == id).map(|(_, n)| n)
    }
}
