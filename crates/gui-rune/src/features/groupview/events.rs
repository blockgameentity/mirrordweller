//! The group's calendar: the tab, the overview's summary and what can be done
//! and what can be done with one event.

use std::collections::{BTreeSet, HashMap};

use rune::{FileDialogOptions, Tx};
use serde_json::{Value, json};

use super::model::{can, list, str_of};
use super::{Tab, events_model as model};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::Confirm;

#[derive(Debug, Clone, Default)]
pub struct Events {
    pub load: Load,
    pub rows: Vec<Value>,
    /// Ids of the events the user follows.
    pub following: BTreeSet<String>,
    pub following_asked: bool,
    /// Which date of a series was picked, by the series' first event.
    pub picked: HashMap<String, String>,
}

pub fn ensure(s: &mut State) {
    let events = &s.features.groupview.events;
    if events.load == Load::Idle {
        reload(s);
    }
    if s.features.groupview.tab == Tab::Events && !s.features.groupview.events.following_asked {
        following(s);
    }
}

pub fn reload(s: &mut State) {
    s.features.groupview.events.load = Load::Loading;
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    let group = id.clone();
    s.backend.call(
        "app__vrchat_tools_group_calendar_get",
        move |host| async move { super::api::unwrap(host.vrchat_remote().group_calendar(group).await) },
        move |s, result: Result<Value, String>, _| {
            if !s.features.groupview.is(&id, generation) {
                return;
            }
            let events = &mut s.features.groupview.events;
            match result {
                Ok(body) => {
                    events.rows = list(body, "results");
                    events.load = Load::Ready;
                }
                Err(error) => events.load = Load::Failed(error),
            }
        },
    );
}

pub fn following(s: &mut State) {
    s.features.groupview.events.following_asked = true;
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    s.backend.call(
        "app__vrchat_tools_following_calendars_get",
        |host| async move {
            let params = serde_json::from_value(json!({ "n": 100, "offset": 0 })).map_err(|e| e.to_string())?;
            super::api::unwrap(host.vrchat_remote().following_calendars(params).await)
        },
        move |s, result: Result<Value, String>, _| {
            if !s.features.groupview.is(&id, generation) {
                return;
            }
            if let Ok(body) = result {
                let rows = list(body, "results");
                let ids = rows.iter().map(|event| model::id(event).to_owned()).filter(|id| !id.is_empty());
                s.features.groupview.events.following.extend(ids);
            }
        },
    );
}

pub fn is_following(s: &State, event: &Value) -> bool {
    s.features.groupview.events.following.contains(model::id(event))
        || event["userInterest"]["isFollowing"].as_bool() == Some(true)
}

pub fn follow(s: &mut State, event_id: String, group: String, on: bool) {
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    let (event, owner) = (event_id.clone(), group);
    s.backend.call(
        "app__vrchat_tools_group_event_follow",
        move |host| async move { super::api::unwrap(host.vrchat_remote().follow_group_event(owner, event, on).await) },
        move |s, result: Result<Value, String>, _| match result {
            Ok(_) => {
                if !s.features.groupview.is(&id, generation) {
                    return;
                }
                let events = &mut s.features.groupview.events;
                if on {
                    events.following.insert(event_id.clone());
                } else {
                    events.following.remove(&event_id);
                }
                for row in &mut events.rows {
                    if model::id(row) == event_id {
                        row["userInterest"]["isFollowing"] = Value::Bool(on);
                    }
                }
            }
            Err(error) => s.ui.toasts.error(format!(
                "{}: {error}",
                i18n::display("host.tools_dialogs.toast.failed_to_update_group_event_follow_state")
            )),
        },
    );
}

pub fn can_manage(s: &State) -> bool {
    let group = &s.features.groupview.profile;
    str_of(group, "ownerId") == s.store.me() || can(group, "group-calendar-manage")
}

/// Where a fetched .ics file goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ics {
    Open,
    Save,
}

pub fn ics(s: &mut State, event: &Value, to: Ics) {
    let (group, event_id) = (model::group_id(event).to_owned(), model::id(event).to_owned());
    let group = if group.is_empty() { s.features.groupview.id.clone() } else { group };
    let name = format!("{event_id}.ics");
    s.backend.call(
        "app__vrchat_tools_group_calendar_ics_get",
        move |host| async move {
            let response = host.vrchat_remote().group_calendar_ics(group, event_id).await.map_err(|e| e.to_string())?;
            calendar_text(response.status, &response.data)
        },
        move |s, result: Result<String, String>, tx| match result {
            Ok(content) if to == Ics::Open => open_ics(s, content),
            Ok(content) => save(tx, name, content),
            Err(error) => s.ui.toasts.error(format!(
                "{}: {error}",
                i18n::display("host.tools_dialogs.toast.failed_to_download_ics_file")
            )),
        },
    );
}

/// The answer as iCalendar text, whether it came bare or as a JSON string.
pub fn calendar_text(status: i32, data: &str) -> Result<String, String> {
    if !(200..300).contains(&status) {
        return Err(format!("VRChat answered {status}"));
    }
    let decoded = serde_json::from_str::<String>(data).unwrap_or_else(|_| data.to_owned());
    let content = decoded.trim_start_matches('\u{feff}').trim_start();
    if content.starts_with("BEGIN:VCALENDAR") {
        Ok(content.to_owned())
    } else {
        Err(i18n::display("dialog.tools.error.failed_to_download_ics_file_invalid_icalendar_content"))
    }
}

fn open_ics(s: &mut State, content: String) {
    s.backend.blocking(
        "app__open_calendar_file",
        move |_| vrcx_0_host_desktop::calendar::open_calendar_file(&content),
        |s, result, _| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

fn save(tx: &mut Tx, name: String, content: String) {
    let options = FileDialogOptions { file_name: Some(name), ..FileDialogOptions::default() }
        .filter("iCalendar", &["ics"]);
    tx.save_file(options, move |s: &mut State, result, _| match result {
        Ok(Some(path)) => s.backend.blocking(
            "app__save_calendar_file",
            move |_| vrcx_0_host_desktop::calendar::write_calendar_file(&path, &content),
            |s, result, _| {
                if let Err(error) = result {
                    s.ui.toasts.error(format!(
                        "{}: {error}",
                        i18n::display("host.tools_dialogs.toast.failed_to_save_ics_file")
                    ));
                }
            },
        ),
        Ok(None) => {}
        Err(error) => s.ui.toasts.error(error.to_string()),
    });
}

pub fn delete(s: &mut State, event_id: String, title: String) {
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("dialog.group_event_edit.delete_confirm"),
            title,
            i18n::display("common.actions.delete"),
            move |s, _| {
                let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
                let (group, event) = (id.clone(), event_id.clone());
                s.backend.call(
                    "app__vrchat_tools_group_event_delete",
                    move |host| async move { super::api::unwrap(host.vrchat_remote().delete_group_event(group, event).await) },
                    move |s, result: Result<Value, String>, _| {
                        let done = i18n::display("dialog.group_event_edit.delete_success");
                        let failed = i18n::display("dialog.group_event_edit.delete_error");
                        if super::editor::done(s, &id, generation, result.map(drop), &done, &failed) {
                            reload(s);
                        }
                    },
                );
            },
        )
        .danger(),
    );
}

