// SPDX-License-Identifier: MIT
//! Languages: 25, from English (US and UK) to Portuguese (Portugal and Brazil), German, Japanese
//! and more. The app's text is written in UK English; each language is a table that maps that
//! English to the translation (assets/i18n/<code>.json). Anything not in a table shows in English.
//! Only the chosen language's table is read (once). Japanese, Korean and Chinese also load a
//! Windows font for their characters, only when chosen.
//!
//! Left out on purpose: Arabic and Hindi. egui (the UI library) can't join Arabic letters or
//! shape Devanagari yet, so they would show broken.
//!
//! The translations are machine-made and not yet checked by native speakers; the language picker
//! says so.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

/// (code, name in its own language, table, CJK font files on Windows).
pub const LANGS: [(&str, &str); 25] = [
    ("en-GB", "English (UK)"),
    ("en-US", "English (US)"),
    ("pt-PT", "Português (Portugal)"),
    ("pt-BR", "Português (Brasil)"),
    ("de", "Deutsch"),
    ("es-ES", "Español (España)"),
    ("es-419", "Español (Latinoamérica)"),
    ("fr", "Français"),
    ("it", "Italiano"),
    ("nl", "Nederlands"),
    ("pl", "Polski"),
    ("tr", "Türkçe"),
    ("ru", "Русский"),
    ("uk", "Українська"),
    ("cs", "Čeština"),
    ("sv", "Svenska"),
    ("nb", "Norsk"),
    ("da", "Dansk"),
    ("fi", "Suomi"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("zh-Hans", "简体中文"),
    ("zh-Hant", "繁體中文"),
    ("id", "Bahasa Indonesia"),
    ("vi", "Tiếng Việt"),
];

macro_rules! table {
    ($c:literal) => {
        include_str!(concat!("../../assets/i18n/", $c, ".json"))
    };
}

fn source(code: &str) -> &'static str {
    match code {
        "en-US" => table!("en-US"),
        "pt-PT" => table!("pt-PT"),
        "pt-BR" => table!("pt-BR"),
        "de" => table!("de"),
        "es-ES" => table!("es-ES"),
        "es-419" => table!("es-419"),
        "fr" => table!("fr"),
        "it" => table!("it"),
        "nl" => table!("nl"),
        "pl" => table!("pl"),
        "tr" => table!("tr"),
        "ru" => table!("ru"),
        "uk" => table!("uk"),
        "cs" => table!("cs"),
        "sv" => table!("sv"),
        "nb" => table!("nb"),
        "da" => table!("da"),
        "fi" => table!("fi"),
        "ja" => table!("ja"),
        "ko" => table!("ko"),
        "zh-Hans" => table!("zh-Hans"),
        "zh-Hant" => table!("zh-Hant"),
        "id" => table!("id"),
        "vi" => table!("vi"),
        _ => "{}",
    }
}

static CURRENT: AtomicUsize = AtomicUsize::new(0);

fn tables() -> &'static [OnceLock<HashMap<String, String>>; 25] {
    static T: OnceLock<[OnceLock<HashMap<String, String>>; 25]> = OnceLock::new();
    T.get_or_init(|| std::array::from_fn(|_| OnceLock::new()))
}

/// Use this language from now on (unknown codes fall back to UK English).
pub fn set(code: &str) {
    let i = LANGS.iter().position(|l| l.0 == code).unwrap_or(0);
    CURRENT.store(i, Ordering::Relaxed);
}

pub fn current() -> &'static str {
    LANGS[CURRENT.load(Ordering::Relaxed)].0
}

/// `text` in the chosen language (the English itself if there's no translation).
pub fn t(text: &str) -> std::borrow::Cow<'_, str> {
    let i = CURRENT.load(Ordering::Relaxed);
    if i == 0 {
        return std::borrow::Cow::Borrowed(text);
    }
    let table = tables()[i].get_or_init(|| serde_json::from_str(source(LANGS[i].0)).unwrap_or_default());
    match table.get(text) {
        Some(s) if !s.is_empty() => std::borrow::Cow::Owned(s.clone()),
        _ => std::borrow::Cow::Borrowed(text),
    }
}

/// `text` in the chosen language as an owned String (fits every egui text argument).
pub fn s(text: &str) -> String {
    t(text).into_owned()
}

/// How many of the app's texts a language has (for the picker).
pub fn coverage(code: &str) -> usize {
    if code == "en-GB" {
        return usize::MAX;
    }
    serde_json::from_str::<HashMap<String, String>>(source(code)).map(|m| m.values().filter(|v| !v.is_empty()).count()).unwrap_or(0)
}

/// The name to show in a language list: its own name, except Japanese, Korean and Chinese while
/// their fonts aren't loaded (they'd show as boxes), which show their English name instead.
pub fn picker_name(code: &str) -> &'static str {
    let native = LANGS.iter().find(|l| l.0 == code).map(|l| l.1).unwrap_or("English (UK)");
    let cjk = matches!(code, "ja" | "ko" | "zh-Hans" | "zh-Hant");
    if !cjk || current() == code {
        return native;
    }
    match code {
        "ja" => "Japanese",
        "ko" => "Korean",
        "zh-Hans" => "Chinese (Simplified)",
        _ => "Chinese (Traditional)",
    }
}

/// Windows font files with the characters of Japanese, Korean or Chinese, if that's chosen.
pub fn cjk_fonts() -> &'static [&'static str] {
    match current() {
        "ja" => &["YuGothM.ttc", "msgothic.ttc"],
        "ko" => &["malgun.ttf"],
        "zh-Hans" => &["msyh.ttc", "simsun.ttc"],
        "zh-Hant" => &["msjh.ttc"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_table_is_valid_json_and_english_passes_through() {
        for (code, _) in LANGS {
            assert!(serde_json::from_str::<HashMap<String, String>>(source(code)).is_ok(), "{code} table parses");
        }
        set("en-GB");
        assert_eq!(t("Settings"), "Settings");
        set("xx");
        assert_eq!(current(), "en-GB");
    }
}
