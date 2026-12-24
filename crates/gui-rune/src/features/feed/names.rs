//! Names for entries recorded without one: the friend log, then the game log.

use std::collections::{HashMap, HashSet};

use serde_json::Value;
use vrcx_0_contracts::game_log_query::{GameLogQuery, GameLogQueryOutput};

use super::control;
use super::kind::Kind;
use super::row::Row;
use crate::state::State;

#[derive(Debug, Clone, Default)]
pub struct Names {
    known: HashMap<String, String>,
    asked: HashSet<String>,
}

impl Names {
    #[must_use]
    pub fn len(&self) -> usize {
        self.known.len()
    }
}

fn usable(name: &str, user_id: &str) -> bool {
    let name = name.trim();
    !name.is_empty() && name != user_id && name != "Unknown" && !name.starts_with("usr_")
}

/// The name to show for a row's person.
pub fn of(s: &State, row: &Row) -> String {
    let id = &row.user_id;
    if usable(&row.display_name, id) {
        return row.display_name.clone();
    }
    if let Some(friend) = s.store.roster.friends.get(id) {
        if usable(&friend.name, id) {
            return friend.name.clone();
        }
    }
    s.features
        .feed
        .names
        .known
        .get(id)
        .cloned()
        .unwrap_or_else(|| crate::i18n::t("ui.feed.unknown_person", "Unknown"))
}

/// Looks up the people a list cannot name yet, and the avatars in it.
pub fn resolve(s: &mut State, column: Option<&str>) {
    let Some(stream) = control::stream(s, column) else { return };
    let mut missing: Vec<String> = Vec::new();
    let mut avatars: Vec<Row> = Vec::new();
    for row in &stream.rows {
        if row.kind == Some(Kind::Avatar) && avatars.len() < 30 {
            avatars.push(row.clone());
        }
        let id = &row.user_id;
        if id.is_empty()
            || usable(&row.display_name, id)
            || s.store.roster.friends.contains_key(id)
            || s.features.feed.names.asked.contains(id)
            || missing.contains(id)
            || missing.len() == 100
        {
            continue;
        }
        missing.push(id.clone());
    }
    super::places::resolve(s, column);
    for row in &avatars {
        super::avatar::lookup(s, row);
    }
    if missing.is_empty() {
        return;
    }
    s.features.feed.names.asked.extend(missing.iter().cloned());
    let me = s.store.me().to_owned();
    s.backend.blocking(
        "feed_names",
        move |host| {
            let data = host.local_data();
            let mut found = HashMap::new();
            let query = GameLogQuery::AllUserStats { user_ids: missing, display_names: Vec::new() };
            let stats = data.game_log_query(query).map_err(|error| error.to_string())?;
            if let GameLogQueryOutput::AllUserStats(rows) = stats {
                let rows = serde_json::to_value(rows).map_err(|error| error.to_string())?;
                keep(&mut found, rows.as_array());
            }
            let log = data.friend_log_current_list(me).map_err(|error| error.to_string())?;
            let log = serde_json::to_value(log).map_err(|error| error.to_string())?;
            keep(&mut found, log.as_array());
            Ok::<_, String>(found)
        },
        |s, result: Result<HashMap<String, String>, String>, _tx| match result {
            Ok(found) => s.features.feed.names.known.extend(found),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn keep(found: &mut HashMap<String, String>, rows: Option<&Vec<Value>>) {
    for row in rows.into_iter().flatten() {
        let id = row["userId"].as_str().unwrap_or_default().trim();
        let name = row["displayName"].as_str().unwrap_or_default().trim();
        if !id.is_empty() && usable(name, id) {
            found.insert(id.to_owned(), name.to_owned());
        }
    }
}
