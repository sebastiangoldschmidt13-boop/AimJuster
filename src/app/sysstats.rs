// SPDX-License-Identifier: MIT
//! System numbers for the stats overlay, read once a second on a background thread while the
//! stats overlay is on: CPU and RAM load, GPU load (Windows performance counters), the monitor's
//! refresh rate, and ping to a server you choose (an ICMP echo, like the `ping` command).
//! Nothing here touches a game. A game's own FPS isn't readable without hooking into the game,
//! so it isn't offered.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    pub cpu: Option<f32>,
    pub ram: Option<f32>,
    pub gpu: Option<f32>,
    pub display_hz: Option<u32>,
    pub ping_ms: Option<u32>,
    pub ping_failed: bool,
    /// GPU temperature (NVIDIA, through the driver's NVML library), °C.
    pub gpu_temp: Option<u32>,
    /// CPU-area temperature from Windows' ACPI thermal zone (not the exact core temperature), °C.
    pub cpu_temp: Option<f32>,
}

pub struct SysStats {
    pub stats: Arc<Mutex<Stats>>,
    host: Arc<Mutex<Option<String>>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl SysStats {
    /// Start reading; `ping_host` None = no ping.
    pub fn start(ping_host: Option<String>) -> SysStats {
        let stats = Arc::new(Mutex::new(Stats::default()));
        let host = Arc::new(Mutex::new(ping_host));
        let stop = Arc::new(AtomicBool::new(false));
        let (s2, h2, st2) = (stats.clone(), host.clone(), stop.clone());
        let thread = std::thread::Builder::new()
            .name("aimjuster-sysstats".into())
            .spawn(move || {
                let mut cpu = win::Cpu::default();
                let mut gpu = win::Gpu::open();
                let nv = win::Nvml::open();
                let mut thermal = win::Thermal::open();
                while !st2.load(Ordering::SeqCst) {
                    let host = h2.lock().ok().and_then(|h| h.clone());
                    let ping = host.as_deref().map(win::ping);
                    let nv_now = nv.as_ref().map(|n| n.sample()).unwrap_or((None, None));
                    let next = Stats {
                        cpu: cpu.sample(),
                        ram: win::ram(),
                        // NVIDIA's own load figure when there is one, else Windows' counters.
                        gpu: nv_now.1.or_else(|| gpu.as_mut().and_then(|g| g.sample())),
                        display_hz: win::display_hz(),
                        ping_ms: ping.flatten(),
                        ping_failed: matches!(ping, Some(None)),
                        gpu_temp: nv_now.0,
                        cpu_temp: thermal.as_mut().and_then(|t| t.sample()),
                    };
                    if let Ok(mut s) = s2.lock() {
                        *s = next;
                    }
                    for _ in 0..10 {
                        if st2.load(Ordering::SeqCst) {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                }
            })
            .ok();
        SysStats { stats, host, stop, thread }
    }

    pub fn set_ping_host(&self, host: Option<String>) {
        if let Ok(mut h) = self.host.lock() {
            *h = host;
        }
    }

    pub fn now(&self) -> Stats {
        self.stats.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

impl Drop for SysStats {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(windows)]
mod win {
    #![allow(non_snake_case)]

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct FileTime {
        lo: u32,
        hi: u32,
    }
    #[repr(C)]
    struct MemStatus {
        len: u32,
        load: u32,
        rest: [u64; 7],
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
        fn GlobalMemoryStatusEx(m: *mut MemStatus) -> i32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn EnumDisplaySettingsW(device: *const u16, mode: u32, dm: *mut u8) -> i32;
    }
    #[link(name = "iphlpapi")]
    extern "system" {
        fn IcmpCreateFile() -> isize;
        fn IcmpCloseHandle(h: isize) -> i32;
        fn IcmpSendEcho(h: isize, dest: u32, data: *const u8, size: u16, options: *const u8, reply: *mut u8, reply_size: u32, timeout: u32) -> u32;
    }
    #[link(name = "pdh")]
    extern "system" {
        fn PdhOpenQueryW(source: *const u16, user: usize, query: *mut isize) -> u32;
        fn PdhAddEnglishCounterW(query: isize, path: *const u16, user: usize, counter: *mut isize) -> u32;
        fn PdhCollectQueryData(query: isize) -> u32;
        fn PdhGetFormattedCounterArrayW(counter: isize, format: u32, size: *mut u32, count: *mut u32, items: *mut u8) -> u32;
        fn PdhCloseQuery(query: isize) -> u32;
    }

    fn ft(f: FileTime) -> u64 {
        ((f.hi as u64) << 32) | f.lo as u64
    }

    /// CPU load from the change in idle / kernel / user time between samples.
    #[derive(Default)]
    pub struct Cpu {
        last: Option<(u64, u64, u64)>,
    }
    impl Cpu {
        pub fn sample(&mut self) -> Option<f32> {
            let (mut i, mut k, mut u) = (FileTime::default(), FileTime::default(), FileTime::default());
            // SAFETY: three FILETIME out-parameters.
            if unsafe { GetSystemTimes(&mut i, &mut k, &mut u) } == 0 {
                return None;
            }
            let now = (ft(i), ft(k), ft(u));
            let out = self.last.and_then(|(li, lk, lu)| {
                let (di, total) = (now.0.saturating_sub(li), now.1.saturating_sub(lk) + now.2.saturating_sub(lu));
                (total > 0).then(|| ((1.0 - di as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32)
            });
            self.last = Some(now);
            out
        }
    }

    pub fn ram() -> Option<f32> {
        let mut m = MemStatus { len: std::mem::size_of::<MemStatus>() as u32, load: 0, rest: [0; 7] };
        // SAFETY: MEMORYSTATUSEX with its length set.
        (unsafe { GlobalMemoryStatusEx(&mut m) } != 0).then_some(m.load as f32)
    }

    /// The primary monitor's refresh rate (DEVMODEW.dmDisplayFrequency).
    pub fn display_hz() -> Option<u32> {
        let mut dm = [0u8; 220];
        dm[68..70].copy_from_slice(&(220u16).to_ne_bytes()); // dmSize
        // SAFETY: a DEVMODEW-sized buffer with dmSize set; ENUM_CURRENT_SETTINGS.
        if unsafe { EnumDisplaySettingsW(std::ptr::null(), u32::MAX, dm.as_mut_ptr()) } == 0 {
            return None;
        }
        let hz = u32::from_ne_bytes(dm[184..188].try_into().ok()?);
        (hz > 1).then_some(hz)
    }

    /// Round trip in ms to `host` (an IPv4 address or a name), or None if it didn't answer.
    pub fn ping(host: &str) -> Option<u32> {
        use std::net::ToSocketAddrs;
        let ip = (host.trim(), 0u16).to_socket_addrs().ok()?.find_map(|a| match a.ip() {
            std::net::IpAddr::V4(v4) => Some(v4),
            _ => None,
        })?;
        let dest = u32::from_ne_bytes(ip.octets());
        let data = *b"AimJuster";
        let mut reply = [0u8; 128];
        // SAFETY: a handle from IcmpCreateFile, our own buffers and their sizes; closed after.
        unsafe {
            let h = IcmpCreateFile();
            if h == -1 || h == 0 {
                return None;
            }
            let n = IcmpSendEcho(h, dest, data.as_ptr(), data.len() as u16, std::ptr::null(), reply.as_mut_ptr(), reply.len() as u32, 900);
            IcmpCloseHandle(h);
            if n == 0 {
                return None;
            }
        }
        let status = u32::from_ne_bytes(reply[4..8].try_into().ok()?);
        let rtt = u32::from_ne_bytes(reply[8..12].try_into().ok()?);
        (status == 0).then_some(rtt)
    }

    /// GPU load: the busiest 3D engine use summed per process, from Windows' "GPU Engine"
    /// performance counters (what Task Manager shows).
    pub struct Gpu {
        query: isize,
        counter: isize,
    }
    impl Gpu {
        pub fn open() -> Option<Gpu> {
            let path: Vec<u16> = "\\GPU Engine(*engtype_3D)\\Utilization Percentage".encode_utf16().chain([0]).collect();
            let (mut q, mut c) = (0isize, 0isize);
            // SAFETY: PDH query and counter handles we own; closed in Drop.
            unsafe {
                if PdhOpenQueryW(std::ptr::null(), 0, &mut q) != 0 {
                    return None;
                }
                if PdhAddEnglishCounterW(q, path.as_ptr(), 0, &mut c) != 0 {
                    PdhCloseQuery(q);
                    return None;
                }
                PdhCollectQueryData(q);
            }
            Some(Gpu { query: q, counter: c })
        }
        pub fn sample(&mut self) -> Option<f32> {
            const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
            const PDH_MORE_DATA: u32 = 0x8000_07D2;
            // SAFETY: two-call pattern: ask for the size, then fill a buffer of that size.
            unsafe {
                if PdhCollectQueryData(self.query) != 0 {
                    return None;
                }
                let (mut size, mut count) = (0u32, 0u32);
                let r = PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, std::ptr::null_mut());
                if r != PDH_MORE_DATA || size == 0 {
                    return None;
                }
                let mut buf = vec![0u8; size as usize];
                if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, buf.as_mut_ptr()) != 0 {
                    return None;
                }
                // PDH_FMT_COUNTERVALUE_ITEM_W: name pointer (8), CStatus (4) + pad (4), double (8).
                let mut total = 0.0f64;
                for i in 0..count as usize {
                    let off = i * 24;
                    if let Some(b) = buf.get(off + 16..off + 24) {
                        let status = u32::from_ne_bytes(buf[off + 8..off + 12].try_into().unwrap());
                        if status == 0 || status == 1 {
                            total += f64::from_ne_bytes(b.try_into().unwrap());
                        }
                    }
                }
                Some(total.clamp(0.0, 100.0) as f32)
            }
        }
    }
    /// NVIDIA's NVML (nvml.dll, installed with the NVIDIA driver), loaded at runtime: GPU
    /// temperature and load of the first GPU. Absent on AMD / Intel graphics.
    pub struct Nvml {
        dev: usize,
        temp: unsafe extern "C" fn(usize, u32, *mut u32) -> u32,
        util: unsafe extern "C" fn(usize, *mut [u32; 2]) -> u32,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(name: *const u16) -> isize;
        fn GetProcAddress(m: isize, name: *const u8) -> *const core::ffi::c_void;
    }
    impl Nvml {
        pub fn open() -> Option<Nvml> {
            let paths = ["nvml.dll".to_string(), r"C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll".to_string()];
            // SAFETY: loading NVIDIA's documented library and calling its documented functions.
            unsafe {
                for p in paths {
                    let w: Vec<u16> = p.encode_utf16().chain([0]).collect();
                    let m = LoadLibraryW(w.as_ptr());
                    if m == 0 {
                        continue;
                    }
                    let init = GetProcAddress(m, b"nvmlInit_v2\0".as_ptr());
                    let handle = GetProcAddress(m, b"nvmlDeviceGetHandleByIndex_v2\0".as_ptr());
                    let temp = GetProcAddress(m, b"nvmlDeviceGetTemperature\0".as_ptr());
                    let util = GetProcAddress(m, b"nvmlDeviceGetUtilizationRates\0".as_ptr());
                    if init.is_null() || handle.is_null() || temp.is_null() || util.is_null() {
                        continue;
                    }
                    let init: unsafe extern "C" fn() -> u32 = std::mem::transmute(init);
                    let handle: unsafe extern "C" fn(u32, *mut usize) -> u32 = std::mem::transmute(handle);
                    if init() != 0 {
                        continue;
                    }
                    let mut dev = 0usize;
                    if handle(0, &mut dev) != 0 {
                        continue;
                    }
                    return Some(Nvml { dev, temp: std::mem::transmute(temp), util: std::mem::transmute(util) });
                }
            }
            None
        }
        /// (temperature °C, load %).
        pub fn sample(&self) -> (Option<u32>, Option<f32>) {
            let (mut t, mut u) = (0u32, [0u32; 2]);
            // SAFETY: the device handle NVML gave us and our own out-parameters.
            unsafe {
                let temp = ((self.temp)(self.dev, 0, &mut t) == 0).then_some(t);
                let util = ((self.util)(self.dev, &mut u) == 0).then_some(u[0] as f32);
                (temp, util)
            }
        }
    }

    /// Windows' ACPI thermal zones ("\Thermal Zone Information(*)\Temperature", in kelvin): a
    /// motherboard / CPU-area temperature where the PC exposes one.
    pub struct Thermal {
        query: isize,
        counter: isize,
    }
    impl Thermal {
        pub fn open() -> Option<Thermal> {
            let path: Vec<u16> = "\\Thermal Zone Information(*)\\Temperature".encode_utf16().chain([0]).collect();
            let (mut q, mut c) = (0isize, 0isize);
            // SAFETY: as for Gpu::open.
            unsafe {
                if PdhOpenQueryW(std::ptr::null(), 0, &mut q) != 0 {
                    return None;
                }
                if PdhAddEnglishCounterW(q, path.as_ptr(), 0, &mut c) != 0 {
                    PdhCloseQuery(q);
                    return None;
                }
                PdhCollectQueryData(q);
            }
            Some(Thermal { query: q, counter: c })
        }
        pub fn sample(&mut self) -> Option<f32> {
            const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
            const PDH_MORE_DATA: u32 = 0x8000_07D2;
            // SAFETY: as for Gpu::sample.
            unsafe {
                if PdhCollectQueryData(self.query) != 0 {
                    return None;
                }
                let (mut size, mut count) = (0u32, 0u32);
                if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, std::ptr::null_mut()) != PDH_MORE_DATA || size == 0 {
                    return None;
                }
                let mut buf = vec![0u8; size as usize];
                if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, buf.as_mut_ptr()) != 0 {
                    return None;
                }
                let mut hottest: Option<f64> = None;
                for i in 0..count as usize {
                    let off = i * 24;
                    if let Some(b) = buf.get(off + 16..off + 24) {
                        let k = f64::from_ne_bytes(b.try_into().unwrap());
                        if k > 200.0 && k < 400.0 {
                            hottest = Some(hottest.map_or(k, |h: f64| h.max(k)));
                        }
                    }
                }
                hottest.map(|k| (k - 273.15) as f32)
            }
        }
    }
    impl Drop for Thermal {
        fn drop(&mut self) {
            // SAFETY: closing our own query.
            unsafe { PdhCloseQuery(self.query) };
        }
    }

    impl Drop for Gpu {
        fn drop(&mut self) {
            // SAFETY: closing our own query.
            unsafe { PdhCloseQuery(self.query) };
        }
    }
}

#[cfg(not(windows))]
mod win {
    #[derive(Default)]
    pub struct Cpu;
    impl Cpu {
        pub fn sample(&mut self) -> Option<f32> {
            None
        }
    }
    pub struct Gpu;
    impl Gpu {
        pub fn open() -> Option<Gpu> {
            None
        }
        pub fn sample(&mut self) -> Option<f32> {
            None
        }
    }
    pub fn ram() -> Option<f32> {
        None
    }
    pub fn display_hz() -> Option<u32> {
        None
    }
    pub fn ping(_h: &str) -> Option<u32> {
        None
    }
    pub struct Nvml;
    impl Nvml {
        pub fn open() -> Option<Nvml> {
            None
        }
        pub fn sample(&self) -> (Option<u32>, Option<f32>) {
            (None, None)
        }
    }
    pub struct Thermal;
    impl Thermal {
        pub fn open() -> Option<Thermal> {
            None
        }
        pub fn sample(&mut self) -> Option<f32> {
            None
        }
    }
}

/// `--stats-check`: read every number twice, one second apart (no ping unless a host is given).
pub fn stats_check(host: Option<String>) -> String {
    let s = SysStats::start(host.clone());
    std::thread::sleep(std::time::Duration::from_millis(2300));
    let n = s.now();
    drop(s);
    format!(
        "CPU {:?} %, RAM {:?} %, GPU {:?} %, GPU temp {:?} °C, CPU-area temp {:?} °C, display {:?} Hz, ping {} {:?} ms{}",
        n.cpu.map(|v| v.round()),
        n.ram,
        n.gpu.map(|v| v.round()),
        n.gpu_temp,
        n.cpu_temp.map(|v| v.round()),
        n.display_hz,
        host.unwrap_or_else(|| "(off)".into()),
        n.ping_ms,
        if n.ping_failed { " (no answer)" } else { "" }
    )
}
