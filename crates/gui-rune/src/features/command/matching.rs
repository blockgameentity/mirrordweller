//! Forgiving matching: accents, lookalikes, kana and width are folded away, and
//! a hit ranks by how much of a word it starts.

use crate::quicksearch::remove_confusables;

const EXACT: u32 = 1000;
const PREFIX: u32 = 800;
const WORD_START: u32 = 600;
const ALL_WORDS: u32 = 550;
const INSIDE: u32 = 400;
const INITIALS: u32 = 300;
const SCATTERED: u32 = 150;

/// Precomposed Latin letters and what they read as.
const ACCENTS: &[(&str, char)] = &[
    ("àáâãäåāăąǎ", 'a'),
    ("çćĉċč", 'c'),
    ("ďđð", 'd'),
    ("èéêëēĕėęěə", 'e'),
    ("ĝğġģ", 'g'),
    ("ĥħ", 'h'),
    ("ìíîïĩīĭįıǐ", 'i'),
    ("ĵ", 'j'),
    ("ķ", 'k'),
    ("ĺļľŀł", 'l'),
    ("ñńņňŋ", 'n'),
    ("òóôõöøōŏőǒ", 'o'),
    ("ŕŗř", 'r'),
    ("śŝşšș", 's'),
    ("ţťŧț", 't'),
    ("ùúûüũūŭůűųǔ", 'u'),
    ("ŵ", 'w'),
    ("ýÿŷ", 'y'),
    ("źżž", 'z'),
];

/// Text ready to be compared: folded, lowercased, one space between words.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folded {
    text: String,
    /// `text` without spaces or punctuation, so "greatpug" finds "Great Pug".
    packed: String,
}

impl Folded {
    #[must_use]
    pub fn new(value: &str) -> Self {
        let mut text = String::with_capacity(value.len());
        for c in value.chars() {
            if c.is_whitespace() {
                if !text.is_empty() && !text.ends_with(' ') {
                    text.push(' ');
                }
                continue;
            }
            // Combining marks left over from a decomposed spelling.
            if ('\u{300}'..='\u{36f}').contains(&c) {
                continue;
            }
            fold_into(c, &mut text);
        }
        text.truncate(text.trim_end().len());
        let packed = text.chars().filter(|c| c.is_alphanumeric()).collect();
        Self { text, packed }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.text.chars().count()
    }

    /// Where words begin. Every CJK character is its own word: there are no
    /// spaces to go by.
    fn words(&self) -> impl Iterator<Item = &str> {
        let mut previous = ' ';
        self.text.char_indices().filter_map(move |(at, c)| {
            let starts = c.is_alphanumeric() && (!previous.is_alphanumeric() || is_cjk(c));
            previous = c;
            starts.then(|| &self.text[at..])
        })
    }
}

fn fold_into(c: char, out: &mut String) {
    let mut buffer = [0; 4];
    let plain = remove_confusables(c.encode_utf8(&mut buffer));
    for c in plain.chars().flat_map(char::to_lowercase) {
        let code = u32::from(c);
        let folded = if (0x30a1..=0x30f6).contains(&code) {
            char::from_u32(code - 0x60).unwrap_or(c)
        } else if c.is_ascii() {
            c
        } else {
            ACCENTS.iter().find(|(from, _)| from.contains(c)).map_or(c, |(_, to)| *to)
        };
        match folded {
            'ß' => out.push_str("ss"),
            'æ' => out.push_str("ae"),
            'œ' => out.push_str("oe"),
            '\u{300}'..='\u{36f}' => {}
            other => out.push(other),
        }
    }
}

fn is_cjk(c: char) -> bool {
    matches!(u32::from(c), 0x3040..=0x30ff | 0x3400..=0x9fff | 0xac00..=0xd7af | 0xf900..=0xfaff)
}

/// How well `needle` names `hay`, or `None` when it does not.
#[must_use]
pub fn score(needle: &Folded, hay: &Folded) -> Option<u32> {
    let n = needle.text.as_str();
    if n.is_empty() || hay.text.is_empty() {
        return None;
    }
    // Shorter names win among equals.
    let length = u32::try_from(hay.len().min(60)).unwrap_or(60);
    let ranked = |base: u32| Some(base + 60 - length);
    if hay.text == n {
        return ranked(EXACT);
    }
    if hay.text.starts_with(n) || (!needle.packed.is_empty() && hay.packed.starts_with(&needle.packed)) {
        return ranked(PREFIX);
    }
    if hay.words().any(|word| word.starts_with(n)) {
        return ranked(WORD_START);
    }
    let mut tokens = n.split(' ').peekable();
    if n.contains(' ') && tokens.all(|token| hay.words().any(|word| word.starts_with(token))) {
        return ranked(ALL_WORDS);
    }
    if hay.text.contains(n) || (!needle.packed.is_empty() && hay.packed.contains(&needle.packed)) {
        return ranked(INSIDE);
    }
    let initials: String = hay.words().filter_map(|word| word.chars().next()).collect();
    if needle.len() >= 2 && initials.starts_with(&needle.packed) && !needle.packed.is_empty() {
        return ranked(INITIALS);
    }
    scattered(&needle.packed, hay).then_some(SCATTERED)
}

/// Letters in order starting at a word, close together: "mdnght" for "midnight".
fn scattered(needle: &str, hay: &Folded) -> bool {
    let count = needle.chars().count();
    if count < 4 {
        return false;
    }
    hay.words().any(|word| {
        let mut wanted = needle.chars().peekable();
        if word.chars().next() != wanted.peek().copied() {
            return false;
        }
        for (used, c) in word.chars().enumerate() {
            if used >= count + count / 2 {
                break;
            }
            if wanted.peek() == Some(&c) {
                wanted.next();
            }
        }
        wanted.peek().is_none()
    })
}

/// Whether `score` stands for letters found in the middle of a word, of a name or of what
/// describes it: "tom" in "Automatically".
#[must_use]
pub fn mid_word(score: u32) -> bool {
    let inside = INSIDE..=INSIDE + 60;
    inside.contains(&score) || (inside.start() / 3..=inside.end() / 3).contains(&score)
}

/// The best of a name and of words that describe the thing; a description counts
/// for less, and only as a plain substring.
#[must_use]
pub fn score_with(needle: &Folded, name: &Folded, more: &Folded) -> Option<u32> {
    let named = score(needle, name);
    // Two letters inside some keyword say nothing.
    let least = if needle.len() < 3 { ALL_WORDS } else { INSIDE };
    let described = score(needle, more).filter(|score| *score >= least).map(|s| s / 3);
    named.max(described)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(needle: &str, hay: &str) -> Option<u32> {
        score(&Folded::new(needle), &Folded::new(hay))
    }

    #[test]
    fn accents_width_kana_and_case_do_not_matter() {
        assert!(hit("cafe", "Café Noir").is_some());
        assert!(hit("ｍｉｒｕ", "Miru").is_some());
        assert!(hit("かふぇ", "カフェ").is_some());
        assert!(hit("strasse", "Straße").is_some());
        assert!(hit("喫茶", "深夜の喫茶店").is_some());
        assert!(hit("greatpug", "The Great Pug").is_some());
    }

    #[test]
    fn letters_in_the_middle_of_a_word_are_told_apart() {
        assert!(mid_word(hit("tom", "Automatically remove").unwrap()));
        assert!(!mid_word(hit("tom", "My Tomodachi Room").unwrap()));
        assert!(!mid_word(hit("tom", "Tom & Jerry").unwrap()));
        let described = |more: &str| score_with(&Folded::new("tts"), &Folded::new("Voice"), &Folded::new(more));
        assert!(!mid_word(described("speech tts").unwrap()));
        assert!(mid_word(described("wattts").unwrap()));
    }

    #[test]
    fn a_prefix_beats_a_word_start_beats_the_middle() {
        let exact = hit("pug", "Pug");
        let prefix = hit("pug", "Pugsley");
        let word = hit("pug", "The Great Pug");
        let inside = hit("pug", "Spugna");
        assert!(exact > prefix && prefix > word && word > inside && inside.is_some());
        assert!(hit("gp", "Great Pug").is_some());
        assert!(hit("mdnght", "Midnight Rooftop").is_some());
        assert!(hit("zzz", "Midnight Rooftop").is_none());
    }
}
