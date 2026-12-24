//! The English strings, ported from `src/localization/en.json`.
//!
//! The web build reads the dictionary at runtime; here it is compiled in, one
//! block per file and each block sorted by key, so a lookup is a binary search.
//! A key with no entry falls back to the key itself, which is what a page shows
//! while a string is still missing.

mod i18n_data_01;
mod i18n_data_02;
mod i18n_data_03;
mod i18n_data_04;
mod i18n_data_05;
mod i18n_data_06;
mod i18n_data_07;
mod i18n_data_08;
mod i18n_data_09;
mod i18n_data_10;
mod i18n_data_11;
mod i18n_data_12;
mod i18n_data_13;
mod i18n_data_14;
mod i18n_data_15;
mod i18n_data_16;
mod i18n_data_17;

mod locale;

pub mod ago;
pub mod duration;

pub use locale::{language, lookup, plural_category, set_language, LANGUAGES};

/// Every block of entries, each sorted by key.
static BLOCKS: &[&[(&str, &str)]] = &[i18n_data_01::ENTRIES, i18n_data_02::ENTRIES, i18n_data_03::ENTRIES, i18n_data_04::ENTRIES, i18n_data_05::ENTRIES, i18n_data_06::ENTRIES, i18n_data_07::ENTRIES, i18n_data_08::ENTRIES, i18n_data_09::ENTRIES, i18n_data_10::ENTRIES, i18n_data_11::ENTRIES, i18n_data_12::ENTRIES, i18n_data_13::ENTRIES, i18n_data_14::ENTRIES, i18n_data_15::ENTRIES, i18n_data_16::ENTRIES, i18n_data_17::ENTRIES];

/// The English string for `key`, if the dictionary has one.
#[must_use]
pub fn translate(key: &str) -> Option<&'static str> {
    let idx = BLOCKS.partition_point(|block| block.last().is_some_and(|(last, _)| *last < key));
    let block = BLOCKS.get(idx)?;
    block
        .binary_search_by(|(candidate, _)| (*candidate).cmp(key))
        .ok()
        .map(|index| block[index].1)
}

/// The string for `key`, or the key itself when it is not a known string.
#[must_use]
pub fn label(key: &str) -> &str {
    lookup(key).unwrap_or(key)
}

/// The last dotted segment, underscores turned into spaces and each word
/// capitalised: how a key with no string yet is shown.
#[must_use]
pub fn humanise(key: &str) -> String {
    let last = key.rsplit('.').next().unwrap_or(key);
    let words: Vec<String> = last
        .split('_')
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect();
    if words.is_empty() {
        key.to_owned()
    } else {
        words.join(" ")
    }
}

/// What the interface draws for `key`: the English string, or the humanised key
/// while the dictionary has no entry for it.
#[must_use]
pub fn display(key: &str) -> String {
    lookup(key).map_or_else(|| humanise(key), str::to_owned)
}

/// A pluralised sentence: `base` with `_one` or `_other` appended, its `{count}`
/// placeholder filled in. The dictionary writes these as two separate keys, so
/// a base with neither falls back to the singular key's own wording.
#[must_use]
pub fn plural(base: &str, count: usize) -> String {
    let key = format!("{base}_{}", plural_category(count));
    let fallback = format!("{base}_{}", if count == 1 { "one" } else { "other" });
    lookup(&key).or_else(|| lookup(&fallback)).map_or_else(
        || humanise(&fallback),
        |template| template.replace("{count}", &count.to_string()),
    )
}

#[cfg(test)]
mod locale_tests;
/// Every entry, for the checks on the tables.
#[cfg(test)]
fn entries() -> Vec<(&'static str, &'static str)> {
    BLOCKS.iter().flat_map(|block| block.iter().copied()).collect()
}

#[cfg(test)]
mod tests;

/// A string this interface adds, before a dictionary has it: `english` until
/// some language translates `key`.
#[must_use]
pub fn t(key: &str, english: &str) -> String {
    lookup(key).map_or_else(|| locale::fallback(english), str::to_owned)
}

/// `display`, with each `{name}` placeholder filled in.
#[must_use]
pub fn display_with(key: &str, values: &[(&str, &str)]) -> String {
    values.iter().fold(display(key), |text, (name, value)| {
        text.replace(&format!("{{{name}}}"), value)
    })
}
