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
    const SYMBOLS: [(char, char); 27] = [
        ('＠', '@'), ('＃', '#'), ('＄', '$'), ('％', '%'), ('＆', '&'), ('＝', '='),
        ('＋', '+'), ('⁄', '/'), ('＼', '\\'), (';', ';'), ('˸', ':'), ('‚', ','),
        ('？', '?'), ('ǃ', '!'), ('＂', '"'), ('≺', '<'), ('≻', '>'), ('․', '.'),
        ('＾', '^'), ('｛', '{'), ('｝', '}'), ('［', '['), ('］', ']'), ('（', '('),
        ('）', ')'), ('｜', '|'), ('∗', '*'),
    ];
    let mapped: String = printable(text)
        .chars()
        .map(|c| SYMBOLS.iter().find(|(from, _)| *from == c).map_or(c, |(_, to)| *to))
        .collect();
    let mut out = String::with_capacity(mapped.len());
    for c in mapped.chars() {
        if !(c == ' ' && out.ends_with(' ')) {
            out.push(c);
        }
    }
    out.trim_end().to_owned()
}
