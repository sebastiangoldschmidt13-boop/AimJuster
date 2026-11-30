// SPDX-License-Identifier: MIT
//! AimJuster Driver files carried inside AimJuster.exe (Windows), so the one-click install puts
//! them next to the installed program: `<install folder>\driver\` with ajdrv.sys, its install /
//! uninstall / test-signing scripts and the readme. Writing the files installs nothing: loading a
//! driver is a separate step the player starts (administrator, and a signature Windows accepts).

use std::path::{Path, PathBuf};

/// The built driver, when the build found one (`driver\build\ajdrv.sys`, see build.rs).
#[cfg(aj_driver)]
const SYS: Option<&[u8]> = Some(include_bytes!("../../driver/build/ajdrv.sys"));
#[cfg(not(aj_driver))]
const SYS: Option<&[u8]> = None;

const FILES: [(&str, &str); 4] = [
    ("install.ps1", include_str!("../../driver/install.ps1")),
    ("uninstall.ps1", include_str!("../../driver/uninstall.ps1")),
    ("sign-test.ps1", include_str!("../../driver/sign-test.ps1")),
    ("README.md", include_str!("../../driver/README.md")),
];

/// Does this AimJuster carry the driver?
pub fn bundled() -> bool {
    SYS.is_some()
}

/// The driver folder beside the installed AimJuster.
pub fn folder() -> PathBuf {
    super::setup::install_dir().join("driver")
}

/// Write the driver files into `<dir>\driver` (replacing older ones) and return that folder.
pub fn write_to(dir: &Path) -> Result<PathBuf, String> {
    let Some(sys) = SYS else {
        return Err("This AimJuster was built without the driver.".into());
    };
    let d = dir.join("driver");
    std::fs::create_dir_all(&d).map_err(|e| format!("Couldn't create {}: {e}", d.display()))?;
    let write = |name: &str, bytes: &[u8]| std::fs::write(d.join(name), bytes).map_err(|e| format!("Couldn't write {name}: {e}"));
    write("ajdrv.sys", sys)?;
    for (name, text) in FILES {
        write(name, text.as_bytes())?;
    }
    write("version.txt", aimjuster::APP_VERSION.as_bytes())?;
    Ok(d)
}

/// After an install or update: refresh the installed driver files if they're missing or from
/// another version. Quiet: a failure only means the folder stays as it was.
pub fn ensure_installed() {
    if !bundled() || !super::setup::running_installed() {
        return;
    }
    let d = folder();
    let current = std::fs::read_to_string(d.join("version.txt")).unwrap_or_default();
    if current.trim() != aimjuster::APP_VERSION || !d.join("ajdrv.sys").is_file() {
        let _ = write_to(&super::setup::install_dir());
    }
}

/// Run one of the driver's scripts as administrator in a visible PowerShell window, so you see
/// what it does and its safety checks (Windows asks for permission first).
pub fn run_script(name: &str) -> Result<(), String> {
    let d = folder();
    let script = d.join(name);
    if !script.is_file() {
        return Err(format!("{} not found: install AimJuster first.", script.display()));
    }
    let q = |s: &str| format!("'{}'", s.replace('\'', "''"));
    let inner = format!("-NoProfile -ExecutionPolicy Bypass -NoExit -File \"{}\"", script.display());
    let cmd = format!("Start-Process powershell -Verb RunAs -WorkingDirectory {} -ArgumentList {}", q(&d.display().to_string()), q(&inner));
    let mut c = std::process::Command::new("powershell");
    c.args(["-NoProfile", "-Command", &cmd]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let out = c.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err("Cancelled (administrator permission wasn't given).".into())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn writes_every_driver_file() {
        if !super::bundled() {
            return; // built without driver\build\ajdrv.sys
        }
        let dir = std::env::temp_dir().join(format!("aj-drvfiles-{}", std::process::id()));
        let d = super::write_to(&dir).unwrap();
        for f in ["ajdrv.sys", "install.ps1", "uninstall.ps1", "sign-test.ps1", "README.md", "version.txt"] {
            assert!(d.join(f).is_file(), "{f} missing");
        }
        // The installed script finds the .sys next to itself (it looks in build\ first, then here).
        assert!(super::FILES[0].1.contains("Join-Path $PSScriptRoot \"ajdrv.sys\""));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
