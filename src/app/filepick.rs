// SPDX-License-Identifier: MIT
//! "Choose a file" with Windows' own Open dialog, run on its own thread so the app keeps drawing
//! while it is open. Used for profile pictures and soundboard sounds. Elsewhere it isn't
//! available yet (files can be dropped on the window instead).

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};

/// Open the dialog; the answer arrives on the receiver (None = cancelled).
/// `filter` pairs are (label, "*.png;*.jpg").
pub fn open(title: &str, filter: &[(&str, &str)]) -> Receiver<Option<PathBuf>> {
    let (tx, rx) = channel();
    let title = title.to_string();
    let filter: Vec<(String, String)> = filter.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    std::thread::spawn(move || {
        let _ = tx.send(pick(&title, &filter));
    });
    rx
}

#[cfg(windows)]
fn pick(title: &str, filter: &[(String, String)]) -> Option<PathBuf> {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct OpenFileName {
        lStructSize: u32,
        hwndOwner: isize,
        hInstance: isize,
        lpstrFilter: *const u16,
        lpstrCustomFilter: *mut u16,
        nMaxCustFilter: u32,
        nFilterIndex: u32,
        lpstrFile: *mut u16,
        nMaxFile: u32,
        lpstrFileTitle: *mut u16,
        nMaxFileTitle: u32,
        lpstrInitialDir: *const u16,
        lpstrTitle: *const u16,
        Flags: u32,
        nFileOffset: u16,
        nFileExtension: u16,
        lpstrDefExt: *const u16,
        lCustData: isize,
        lpfnHook: isize,
        lpTemplateName: *const u16,
        pvReserved: *mut core::ffi::c_void,
        dwReserved: u32,
        FlagsEx: u32,
    }
    #[link(name = "comdlg32")]
    extern "system" {
        fn GetOpenFileNameW(ofn: *mut OpenFileName) -> i32;
    }
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
    const OFN_EXPLORER: u32 = 0x0008_0000;
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    // "Label\0*.a;*.b\0...\0\0"
    let mut f: Vec<u16> = Vec::new();
    for (label, pattern) in filter {
        f.extend(label.encode_utf16());
        f.push(0);
        f.extend(pattern.encode_utf16());
        f.push(0);
    }
    f.push(0);
    let title_w = wide(title);
    let mut buf = vec![0u16; 1024];
    let mut ofn = OpenFileName {
        lStructSize: std::mem::size_of::<OpenFileName>() as u32,
        hwndOwner: 0,
        hInstance: 0,
        lpstrFilter: f.as_ptr(),
        lpstrCustomFilter: std::ptr::null_mut(),
        nMaxCustFilter: 0,
        nFilterIndex: 1,
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as u32,
        lpstrFileTitle: std::ptr::null_mut(),
        nMaxFileTitle: 0,
        lpstrInitialDir: std::ptr::null(),
        lpstrTitle: title_w.as_ptr(),
        Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        nFileOffset: 0,
        nFileExtension: 0,
        lpstrDefExt: std::ptr::null(),
        lCustData: 0,
        lpfnHook: 0,
        lpTemplateName: std::ptr::null(),
        pvReserved: std::ptr::null_mut(),
        dwReserved: 0,
        FlagsEx: 0,
    };
    // SAFETY: every pointer refers to a buffer that outlives the call; the dialog writes at most
    // nMaxFile characters into `buf`.
    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..end])))
}

#[cfg(not(windows))]
fn pick(_title: &str, _filter: &[(String, String)]) -> Option<PathBuf> {
    None
}
