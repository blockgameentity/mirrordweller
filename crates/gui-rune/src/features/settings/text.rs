//! The text fields of the page, filled from what is stored.

use rune::TextEdit;

use super::control::{control, Control};
use crate::settingsmanifest::entries;
use crate::state::State;

/// The stored value of a number field as it is shown.
#[must_use]
pub fn shown_number(s: &State, number: super::control::Number) -> String {
    (s.features.settings.prefs.int(number.key) / number.scale.max(1)).to_string()
}

/// Refills every field; after loading, a failed write or a reset.
pub fn sync(s: &mut State) {
    let filled: Vec<(&'static str, String)> = entries()
        .filter_map(|entry| match control(entry.id) {
            Control::Number(number) => Some((number.key, shown_number(s, number))),
            _ => None,
        })
        .collect();
    for (key, text) in filled {
        s.features.settings.drafts.insert(key, TextEdit::new(text));
    }
    super::custom::sync(s);
}

/// The draft behind a field, created empty on first use.
pub fn draft<'a>(s: &'a mut State, key: &'static str) -> &'a mut TextEdit {
    s.features.settings.drafts.entry(key).or_insert_with(|| TextEdit::new(String::new()))
}

/// The draft as the view reads it.
#[must_use]
pub fn peek(s: &State, key: &'static str) -> TextEdit {
    s.features.settings.drafts.get(key).cloned().unwrap_or_else(|| TextEdit::new(String::new()))
}
