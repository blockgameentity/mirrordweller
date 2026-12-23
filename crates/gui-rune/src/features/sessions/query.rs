//! What each view asks the database for.

use vrcx_0_application_game::{GameLogSessionDto, GameLogSessionsQueryInput};
use vrcx_0_contracts::game_log_query::{GameLogQuery, GameLogQueryOutput, GameLogRowOutput};

use super::prefs::View;
use crate::backend::Host;
use crate::state::State;

const DEFAULT_MAX_TABLE_SIZE: i64 = 500;
const DEFAULT_SEARCH_LIMIT: i64 = 50_000;

/// How many visits are asked for at first, and added by "Load more".
pub const PAGE: usize = 20;
pub const LIMIT_MAX: usize = 1000;

/// Favourite friends, on VRChat or on this machine.
pub fn favorite_ids(s: &State) -> Vec<String> {
    let favorites = &s.store.favorites;
    let mut ids: Vec<String> = favorites
        .friend_ids
        .iter()
        .chain(favorites.local_friends.values().flatten())
        .map(|id| id.trim().to_owned())
        .filter(|id| !id.is_empty())
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

fn kinds(s: &State) -> Vec<String> {
    s.features.sessions.prefs.filter().kinds.iter().map(|kind| (*kind).to_owned()).collect()
}

fn favorites_filter(s: &State) -> Vec<String> {
    if s.features.sessions.prefs.filter().favorites_only {
        favorite_ids(s)
    } else {
        Vec::new()
    }
}

/// The visits the list asks for.
pub fn sessions_input(s: &State, limit: usize) -> GameLogSessionsQueryInput {
    let slice = &s.features.sessions;
    GameLogSessionsQueryInput {
        search: slice.committed.trim().to_owned(),
        filters: kinds(s),
        favorite_user_ids: favorites_filter(s),
        date_from: slice.prefs.date_from.clone(),
        date_to: slice.prefs.date_to.clone(),
        limit: i64::try_from(limit).unwrap_or(25),
        max_table_size: slice.prefs.max_table_size,
        search_limit: slice.prefs.search_limit,
    }
}

/// The rows the table asks for.
pub fn rows_query(s: &State) -> GameLogQuery {
    let slice = &s.features.sessions;
    let positive = |value: i64, fallback: i64| if value > 0 { value } else { fallback };
    let max_table = positive(slice.prefs.max_table_size, DEFAULT_MAX_TABLE_SIZE);
    let search_limit = positive(slice.prefs.search_limit, DEFAULT_SEARCH_LIMIT);
    let search = slice.committed.trim().to_owned();
    let filters = kinds(s);
    let vip_list = favorites_filter(s);
    if search.is_empty() {
        return GameLogQuery::LookupRows {
            filters,
            vip_list,
            max_entries: Some(max_table),
            max_rows: Some(max_table),
        };
    }
    let current_user_id = s.store.me().to_owned();
    let (max_entries, max_rows) = (Some(search_limit), Some(search_limit));
    // A world or group id means "what happened there".
    if search.starts_with("wrld_") || search.starts_with("grp_") {
        GameLogQuery::RowsByLocation {
            instance_id: search,
            current_user_id,
            filters,
            vip_list,
            max_entries,
            max_rows,
        }
    } else {
        GameLogQuery::SearchRows { search, current_user_id, filters, vip_list, max_entries, max_rows }
    }
}

/// What a read brought back.
pub enum Answer {
    Sessions(Vec<GameLogSessionDto>),
    Rows(Vec<GameLogRowOutput>),
}

fn rows_of(output: GameLogQueryOutput) -> Vec<GameLogRowOutput> {
    match output {
        GameLogQueryOutput::RowsByLocation(rows)
        | GameLogQueryOutput::LookupRows(rows)
        | GameLogQueryOutput::SearchRows(rows) => rows,
        _ => Vec::new(),
    }
}

/// Reads what the view on screen needs and hands it to `land`, unless the
/// question has changed meanwhile.
pub fn read(s: &State) {
    let generation = s.features.sessions.generation;
    let land = move |s: &mut State, result: Result<Answer, String>, tx: &mut rune::Tx| {
        if s.features.sessions.generation == generation {
            super::control::landed(s, result, tx);
        }
    };
    match s.features.sessions.prefs.view {
        View::Sessions => {
            let input = sessions_input(s, s.features.sessions.limit);
            s.backend.blocking(
                "app__game_log_sessions_query",
                move |host: &Host| {
                    host.local_data()
                        .game_log_sessions_query(input)
                        .map(Answer::Sessions)
                        .map_err(|error| error.to_string())
                },
                land,
            );
        }
        View::Table => {
            let query = rows_query(s);
            s.backend.blocking(
                "app__game_log_query",
                move |host: &Host| {
                    host.local_data()
                        .game_log_query(query)
                        .map(|output| Answer::Rows(rows_of(output)))
                        .map_err(|error| error.to_string())
                },
                land,
            );
        }
    }
}
