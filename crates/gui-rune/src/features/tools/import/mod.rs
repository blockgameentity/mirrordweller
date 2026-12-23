//! Importing favourites: paste ids or read them from a file, look them up, and
//! add them to a VRChat group or a local one.

mod demo;
mod run;
#[cfg(test)]
mod tests;
pub mod view;

pub use demo::demo;
pub use run::{can_import, cancel, import, on_event, process, remote_groups};
#[cfg(test)]
use run::apply;

use std::path::PathBuf;

use rune::{TextEdit, Tx};
use serde::Deserialize;
use serde_json::Value;

use crate::favoriteimport::{extract_ids, ImportStore, Kind as IdKind};
use crate::favorites::Kind;
use crate::features::favorites::model::entity_kind;
use crate::i18n;
use crate::state::{Route, State};

/// `FavoriteImportStatus` as it arrives (the crate type only serialises).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Status {
    run_id: String,
    status: String,
    operation: String,
    kind: String,
    total: u32,
    processed: u32,
    succeeded: u32,
    items: Vec<Item>,
    last_error: Option<String>,
}

impl Status {
    fn active(&self) -> bool {
        matches!(self.status.as_str(), "running" | "cancelling")
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct Item {
    id: String,
    state: String,
    message: String,
    entity: Option<Value>,
}

/// Something looked up and waiting to be imported.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub detail: String,
    pub image: String,
}

impl Row {
    fn read(kind: Kind, id: &str, entity: Option<&Value>) -> Self {
        let first = |keys: &[&str]| {
            keys.iter()
                .filter_map(|key| entity?.get(key)?.as_str())
                .find(|value| !value.is_empty())
                .unwrap_or_default()
                .to_owned()
        };
        let (name, detail) = if kind == Kind::Friend {
            (first(&["displayName", "username"]), first(&["statusDescription", "status", "username"]))
        } else {
            (first(&["name"]), first(&["authorName", "authorId"]))
        };
        Self {
            id: id.to_owned(),
            name: if name.is_empty() { id.to_owned() } else { name },
            detail,
            image: first(&["thumbnailImageUrl", "imageUrl", "iconUrl"]),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Hydrate,
    Import,
}

/// The work the runtime is doing for this page.
#[derive(Debug, Clone)]
pub struct Run {
    operation: Operation,
    kind: Kind,
    /// Empty until the runtime has answered.
    id: String,
    /// Results already taken from the status.
    applied: usize,
    pub processed: u32,
    pub total: u32,
    remote: bool,
}

#[derive(Debug, Clone)]
pub struct Import {
    pub kind: Kind,
    pub input: TextEdit,
    pub rows: Vec<Row>,
    pub errors: String,
    /// Import to the database here rather than to VRChat.
    pub local: bool,
    pub remote_group: String,
    pub local_group: Option<i64>,
    pub local_groups: Vec<(i64, String)>,
    pub run: Option<Run>,
    shown: bool,
    session: u64,
    /// The account the box and the table belong to, once something was looked up.
    owner: Option<Account>,
    /// Width of the page body, to put the box beside or above the table.
    width: f32,
}

impl Default for Import {
    fn default() -> Self {
        Self {
            kind: Kind::World,
            input: TextEdit::default(),
            rows: Vec::new(),
            errors: String::new(),
            local: false,
            remote_group: String::new(),
            local_group: None,
            local_groups: Vec::new(),
            run: None,
            shown: false,
            session: 0,
            owner: None,
            width: 0.0,
        }
    }
}

fn slice(s: &mut State) -> &mut Import {
    &mut s.features.tools.import
}

/// Who is signed in: whether, who, where, and which sign-in.
type Account = (bool, String, String, u64);

fn account(s: &State) -> Account {
    let session = s.store.session.as_ref();
    (
        s.signed_in,
        s.store.me().to_owned(),
        session.map(|it| it.endpoint.clone()).unwrap_or_default(),
        session.map_or(0, |it| it.generation),
    )
}

/// Another account must not see, or be written to by, what this one started.
fn check_account(s: &mut State) {
    let Some(owner) = slice(s).owner.clone() else { return };
    if owner == account(s) {
        return;
    }
    cancel(s);
    let kind = slice(s).kind;
    slice(s).reset(kind);
    if slice(s).shown {
        load_groups(s);
    }
}

fn id_kind(kind: Kind) -> IdKind {
    match kind {
        Kind::Friend => IdKind::Friend,
        Kind::World => IdKind::World,
        Kind::Avatar => IdKind::Avatar,
    }
}

impl Import {
    /// The ids in the box that the table does not hold yet.
    pub fn pending(&self) -> Vec<String> {
        let mut ids = extract_ids(id_kind(self.kind), &self.input.text);
        ids.retain(|id| !self.rows.iter().any(|row| &row.id == id));
        ids
    }

    fn fail(&mut self, id: &str, message: &str) {
        self.errors.push_str(&ImportStore::error_record(id_kind(self.kind), id, message));
    }

    /// Everything back to the start, for `kind`.
    fn reset(&mut self, kind: Kind) {
        *self = Self {
            kind,
            shown: self.shown,
            width: self.width,
            session: self.session + 1,
            ..Self::default()
        };
    }
}

/// Opens the page for `kind`.
pub fn open(s: &mut State, kind: Kind, tx: &mut Tx) {
    set_kind(s, kind);
    crate::shell::go(s, Route::FavoriteImport, tx);
}

pub fn set_kind(s: &mut State, kind: Kind) {
    check_account(s);
    if slice(s).kind == kind {
        return;
    }
    // Only Cancel stops a run; until then the page stays on what it is doing.
    if slice(s).run.is_some() {
        s.ui.toasts.info(i18n::t(
            "ui.tools.import.busy",
            "An import is still running. Cancel it or let it finish first.",
        ));
        return;
    }
    slice(s).reset(kind);
    if slice(s).shown {
        load_groups(s);
    }
}

/// Called on every route change. Work under way carries on out of sight; an
/// idle page is emptied when it is left.
pub fn visible(s: &mut State, on: bool) {
    check_account(s);
    if slice(s).shown == on {
        return;
    }
    slice(s).shown = on;
    if on {
        load_groups(s);
    } else if slice(s).run.is_none() {
        let kind = slice(s).kind;
        slice(s).reset(kind);
    }
}

fn load_groups(s: &State) {
    let kind = s.features.tools.import.kind;
    s.backend.blocking(
        "app__favorite_local_snapshot",
        move |host| {
            host.local_data().favorite_snapshot(entity_kind(kind)).map(|snapshot| {
                snapshot.groups.into_iter().map(|group| (group.id, group.name)).collect::<Vec<_>>()
            })
        },
        move |s, result, _tx| match result {
            Ok(groups) if slice(s).kind == kind => slice(s).local_groups = groups,
            Ok(_) => {}
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

pub fn set_location(s: &mut State, local: bool) {
    let import = slice(s);
    if import.local == local {
        return;
    }
    import.local = local;
    import.remote_group.clear();
    import.local_group = None;
}


/// Asks for a text or CSV file and puts what it holds in the box.
pub fn choose_file(s: &mut State, tx: &mut Tx) {
    let session = slice(s).session;
    let label = i18n::t("ui.tools.import.file_filter", "Text or CSV");
    let options = crate::features::desktop::dialog_options(
        "",
        None,
        &[(&label, &["txt", "csv", "json"])],
    );
    crate::features::desktop::pick_file(tx, options, move |s, path, _tx| {
        if let Some(path) = path {
            read_file(s, session, path);
        }
    });
}

fn read_file(s: &State, session: u64, path: PathBuf) {
    s.backend.blocking(
        "read_favorite_import_file",
        move |_| std::fs::read_to_string(&path),
        move |s, result, _tx| {
            if slice(s).session != session {
                return;
            }
            match result {
                Ok(text) => slice(s).input = TextEdit::new(text),
                Err(error) => s.ui.toasts.error(format!(
                    "{}: {error}",
                    i18n::t("ui.tools.import.file_failed", "The file could not be read")
                )),
            }
        },
    );
}
