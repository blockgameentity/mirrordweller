//! Reading and writing the dashboards, and everything that changes them.

use std::collections::HashMap;

use rune::{TextEdit, Tx};
use serde_json::Value;
use vrcx_0_contracts::{ConfigWriteEntry, resolve_config_key};

use super::model::{self, Board};
use crate::dashboard::{DEFAULT_ICON, STORAGE_KEY};
use crate::i18n;
use crate::state::{Route, State};
use crate::store::Load;

pub const SIZES_KEY: &str = "VRCX_dashboardPanelSizes";

/// The settings the widgets follow.
#[derive(Debug, Clone, Default)]
pub struct Prefs {
    pub hidden: Vec<String>,
    pub hide_all: bool,
    pub groups: Vec<String>,
    pub no_history: bool,
    /// Names in colours of their own, in the style named here.
    pub name_style: Option<String>,
    pub trust_colors: Option<serde_json::Value>,
}

/// A board being edited.
#[derive(Debug, Clone, Default)]
pub struct Draft {
    pub board: Board,
    pub name: TextEdit,
    pub selected: Option<(usize, usize)>,
}

impl Draft {
    /// The board as Save would store it.
    #[must_use]
    pub fn result(&self) -> Board {
        let mut board = self.board.clone();
        let name = self.name.text.trim();
        board.name = if name.is_empty() { "Dashboard".to_owned() } else { name.to_owned() };
        board
    }
}

fn strings(raw: &str) -> Vec<String> {
    let value: Value = serde_json::from_str(raw).unwrap_or_default();
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            entry.as_str().or_else(|| entry.get("userId").and_then(Value::as_str))
        })
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Takes the stored rows in.
pub fn apply(s: &mut State, rows: &HashMap<String, String>) {
    let get = |key: &str| rows.get(&resolve_config_key(key)).map(String::as_str).unwrap_or_default();
    let slice = &mut s.features.dashboard;
    slice.boards = model::parse(get(STORAGE_KEY));
    slice.sizes = model::parse_sizes(get(SIZES_KEY));
    slice.prefs = Prefs {
        hidden: strings(get("feedHiddenUsers")),
        hide_all: get("feedHiddenUsersHideAll") == "true",
        groups: strings(get("localFavoriteFriendsGroups")),
        no_history: get("feedPersistenceDisabled") == "true",
        name_style: (get("randomUserColours") == "true").then(|| {
            let style = get("randomUserColourStyle");
            if style.is_empty() { "classic" } else { style }.to_owned()
        }),
        trust_colors: serde_json::from_str(get("trustColor")).ok(),
    };
    slice.load = Load::Ready;
}

pub fn load(s: &mut State, _tx: &mut Tx) {
    if s.features.dashboard.load == Load::Idle {
        s.features.dashboard.load = Load::Loading;
    }
    s.backend.blocking(
        "app__config_list_values",
        |host| host.local_data().config_list_values().map_err(|e| e.to_string()),
        |s, result, tx| match result {
            Ok(rows) => {
                let map = rows.into_iter().map(|row| (row.key, row.value)).collect();
                apply(s, &map);
                super::settle(s, tx);
                if s.features.dashboard.edit_when_read {
                    edit(s);
                }
            }
            Err(error) => {
                s.features.dashboard.load = Load::Failed(error);
                s.ui.toasts.error(i18n::display(
                    "view.dashboard.toast.failed_to_load_dashboard_configuration",
                ));
            }
        },
    );
}

fn write(s: &State, key: &str, value: String, failed: &'static str) {
    // The sidebar lists the dashboards, so it reads them again once they land.
    let listed = key == STORAGE_KEY;
    let key = resolve_config_key(key);
    s.backend.blocking(
        "app__config_set_values",
        move |host| {
            host.config_set_values(vec![ConfigWriteEntry { key, value }]).map_err(|e| e.to_string())
        },
        move |s, result, tx| match result {
            Ok(_) if listed => crate::shell::reload_navigation(s, tx),
            Ok(_) => {}
            Err(error) => s.ui.toasts.error(i18n::labelled(i18n::display(failed), &error)),
        },
    );
}

fn persist(s: &State, failed: &'static str) {
    write(s, STORAGE_KEY, model::to_json(&s.features.dashboard.boards), failed);
}

pub fn persist_sizes(s: &State) {
    write(
        s,
        SIZES_KEY,
        model::sizes_json(&s.features.dashboard.sizes),
        "view.dashboard.toast.failed_to_save_dashboard",
    );
}

/// Makes an empty dashboard and opens it in edit mode.
pub fn create(s: &mut State, tx: &mut Tx) {
    let slice = &mut s.features.dashboard;
    let board = Board {
        id: model::new_id(),
        name: model::next_name(&slice.boards, &i18n::display("dashboard.default_name")),
        icon: DEFAULT_ICON.to_owned(),
        rows: Vec::new(),
    };
    slice.current.clone_from(&board.id);
    slice.boards.push(board);
    persist(s, "view.dashboard.toast.failed_to_create_dashboard");
    edit(s);
    super::settle(s, tx);
}

pub fn edit(s: &mut State) {
    let slice = &mut s.features.dashboard;
    slice.edit_when_read = slice.load != Load::Ready;
    let Some(board) = slice.boards.iter().find(|b| b.id == slice.current) else { return };
    slice.draft = Some(Draft {
        board: board.clone(),
        name: TextEdit::new(board.name.clone()),
        selected: None,
    });
    slice.picker = None;
    slice.menu = None;
}

pub fn cancel(s: &mut State, tx: &mut Tx) {
    s.features.dashboard.draft = None;
    s.features.dashboard.picker = None;
    super::settle(s, tx);
}

/// Whether Save has anything to do.
#[must_use]
pub fn dirty(s: &State) -> bool {
    let slice = &s.features.dashboard;
    slice
        .draft
        .as_ref()
        .is_some_and(|d| slice.boards.iter().find(|b| b.id == d.board.id) != Some(&d.result()))
}

pub fn save(s: &mut State, tx: &mut Tx) {
    let slice = &mut s.features.dashboard;
    let Some(draft) = slice.draft.take() else { return };
    let mut board = draft.result();
    board.fill_ids();
    let Some(stored) = slice.boards.iter_mut().find(|b| b.id == board.id) else {
        s.ui.toasts.error(i18n::display("view.dashboard.error.dashboard_not_found"));
        return;
    };
    *stored = board;
    slice.picker = None;
    persist(s, "view.dashboard.toast.failed_to_save_dashboard");
    s.ui.toasts.success(i18n::display("view.dashboard.success.dashboard_saved"));
    super::settle(s, tx);
}

pub fn delete(s: &mut State, id: &str, tx: &mut Tx) {
    let slice = &mut s.features.dashboard;
    let Some(at) = slice.boards.iter().position(|b| b.id == id) else { return };
    slice.boards.remove(at);
    slice.sizes.remove(id);
    slice.draft = None;
    slice.picker = None;
    let next = slice.boards.get(at.min(slice.boards.len().saturating_sub(1))).map(|b| b.id.clone());
    persist(s, "view.dashboard.toast.failed_to_delete_dashboard");
    persist_sizes(s);
    match next {
        Some(next) => {
            s.features.dashboard.current = next;
            super::settle(s, tx);
        }
        None => {
            s.features.dashboard.current.clear();
            crate::shell::go(s, Route::Feed, tx);
        }
    }
}

/// Moves the shown dashboard one place left (`-1`) or right.
pub fn reorder(s: &mut State, by: isize) {
    let slice = &mut s.features.dashboard;
    let Some(at) = slice.boards.iter().position(|b| b.id == slice.current) else { return };
    let Some(to) = at.checked_add_signed(by).filter(|to| *to < slice.boards.len()) else { return };
    slice.boards.swap(at, to);
    persist(s, "view.dashboard.toast.failed_to_save_dashboard");
}

/// Changes one panel: in the draft while editing, else stored at once.
pub fn set_panel(s: &mut State, row: usize, panel: usize, value: Value, tx: &mut Tx) {
    let slice = &mut s.features.dashboard;
    if let Some(draft) = &mut slice.draft {
        draft.board.set_panel(row, panel, value);
    } else {
        let Some(board) = slice.boards.iter_mut().find(|b| b.id == slice.current) else { return };
        board.set_panel(row, panel, value);
        persist(s, "view.dashboard.toast.failed_to_update_dashboard_panel");
    }
    super::settle(s, tx);
}
