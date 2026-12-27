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

/// What this interface adds to those dictionaries, flat: `ui.<feature>.<name>`. English first,
/// in [`LANGUAGES`] order.
static ADDED: [&str; 11] = [
    include_str!("../../locales/ui/en.json"),
    include_str!("../../locales/ui/cs.json"),
    include_str!("../../locales/ui/de.json"),
    include_str!("../../locales/ui/es.json"),
    include_str!("../../locales/ui/fr.json"),
    include_str!("../../locales/ui/ja.json"),
    include_str!("../../locales/ui/ko.json"),
    include_str!("../../locales/ui/pt.json"),
    include_str!("../../locales/ui/ru.json"),
    include_str!("../../locales/ui/zh-CN.json"),
    include_str!("../../locales/ui/zh-TW.json"),
];

pub(super) type Dictionary = HashMap<String, String>;

/// Parsed the first time a language is chosen.
static PARSED: [OnceLock<Dictionary>; 11] = [const { OnceLock::new() }; 11];

/// The index into [`LANGUAGES`].
static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// Debug builds only: the language `xx` is English with a mark at each end of every string
/// that came out of a lookup, so what bypasses translation stands out in a dump of a page.
/// Per thread, so a test that turns it on leaves the others alone.
#[cfg(debug_assertions)]
mod pseudo {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;

    thread_local! {
        pub(super) static ON: Cell<bool> = const { Cell::new(false) };
        static MARKED: RefCell<HashMap<String, &'static str>> = RefCell::default();
    }

    pub(super) fn mark(text: &str) -> &'static str {
        MARKED.with_borrow_mut(|marked| {
            *marked.entry(text.to_owned()).or_insert_with(|| format!("⟦{text}⟧").leak())
        })
    }
}

/// `text`, marked while the pseudo-language is in use.
fn marked(text: &'static str) -> &'static str {
    #[cfg(debug_assertions)]
    if pseudo::ON.get() {
        return pseudo::mark(text);
    }
    text
}

/// An English fallback that is in no dictionary, marked like the rest.
pub(super) fn fallback(text: &str) -> String {
    #[cfg(debug_assertions)]
    if pseudo::ON.get() {
        return pseudo::mark(text).to_owned();
    }
    text.to_owned()
}

/// Switches the language every lookup answers in. An unknown code is English.
pub fn set_language(code: &str) {
    #[cfg(debug_assertions)]
    pseudo::ON.set(code == "xx");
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
    lookup_in(CURRENT.load(Ordering::Relaxed), key).map(marked)
}

pub(super) fn lookup_in(language: usize, key: &str) -> Option<&'static str> {
    let added = |index: usize| dictionary(index).get(key).map(String::as_str);
    if language > 0 {
        if let Some(hit) = added(language) {
            return Some(hit);
        }
    }
    if key.split_once('.').is_some_and(|(area, _)| area == "ui") {
        return added(0).or_else(|| super::translate(key));
    }
    super::translate(key).or_else(|| added(0))
}

/// Everything a language says. English has only what this interface adds: the rest is
/// compiled in.
pub(super) fn dictionary(language: usize) -> &'static Dictionary {
    PARSED[language].get_or_init(|| {
        let mut flat = Dictionary::new();
        for source in language.checked_sub(1).map(|index| SOURCES[index]).into_iter().chain([ADDED[language]]) {
            if let Ok(tree) = serde_json::from_str::<Value>(source) {
                flatten(&tree, "", &mut flat);
            }
        }
        flat
    })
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
