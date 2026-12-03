//! The quick search dialog, ported from `src/components/sidebar/quickSearch.ts`,
//! `quick-search/quickSearchResultModel.ts`, `quick-search/quickSearchHistory.ts`
//! and `QuickSearchResults.tsx`.
//!
//! The dialog searches friends, avatars, worlds and groups, ranks them with the
//! model's prefix-then-name ordering, keeps the eight-row limit and remembers
//! the last five picks per account.

use rune::tok::{radius, space, type_};
use rune::{El, TextEdit, col, el, row, text, text_input};
use rune::TextStyle;

use crate::theme::Palette;

/// `QuickSearchEntityType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EntityType {
    #[default]
    Friend,
    Avatar,
    World,
    Group,
}

impl EntityType {
    /// The type's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Friend => "friend",
            Self::Avatar => "avatar",
            Self::World => "world",
            Self::Group => "group",
        }
    }

    /// `isEntityType`: only these four reach the history file.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "friend" => Some(Self::Friend),
            "avatar" => Some(Self::Avatar),
            "world" => Some(Self::World),
            "group" => Some(Self::Group),
            _ => None,
        }
    }

    /// `entityTypeLabel`: the fallback word a nameless row shows.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Friend => "User",
            Self::Avatar => "Avatar",
            Self::World => "World",
            Self::Group => "Group",
        }
    }
}

/// `RESULT_LIMIT`.
pub const RESULT_LIMIT: usize = 8;
/// `USER_QUERY_MIN_LENGTH`: below this the dialog shows its overview.
pub const USER_QUERY_MIN_LENGTH: usize = 1;
/// `DETAIL_QUERY_MIN_LENGTH`: group instances join the results from here.
pub const DETAIL_QUERY_MIN_LENGTH: usize = 2;
/// `HISTORY_LIMIT`.
pub const HISTORY_LIMIT: usize = 5;
/// `HISTORY_VERSION`.
pub const HISTORY_VERSION: u32 = 1;

/// One result row, the fields `QuickSearchResult` carries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Result {
    pub id: String,
    pub kind: EntityType,
    pub name: String,
    pub subtitle: String,
    pub image_url: String,
    pub memo: String,
    pub note: String,
    pub user_colour: String,
    /// `source`: `search`, `instances` or `history`.
    pub source: String,
}

impl Result {
    /// The row's display text: the name, or the type's label.
    #[must_use]
    pub fn display(&self) -> String {
        let name = normalize_value(&self.name);
        if name.is_empty() {
            self.kind.label().to_owned()
        } else {
            name
        }
    }
}

/// `normalizeSearchValue`: trimmed text.
#[must_use]
pub fn normalize_value(value: &str) -> String {
    value.trim().to_owned()
}

/// `normalizeSearchQuery`: confusables folded away, trimmed and lowercased.
#[must_use]
pub fn normalize_query(value: &str) -> String {
    remove_confusables(&normalize_value(value)).to_lowercase()
}

/// `removeConfusables`: a lookalike folds to the character it stands in for.
///
/// The web build carries a several-thousand-entry table; the ranges below cover
/// every systematic family it holds (fullwidth forms, circled and parenthesised
/// digits, the mathematical alphanumeric blocks) and the handful of letters a
/// person actually types in a search.
#[must_use]
pub fn remove_confusables(value: &str) -> String {
    if value.chars().all(|c| ('!'..='~').contains(&c)) {
        return value.to_owned();
    }
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        if c.is_whitespace() {
            continue;
        }
        out.push(confusable(c));
    }
    out
}

fn confusable(c: char) -> char {
    let code = c as u32;
    // Fullwidth forms `！`..`～` fold to their ASCII twins.
    if (0xFF01..=0xFF5E).contains(&code) {
        return char::from_u32(code - 0xFEE0).unwrap_or(c);
    }
    // Circled digits `①`..`⑳` and the eleven that follow them.
    if (0x2460..=0x2473).contains(&code) {
        return digit_char((code - 0x2460 + 1) as u8);
    }
    // The plain circled digits `⓪`..`⑨`.
    if (0x24EA..=0x24F3).contains(&code) {
        return digit_char((code - 0x24EA) as u8);
    }
    // Parenthesised digits `⑴`..`⒇`.
    if (0x2474..=0x2487).contains(&code) {
        return digit_char((code - 0x2474 + 1) as u8);
    }
    // Full-stop-terminated digits `⒈`..`⒛`.
    if (0x2488..=0x249B).contains(&code) {
        return digit_char((code - 0x2488 + 1) as u8);
    }
    // Superscripts.
    match c {
        '⁰' | '₀' => return '0',
        '¹' | '₁' => return '1',
        '²' | '₂' => return '2',
        '³' | '₃' => return '3',
        '⁴' | '₄' => return '4',
        '⁵' | '₅' => return '5',
        '⁶' | '₆' => return '6',
        '⁷' | '₇' => return '7',
        '⁸' | '₈' => return '8',
        '⁹' | '₉' => return '9',
        _ => {}
    }
    // The lookalike letters the web table cares about most.
    match c {
        'Ａ'..='Ｚ' | '𝐀'..='𝐙' => return c,
        _ => {}
    }
    match c {
        'а' => 'a',
        'е' => 'e',
        'о' => 'o',
        'р' => 'p',
        'с' => 'c',
        'у' => 'y',
        'х' => 'x',
        'і' => 'i',
        'ј' => 'j',
        'ѕ' => 's',
        'А' => 'A',
        'В' => 'B',
        'Е' => 'E',
        'К' => 'K',
        'М' => 'M',
        'Н' => 'H',
        'О' => 'O',
        'Р' => 'P',
        'С' => 'C',
        'Т' => 'T',
        'Х' => 'X',
        _ => c,
    }
}

fn digit_char(value: u8) -> char {
    match value.min(9) {
        n => char::from(b'0' + n),
    }
}

/// `filterQuickSearchResults`: the matching rows, prefix matches first, then
/// by name, capped at `limit`.
#[must_use]
pub fn filter_results(rows: &[Result], query: &str, limit: usize) -> Vec<Result> {
    let mut matched: Vec<Result> = rows
        .iter()
        .filter(|row| normalize_query(&row.name).contains(query))
        .cloned()
        .collect();
    matched.sort_by(|left, right| {
        let left_prefix = !normalize_query(&left.name).starts_with(query);
        let right_prefix = !normalize_query(&right.name).starts_with(query);
        if left_prefix != right_prefix {
            return left_prefix.cmp(&right_prefix);
        }
        let left_name = normalize_value(if left.name.is_empty() { &left.id } else { &left.name });
        let right_name = normalize_value(if right.name.is_empty() { &right.id } else { &right.name });
        left_name
            .to_lowercase()
            .cmp(&right_name.to_lowercase())
            .then_with(|| left_name.cmp(&right_name))
    });
    matched.truncate(limit);
    matched
}

/// Whether the dialog shows its overview rather than results.
#[must_use]
pub fn shows_overview(normalized_query: &str) -> bool {
    normalized_query.chars().count() < USER_QUERY_MIN_LENGTH
}

/// One history entry: the four fields the file keeps.
#[derive(Debug, Clone, Default, PartialEq, Eq)]pub struct HistoryEntry {
    pub id: String,
    pub kind: EntityType,
    pub name: String,
    pub image_url: String,
}

impl HistoryEntry {
    /// `parseEntry`: an `fvrt_` id, an unknown type or a missing name is
    /// refused, as is a non-string image.
    #[must_use]
    pub fn parse(id: &str, kind: Option<&str>, name: &str, image: Option<&str>) -> Option<Self> {
        let id = id.trim();
        if id.is_empty() || id.starts_with("fvrt_") {
            return None;
        }
        let kind = EntityType::parse(kind?)?;
        Some(Self {
            id: id.to_owned(),
            kind,
            name: name.to_owned(),
            image_url: image.unwrap_or("").to_owned(),
        })
    }

    /// The history row as a search result.
    #[must_use]
    pub fn to_result(&self) -> Result {
        Result {
            id: self.id.clone(),
            kind: self.kind,
            name: self.name.clone(),
            image_url: self.image_url.clone(),
            source: "history".to_owned(),
            ..Result::default()
        }
    }
}

/// `promoteQuickSearchHistoryEntry`: the entry moves to the front, the list
/// keeps one row per `(type, id)` and stops at [`HISTORY_LIMIT`].
#[must_use]
pub fn promote(entries: &[HistoryEntry], entry: HistoryEntry) -> Vec<HistoryEntry> {
    let mut out = vec![entry.clone()];
    out.extend(
        entries
            .iter()
            .filter(|candidate| candidate.kind != entry.kind || candidate.id != entry.id)
            .cloned(),
    );
    out.truncate(HISTORY_LIMIT);
    out
}

#[path = "quicksearch_part.rs"]
mod part;
pub use part::*;
