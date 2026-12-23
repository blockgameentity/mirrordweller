//! The member list's data: pages, the staff, the search and the export.

use std::collections::BTreeSet;
use std::time::Duration;

use rune::{FileDialogOptions, TextEdit, Tx};
use serde_json::{Value, json};

use super::api::group_call;
use super::model::{list, roles, str_of, strings};
use crate::i18n;
use crate::state::State;
use crate::store::Load;

#[derive(Debug, Clone, Default)]
pub struct Members {
    pub load: Load,
    /// Pages as they arrived, newest member first.
    pub rows: Vec<Value>,
    /// The holders of the highest roles, fetched by role.
    pub staff: Vec<Value>,
    /// How far into the list the server has been read.
    pub offset: usize,
    pub has_more: bool,
    pub loading_more: bool,
    pub error: String,
    pub search: TextEdit,
    /// Bumped per keystroke, so only the last search is shown.
    pub sequence: u64,
    pub found: Vec<Value>,
    pub search_load: Load,
    pub friends_only: bool,
    /// Buckets whose open state the user flipped.
    pub toggled: BTreeSet<String>,
    pub exporting: bool,
}

pub const PAGE: usize = 100;
const STAFF_ROLES: usize = 4;

pub fn user_id(row: &Value) -> &str {
    match str_of(row, "userId") {
        "" => str_of(&row["user"], "id"),
        id => id,
    }
}

fn row_key(row: &Value) -> &str {
    match user_id(row) {
        "" => str_of(row, "id"),
        id => id,
    }
}

pub fn append_unique(rows: &mut Vec<Value>, more: Vec<Value>) {
    let mut seen: BTreeSet<String> = rows.iter().map(|row| row_key(row).to_owned()).collect();
    rows.extend(more.into_iter().filter(|row| {
        let key = row_key(row);
        key.is_empty() || seen.insert(key.to_owned())
    }));
}

/// The roles worth their own bucket, highest first.
pub fn ranked(group: &Value) -> Vec<&Value> {
    let mut ranked: Vec<&Value> = roles(group)
        .iter()
        .filter(|role| {
            !str_of(role, "id").is_empty()
                && (role["isManagementRole"].as_bool() == Some(true) || !strings(&role["permissions"]).is_empty())
        })
        .collect();
    ranked.sort_by_key(|role| role["order"].as_i64().unwrap_or(i64::MAX));
    ranked
}

fn here(s: &State) -> (String, u64) {
    (s.features.groupview.id.clone(), s.features.groupview.generation)
}

fn params(group: &str, offset: usize, role: &str) -> Value {
    json!({ "groupId": group, "n": PAGE, "offset": offset, "sort": "joinedAt:desc", "roleId": role })
}

pub fn ensure(s: &mut State) {
    if matches!(s.features.groupview.members.load, Load::Idle | Load::Failed(_)) {
        refresh(s);
    }
}

pub fn refresh(s: &mut State) {
    let members = &mut s.features.groupview.members;
    members.load = Load::Loading;
    members.error.clear();
    members.offset = 0;
    members.loading_more = false;
    members.staff.clear();
    staff(s);
    first_page(s);
}

fn staff(s: &mut State) {
    let ids: Vec<String> = ranked(&s.features.groupview.profile)
        .iter()
        .take(STAFF_ROLES)
        .map(|role| str_of(role, "id").to_owned())
        .collect();
    let (id, generation) = here(s);
    for role in ids {
        let group = id.clone();
        let input = params(&id, 0, &role);
        group_call!(s, members, input, move |s: &mut State, result: Result<Value, String>, _| {
            if s.features.groupview.is(&group, generation) {
                if let Ok(body) = result {
                    append_unique(&mut s.features.groupview.members.staff, list(body, "members"));
                }
            }
        });
    }
}

fn first_page(s: &mut State) {
    let (id, generation) = here(s);
    let input = params(&id, 0, "");
    group_call!(s, members, input, move |s: &mut State, result: Result<Value, String>, _| {
        if !s.features.groupview.is(&id, generation) {
            return;
        }
        let members = &mut s.features.groupview.members;
        match result {
            Ok(body) => {
                let rows = list(body, "members");
                members.offset = rows.len();
                members.has_more = rows.len() >= PAGE;
                members.rows = rows;
                members.load = Load::Ready;
            }
            Err(error) => {
                members.rows.clear();
                members.has_more = false;
                members.load = Load::Failed(error);
            }
        }
    });
}

pub fn load_more(s: &mut State) {
    let members = &mut s.features.groupview.members;
    if members.loading_more || !members.has_more || members.load != Load::Ready {
        return;
    }
    members.loading_more = true;
    members.error.clear();
    let offset = members.offset;
    let (id, generation) = here(s);
    let input = params(&id, offset, "");
    group_call!(s, members, input, move |s: &mut State, result: Result<Value, String>, _| {
        if !s.features.groupview.is(&id, generation) || s.features.groupview.members.offset != offset {
            return;
        }
        let members = &mut s.features.groupview.members;
        members.loading_more = false;
        match result {
            Ok(body) => {
                let page = list(body, "members");
                members.offset += page.len();
                members.has_more = page.len() >= PAGE;
                append_unique(&mut members.rows, page);
            }
            Err(error) => members.error = error,
        }
    });
}

/// The search box changed: ask once typing has paused.
pub fn searched(s: &mut State) {
    let members = &mut s.features.groupview.members;
    members.sequence += 1;
    let sequence = members.sequence;
    let query = members.search.text.trim().to_owned();
    if query.is_empty() {
        members.found.clear();
        members.search_load = Load::Idle;
        return;
    }
    members.search_load = Load::Loading;
    let (id, generation) = here(s);
    s.backend.call(
        "group_member_search_wait",
        |_| async {
            tokio::time::sleep(Duration::from_millis(300)).await;
            Ok::<(), String>(())
        },
        move |s, _, _| {
            if s.features.groupview.is(&id, generation) && s.features.groupview.members.sequence == sequence {
                search(s, query, sequence);
            }
        },
    );
}

fn search(s: &mut State, query: String, sequence: u64) {
    let (id, generation) = here(s);
    let input = json!({ "groupId": id, "n": PAGE, "offset": 0, "query": query });
    group_call!(s, search_members, input, move |s: &mut State, result: Result<Value, String>, _| {
        if !s.features.groupview.is(&id, generation) || s.features.groupview.members.sequence != sequence {
            return;
        }
        let members = &mut s.features.groupview.members;
        match result {
            Ok(body) => {
                members.found = list(body, "results");
                members.search_load = Load::Ready;
            }
            Err(error) => {
                members.found.clear();
                members.search_load = Load::Failed(error);
            }
        }
    });
}

/// The server's matches, then loaded members whose name matches.
pub fn matches(members: &Members) -> Vec<&Value> {
    let query = members.search.text.trim().to_lowercase();
    let mut found: Vec<&Value> = members.found.iter().collect();
    if members.search_load == Load::Ready {
        let seen: BTreeSet<&str> = members.found.iter().map(row_key).collect();
        found.extend(members.rows.iter().filter(|row| {
            !seen.contains(row_key(row)) && str_of(&row["user"], "displayName").to_lowercase().contains(&query)
        }));
    }
    found
}

/// Saves the loaded members, or reads every page first.
pub fn export(s: &mut State, tx: &mut Tx, all: bool) {
    if s.features.groupview.members.exporting {
        return;
    }
    if !all {
        save(tx, format!("{}_members.json", s.features.groupview.id), &s.features.groupview.members.rows);
        return;
    }
    s.features.groupview.members.exporting = true;
    every(s, Vec::new(), 0);
}

fn every(s: &mut State, mut rows: Vec<Value>, offset: usize) {
    let (id, generation) = here(s);
    let input = params(&id, offset, "");
    group_call!(s, members, input, move |s: &mut State, result: Result<Value, String>, tx: &mut Tx| {
        if !s.features.groupview.is(&id, generation) {
            return;
        }
        match result {
            Ok(body) => {
                let page = list(body, "members");
                let length = page.len();
                append_unique(&mut rows, page);
                if length >= PAGE {
                    return every(s, rows, offset + length);
                }
                let members = &mut s.features.groupview.members;
                members.exporting = false;
                members.has_more = false;
                members.offset = rows.len();
                members.rows = rows;
                save(tx, format!("{id}_members.json"), &s.features.groupview.members.rows);
            }
            Err(error) => {
                s.features.groupview.members.exporting = false;
                s.ui.toasts.error(format!("{}: {error}", i18n::display("dialog.group.members.failed_to_load")));
            }
        }
    });
}

fn save(tx: &mut Tx, name: String, rows: &[Value]) {
    let content = serde_json::to_string_pretty(rows).unwrap_or_default();
    let options = FileDialogOptions { file_name: Some(name), ..FileDialogOptions::default() }.filter("JSON", &["json"]);
    tx.save_file(options, move |s: &mut State, result, _| match result {
        Ok(Some(path)) => s.backend.blocking(
            "group_members_export",
            move |_| std::fs::write(&path, content),
            |s, result, _| match result {
                Ok(()) => s.ui.toasts.success(i18n::t("ui.groupview.exported", "Members saved")),
                Err(error) => s.ui.toasts.error(error),
            },
        ),
        Ok(None) => {}
        Err(error) => s.ui.toasts.error(error.to_string()),
    });
}
