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
use rune::tok::{radius, space, type_};
use rune::{El, TextEdit, col, el, row, text, text_input};
use rune::TextStyle;

use crate::theme::Palette;

/// `FavoriteEntityKind`, the kind the page imports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Avatar,
    World,
    Friend,
}

impl Kind {
    /// Every kind, in the order the picker lists them.
    pub const ALL: [Kind; 3] = [Kind::Avatar, Kind::World, Kind::Friend];

    /// The kind's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Avatar => "avatar",
            Self::World => "world",
            Self::Friend => "friend",
        }
    }

    /// The route segment the kind is opened with (`/favorites/import/:kind`).
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "avatar" => Some(Self::Avatar),
            "world" => Some(Self::World),
            "friend" => Some(Self::Friend),
            _ => None,
        }
    }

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

    /// The favorite store key the remote groups live under.
    #[must_use]
    pub fn remote_groups_key(self) -> &'static str {
        match self {
            Self::Avatar => "favoriteAvatarGroups",
            Self::World => "favoriteWorldGroups",
            Self::Friend => "favoriteFriendGroups",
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

/// `normalizeFavoriteType`: a group's favorite type, or the page's kind.
#[must_use]
pub fn normalize_favorite_type(value: Option<&str>, fallback: Kind) -> String {
    match value.map(str::trim) {
        Some("avatar") => "avatar".to_owned(),
        Some("world") => "world".to_owned(),
        Some("vrcPlusWorld") => "vrcPlusWorld".to_owned(),
        Some("friend") => "friend".to_owned(),
        _ => fallback.key().to_owned(),
    }
}

/// A row the page has hydrated: the id plus whatever entity detail came back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub detail: String,
}

/// A remote favorite group the page can import into.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemoteGroup {
    pub name: String,
    pub kind: Option<String>,
}

/// A local favorite group the page can import into.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocalGroup {
    pub id: String,
    pub name: String,
}

/// `FavoriteImportTarget`: where the rows go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// `{ location: 'remote', group, favoriteType }`.
    Remote { group: String, favorite_type: String },
    /// `{ location: 'local', group, favoriteType: null }`.
    Local { group: String },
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
    /// `openDialog`: resets to the defaults and bumps the session.
    pub fn open_dialog(&mut self, kind: Kind, input: &str) {
        let session = self.session_id + 1;
        *self = Self {
            open: true,
            kind,
            input: TextEdit::new(input.trim().to_owned()),
            session_id: session,
            ..Self::default()
        };
    }

    /// `closeDialog`: everything back to the defaults, session bumped.
    pub fn close_dialog(&mut self) {
        let session = self.session_id + 1;
        *self = Self {
            session_id: session,
            ..Self::default()
        };
    }

    /// `cancelActiveWork`: drops the progress and bumps the session, keeping
    /// the input and rows.
    pub fn cancel_active_work(&mut self) {
        self.loading = false;
        self.progress = 0;
        self.progress_total = 0;
        self.import_progress = 0;
        self.import_progress_total = 0;
        self.session_id += 1;
    }

    /// `setProgress`.
    pub fn set_progress(&mut self, done: u32, total: u32) {
        self.progress = done;
        self.progress_total = total;
    }

    /// `setImportProgress`.
    pub fn set_import_progress(&mut self, done: u32, total: u32) {
        self.import_progress = done;
        self.import_progress_total = total;
    }

    /// `appendError`: appends one record, leaving it newline-terminated.
    pub fn append_error(&mut self, error: &str) {
        if error.is_empty() {
            return;
        }
        self.errors.push_str(error);
        if !error.ends_with('\n') {
            self.errors.push('\n');
        }
    }

    /// `addRow`: a row with no id is refused, and so is a duplicate.
    pub fn add_row(&mut self, row: Row) {
        if row.id.is_empty() {
            return;
        }
        if self.rows.iter().any(|existing| existing.id == row.id) {
            return;
        }
        self.rows.push(row);
    }

    /// `removeRow`.
    pub fn remove_row(&mut self, id: &str) {
        self.rows.retain(|row| row.id != id);
    }

    /// `clearRows`.
    pub fn clear_rows(&mut self) {
        self.rows.clear();
    }

    /// `setRemoteGroupName`: picks the remote target and clears the local one.
    pub fn set_remote_group_name(&mut self, name: &str) {
        self.remote_group_name = name.to_owned();
        self.local_group_id.clear();
    }

    /// `setLocalGroupId`: picks the local target and clears the remote one.
    pub fn set_local_group_id(&mut self, id: &str) {
        self.local_group_id = id.to_owned();
        self.remote_group_name.clear();
    }

    /// `resetImportState`: keeps whether the dialog is open and its kind.
    pub fn reset_import_state(&mut self) {
        let open = self.open;
        let kind = self.kind;
        let session = self.session_id;
        *self = Self {
            open,
            kind,
            session_id: session,
            ..Self::default()
        };
    }

    /// `processFavoriteImportList`: the ids the input holds that no row
    /// already covers.
    #[must_use]
    pub fn pending_ids(&self) -> Vec<String> {
        extract_ids(self.kind, &self.input.text)
            .into_iter()
            .filter(|id| !self.rows.iter().any(|row| &row.id == id))
            .collect()
    }

    /// `importFavoriteImportRows`'s target: the remote group wins, then the
    /// local one, and with neither there is nothing to import into.
    #[must_use]
    pub fn target(&self, remote: &[RemoteGroup]) -> Option<Target> {
        if !self.remote_group_name.is_empty() {
            if let Some(group) = remote
                .iter()
                .find(|group| group.name == self.remote_group_name)
            {
                return Some(Target::Remote {
                    group: group.name.clone(),
                    favorite_type: normalize_favorite_type(group.kind.as_deref(), self.kind),
                });
            }
        }
        if !self.local_group_id.is_empty() {
            return Some(Target::Local {
                group: self.local_group_id.clone(),
            });
        }
        None
    }

    /// Whether the import button is enabled: rows exist and a target is set.
    #[must_use]
    pub fn can_import(&self, remote: &[RemoteGroup]) -> bool {
        !self.rows.is_empty() && self.target(remote).is_some() && !self.loading
    }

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
fn label(p: &Palette, key: &str, value: &str) -> El {
    text(value.to_owned())
        .key(key)
        .font(type_::LABEL)
        .color(p.theme.text_secondary)
}

fn button(p: &Palette, key: &str, value: &str, enabled: bool) -> El {
    text(value.to_owned())
        .key(key)
        .role("button")
        .label(value.to_owned())
        .focusable(enabled)
        .font(type_::LABEL)
        .color(if enabled { p.theme.text } else { p.theme.text_secondary })
}

#[path = "favoriteimport_part.rs"]
mod part;
pub use part::*;
