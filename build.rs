// SPDX-License-Identifier: MIT
//! Embeds the icon and version info into AimJuster.exe (Windows, GNU toolchain via windres).
//! If windres isn't available the build still works, just without the embedded icon.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/aimjuster.rc");
    println!("cargo:rerun-if-changed=assets/aimjuster.ico");
    let target = std::env::var("TARGET").unwrap_or_default();
    if !target.contains("windows") {
        return;
    }
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let rc = manifest_dir.join("assets").join("aimjuster.rc");
    if !rc.exists() || !manifest_dir.join("assets").join("aimjuster.ico").exists() {
        println!("cargo:warning=assets/aimjuster.ico missing: run `aimjuster --write-icon assets` once");
        return;
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("aimjuster_res.o");
    if target.contains("gnu") {
        let status = Command::new("windres")
            .current_dir(manifest_dir.join("assets"))
            .args(["aimjuster.rc", "-O", "coff", "-o"])
            .arg(&out)
            .status();
        match status {
            Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", out.display()),
            _ => println!("cargo:warning=windres failed or not found; building without the embedded icon"),
        }
    }
}
