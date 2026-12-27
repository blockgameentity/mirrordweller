//! What the widgets show: the same reads React made, one per distinct setting.

use std::collections::HashSet;
use std::time::Duration;

use serde_json::{Value, json};
use vrcx_0_contracts::feed::FeedLatestQueryInput;
use vrcx_0_contracts::game_log_query::{GameLogQuery, GameLogQueryOutput};

use crate::backend::events::Event;
use crate::dashboard::{filter_list, resolve_panel_key};
use crate::state::{Route, State};
use crate::store::Load;

pub use super::roster::{Player, Room};

pub const FEED_TYPES: [&str; 6] = ["GPS", "Online", "Offline", "Status", "Avatar", "Bio"];
pub const LOG_TYPES: [&str; 9] = [
    "Location", "OnPlayerJoined", "OnPlayerLeft", "PortalSpawn", "VideoPlay", "Event",
    "External", "StringLoad", "ImageLoad",
];
pub const FEED_MAX: usize = 100;
pub const LOG_MAX: usize = 200;

/// The read behind a widget. Panels with the same settings share it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Query {
    Feed { filters: Vec<String>, favorites_only: bool },
    Log { filters: Vec<String> },
    Players,
}

/// One feed or game-log entry.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Line {
    pub kind: String,
    pub created_at: String,
    pub at_ms: i64,
    pub user_id: String,
    pub name: String,
    pub location: String,
    pub world_name: String,
    pub group_name: String,
    pub status: String,
    /// The status message, the avatar's name or what the entry says.
    pub text: String,
    pub video_url: String,
    pub video_id: String,
}

#[derive(Debug, Clone, Default)]
pub struct Cell {
    pub load: Load,
    pub lines: Vec<Line>,
    pub room: Room,
    busy: bool,
    stale: bool,
}

impl Cell {
    #[must_use]
    pub fn ready(lines: Vec<Line>, room: Room) -> Self {
        Self { load: Load::Ready, lines, room, busy: false, stale: false }
    }
}

impl Line {
    /// Reads a feed or game-log row in the shape the frontend received it.
    #[must_use]
    pub fn from_value(row: &Value) -> Self {
        let text = |key: &str| row.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
        let kind = text("type");
        let detail = match kind.as_str() {
            "Status" => crate::searchpage::replace_bio_symbols(&text("statusDescription")),
            "Avatar" => text("avatarName"),
            "VideoPlay" => Some(text("videoName")).filter(|n| !n.is_empty()).unwrap_or_else(|| text("videoUrl")),
            "Event" => text("data"),
            "External" => text("message"),
            "StringLoad" | "ImageLoad" => text("resourceUrl"),
            _ => String::new(),
        };
        let created_at = text("created_at");
        Self {
            at_ms: crate::iso::parse_millis(&created_at).unwrap_or(0),
            created_at,
            user_id: text("userId").trim().to_owned(),
            name: text("displayName").trim().to_owned(),
            location: text("location"),
            world_name: text("worldName"),
            group_name: text("groupName"),
            status: text("status"),
            text: detail,
            video_url: text("videoUrl"),
            video_id: text("videoId"),
            kind,
        }
    }
}

/// The stored `filters` that name a real type.
#[must_use]
pub fn filters(config: &Value, types: &[&str]) -> Vec<String> {
    filter_list(Some(config))
        .iter()
        .filter_map(Value::as_str)
        .filter(|f| types.contains(f))
        .map(str::to_owned)
        .collect()
}

/// The read a panel needs, when it is a widget.
#[must_use]
pub fn query_of(panel: &Value) -> Option<Query> {
    let config = panel.get("config").cloned().unwrap_or_default();
    match resolve_panel_key(Some(panel))?.as_str() {
        "widget:feed" => Some(Query::Feed {
            filters: filters(&config, &FEED_TYPES),
            favorites_only: config.get("favoritesOnly") == Some(&Value::Bool(true)),
        }),
        "widget:game-log" => Some(Query::Log { filters: filters(&config, &LOG_TYPES) }),
        "widget:instance" => Some(Query::Players),
        _ => None,
    }
}

fn wanted(s: &State) -> Vec<Query> {
    let mut seen = HashSet::new();
    super::shown(s)
        .into_iter()
        .flat_map(|board| board.rows.iter().flat_map(|row| row.panels.iter()))
        .filter_map(query_of)
        .filter(|query| seen.insert(query.clone()))
        .collect()
}

/// Starts whatever the shown widgets still miss.
pub fn ensure(s: &mut State) {
    if !s.signed_in || s.visible_route() != Route::Dashboard {
        return;
    }
    let revision = s.store.favorites.revision;
    if s.features.dashboard.favorites_seen != revision {
        s.features.dashboard.favorites_seen = revision;
        invalidate(s, |query| matches!(query, Query::Feed { favorites_only: true, .. }));
    }
    for query in wanted(s) {
        let cell = s.features.dashboard.data.entry(query.clone()).or_default();
        if cell.busy || (cell.load == Load::Ready && !cell.stale) || matches!(cell.load, Load::Failed(_)) && !cell.stale {
            continue;
        }
        cell.busy = true;
        cell.stale = false;
        if cell.load != Load::Ready {
            cell.load = Load::Loading;
        }
        match &query {
            Query::Feed { filters, favorites_only } => load_feed(s, filters.clone(), *favorites_only, query),
            Query::Log { filters } => load_log(s, filters.clone(), query),
            Query::Players => super::roster::load(s),
        }
    }
}

pub fn invalidate(s: &mut State, which: impl Fn(&Query) -> bool) {
    for (query, cell) in &mut s.features.dashboard.data {
        if which(query) {
            cell.stale = true;
        }
    }
}

pub(super) fn finish(s: &mut State, query: &Query, result: Result<(Vec<Line>, Room), String>) {
    let Some(cell) = s.features.dashboard.data.get_mut(query) else { return };
    cell.busy = false;
    match result {
        Ok((lines, room)) => {
            cell.lines = lines;
            cell.room = room;
            cell.load = Load::Ready;
        }
        Err(error) => cell.load = Load::Failed(error),
    }
    // Something arrived while this was reading: read again.
    if cell.stale {
        ensure(s);
    }
}

/// The favourites the chosen groups name, every group when none is chosen.
fn favorite_ids(s: &State) -> Vec<String> {
    let favorites = &s.store.favorites;
    let chosen = &s.features.dashboard.prefs.groups;
    let mut ids: Vec<String> = if chosen.is_empty() {
        favorites
            .friends_by_group
            .values()
            .chain(favorites.local_friends.values())
            .flatten()
            .cloned()
            .collect()
    } else {
        chosen
            .iter()
            .filter_map(|key| match key.strip_prefix("local:") {
                Some(name) => favorites.local_friends.get(name),
                None => favorites.friends_by_group.get(key),
            })
            .flatten()
            .cloned()
            .collect()
    };
    ids.retain(|id| !id.is_empty());
    ids.sort();
    ids.dedup();
    ids
}

fn load_feed(s: &mut State, types: Vec<String>, favorites_only: bool, query: Query) {
    let me = s.store.me().to_owned();
    let ids = if favorites_only { favorite_ids(s) } else { Vec::new() };
    let prefs = &s.features.dashboard.prefs;
    let (excluded, location_hidden) = if prefs.hide_all {
        (prefs.hidden.clone(), Vec::new())
    } else {
        (Vec::new(), prefs.hidden.clone())
    };
    // An empty favourites list means "no filter" to the query.
    if favorites_only && ids.is_empty() {
        return finish(s, &query, Ok((Vec::new(), Room::default())));
    }
    s.backend.blocking(
        "app__feed_query_latest",
        move |host| {
            let input: FeedLatestQueryInput = serde_json::from_value(json!({
                "userId": me,
                "filters": types,
                "favoriteUserIds": ids,
                "excludedUserIds": excluded,
                "locationHiddenUserIds": location_hidden,
                "favoritesOnly": favorites_only,
                "maxRows": FEED_MAX,
            }))
            .map_err(|e| e.to_string())?;
            let result = host.local_data().query_feed_latest(input).map_err(|e| e.to_string())?;
            let lines = result
                .rows
                .into_iter()
                .filter_map(|row| serde_json::to_value(row).ok())
                .map(|row| Line::from_value(&row))
                .collect();
            Ok::<_, String>((lines, Room::default()))
        },
        move |s, result, _tx| finish(s, &query, result),
    );
}

fn load_log(s: &mut State, types: Vec<String>, query: Query) {
    s.backend.blocking(
        "app__game_log_query",
        move |host| {
            let max = Some(LOG_MAX as i64);
            let input = GameLogQuery::LookupRows {
                filters: types,
                vip_list: Vec::new(),
                max_entries: max,
                max_rows: max,
            };
            let output = host.local_data().game_log_query(input).map_err(|e| e.to_string())?;
            let GameLogQueryOutput::LookupRows(rows) = output else {
                return Err("unexpected game log answer".to_owned());
            };
            let lines = rows
                .into_iter()
                .take(LOG_MAX)
                .filter_map(|row| serde_json::to_value(row).ok())
                .map(|row| Line::from_value(&row))
                .collect();
            Ok::<_, String>((lines, Room::default()))
        },
        move |s, result, _tx| finish(s, &query, result),
    );
}

pub fn on_event(s: &mut State, event: &Event) {
    match event.name.as_str() {
        "gameLogProjection" | "addGameLogEvent" => {
            invalidate(s, |q| matches!(q, Query::Log { .. } | Query::Players));
        }
        "realtimeFeedProjection" => {
            // With history off nothing is written, so live entries are all there is.
            if s.features.dashboard.prefs.no_history {
                live(s, &event.payload);
            } else {
                invalidate(s, |q| matches!(q, Query::Feed { .. }));
            }
        }
        "realtimeEntryCorrection" => {
            invalidate(s, |q| matches!(q, Query::Feed { .. } | Query::Log { .. }));
        }
        _ => {}
    }
    ensure(s);
    tick(s);
}

fn live(s: &mut State, payload: &Value) {
    let upserts = payload.get("upserts").and_then(Value::as_array);
    let fresh: Vec<Line> = upserts
        .into_iter()
        .flatten()
        .filter_map(|upsert| upsert.get("entry"))
        .map(Line::from_value)
        .collect();
    for (query, cell) in &mut s.features.dashboard.data {
        let Query::Feed { filters, favorites_only: false } = query else { continue };
        for line in &fresh {
            if filters.is_empty() || filters.contains(&line.kind) {
                cell.lines.insert(0, line.clone());
            }
        }
        cell.lines.truncate(FEED_MAX);
    }
}

/// Moves the instance widget's timers on, twice a minute while it is shown.
pub fn tick(s: &mut State) {
    let shown = s.visible_route() == Route::Dashboard && wanted(s).contains(&Query::Players);
    if !shown || s.features.dashboard.ticking {
        return;
    }
    s.features.dashboard.ticking = true;
    s.backend.call_if(
        "dashboard__tick",
        |host| async move {
            loop {
                tokio::time::sleep(Duration::from_secs(30)).await;
                if host.app().is_visible() {
                    return Ok::<_, String>(());
                }
            }
        },
        |s, _result, _tx| {
            s.features.dashboard.ticking = false;
            let still_shown =
                s.visible_route() == Route::Dashboard && wanted(s).contains(&Query::Players);
            if still_shown {
                s.features.dashboard.ticks += 1;
                tick(s);
            }
            still_shown
        },
    );
}
