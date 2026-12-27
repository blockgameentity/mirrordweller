//! The open record of past instances: loading it, its details and deleting.

use std::collections::HashMap;

use rune::{TextEdit, Tx};
use vrcx_0_application_game::InstanceHistoryQueryInput;

use crate::backend::Host;
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::Confirm;

use super::common;
use super::history_model::{Sort, Visit};
use crate::features::worlds::visit as panel;

#[derive(Debug, Clone, Default)]
pub(super) struct History {
    pub generation: u64,
    pub kind: Kind,
    pub id: String,
    pub title: String,
    pub load: Load,
    pub visits: Vec<Visit>,
    pub query: TextEdit,
    pub sort: Sort,
    pub descending: bool,
    pub details: Option<panel::Details>,
    /// Where the open menu of a visit was asked for.
    pub menu_at: Option<rune::PointerPress>,
    /// Names of creators and players who are not friends.
    pub names: HashMap<String, String>,
}

impl History {
    /// The name shown for a visit's creator.
    pub(super) fn owner_name(&self, s: &State, visit: &Visit) -> String {
        match visit.owner() {
            Some((true, id)) if visit.group_name.is_empty() => {
                self.names.get(&id).cloned().unwrap_or(id)
            }
            Some((true, _)) => visit.group_name.clone(),
            Some((false, id)) => self.name(s, &id),
            None => "\u{2014}".to_owned(),
        }
    }

    pub(super) fn name(&self, s: &State, user_id: &str) -> String {
        self.names.get(user_id).cloned().unwrap_or_else(|| common::name_of(s, user_id))
    }
}

fn visits(host: &Host, kind: Kind, id: String) -> Result<Vec<Visit>, String> {
    let say = |error: vrcx_0_application_core::Error| error.to_string();
    let data = host.local_data();
    Ok(match kind {
        Kind::World => data
            .previous_instances_by_world_id(id)
            .map_err(say)?
            .into_iter()
            .map(|row| Visit {
                created_at: row.created_at,
                location: row.location,
                time: row.time,
                world_name: row.world_name,
                group_name: row.group_name,
                ..Visit::default()
            })
            .collect(),
        Kind::Group => {
            let mut list: Vec<Visit> = Vec::new();
            for row in data.previous_instances_by_group_id(id).map_err(say)? {
                let visit = Visit {
                    created_at: row.created_at,
                    location: row.location,
                    time: row.time,
                    world_name: row.world_name,
                    group_name: row.group_name,
                    ..Visit::default()
                };
                match list.iter_mut().find(|known| known.location == visit.location) {
                    Some(known) => *known = visit,
                    None => list.push(visit),
                }
            }
            list
        }
        _ => data
            .instance_history_query(InstanceHistoryQueryInput {
                user_id: id,
                ..InstanceHistoryQueryInput::default()
            })
            .map_err(say)?
            .into_iter()
            .map(|row| Visit {
                created_at: row.created_at,
                location: row.location,
                time: row.time,
                world_name: row.world_name,
                group_name: row.group_name,
                events: row.events,
                last_ts: row.last_ts,
            })
            .collect(),
    })
}

pub(super) fn current(s: &mut State, generation: u64) -> Option<&mut History> {
    s.features.invites.history.as_mut().filter(|history| history.generation == generation)
}

pub(super) fn open(s: &mut State, kind: Kind, id: &str, title: &str, _tx: &mut Tx) {
    let generation = s.features.invites.next();
    s.features.invites.history = Some(History {
        generation,
        kind,
        id: id.to_owned(),
        title: title.to_owned(),
        load: Load::Loading,
        descending: true,
        ..History::default()
    });
    load(s);
}

pub(super) fn load(s: &mut State) {
    let Some(history) = s.features.invites.history.as_mut() else { return };
    history.load = Load::Loading;
    let (generation, kind, id) = (history.generation, history.kind, history.id.clone());
    s.backend.blocking(
        "app__game_log_previous_instances",
        move |host| visits(host, kind, id),
        move |s, result, _tx| {
            let Some(history) = current(s, generation) else { return };
            match result {
                Ok(visits) => {
                    history.visits = visits;
                    history.load = Load::Ready;
                    let creators = history
                        .visits
                        .iter()
                        .filter(|visit| visit.group_name.is_empty())
                        .filter_map(Visit::owner)
                        .collect();
                    resolve_names(s, generation, creators);
                }
                Err(error) => history.load = Load::Failed(error),
            }
        },
    );
}

/// Asks VRChat for the names not already known, as `(is a group, id)`.
fn resolve_names(s: &mut State, generation: u64, ids: Vec<(bool, String)>) {
    let mut wanted: Vec<(bool, String)> = Vec::new();
    for (group, id) in ids {
        let known = !group && common::name_of(s, &id) != id;
        if !known && !wanted.iter().any(|(_, it)| *it == id) {
            wanted.push((group, id));
        }
    }
    if let Some(history) = current(s, generation) {
        wanted.retain(|(_, id)| !history.names.contains_key(id));
    }
    wanted.truncate(50);
    for (group, id) in wanted {
        let asked = id.clone();
        s.backend.call(
            if group { "app__vrchat_group_get" } else { "app__vrchat_user_profile_get" },
            move |host| async move {
                let (response, key) = if group {
                    let input = serde_json::from_value(serde_json::json!({ "groupId": asked }))
                        .map_err(|error| error.to_string())?;
                    (host.groups().get(input).await.map_err(|error| error.to_string()), "name")
                } else {
                    let response = host.vrchat_remote().user_profile(asked, false).await;
                    (response.map_err(|error| error.to_string()), "displayName")
                };
                common::vrchat_json(response).map(|json| common::field(&json, key))
            },
            move |s, result, _tx| {
                // A name that cannot be had leaves the id showing.
                if let (Some(history), Ok(name)) = (current(s, generation), result) {
                    if !name.is_empty() {
                        history.names.insert(id, name);
                    }
                }
            },
        );
    }
}

/// Where the shared visit panel finds the dialog's details.
pub(super) const PLACE: panel::Place = panel::Place {
    get: |s| s.features.invites.history.as_ref()?.details.as_ref(),
    get_mut: |s| s.features.invites.history.as_mut()?.details.as_mut(),
    close: |s| {
        if let Some(history) = s.features.invites.history.as_mut() {
            history.details = None;
        }
    },
    // A profile opens in the dock, which the dialog would cover.
    leave: |s| s.features.invites.history = None,
    width: |_| 720.0,
};

pub(super) fn show_details(s: &mut State, index: usize) {
    let Some(history) = s.features.invites.history.as_mut() else { return };
    let Some(visit) = history.visits.get(index).cloned() else { return };
    let (previous, names) = (history.details.take(), history.names.clone());
    let mut details = panel::start(s, visit, previous.as_ref());
    details.names.extend(names);
    if let Some(history) = s.features.invites.history.as_mut() {
        history.details = Some(details);
    }
    panel::load(s, PLACE);
}

/// Asks, then removes the record of one visit.
pub(super) fn delete(s: &mut State, index: usize) {
    let Some(history) = s.features.invites.history.as_ref() else { return };
    let Some(visit) = history.visits.get(index).cloned() else { return };
    let (generation, kind) = (history.generation, history.kind);
    let when = panel::written(super::history_model::ms(&visit.created_at), i18n::moment::recent);
    let which = match visit.world_name.trim() {
        "" => when,
        world => format!("{} \u{b7} {when}", crate::ui::one_line(world)),
    };
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("dialog.previous_instances_table.modal.delete_instance_record"),
            which,
            i18n::display("common.actions.delete"),
            move |s: &mut State, _tx: &mut Tx| remove(s, generation, kind, visit.clone()),
        )
        .danger(),
    );
}

fn remove(s: &mut State, generation: u64, kind: Kind, visit: Visit) {
    if kind == Kind::User && visit.events.is_empty() {
        s.ui.toasts.error(i18n::display(
            "dialog.previous_instances.error.this_user_instance_row_cannot_be_deleted_without_event_ids",
        ));
        return;
    }
    let (location, events) = (visit.location.clone(), visit.events.clone());
    s.backend.blocking(
        "app__game_log_instance_delete",
        move |host| {
            let data = host.local_data();
            if kind == Kind::User {
                data.game_log_instance_delete(location, events)
            } else {
                data.game_log_instance_delete_by_location(location)
            }
        },
        move |s, result, _tx| match result {
            Ok(_) => {
                if let Some(history) = current(s, generation) {
                    history.visits.retain(|it| *it != visit);
                    if history.details.as_ref().is_some_and(|d| d.visit == visit) {
                        history.details = None;
                    }
                }
                s.ui.toasts.success(i18n::display(
                    "dialog.previous_instances.success.instance_record_deleted",
                ));
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}
