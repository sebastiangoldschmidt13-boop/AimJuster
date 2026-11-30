// SPDX-License-Identifier: MIT
//! AimJuster: directional mouse-sensitivity calibration.
//!
//! It measures where your flicks land in every direction, fits the profile that cancels your
//! steady overshoot, and exports it to places that need no background app: the Raw Accel driver,
//! your mouse's own X/Y DPI, or a game's vertical setting.

pub mod core;

pub use core::profile::{Profile, V2};

pub const APP_NAME: &str = "AimJuster";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Made by.
pub const AUTHOR: &str = "FrDevSpeefe";
/// The project page (from Cargo.toml's `repository`).
pub const REPO_URL: &str = env!("CARGO_PKG_REPOSITORY");
/// Support the developer (4Fund).
pub const DONATE_URL: &str = "https://4fund.com/6etmng";
/// The developer's socials.
pub const SOCIALS_URL: &str = "https://linktr.ee/FrSpeefe";
/// The AimJuster Discord server.
pub const DISCORD_URL: &str = "https://discord.com/invite/4K9pHzcAfx";
