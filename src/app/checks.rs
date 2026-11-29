// SPDX-License-Identifier: MIT
//! "Check everything": every end-to-end check from inside the app, with a pass/fail list.
//! The same checks as the command-line ones (--selftest, --live-input-test, --keyboard-check,
//! --game-mode-check, --learn-check, --setup-check), run in a background thread. Nothing here touches the
//! player's real Raw Accel settings, shortcuts or keys: game mode and setup run in scratch folders,
//! the keyboard check uses F13-F24.

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Status {
    Pass,
    Fail,
    /// Not run (with the reason in the detail).
    Skip,
    /// Something to know, not a failure of AimJuster.
    Note,
}

#[derive(Debug, Clone)]
pub struct CheckResult {
    pub name: &'static str,
    pub status: Status,
    pub detail: String,
}

fn r(name: &'static str, status: Status, detail: impl Into<String>) -> CheckResult {
    CheckResult { name, status, detail: detail.into() }
}

/// Run everything. `keyboard_active`: the player's keyboard features are on (the keyboard check
/// would interrupt them, so it is skipped).
pub fn run_all(keyboard_active: bool) -> Vec<CheckResult> {
    let mut out = Vec::new();
    let scratch = std::env::temp_dir().join(format!("aimjuster-check-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    let _ = std::fs::create_dir_all(&scratch);

    // 1. Maths: three simulated players through the real trainer, parser and fit.
    out.push(if crate::selftest() { r("Calibration maths", Status::Pass, "Three simulated players through the real trainer, parser and fit: hidden biases recovered.") } else { r("Calibration maths", Status::Fail, "The self-test didn't recover a simulated player's bias.") });

    // Linux and macOS: the maths and how the mouse is read; everything else is Windows-only.
    if !cfg!(windows) {
        out.push(match crate::app::rawinput::RawCapture::start() {
            Ok(cap) => {
                drop(cap);
                let note = crate::app::rawinput::input_note();
                if note.starts_with("Window") {
                    r("Mouse input", Status::Note, note)
                } else {
                    r("Mouse input", Status::Pass, note)
                }
            }
            Err(e) => r("Mouse input", Status::Fail, e),
        });
        let _ = std::fs::remove_dir_all(&scratch);
        return out;
    }

    // 2. Real mouse input path (Windows raw input -> trainer).
    out.push(match crate::app::trainer::live_input_test() {
        Ok(m) => r("Mouse input", Status::Pass, m),
        Err(e) if e.contains("is running") => r("Mouse input", Status::Skip, e),
        Err(e) => r("Mouse input", Status::Fail, e),
    });

    // 3. Keyboard hook.
    out.push(if keyboard_active {
        r("Keyboard hook", Status::Skip, "Your keyboard features are on right now; turn them off for a moment to run this check.")
    } else {
        match crate::app::keyboard::keyboard_check() {
            Ok(m) => r("Keyboard hook", Status::Pass, m),
            Err(e) if e.contains("is running") => r("Keyboard hook", Status::Skip, e),
            Err(e) => r("Keyboard hook", Status::Fail, e),
        }
    });

    // 4. Game mode against a scratch Raw Accel folder (a stand-in writer).
    let gm = scratch.join("rawaccel");
    let _ = std::fs::create_dir_all(&gm);
    let sort = std::path::PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).join("System32").join("sort.exe");
    out.push(match std::fs::copy(&sort, gm.join("writer.exe")) {
        Err(e) => r("Game mode", Status::Skip, format!("Couldn't prepare the scratch folder: {e}")),
        Ok(_) => match crate::app::live::game_mode_check(&gm) {
            Ok(m) => r("Game mode", Status::Pass, m),
            Err(e) => r("Game mode", Status::Fail, e),
        },
    });

    // 4b. In-game learning: a simulated player's reports through the real learning path.
    let lc = scratch.join("learn");
    let _ = std::fs::create_dir_all(&lc);
    out.push(match std::fs::copy(&sort, lc.join("writer.exe")) {
        Err(e) => r("Learning while you play", Status::Skip, format!("Couldn't prepare the scratch folder: {e}")),
        Ok(_) => match crate::app::live::learn_check(&lc) {
            Ok(m) => r("Learning while you play", Status::Pass, m),
            Err(e) => r("Learning while you play", Status::Fail, e),
        },
    });

    // 4c. The real Raw Accel accepts everything AimJuster writes (only when its driver runs).
    let ra = crate::app::tools::rawaccel_home();
    out.push(if aimjuster::core::rawaccel::driver_status() != aimjuster::core::rawaccel::DriverStatus::Running {
        r("Raw Accel accepts AimJuster's settings", Status::Skip, "Raw Accel's driver isn't running.")
    } else if !ra.join("settings.json").is_file() {
        r("Raw Accel accepts AimJuster's settings", Status::Skip, format!("No Raw Accel settings.json in {}.", ra.display()))
    } else {
        match crate::app::tools::rawaccel_format_check(&ra) {
            Ok(m) => r("Raw Accel accepts AimJuster's settings", Status::Pass, m),
            Err(e) => r("Raw Accel accepts AimJuster's settings", Status::Fail, e),
        }
    });

    // 5. Setup (install, shortcuts, uninstall) in a scratch folder.
    out.push(match crate::app::setup::setup_check(&scratch.join("setup")) {
        Ok(m) => r("Setup and uninstall", Status::Pass, m),
        Err(e) => r("Setup and uninstall", Status::Fail, e),
    });

    // 6. Windows settings.
    let w = crate::app::winsettings::check();
    let mut issues = Vec::new();
    if w.pointer_precision {
        issues.push("\"Enhance pointer precision\" is on");
    }
    if w.sticky_shortcut || w.filter_shortcut || w.toggle_shortcut || w.sticky_on || w.filter_on {
        issues.push("Sticky/Filter/Toggle Keys shortcuts are on");
    }
    if w.system_sounds == Some(true) {
        issues.push("Windows sound effects are on");
    }
    out.push(if issues.is_empty() { r("Windows settings", Status::Pass, "No hidden acceleration, no accessibility pop-ups.") } else { r("Windows settings", Status::Note, format!("{} (fix them on the Keyboard & mouse page).", issues.join("; "))) });

    // 7. Drivers: what will carry the correction into games.
    let ra = aimjuster::core::rawaccel::driver_status() == aimjuster::core::rawaccel::DriverStatus::Running;
    let aj = aimjuster::core::ajdriver::status() == aimjuster::core::ajdriver::Status::Running;
    out.push(match (ra, aj) {
        (_, true) => r("Mouse driver", Status::Pass, "AimJuster Driver is running."),
        (true, false) => r("Mouse driver", Status::Pass, "Raw Accel's driver is running."),
        _ => r("Mouse driver", Status::Note, "No mouse driver is running yet: corrections, the flick curve and straight lines reach games only through Raw Accel or AimJuster Driver."),
    });

    let _ = std::fs::remove_dir_all(&scratch);
    out
}
