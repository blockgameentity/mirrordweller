//! The chosen language, and the strings of every language but English.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

use serde_json::Value;

/// Every language the app ships, English first, with its own name.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("en", "English"),
    ("cs", "Čeština"),
    ("de", "Deutsch"),
    ("es", "Español"),
    ("fr", "Français"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("pt", "Português"),
    ("ru", "Русский"),
    ("zh-CN", "简体中文"),
    ("zh-TW", "繁體中文"),
];

/// The dictionaries, in [`LANGUAGES`] order without English, which is compiled
/// in as sorted tables.
static SOURCES: [&str; 10] = [
    include_str!("../../locales/cs.json"),
    include_str!("../../locales/de.json"),
    include_str!("../../locales/es.json"),
    include_str!("../../locales/fr.json"),
    include_str!("../../locales/ja.json"),
    include_str!("../../locales/ko.json"),
    include_str!("../../locales/pt.json"),
    include_str!("../../locales/ru.json"),
    include_str!("../../locales/zh-CN.json"),
    include_str!("../../locales/zh-TW.json"),
];

type Dictionary = HashMap<String, String>;

/// Parsed the first time a language is chosen.
static PARSED: [OnceLock<Dictionary>; 10] = [const { OnceLock::new() }; 10];

/// The index into [`LANGUAGES`].
static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// Switches the language every lookup answers in. An unknown code is English.
pub fn set_language(code: &str) {
    let index = LANGUAGES.iter().position(|(known, _)| *known == code).unwrap_or(0);
    CURRENT.store(index, Ordering::Relaxed);
}

/// The code of the language in use.
#[must_use]
pub fn language() -> &'static str {
    LANGUAGES[CURRENT.load(Ordering::Relaxed)].0
}

/// The string for `key` in the language in use, or the English one.
#[must_use]
pub fn lookup(key: &str) -> Option<&'static str> {
    lookup_in(CURRENT.load(Ordering::Relaxed), key)
}

pub(super) fn lookup_in(language: usize, key: &str) -> Option<&'static str> {
    let translated = language.checked_sub(1).and_then(|index| {
        PARSED[index].get_or_init(|| parse(SOURCES[index])).get(key).map(String::as_str)
    });
    translated.or_else(|| super::translate(key))
}

fn parse(source: &str) -> Dictionary {
    let mut flat = Dictionary::new();
    if let Ok(tree) = serde_json::from_str::<Value>(source) {
        flatten(&tree, "", &mut flat);
    }
    flat
}

fn flatten(node: &Value, path: &str, flat: &mut Dictionary) {
    match node {
        Value::Object(children) => {
            for (name, child) in children {
                let path = if path.is_empty() { name.clone() } else { format!("{path}.{name}") };
                flatten(child, &path, flat);
            }
        }
        Value::String(text) if !text.is_empty() => {
            flat.insert(path.to_owned(), text.clone());
        }
        _ => {}
    }
}

/// The CLDR plural category of a whole number in the language in use.
#[must_use]
pub fn plural_category(count: usize) -> &'static str {
    category(language(), count)
}

pub(super) fn category(language: &str, count: usize) -> &'static str {
    let (ones, tens) = (count % 10, count % 100);
    match language {
        "ja" | "ko" | "zh-CN" | "zh-TW" => "other",
        "ru" if ones == 1 && tens != 11 => "one",
        "ru" if (2..=4).contains(&ones) && !(12..=14).contains(&tens) => "few",
        "ru" => "many",
        "cs" if (2..=4).contains(&count) => "few",
        "fr" | "pt" if count == 0 => "one",
        _ if count == 1 => "one",
        _ => "other",
    }
}
