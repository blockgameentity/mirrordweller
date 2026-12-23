//! The favorite import page, ported from
//! `src/features/favorites/FavoriteImportPage.tsx`,
//! `src/services/favoriteImportService.ts` and
//! `src/state/favoriteImportStore.ts`.
//!
//! The page collects a pasted block of ids, extracts the ones of the page's
//! kind, keeps one row per id, and imports them into either a VRChat group or a
//! local group. What the React page awaits from the backend (`appFavoriteImport
//! Start`, its status events) is modelled here as the store's own progress
//! fields, so the view reads exactly the same shape.

use regex::Regex;
use rune::TextEdit;

/// `FavoriteEntityKind`, the kind the page imports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Avatar,
    World,
    Friend,
}

impl Kind {

    /// `TYPE_CONFIG[kind].label`, the word the page's headings use.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Avatar => "Avatar",
            Self::World => "World",
            Self::Friend => "Friend",
        }
    }

    /// `TYPE_CONFIG[kind].regex`'s prefix: the ids it extracts start here.
    #[must_use]
    pub fn id_prefix(self) -> &'static str {
        match self {
            Self::Avatar => "avtr_",
            Self::World => "wrld_",
            Self::Friend => "usr_",
        }
    }

}

/// The id pattern `TYPE_CONFIG` matches: the prefix, then a UUID.
fn id_regex(kind: Kind) -> Regex {
    Regex::new(&format!(
        r"{}[0-9A-Fa-f]{{8}}-(?:[0-9A-Fa-f]{{4}}-){{3}}[0-9A-Fa-f]{{12}}",
        kind.id_prefix()
    ))
    .expect("the id pattern is a literal")
}

/// `extractIds`: every distinct id of `kind` in `input`, in first-seen order.
#[must_use]
pub fn extract_ids(kind: Kind, input: &str) -> Vec<String> {
    let regex = id_regex(kind);
    let mut seen: Vec<String> = Vec::new();
    for found in regex.find_iter(input) {
        let id = found.as_str().to_owned();
        if !seen.iter().any(|existing| existing == &id) {
            seen.push(id);
        }
    }
    seen
}

/// A row the page has hydrated: the id plus whatever entity detail came back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub detail: String,
}

/// `FavoriteImportStore`.
#[derive(Debug, Clone)]
pub struct ImportStore {
    pub open: bool,
    pub kind: Kind,
    pub input: TextEdit,
    pub rows: Vec<Row>,
    pub loading: bool,
    pub progress: u32,
    pub progress_total: u32,
    pub import_progress: u32,
    pub import_progress_total: u32,
    pub errors: String,
    pub remote_group_name: String,
    pub local_group_id: String,
    pub session_id: u32,
}

impl Default for ImportStore {
    fn default() -> Self {
        Self {
            open: false,
            kind: Kind::Avatar,
            input: TextEdit::default(),
            rows: Vec::new(),
            loading: false,
            progress: 0,
            progress_total: 0,
            import_progress: 0,
            import_progress_total: 0,
            errors: String::new(),
            remote_group_name: String::new(),
            local_group_id: String::new(),
            session_id: 0,
        }
    }
}

impl ImportStore {

    /// `buildError`: the `TypeId: id` subject, the message, and a blank line.
    #[must_use]
    pub fn error_record(kind: Kind, id: &str, message: &str) -> String {
        let subject = if id.is_empty() {
            kind.label().to_owned()
        } else {
            format!("{}Id: {id}", kind.label())
        };
        format!("{subject}\n{message}\n\n")
    }
}

#[path = "favoriteimport_part.rs"]
mod part;
