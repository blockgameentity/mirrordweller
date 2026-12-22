//! The open record of past instances: loading it, its details and deleting.

use std::collections::HashMap;

use rune::{TextEdit, Tx};
use vrcx_0_application_game::InstanceHistoryQueryInput;
use vrcx_0_contracts::game_log_query::{GameLogQuery, GameLogQueryOutput};
use vrcx_0_contracts::AvatarWearSegment;

use crate::backend::Host;
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::Confirm;

use super::common;
use super::history_model::{self as model, Player, PlayerEvent, Sort, Visit};

#[derive(Debug, Clone, Default)]
pub(super) struct Details {
    pub visit: Visit,
    pub load: Load,
    pub players: Vec<Player>,
    /// `(leave time, name, user id, duration)` of every stay.
    pub rows: Vec<(i64, String, String, i64)>,
    pub avatars: Vec<AvatarWearSegment>,
    /// The timeline rather than the table.
    pub timeline: bool,
}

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
    pub details: Option<Details>,
    /// Names of creators and players who are not friends.
    pub names: HashMap<String, String>,
}

impl History {
    /// The name shown for a visit's creator.
    pub(super) fn owner_name(&self, s: &State, visit: &Visit) -> String {
        match model::owner(visit) {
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

fn query(host: &Host, query: GameLogQuery) -> Result<GameLogQueryOutput, String> {
    host.local_data().game_log_query(query).map_err(|error| error.to_string())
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
                        .filter_map(model::owner)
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

struct Loaded {
    players: Vec<Player>,
    rows: Vec<(i64, String, String, i64)>,
    avatars: Vec<AvatarWearSegment>,
}

fn load_details(
    host: &Host,
    me: String,
    location: String,
    window: Option<(i64, i64)>,
    ongoing: bool,
) -> Result<Loaded, String> {
    let request = GameLogQuery::PlayersFromInstanceRows { location: location.clone() };
    let events = match query(host, request)? {
        GameLogQueryOutput::PlayersFromInstanceRows(rows) => rows
            .into_iter()
            .map(|row| PlayerEvent {
                row_id: row.row_id,
                created_at: row.created_at,
                name: row.display_name.trim().to_owned(),
                user_id: row.user_id.trim().to_owned(),
                time: row.time,
                kind: row.r#type,
            })
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let rows = match query(host, GameLogQuery::PlayerDetailFromInstance { location })? {
        GameLogQueryOutput::PlayerDetailFromInstance(rows) => rows
            .into_iter()
            .map(|row| {
                (model::ms(&row.created_at), row.display_name, row.user_id, row.time)
            })
            .collect(),
        _ => Vec::new(),
    };
    let mut avatars = Vec::new();
    if let Some((start, end)) = window.filter(|_| !me.is_empty()) {
        let end = if ongoing { chrono::Utc::now().timestamp_millis() } else { end };
        avatars = host
            .local_data()
            .avatar_wear_segments(me, start, end)
            .map_err(|error| error.to_string())?;
        // Each lasts until the next one; the first from arrival.
        for i in 0..avatars.len() {
            avatars[i].ended_at_ms = avatars.get(i + 1).map_or(end, |next| next.started_at_ms);
        }
        if let Some(first) = avatars.first_mut() {
            first.started_at_ms = start;
        }
    }
    Ok(Loaded { players: model::players(&events), rows, avatars })
}

pub(super) fn show_details(s: &mut State, index: usize) {
    let me = s.store.me().to_owned();
    let here = common::current_location(s);
    let running = s.store.connection.game_running;
    let Some(history) = s.features.invites.history.as_mut() else { return };
    let Some(visit) = history.visits.get(index).cloned() else { return };
    let location = visit.location.clone();
    let window = model::window(&visit);
    let ongoing = running && here == location && window.is_some_and(|(a, b)| b <= a);
    history.details =
        Some(Details { visit, load: Load::Loading, ..Details::default() });
    let generation = history.generation;
    let wanted = location.clone();
    s.backend.blocking(
        "app__game_log_query",
        move |host| load_details(host, me, location, window, ongoing),
        move |s, result, _tx| {
            let Some(history) = current(s, generation) else { return };
            let Some(details) = history.details.as_mut() else { return };
            if details.visit.location != wanted {
                return;
            }
            match result {
                Ok(loaded) => {
                    details.load = Load::Ready;
                    details.players = loaded.players;
                    details.rows = loaded.rows;
                    details.avatars = loaded.avatars;
                    let unnamed = details
                        .players
                        .iter()
                        .filter(|p| !p.user_id.is_empty())
                        .filter(|p| p.name.is_empty() || p.name == p.user_id)
                        .map(|p| (false, p.user_id.clone()))
                        .collect();
                    resolve_names(s, generation, unnamed);
                }
                Err(error) => details.load = Load::Failed(error),
            }
        },
    );
}

/// Asks, then removes the record of one visit.
pub(super) fn delete(s: &mut State, index: usize) {
    let Some(history) = s.features.invites.history.as_ref() else { return };
    let Some(visit) = history.visits.get(index).cloned() else { return };
    let (generation, kind) = (history.generation, history.kind);
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("dialog.previous_instances_table.modal.delete_instance_record"),
            visit.location.clone(),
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
