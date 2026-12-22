// SPDX-License-Identifier: MIT
//! Accounts (Supabase Auth): create an account (username, email, password), sign in with email
//! and password, stay signed in, sign out, reset a forgotten password.
//!
//! Security:
//! - Passwords go straight to Supabase Auth over HTTPS and are never stored. Fields are cleared
//!   right after sending.
//! - Requests run through the system's curl with everything (address, headers, body) handed over
//!   on standard input (`curl -K -`), so no token or password ever appears on a command line
//!   other programs could read.
//! - The saved sign-in (a refresh token) sits in `account.json`. On Windows it's encrypted with
//!   DPAPI for this Windows user only; other systems keep it in the user's data folder.
//! - The app only holds the project's publishable key. The database's row rules decide what
//!   anyone may read or write (see supabase/migrations).

use aimjuster::core::store;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const URL: &str = "https://hshcssiwdpkprootjzzu.supabase.co";
/// Publishable (public) key: safe to ship, it only allows what the row rules allow.
pub const KEY: &str = "sb_publishable_hsUW9R8i2vL7MqTOn73z-w_K4QtkIq1";

/// The signed-in player (kept in memory; the refresh token is saved encrypted).
#[derive(Debug, Clone, Default)]
pub struct Session {
    pub user_id: String,
    pub username: String,
    pub email: String,
    pub access_token: String,
    pub refresh_token: String,
    /// Seconds on the app clock when the access token runs out.
    pub expires_at: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct SavedAccount {
    user_id: String,
    username: String,
    email: String,
    /// Hex. Windows: DPAPI-protected bytes; elsewhere the token itself.
    refresh: String,
    protected: bool,
}

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r"))
}

/// One HTTPS request to the project: (status, body). `bearer` is a signed-in player's token.
pub fn request(method: &str, path: &str, bearer: Option<&str>, body: Option<&serde_json::Value>) -> Result<(u16, String), String> {
    use std::io::Write;
    let mut cfg = String::new();
    cfg.push_str(&format!("url = {}\n", quote(&format!("{URL}{path}"))));
    cfg.push_str(&format!("request = {}\n", quote(method)));
    cfg.push_str(&format!("header = {}\n", quote(&format!("apikey: {KEY}"))));
    cfg.push_str(&format!("header = {}\n", quote("User-Agent: AimJuster")));
    if let Some(t) = bearer {
        cfg.push_str(&format!("header = {}\n", quote(&format!("Authorization: Bearer {t}"))));
    }
    if let Some(b) = body {
        cfg.push_str(&format!("header = {}\n", quote("Content-Type: application/json")));
        cfg.push_str(&format!("data-binary = {}\n", quote(&b.to_string())));
    }
    cfg.push_str("silent\nshow-error\nmax-time = 20\nwrite-out = \"\\n%{http_code}\"\n");
    let mut cmd = std::process::Command::new(curl_path());
    cmd.args(["-q", "-K", "-"]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    let mut child = cmd.spawn().map_err(|e| format!("curl didn't start ({e})"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(cfg.as_bytes()).map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let (body, code) = text.rsplit_once('\n').unwrap_or(("", text.as_str()));
    let code: u16 = code.trim().parse().unwrap_or(0);
    if code == 0 {
        return Err(format!("Couldn't reach the AimJuster server: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok((code, body.to_string()))
}

/// Windows' own curl (never one planted next to a portable copy); `curl` elsewhere.
pub fn curl_path() -> std::path::PathBuf {
    #[cfg(windows)]
    {
        let win = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let p = std::path::Path::new(&win).join("System32").join("curl.exe");
        if p.exists() {
            return p;
        }
    }
    std::path::PathBuf::from("curl")
}

/// The readable part of a server error answer.
pub fn error_text(body: &str) -> String {
    err_text(body)
}

fn err_text(body: &str) -> String {
    let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    for k in ["msg", "error_description", "message", "error"] {
        if let Some(s) = v.get(k).and_then(|x| x.as_str()) {
            return s.to_string();
        }
    }
    "Something went wrong on the server.".into()
}

pub fn valid_username(u: &str) -> bool {
    (3..=20).contains(&u.len()) && u.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub fn valid_email(e: &str) -> bool {
    let e = e.trim();
    match e.split_once('@') {
        Some((a, b)) => !a.is_empty() && b.contains('.') && !b.starts_with('.') && !b.ends_with('.') && !e.contains(' ') && e.len() <= 254,
        None => false,
    }
}

/// A short reason the password is too weak, or None if it's fine.
pub fn password_problem(p: &str, username: &str) -> Option<&'static str> {
    if p.chars().count() < 8 {
        return Some("At least 8 characters");
    }
    if p.chars().count() > 72 {
        return Some("At most 72 characters");
    }
    if !username.is_empty() && p.to_lowercase().contains(&username.to_lowercase()) {
        return Some("Don't put your username in your password");
    }
    let kinds = [p.chars().any(|c| c.is_ascii_lowercase()), p.chars().any(|c| c.is_ascii_uppercase()), p.chars().any(|c| c.is_ascii_digit()), p.chars().any(|c| !c.is_ascii_alphanumeric())];
    if kinds.iter().filter(|k| **k).count() < 2 {
        return Some("Mix letters with numbers or symbols");
    }
    None
}

/// Is this username free? (Profiles are public, so this is an ordinary read.)
pub fn username_free(u: &str) -> Result<bool, String> {
    let (code, body) = request("GET", &format!("/rest/v1/profiles?select=id&username=eq.{u}"), None, None)?;
    if code != 200 {
        return Err(err_text(&body));
    }
    Ok(body.trim() == "[]")
}

/// Create an account. Supabase sends a confirmation link to the email.
pub fn sign_up(username: &str, email: &str, password: &str) -> Result<(), String> {
    if !valid_username(username) {
        return Err("Usernames are 3-20 letters, numbers or _".into());
    }
    if !username_free(username)? {
        return Err(format!("{username} is taken. Try another name."));
    }
    let body = serde_json::json!({ "email": email.trim(), "password": password, "data": { "username": username } });
    let (code, resp) = request("POST", "/auth/v1/signup", None, Some(&body))?;
    match code {
        200 | 201 => Ok(()),
        _ => {
            let t = err_text(&resp);
            Err(if t.contains("Database error") { "That username was just taken. Try another name.".into() } else if t.to_lowercase().contains("already registered") { "That email already has an account. Sign in instead.".into() } else { t })
        }
    }
}

fn session_from(v: &serde_json::Value, now: f64) -> Option<Session> {
    let user = v.get("user")?;
    Some(Session {
        user_id: user.get("id")?.as_str()?.to_string(),
        username: user.pointer("/user_metadata/username").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        email: user.get("email").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        access_token: v.get("access_token")?.as_str()?.to_string(),
        refresh_token: v.get("refresh_token")?.as_str()?.to_string(),
        expires_at: now + v.get("expires_in").and_then(|x| x.as_f64()).unwrap_or(3600.0) - 60.0,
    })
}

pub fn sign_in(email: &str, password: &str, now: f64) -> Result<Session, String> {
    let body = serde_json::json!({ "email": email.trim(), "password": password });
    let (code, resp) = request("POST", "/auth/v1/token?grant_type=password", None, Some(&body))?;
    if code != 200 {
        let t = err_text(&resp);
        return Err(if t.to_lowercase().contains("not confirmed") { "Confirm your email first: open the link we sent you.".into() } else if t.to_lowercase().contains("invalid") { "Wrong email or password.".into() } else { t });
    }
    let v: serde_json::Value = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
    session_from(&v, now).ok_or_else(|| "The server's answer was incomplete.".into())
}

/// A fresh access token (Supabase hands out a new refresh token each time; it must be saved).
pub fn refresh(refresh_token: &str, now: f64) -> Result<Session, String> {
    let body = serde_json::json!({ "refresh_token": refresh_token });
    let (code, resp) = request("POST", "/auth/v1/token?grant_type=refresh_token", None, Some(&body))?;
    if code != 200 {
        return Err(err_text(&resp));
    }
    let v: serde_json::Value = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
    session_from(&v, now).ok_or_else(|| "The server's answer was incomplete.".into())
}

/// Upload a profile picture to the player's own folder in the "profile-media" bucket and return
/// its public address. `name` is a plain file name; the file goes through a temporary copy so its
/// bytes never pass through the command line.
pub fn upload_media(user_id: &str, name: &str, bytes: &[u8], mime: &str, token: &str) -> Result<String, String> {
    upload_to("profile-media", user_id, name, bytes, mime, token)
}

/// Upload into a public bucket under the player's own folder ("chat-media" or "profile-media");
/// returns the public address.
pub fn upload_to(bucket: &str, user_id: &str, name: &str, bytes: &[u8], mime: &str, token: &str) -> Result<String, String> {
    use std::io::Write;
    if !matches!(bucket, "profile-media" | "chat-media") {
        return Err("bad bucket".into());
    }
    if !super::profile::is_uuid(user_id) || name.contains(['/', '\\', ':']) || name.contains("..") || name.is_empty() {
        return Err("bad file name".into());
    }
    let tmp = std::env::temp_dir().join(format!("aimjuster-upload-{}-{name}", std::process::id()));
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    let object = format!("{bucket}/{user_id}/{name}");
    let mut cfg = String::new();
    cfg.push_str(&format!("url = {}\n", quote(&format!("{URL}/storage/v1/object/{object}"))));
    cfg.push_str("request = \"POST\"\n");
    for h in [format!("apikey: {KEY}"), format!("Authorization: Bearer {token}"), format!("Content-Type: {mime}"), "x-upsert: true".to_string(), "User-Agent: AimJuster".to_string()] {
        cfg.push_str(&format!("header = {}\n", quote(&h)));
    }
    cfg.push_str(&format!("data-binary = {}\n", quote(&format!("@{}", tmp.display()))));
    cfg.push_str("silent\nshow-error\nmax-time = 60\nwrite-out = \"\\n%{http_code}\"\n");
    let mut cmd = std::process::Command::new(curl_path());
    cmd.args(["-q", "-K", "-"]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let result = (|| {
        let mut child = cmd.spawn().map_err(|e| format!("curl didn't start ({e})"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(cfg.as_bytes()).map_err(|e| e.to_string())?;
        }
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let (body, code) = text.rsplit_once('\n').unwrap_or(("", text.as_str()));
        match code.trim().parse::<u16>().unwrap_or(0) {
            200 | 201 => Ok(format!("{URL}/storage/v1/object/public/{object}")),
            0 => Err(format!("Couldn't reach the AimJuster server: {}", String::from_utf8_lossy(&out.stderr).trim())),
            c => Err(format!("upload refused ({c}): {}", err_text(body))),
        }
    })();
    let _ = std::fs::remove_file(&tmp);
    result
}

/// Download a profile picture, only from AimJuster's own picture storage (max 3 MB).
pub fn download_media(url: &str) -> Result<Vec<u8>, String> {
    let profile = format!("{URL}/storage/v1/object/public/profile-media/");
    let chat = format!("{URL}/storage/v1/object/public/chat-media/");
    if !(url.starts_with(&profile) || url.starts_with(&chat)) || url.contains("..") || url.len() > 300 {
        return Err("not an AimJuster picture".into());
    }
    let max = if url.starts_with(&chat) { 8_388_608 } else { 3_145_728 };
    // A name per address (several chat pictures can download at once).
    let h = url.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    let tmp = std::env::temp_dir().join(format!("aimjuster-download-{}-{h:016x}", std::process::id()));
    let cfg = format!("url = {}\noutput = {}\nsilent\nshow-error\nfail\nmax-time = 40\nmax-filesize = {max}\n", quote(url), quote(&tmp.display().to_string()));
    let mut cmd = std::process::Command::new(curl_path());
    cmd.args(["-q", "-K", "-"]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| format!("curl didn't start ({e})"))?;
    {
        use std::io::Write;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(cfg.as_bytes()).map_err(|e| e.to_string())?;
        }
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let r = if out.status.success() { std::fs::read(&tmp).map_err(|e| e.to_string()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) };
    let _ = std::fs::remove_file(&tmp);
    r
}

/// Change your username (server rules: 3-20 letters, numbers or _, not taken, every 30 days).
pub fn change_username(new_name: &str, token: &str) -> Result<String, String> {
    match request("POST", "/rest/v1/rpc/change_username", Some(token), Some(&serde_json::json!({ "new_name": new_name.trim() }))) {
        Ok((200, body)) => Ok(serde_json::from_str::<String>(&body).unwrap_or_else(|_| new_name.trim().to_string())),
        Ok((_, body)) => Err(err_text(&body)),
        Err(e) => Err(e),
    }
}

/// Is this signed-in account on the server's admin list? (false on any error.)
pub fn is_admin(access_token: &str) -> bool {
    matches!(request("POST", "/rest/v1/rpc/admin_check", Some(access_token), Some(&serde_json::json!({}))), Ok((200, body)) if body.trim() == "true")
}

/// Where AimJuster Admin is installed on the owner's PC (it is never shipped with AimJuster).
pub fn admin_app() -> Option<std::path::PathBuf> {
    let p = dirs::data_local_dir()?.join("Programs").join("AimJuster-Admin").join("AimJuster-Admin.exe");
    p.exists().then_some(p)
}

pub fn sign_out(access_token: &str) {
    let _ = request("POST", "/auth/v1/logout", Some(access_token), None);
}

/// Delete the signed-in account for good: first the player's own files (Storage only lets the API
/// remove them), then the account with everything linked to it.
pub fn delete_account(user_id: &str, token: &str) -> Result<(), String> {
    if !super::profile::is_uuid(user_id) {
        return Err("bad account".into());
    }
    for bucket in ["chat-media", "profile-media"] {
        // 100 at a time; the cap only stops an endless loop.
        for _ in 0..200 {
            let list = serde_json::json!({ "prefix": user_id, "limit": 100, "offset": 0 });
            let (code, body) = request("POST", &format!("/storage/v1/object/list/{bucket}"), Some(token), Some(&list))?;
            if code != 200 {
                return Err(err_text(&body));
            }
            let files = own_files(&body, user_id);
            if files.is_empty() {
                break;
            }
            let (code, body) = request("DELETE", &format!("/storage/v1/object/{bucket}"), Some(token), Some(&serde_json::json!({ "prefixes": files })))?;
            if code != 200 {
                return Err(err_text(&body));
            }
        }
    }
    match request("POST", "/rest/v1/rpc/delete_my_account", Some(token), Some(&serde_json::json!({})))? {
        (200 | 204, _) => Ok(()),
        (_, body) => Err(err_text(&body)),
    }
}

/// The paths in a Storage list answer, inside the player's own folder.
fn own_files(list: &str, user_id: &str) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(list).unwrap_or_default();
    v.as_array().map(|a| a.iter().filter_map(|f| f["name"].as_str()).map(|n| format!("{user_id}/{n}")).collect()).unwrap_or_default()
}

/// Send a password-reset email.
pub fn reset_password(email: &str) -> Result<(), String> {
    let (code, resp) = request("POST", "/auth/v1/recover", None, Some(&serde_json::json!({ "email": email.trim() })))?;
    if code == 200 {
        Ok(())
    } else {
        Err(err_text(&resp))
    }
}

// ------------------------------------------------------------------ saved sign-in

fn account_file(dir: &Path) -> std::path::PathBuf {
    dir.join("account.json")
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

#[cfg(windows)]
mod dpapi {
    #[repr(C)]
    struct Blob {
        cb: u32,
        pb: *mut u8,
    }
    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(input: *const Blob, descr: *const u16, entropy: *const Blob, reserved: *mut core::ffi::c_void, prompt: *mut core::ffi::c_void, flags: u32, out: *mut Blob) -> i32;
        fn CryptUnprotectData(input: *const Blob, descr: *mut *mut u16, entropy: *const Blob, reserved: *mut core::ffi::c_void, prompt: *mut core::ffi::c_void, flags: u32, out: *mut Blob) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    }
    const UI_FORBIDDEN: u32 = 0x1;

    fn call(data: &[u8], protect: bool) -> Option<Vec<u8>> {
        let input = Blob { cb: data.len() as u32, pb: data.as_ptr() as *mut u8 };
        let mut out = Blob { cb: 0, pb: std::ptr::null_mut() };
        // SAFETY: documented DPAPI calls; the output buffer is copied, then freed with LocalFree.
        unsafe {
            let ok = if protect {
                CryptProtectData(&input, std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), UI_FORBIDDEN, &mut out)
            } else {
                CryptUnprotectData(&input, std::ptr::null_mut(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), UI_FORBIDDEN, &mut out)
            };
            if ok == 0 || out.pb.is_null() {
                return None;
            }
            let v = std::slice::from_raw_parts(out.pb, out.cb as usize).to_vec();
            LocalFree(out.pb as *mut core::ffi::c_void);
            Some(v)
        }
    }
    pub fn protect(d: &[u8]) -> Option<Vec<u8>> {
        call(d, true)
    }
    pub fn unprotect(d: &[u8]) -> Option<Vec<u8>> {
        call(d, false)
    }
}

/// Keep the sign-in for next time (the refresh token, encrypted on Windows).
pub fn save(dir: &Path, s: &Session) -> Result<(), String> {
    #[cfg(windows)]
    let (refresh, protected) = (hex(&dpapi::protect(s.refresh_token.as_bytes()).ok_or("Windows couldn't protect the sign-in")?), true);
    #[cfg(not(windows))]
    let (refresh, protected) = (hex(s.refresh_token.as_bytes()), false);
    let path = account_file(dir);
    store::write_json(&path, &SavedAccount { user_id: s.user_id.clone(), username: s.username.clone(), email: s.email.clone(), refresh, protected })?;
    // Elsewhere than Windows there's no DPAPI: at least only this user may read the file.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// The saved sign-in: (username, email, refresh token), if any.
pub fn load(dir: &Path) -> Option<(String, String, String)> {
    let a: SavedAccount = store::read_json_pub(&account_file(dir))?;
    let bytes = unhex(&a.refresh)?;
    #[cfg(windows)]
    let bytes = if a.protected { dpapi::unprotect(&bytes)? } else { bytes };
    Some((a.username, a.email, String::from_utf8(bytes).ok()?))
}

/// Forget the saved sign-in (and its backup copy).
pub fn forget(dir: &Path) {
    let f = account_file(dir);
    let _ = std::fs::remove_file(&f);
    let _ = std::fs::remove_file(f.with_extension("json.bak"));
}

/// `--online-check`: talk to the real server the way the app does. Without a test login it
/// checks reading and a refused sign-in; with AJ_TEST_EMAIL / AJ_TEST_PASSWORD (a confirmed test
/// player) it signs in, refreshes, reads its profile, tries to cheat its counters, edits its bio
/// and signs out. Returns the exit code (0 = all passed).
pub fn self_check() -> i32 {
    let mut fails = 0;
    let mut check = |name: &str, ok: bool, detail: String| {
        println!("{} {name}{}", if ok { "ok  " } else { "FAIL" }, if detail.is_empty() { String::new() } else { format!(": {detail}") });
        if !ok {
            fails += 1;
        }
    };
    match username_free("nobody_has_this_name_x") {
        Ok(free) => check("read profiles (username free)", free, String::new()),
        Err(e) => check("read profiles (username free)", false, e),
    }
    match sign_in("not-an-account@example.com", "wrong-password-1", 0.0) {
        Err(e) => check("wrong password refused", e.contains("Wrong"), e),
        Ok(_) => check("wrong password refused", false, "signed in?!".into()),
    }
    if let (Ok(email), Ok(pw)) = (std::env::var("AJ_TEST_EMAIL"), std::env::var("AJ_TEST_PASSWORD")) {
        match sign_in(&email, &pw, 0.0) {
            Ok(s) => {
                check("sign in", !s.access_token.is_empty() && !s.username.is_empty(), format!("as {}", s.username));
                let fresh = refresh(&s.refresh_token, 0.0);
                check("refresh (new token handed out)", fresh.as_ref().map(|f| f.refresh_token != s.refresh_token).unwrap_or(false), fresh.as_ref().err().cloned().unwrap_or_default());
                let s = fresh.unwrap_or(s);
                let path = format!("/rest/v1/profiles?id=eq.{}", s.user_id);
                let (code, body) = request("GET", &format!("{path}&select=username,profile_views"), Some(&s.access_token), None).unwrap_or((0, String::new()));
                check("read own profile", code == 200 && body.contains(&s.username), format!("HTTP {code}"));
                let (code, _) = request("PATCH", &path, Some(&s.access_token), Some(&serde_json::json!({ "profile_views": 9999 }))).unwrap_or((0, String::new()));
                check("can't change own view counter", code == 401 || code == 403, format!("HTTP {code}"));
                let (code, _) = request("PATCH", &path, Some(&s.access_token), Some(&serde_json::json!({ "bio": "online check" }))).unwrap_or((0, String::new()));
                check("edit own bio", code == 204 || code == 200, format!("HTTP {code}"));
                let (code, _) = request("POST", "/rest/v1/scores", Some(&s.access_token), Some(&serde_json::json!({ "user_id": s.user_id, "round_id": "00000000-0000-0000-0000-000000000000", "scenario": "x", "score": 999, "stars": 3 }))).unwrap_or((0, String::new()));
                check("can't write a score", code == 401 || code == 403, format!("HTTP {code}"));
                sign_out(&s.access_token);
                let after = refresh(&s.refresh_token, 0.0);
                check("signed out (old sign-in no longer works)", after.is_err(), String::new());
            }
            Err(e) => check("sign in", false, e),
        }
    } else {
        println!("(no AJ_TEST_EMAIL / AJ_TEST_PASSWORD: sign-in steps skipped)");
    }
    println!("{}", if fails == 0 { "ONLINE CHECK PASS" } else { "ONLINE CHECK FAIL" });
    i32::from(fails > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_files_stay_in_the_players_folder() {
        let id = "11111111-2222-3333-4444-555555555555";
        assert_eq!(own_files(r#"[{"name":"a.png","id":"x"},{"name":"b.mp4"}]"#, id), vec![format!("{id}/a.png"), format!("{id}/b.mp4")]);
        assert!(own_files("[]", id).is_empty() && own_files("nonsense", id).is_empty());
        assert!(delete_account("../other", "t").is_err());
    }

    #[test]
    fn checks_names_emails_and_passwords() {
        assert!(valid_username("Ace_99") && !valid_username("ab") && !valid_username("bad name") && !valid_username("x!y"));
        assert!(valid_email("a@b.co") && !valid_email("a@b") && !valid_email("@b.co") && !valid_email("a b@c.de"));
        assert!(password_problem("short1", "").is_some());
        assert!(password_problem("allletters", "").is_some());
        assert!(password_problem("MyName123", "myname").is_some());
        assert!(password_problem("flick-2026!", "ace").is_none());
    }

    #[test]
    fn config_quoting_survives_json() {
        let j = serde_json::json!({ "password": "a\"b\\c" }).to_string();
        let q = quote(&j);
        assert!(q.starts_with('"') && q.ends_with('"'));
        assert!(q.contains("\\\\\\\\") || q.contains("\\\\"), "backslashes doubled");
        assert!(!q[1..q.len() - 1].replace("\\\"", "").contains('"'), "every inner quote escaped");
    }

    #[test]
    fn saved_sign_in_round_trips() {
        let dir = std::env::temp_dir().join(format!("aj-acct-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let s = Session { user_id: "u1".into(), username: "Ace".into(), email: "a@b.co".into(), refresh_token: "secret-refresh".into(), ..Default::default() };
        save(&dir, &s).unwrap();
        let raw = std::fs::read_to_string(dir.join("account.json")).unwrap();
        assert!(!raw.contains("secret-refresh"), "the token is never stored as plain text");
        assert_eq!(load(&dir).unwrap(), ("Ace".into(), "a@b.co".into(), "secret-refresh".into()));
        forget(&dir);
        assert!(load(&dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
