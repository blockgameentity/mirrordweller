//! Copying local memos into VRChat's notes, one every few seconds.

use std::collections::{HashMap, HashSet};

use rune::{TextEdit, Tx};
use serde::Deserialize;
use serde_json::Value;
use vrcx_0_application::social::{NoteExportItemInput, NoteExportStartInput};

use super::frame::words;
use crate::state::State;
use crate::store::Load;

/// VRChat keeps this much of a note.
pub(super) const LIMIT: usize = 256;

#[derive(Debug, Clone, Default)]
pub(super) struct Row {
    pub id: String,
    pub name: String,
    pub icon: String,
    /// What VRChat holds now.
    pub current: String,
    pub memo: TextEdit,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Notes {
    pub load: Load,
    pub rows: Vec<Row>,
    pub skipped: HashSet<String>,
    /// A run is writing notes.
    pub running: bool,
    pub done: u32,
    pub total: u32,
    pub error: String,
    /// Whose picture is shown large.
    pub picture: Option<String>,
    /// Takes the keystrokes of a row that has left.
    pub spare: TextEdit,
    run: String,
    finished_run: String,
    generation: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Item {
    pub user_id: String,
    pub display_name: String,
    pub note: String,
    pub state: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Status {
    pub run_id: String,
    pub status: String,
    pub total: u32,
    pub processed: u32,
    pub items: Vec<Item>,
    pub last_error: Option<String>,
}

impl Status {
    fn active(&self) -> bool {
        matches!(self.status.as_str(), "running" | "cancelling")
    }
}

fn decode(status: impl serde::Serialize) -> Result<Status, String> {
    serde_json::to_value(status)
        .and_then(serde_json::from_value)
        .map_err(|error| error.to_string())
}

/// One line, at most as long as VRChat takes.
pub(super) fn tidy(text: &str) -> String {
    text.chars()
        .map(|c| if c == '\r' || c == '\n' { ' ' } else { c })
        .take(LIMIT)
        .collect()
}

/// The friends whose VRChat note differs from the local memo.
pub(super) fn differences(s: &State, memos: &HashMap<String, String>) -> Vec<Row> {
    super::export::friends(s)
        .into_iter()
        .filter_map(|person| {
            let friend = s.store.roster.friends.get(&person.id)?;
            // The local memo, or the one the friend list already carries.
            let memo = memos
                .get(&person.id)
                .map(String::as_str)
                .filter(|memo| !memo.is_empty())
                .or_else(|| friend.extra.get("memo").and_then(Value::as_str))?;
            let memo = tidy(memo);
            let current = friend.extra.get("note").and_then(Value::as_str).unwrap_or_default();
            (!memo.is_empty() && current != memo).then(|| Row {
                id: person.id,
                name: friend.name.clone(),
                icon: friend.icon_url.clone(),
                current: current.to_owned(),
                memo: TextEdit::new(memo),
            })
        })
        .collect()
}

pub(super) fn load(s: &mut State) {
    let generation = s.features.tooldialogs.notes.generation + 1;
    s.features.tooldialogs.notes =
        Notes { load: Load::Loading, generation, ..Notes::default() };
    s.backend.blocking(
        "app__note_export_status",
        |host| decode(host.note_export_status()),
        move |s, result, _tx| {
            if s.features.tooldialogs.notes.generation != generation {
                return;
            }
            match result {
                Ok(status) if status.active() => {
                    s.features.tooldialogs.notes.load = Load::Ready;
                    apply(s, status);
                }
                Ok(_) => refresh(s),
                Err(error) => s.features.tooldialogs.notes.load = Load::Failed(error),
            }
        },
    );
}

/// Reads the memos again and lists what differs.
pub(super) fn refresh(s: &mut State) {
    let data = &mut s.features.tooldialogs.notes;
    data.generation += 1;
    data.load = Load::Loading;
    data.error.clear();
    let generation = data.generation;
    s.backend.blocking(
        "app__memo_list_users",
        |host| host.local_data().memo_list_users().map_err(|error| error.to_string()),
        move |s, result, _tx| {
            if s.features.tooldialogs.notes.generation != generation {
                return;
            }
            let rows = result.map(|rows| {
                let memos = rows.into_iter().map(|row| (row.user_id, row.memo)).collect();
                differences(s, &memos)
            });
            let data = &mut s.features.tooldialogs.notes;
            match rows {
                Ok(rows) => {
                    data.rows = rows;
                    data.skipped.clear();
                    data.load = Load::Ready;
                }
                Err(error) => {
                    data.load = Load::Failed(format!(
                        "{} {error}",
                        words("host.tools_dialogs.toast.failed_to_load_memo_export_rows")
                    ));
                }
            }
        },
    );
}

/// Takes a run's progress into the list.
pub(super) fn apply(s: &mut State, status: Status) {
    let failed_text = words("dialog.note_export.failed_to_update_local_note");
    let data = &mut s.features.tooldialogs.notes;
    let active = status.active();
    if status.run_id.is_empty() || (active && data.finished_run == status.run_id) {
        return;
    }
    if data.run.is_empty() {
        data.run = status.run_id.clone();
    }
    if data.run != status.run_id {
        return;
    }
    if data.rows.is_empty() {
        data.rows = status
            .items
            .iter()
            .filter(|item| item.state != "succeeded")
            .map(|item| Row {
                id: item.user_id.clone(),
                name: if item.display_name.is_empty() {
                    item.user_id.clone()
                } else {
                    item.display_name.clone()
                },
                memo: TextEdit::new(item.note.clone()),
                ..Row::default()
            })
            .collect();
    } else {
        let done: HashSet<&str> = status
            .items
            .iter()
            .filter(|item| item.state == "succeeded")
            .map(|item| item.user_id.as_str())
            .collect();
        data.rows.retain(|row| !done.contains(row.id.as_str()));
    }
    data.done = status.processed;
    data.total = status.total;
    data.running = active;
    if let Some(item) = status.items.iter().find(|item| item.state == "failed") {
        let name = if item.display_name.is_empty() { &item.user_id } else { &item.display_name };
        let why = item.error.clone().or(status.last_error.clone()).unwrap_or(failed_text);
        data.error = crate::i18n::labelled(name, &why);
    }
    if !active {
        data.finished_run = status.run_id;
        data.run.clear();
    }
}

pub(super) fn on_status(s: &mut State, payload: &Value) {
    if s.features.tooldialogs.loaded != Some("export-notes") {
        return;
    }
    match serde_json::from_value::<Status>(payload.clone()) {
        Ok(status) => apply(s, status),
        Err(error) => s.features.tooldialogs.notes.error = error.to_string(),
    }
}

/// The rows that will be written, oldest friend last as VRCX always did.
pub(super) fn chosen(data: &Notes) -> Vec<NoteExportItemInput> {
    data.rows
        .iter()
        .rev()
        .filter(|row| !data.skipped.contains(&row.id))
        .map(|row| NoteExportItemInput {
            user_id: row.id.clone(),
            display_name: row.name.clone(),
            note: tidy(&row.memo.text),
        })
        .collect()
}

pub(super) fn start(s: &mut State, _tx: &mut Tx) {
    let data = &mut s.features.tooldialogs.notes;
    let items = chosen(data);
    if items.is_empty() || data.running {
        return;
    }
    data.running = true;
    data.done = 0;
    data.total = u32::try_from(items.len()).unwrap_or(u32::MAX);
    data.error.clear();
    data.run.clear();
    data.finished_run.clear();
    let generation = data.generation;
    s.backend.blocking(
        "app__note_export_start",
        move |host| {
            let status = host
                .start_note_export(NoteExportStartInput { items })
                .map_err(|error| error.to_string())?;
            decode(status)
        },
        move |s, result, _tx| {
            if s.features.tooldialogs.notes.generation != generation {
                return;
            }
            match result {
                Ok(status) => apply(s, status),
                Err(error) => {
                    let data = &mut s.features.tooldialogs.notes;
                    data.running = false;
                    data.error = error;
                }
            }
        },
    );
}

pub(super) fn cancel(s: &mut State, _tx: &mut Tx) {
    let generation = s.features.tooldialogs.notes.generation;
    s.backend.blocking(
        "app__note_export_cancel",
        |host| decode(host.cancel_note_export()),
        move |s, result, _tx| {
            if s.features.tooldialogs.notes.generation != generation {
                return;
            }
            match result {
                Ok(status) => apply(s, status),
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

/// Closing the dialog stops the run, as it always has.
pub(super) fn leave(s: &mut State) {
    let data = &mut s.features.tooldialogs.notes;
    data.generation += 1;
    if std::mem::take(&mut data.running) {
        s.backend.blocking(
            "app__note_export_cancel",
            |host| decode(host.cancel_note_export()),
            |s, result, _tx| {
                if let Err(error) = result {
                    s.ui.toasts.error(error);
                }
            },
        );
    }
    let data = &mut s.features.tooldialogs.notes;
    data.rows.clear();
    data.picture = None;
    data.skipped.clear();
    data.error.clear();
}
