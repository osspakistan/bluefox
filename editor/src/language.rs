//! The reader's language: chosen in the File menu, or taken from the system.

use std::{
    path::PathBuf,
    sync::{LazyLock, RwLock},
};

use gpui::SharedString;

use crate::i18n::{Arg, Catalog, MessageKey};

macro_rules! languages {
    ($($code:literal => $name:literal),+ $(,)?) => {
        /// Each language's code, its own name, and its catalog.
        pub(crate) const LANGUAGES: &[(&str, &str, &str)] =
            &[$(($code, $name, include_str!(concat!("../../locales/", $code, ".json")))),+];
    };
}

languages! {
    "en" => "English",
    "ar" => "العربية",
    "de" => "Deutsch",
    "es" => "Español",
    "fr" => "Français",
    "id" => "Bahasa Indonesia",
    "it" => "Italiano",
    "ja" => "日本語",
    "ko" => "한국어",
    "nl" => "Nederlands",
    "pl" => "Polski",
    "pt" => "Português",
    "ru" => "Русский",
    "th" => "ไทย",
    "tr" => "Türkçe",
    "vi" => "Tiếng Việt",
    "zh-Hans" => "简体中文",
    "zh-Hant" => "繁體中文",
}

static CURRENT: LazyLock<RwLock<Catalog>> = LazyLock::new(RwLock::default);

fn file() -> Option<PathBuf> {
    crate::library::user_folder("XDG_DATA_HOME", ".local/share")
        .map(|folder| folder.join("language"))
}

/// The language of a locale name such as `pt_BR.UTF-8`, if the reader has it.
fn matching(locale: &str) -> Option<&'static str> {
    let locale = locale.split(['.', '@']).next().unwrap_or_default();
    let mut parts = locale.split(['_', '-']);
    let language = parts.next().unwrap_or_default().to_ascii_lowercase();
    let region = parts.next().unwrap_or_default();
    let code = match language.as_str() {
        "zh" if matches!(region, "TW" | "HK" | "MO" | "Hant") => "zh-Hant",
        "zh" => "zh-Hans",
        other => other,
    };
    LANGUAGES
        .iter()
        .map(|(known, ..)| *known)
        .find(|known| *known == code)
}

fn apply(code: &str) {
    let catalog = LANGUAGES
        .iter()
        .find(|(known, ..)| *known == code)
        .and_then(|(code, _, json)| Catalog::from_json(*code, json, Vec::new()).ok());
    if let Ok(mut current) = CURRENT.write() {
        *current = catalog.unwrap_or_default();
    }
}

/// Picks up the chosen language, or the system's. Called as the reader starts.
pub(crate) fn load() {
    let chosen = file()
        .and_then(|file| std::fs::read_to_string(file).ok())
        .and_then(|saved| matching(saved.trim()));
    let system = || {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
            .and_then(|value| matching(&value))
    };
    apply(chosen.or_else(system).unwrap_or("en"));
}

/// Switches language and remembers it.
pub(crate) fn choose(code: &str) {
    apply(code);
    let Some(file) = file() else { return };
    let saved = file
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&file, code));
    if let Err(error) = saved {
        eprintln!("Bluefox could not save the language: {error}");
    }
}

/// The code and own name of the language in use.
pub(crate) fn current() -> (&'static str, &'static str) {
    let code = CURRENT
        .read()
        .map(|catalog| catalog.locale().to_owned())
        .unwrap_or_default();
    LANGUAGES
        .iter()
        .find(|(known, ..)| *known == code)
        .map_or(("en", "English"), |(code, name, _)| (code, name))
}

/// A message in the reader's language.
pub(crate) fn say(key: MessageKey) -> SharedString {
    CURRENT
        .read()
        .map_or_else(|_| SharedString::from(key.english()), |c| c.translate(key))
}

/// A message with its `{name}` parts filled in.
pub(crate) fn say_with(key: MessageKey, args: &[(&str, Arg<'_>)]) -> SharedString {
    CURRENT.read().map_or_else(
        |_| SharedString::from(key.english()),
        |catalog| catalog.format(key, args),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_locales_find_their_language() {
        assert_eq!(matching("pt_BR.UTF-8"), Some("pt"));
        assert_eq!(matching("zh_TW"), Some("zh-Hant"));
        assert_eq!(matching("zh_CN.UTF-8"), Some("zh-Hans"));
        assert_eq!(matching("C"), None);
    }

    #[test]
    fn every_language_has_every_reader_message() {
        let english = LANGUAGES[0].2;
        let keys: Vec<&str> = english
            .lines()
            .filter_map(|line| line.trim().strip_prefix('"')?.split('"').next())
            .filter(|key| key.starts_with("reader."))
            .collect();
        assert!(!keys.is_empty());
        for (code, _, json) in LANGUAGES {
            for key in &keys {
                assert!(json.contains(&format!("\"{key}\"")), "{code} lacks {key}");
            }
        }
    }
}
