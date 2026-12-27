//! The rows the table shows: the roster joined with everything known of each
//! player, filtered and sorted.

use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use rune_kit::SortDir;
use serde_json::Value;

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

fn row(s: &State, source: &Source) -> Row {
    let players = &s.features.now.players;
    let id = source.user_id.as_str();
    let is_me = !id.is_empty() && id == s.store.me();
    let moderation = players.moderation.get(id).copied().unwrap_or_default();
    let favorites = &s.store.favorites;
    let mut row = Row {
        key: format!("{id}:{}", source.name),
        user_id: id.to_owned(),
        name: source.name.clone(),
        is_me,
        friend: s.store.roster.friends.contains_key(id),
        favorite: favorites.is_friend_favorite(id),
        blocked: moderation.block,
        muted: moderation.mute,
        joined_ms: source.joined_ms,
        ..Row::default()
    };
    if is_me {
        if let Some(record) = current_user(s).and_then(Value::as_object) {
            model::describe(&mut row, record);
            if row.name.is_empty() {
                row.name = record.get("displayName").and_then(Value::as_str).unwrap_or(id).to_owned();
            }
        }
    } else {
        let friend = s.store.roster.friends.get(id);
        let profile = players.profiles.get(id).and_then(Value::as_object);
        model::describe_from_sources(&mut row, friend, profile, id);
    }
    if row.bio_links.is_empty() {
        row.bio_links = players.links.get(id).cloned().unwrap_or_default();
    }
    row
}

#[derive(PartialEq, Eq)]
struct AllCacheKey {
    game_running: bool,
    location: String,
    me: String,
    started_ms: i64,
    facts_known: bool,
    players_fp: u64,
    roster_rev: u64,
    roster_len: usize,
    favorites_rev: u64,
    profiles_len: usize,
    links_len: usize,
    moderation_len: usize,
    my_name: String,
}

thread_local! {
    static ALL_CACHE: RefCell<Option<(AllCacheKey, Rc<Vec<Row>>)>> = const { RefCell::new(None) };
}

/// Everyone in the instance, unfiltered, cached across frames while inputs are unchanged.
pub fn all_rc(s: &State) -> Rc<Vec<Row>> {
    let players = &s.features.now.players;
    if !s.features.now.live.game_running || players.location.is_empty() {
        return Rc::new(Vec::new());
    }
    let me = s.store.me();
    let my_name = current_user(s)
        .and_then(|user| user.get("displayName"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let started = started_ms(s);
    let mut h = DefaultHasher::new();
    players.players.len().hash(&mut h);
    for src in &players.players {
        src.user_id.hash(&mut h);
        src.name.hash(&mut h);
        src.joined_ms.hash(&mut h);
    }
    let players_fp = h.finish();

    ALL_CACHE.with(|cell| {
        let mut slot = cell.borrow_mut();
        if let Some((key, cached)) = slot.as_ref() {
            if key.game_running == s.features.now.live.game_running
                && key.started_ms == started
                && key.facts_known == players.context.facts_known
                && key.players_fp == players_fp
                && key.roster_rev == s.store.roster.revision
                && key.roster_len == s.store.roster.friends.len()
                && key.favorites_rev == s.store.favorites.revision
                && key.profiles_len == players.profiles.len()
                && key.links_len == players.links.len()
                && key.moderation_len == players.moderation.len()
                && key.location == players.location
                && key.me == me
                && key.my_name == my_name
            {
                return Rc::clone(cached);
            }
        }
        let built: Rc<Vec<Row>> = Rc::new(
            model::source_rows(&players.players, me, my_name, players.context.facts_known, started)
                .iter()
                .map(|source| row(s, source))
                .collect(),
        );
        *slot = Some((
            AllCacheKey {
                game_running: s.features.now.live.game_running,
                location: players.location.clone(),
                me: me.to_owned(),
                started_ms: started,
                facts_known: players.context.facts_known,
                players_fp,
                roster_rev: s.store.roster.revision,
                roster_len: s.store.roster.friends.len(),
                favorites_rev: s.store.favorites.revision,
                profiles_len: players.profiles.len(),
                links_len: players.links.len(),
                moderation_len: players.moderation.len(),
                my_name: my_name.to_owned(),
            },
            Rc::clone(&built),
        ));
        built
    })
}

/// Everyone in the instance, unfiltered.
#[allow(dead_code)]
pub fn all(s: &State) -> Vec<Row> {
    (*all_rc(s)).clone()
}

pub fn scope(s: &State) -> Scope {
    s.features.now.players.scope.unwrap_or(Scope::All)
}

pub fn counts(rows: &[Row]) -> Counts {
    let mut counts = Counts::default();
    for row in rows {
        counts.all += 1;
        if row.friend {
            counts.friend += 1;
        }
        if row.favorite {
            counts.favorite += 1;
        }
        if row.blocked || row.muted {
            counts.restricted += 1;
        }
    }
    counts
}

/// Searched, scoped and in the table's order.
pub fn shown(s: &State, all: &[Row], now_ms: i64) -> Vec<Row> {
    let players = &s.features.now.players;
    let normalized_query = crate::playerlist::normalized_search_text(players.query.text.as_str());
    let active_scope = scope(s);
    let mut rows: Vec<Row> = all
        .iter()
        .filter(|row| row.matches_normalized(&normalized_query, active_scope))
        .cloned()
        .collect();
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
