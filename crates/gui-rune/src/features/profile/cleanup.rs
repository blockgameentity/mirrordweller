//! Makes text typed on VRChat readable. Other pages can use both functions as
//! `crate::features::profile::{plain_symbols, printable}`.

/// Text the font can draw: one kind of line break, no other control characters.
#[must_use]
pub fn printable(text: &str) -> String {
    text.replace("\r\n", "\n")
        .chars()
        .filter_map(|c| match c {
            '\r' | '\u{2028}' | '\u{2029}' => Some('\n'),
            '\t' => Some(' '),
            '\n' => Some(c),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect()
}

/// Undoes the look-alike characters VRChat puts into free text.
#[must_use]
pub fn plain_symbols(text: &str) -> String {
    crate::searchpage::replace_bio_symbols(&printable(text))
}
