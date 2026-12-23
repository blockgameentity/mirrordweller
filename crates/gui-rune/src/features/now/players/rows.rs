//! The rows the table shows: the roster joined with everything known of each
//! player, filtered and sorted.

use rune_kit::SortDir;
use serde_json::{Map, Value};

use super::model::{self, Row, Source};
use super::{groups, layout, mutual};
use crate::playerlist::{Counts, Scope};
use crate::state::State;

/// `parseTimeMs` of a join or start time.
pub fn time_ms(value: &str) -> i64 {
    crate::feedtime::parse_timestamp(value).unwrap_or(0)
}

/// When the current stay began.
pub fn started_ms(s: &State) -> i64 {
    let started = time_ms(crate::features::now::live::roster_started_at(s));
    if started > 0 { started } else { time_ms(&s.features.now.players.context.created_at) }
}

fn current_user(s: &State) -> Option<&Value> {
    s.store.session.as_ref().map(|session| &session.user)
}

fn friend_record(s: &State, id: &str) -> Option<Map<String, Value>> {
    let friend = s.store.roster.friends.get(id)?;
    let mut record = (*friend.extra).clone();
    for (key, value) in [
        ("status", &friend.status),
        ("statusDescription", &friend.status_text),
        ("iconUrl", &friend.icon_url),
    ] {
        record.insert(key.to_owned(), Value::String(value.clone()));
    }
    Some(record)
}

fn row(s: &State, source: &Source) -> Row {
    let players = &s.features.now.players;
    let id = source.user_id.as_str();
    let is_me = !id.is_empty() && id == s.store.me();
    let record = if is_me {
        current_user(s).and_then(Value::as_object).cloned()
    } else {
        model::merge(friend_record(s, id), players.profiles.get(id))
    };
    let moderation = players.moderation.get(id).copied().unwrap_or_default();
    let favorites = &s.store.favorites;
    let mut row = Row {
        key: format!("{id}:{}", source.name),
        user_id: id.to_owned(),
        name: source.name.clone(),
        is_me,
        friend: s.store.roster.friends.contains_key(id),
        favorite: !id.is_empty()
            && (favorites.friend_ids.iter().any(|f| f == id)
                || favorites.local_friends.values().any(|ids| ids.iter().any(|f| f == id))),
        blocked: moderation.block,
        muted: moderation.mute,
        joined_ms: source.joined_ms,
        ..Row::default()
    };
    if let Some(record) = record {
        model::describe(&mut row, &record);
        if row.name.is_empty() {
            row.name = record.get("displayName").and_then(Value::as_str).unwrap_or(id).to_owned();
        }
    }
    row
}

/// Everyone in the instance, unfiltered.
pub fn all(s: &State) -> Vec<Row> {
    let players = &s.features.now.players;
    if !s.features.now.live.game_running || players.location.is_empty() {
        return Vec::new();
    }
    let my_name = current_user(s)
        .and_then(|user| user.get("displayName"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    model::source_rows(&players.players, s.store.me(), my_name, players.context.facts_known, started_ms(s))
        .iter()
        .map(|source| row(s, source))
        .collect()
}

pub fn scope(s: &State) -> Scope {
    s.features.now.players.scope.unwrap_or(Scope::All)
}

pub fn counts(rows: &[Row]) -> Counts {
    let flat: Vec<_> = rows.iter().map(Row::filter_row).collect();
    crate::playerlist::count_scopes(&flat)
}

/// Searched, scoped and in the table's order.
pub fn shown(s: &State, mut rows: Vec<Row>, now_ms: i64) -> Vec<Row> {
    let players = &s.features.now.players;
    let (query, scope) = (players.query.text.as_str(), scope(s));
    rows.retain(|row| row.matches(query, scope));
    let (column, dir) = players.layout.table.sort().unwrap_or(("timer", SortDir::Descending));
    // The hidden mutual column cannot order the table.
    if column == layout::MUTUALS && !players.scan.shown {
        model::sort(&mut rows, "timer", true, now_ms, |_| None);
        return rows;
    }
    model::sort(&mut rows, column, dir == SortDir::Descending, now_ms, |row| {
        if column == layout::MUTUALS {
            mutual::count(s, &row.user_id)
        } else {
            groups::of(s, &row.user_id).and_then(|(_, order)| order)
        }
    });
    rows
}
