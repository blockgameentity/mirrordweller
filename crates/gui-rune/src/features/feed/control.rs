//! Loading: the saved settings, the newest entries, older pages.

use vrcx_0_host_desktop::host_capabilities::current_host_capabilities;
use rune::Tx;

use super::columns;
use super::kind::{self, Kind};
use super::prefs::{self, Prefs, View};
use super::query::{PAGE_SIZE, Query};
use super::stream::{Limits, Stream};
use crate::feedcolumns::Column;
use crate::state::{Route, State};
use crate::store::Load;

/// Opens the feed narrowed to these people.
pub fn show_people(s: &mut State, user_ids: Vec<String>, tx: &mut Tx) {
    s.features.feed.scoped = user_ids;
    crate::shell::go(s, Route::Feed, tx);
}

/// Opens the feed narrowed to one person.
pub fn show_person(s: &mut State, user_id: &str, tx: &mut Tx) {
    show_people(s, vec![user_id.to_owned()], tx);
}

/// The route became visible: read the settings, then the entries.
pub fn open(s: &mut State, _tx: &mut Tx) {
    start_clock(s);
    if s.features.feed.load != Load::Ready {
        s.features.feed.load = Load::Loading;
    }
    s.backend.blocking(
        "feed_settings",
        |host| Ok::<_, String>(prefs::read(host)),
        |s, result: Result<Prefs, String>, _tx| match result {
            Ok(prefs) => {
                s.features.feed.prefs = prefs;
                s.features.feed.load = Load::Ready;
                reload(s);
            }
            Err(error) => s.features.feed.load = Load::Failed(error),
        },
    );
}

pub fn restart_main(s: &mut State) {
    let query = main_query(s);
    let waits = waits_for_favorites(s, None);
    let generation = s.features.feed.main.restart(query.clone());
    if !waits && !s.store.me().is_empty() {
        fetch(s, None, query, generation);
    }
}

/// Ticks once a minute while the feed is on screen.
fn start_clock(s: &mut State) {
    if s.features.feed.ticking {
        return;
    }
    s.features.feed.ticking = true;
    wait_a_minute(s);
}

fn wait_a_minute(s: &State) {
    s.backend.call_if(
        "feed_clock",
        |host| async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                if host.app().is_visible() {
                    return Ok::<_, String>(());
                }
            }
        },
        |s, _result, _tx| {
            if crate::features::route_on_screen(s, Route::Feed) {
                s.features.feed.tick += 1;
                wait_a_minute(s);
                true
            } else {
                s.features.feed.ticking = false;
                false
            }
        },
    );
}

pub fn limits(s: &State) -> Limits {
    let prefs = &s.features.feed.prefs;
    Limits { max_rows: prefs.max_rows, persistence_disabled: prefs.persistence_disabled }
}

/// (left out entirely, movements left out)
fn hidden(prefs: &Prefs) -> (Vec<String>, Vec<String>) {
    if prefs.hide_all {
        (prefs.hidden_users.clone(), Vec::new())
    } else {
        (Vec::new(), prefs.hidden_users.clone())
    }
}

/// What the list and the table ask for.
pub fn main_query(s: &State) -> Query {
    let feed = &s.features.feed;
    let favorites_only = feed.prefs.favorites_only && feed.scoped.is_empty();
    let (excluded, location_hidden) = hidden(&feed.prefs);
    Query {
        user_id: s.store.me().to_owned(),
        kinds: feed.prefs.kinds.clone(),
        favorite_ids: if favorites_only {
            columns::grouped_friend_ids(&s.store.favorites, &feed.prefs.grouped_groups)
        } else {
            Vec::new()
        },
        favorites_only,
        scoped: feed.scoped.clone(),
        excluded,
        location_hidden,
        search: feed.committed.clone(),
        date_from: feed.date_from.clone(),
        date_to: feed.date_to.clone(),
        nobody: false,
    }
}

/// What one column asks for.
pub fn column_query(s: &State, column: &Column) -> Query {
    let (mut excluded, location_hidden) = hidden(&s.features.feed.prefs);
    let (included, left_out) = columns::scope_ids(column, &s.store.favorites);
    for id in left_out {
        if !excluded.contains(&id) {
            excluded.push(id);
        }
    }
    let favorites_only = column.config.friend_scope.kind == "favorites";
    Query {
        user_id: s.store.me().to_owned(),
        kinds: kind::normalize(column.config.feed_types.iter().filter_map(|t| Kind::parse(t))),
        nobody: favorites_only && included.is_empty(),
        favorite_ids: included,
        favorites_only,
        excluded,
        location_hidden,
        ..Query::default()
    }
}

/// Whether a list waits for the favourites before it can be asked for.
pub fn waits_for_favorites(s: &State, column: Option<&Column>) -> bool {
    if s.store.favorites.load == Load::Ready {
        return false;
    }
    match column {
        None => s.features.feed.prefs.favorites_only && s.features.feed.scoped.is_empty(),
        Some(column) => {
            column.config.friend_scope.kind == "favorites"
                || column.config.friend_scope.excluded_favorite_group_keys.is_some()
        }
    }
}

/// Which stream a list is: the main one, or a column's.
pub fn stream_mut<'a>(s: &'a mut State, column: Option<&str>) -> Option<&'a mut Stream> {
    match column {
        None => Some(&mut s.features.feed.main),
        Some(id) => s.features.feed.column_streams.get_mut(id),
    }
}

pub fn stream<'a>(s: &'a State, column: Option<&str>) -> Option<&'a Stream> {
    match column {
        None => Some(&s.features.feed.main),
        Some(id) => s.features.feed.column_streams.get(id),
    }
}

/// Asks again for whatever the current view shows.
pub fn reload(s: &mut State) {
    s.features.feed.favorites_seen = s.store.favorites.revision;
    s.features.feed.expanded.clear();
    s.features.feed.fresh.clear();
    if s.features.feed.prefs.view == View::Columns {
        let list = s.features.feed.prefs.columns.clone();
        s.features
            .feed
            .column_streams
            .retain(|id, _| list.iter().any(|column| &column.id == id));
        for column in &list {
            let query = column_query(s, column);
            let waits = waits_for_favorites(s, Some(column));
            let stream = s.features.feed.column_streams.entry(column.id.clone()).or_default();
            let generation = stream.restart(query.clone());
            if !waits && !s.store.me().is_empty() {
                fetch(s, Some(column.id.clone()), query, generation);
            }
        }
    } else {
        restart_main(s);
    }
}

fn fetch(s: &State, column: Option<String>, query: Query, generation: u64) {
    let search_limit = s.features.feed.prefs.search_limit;
    s.backend.blocking(
        "query_feed",
        move |host| {
            if query.nobody {
                return Ok(super::query::Page {
                    rows: Vec::new(),
                    cursor: None,
                    has_more: false,
                    max_sequence: 0,
                });
            }
            query.first(host, search_limit)
        },
        move |s, result, _tx| {
            let limits = limits(s);
            let replay = s.features.feed.replay.clone();
            let Some(stream) = stream_mut(s, column.as_deref()) else { return };
            if stream.generation != generation {
                return;
            }
            match result {
                Ok(page) => stream.land(page, limits, &replay),
                Err(error) => stream.fail(error),
            }
            if column.is_none() {
                welcome(s);
            }
            super::names::resolve(s, column.as_deref());
        },
    );
}

/// A feed with nothing in it at all offers to import history.
fn welcome(s: &mut State) {
    let feed = &mut s.features.feed;
    let unfiltered = !feed.main.query.is_search()
        && feed.prefs.kinds.is_empty()
        && !feed.prefs.favorites_only;
    feed.welcome = !feed.prefs.welcome_seen
        && unfiltered
        && feed.main.load == Load::Ready
        && feed.main.rows.is_empty();
    if feed.welcome {
        feed.game_log_import = current_host_capabilities().runtime_game_log_ingest.supported;
    }
}

/// Fetches the page before the oldest row, when there is one.
pub fn load_older(s: &mut State, column: Option<&str>) -> bool {
    let limits = limits(s);
    let Some(stream) = stream_mut(s, column) else { return false };
    let Some(cursor) = stream.wants_older(limits) else { return false };
    stream.loading_older = true;
    let (query, generation) = (stream.query.clone(), stream.generation);
    let column = column.map(str::to_owned);
    s.backend.blocking(
        "query_feed_page",
        move |host| query.older(host, PAGE_SIZE, Some(cursor)),
        move |s, result, _tx| {
            let limits = self::limits(s);
            let Some(stream) = stream_mut(s, column.as_deref()) else { return };
            if stream.generation != generation {
                return;
            }
            match result {
                Ok(rows) => stream.append(rows, limits),
                Err(error) => {
                    stream.loading_older = false;
                    stream.has_more = false;
                    s.ui.toasts.error(error);
                }
            }
            super::names::resolve(s, column.as_deref());
        },
    );
    true
}

/// The rows on screen are `range`; the list has `count` of them.
pub fn seen(s: &mut State, column: Option<&str>, range: &std::ops::Range<usize>, count: usize) -> bool {
    let mut changed = false;
    let mut at_end = false;
    if let Some(stream) = stream_mut(s, column) {
        let at_top = range.start <= 1 && !stream.dropped_latest;
        if stream.at_top != at_top {
            stream.at_top = at_top;
            changed = true;
        }
        if at_top && stream.new_count != 0 {
            stream.new_count = 0;
            changed = true;
        }
        at_end = count > 0 && range.end + 8 >= count;
    }
    (at_end && load_older(s, column)) || changed
}

/// Back to the newest entries.
pub fn to_latest(s: &mut State, column: Option<&str>) {
    let Some(stream) = stream_mut(s, column) else { return };
    stream.at_top = true;
    stream.new_count = 0;
    if stream.dropped_latest {
        let query = stream.query.clone();
        let generation = stream.restart(query.clone());
        fetch(s, column.map(str::to_owned), query, generation);
    }
}

pub fn toggle_kind(s: &mut State, kind: Kind) {
    let prefs = &mut s.features.feed.prefs;
    prefs.kinds = kind::toggle(&prefs.kinds, kind);
    changed_filters(s);
}

pub fn set_kinds(s: &mut State, kinds: Vec<Kind>) {
    s.features.feed.prefs.kinds = kind::normalize(kinds);
    changed_filters(s);
}

pub fn toggle_favorites_only(s: &mut State) {
    s.features.feed.prefs.favorites_only = !s.features.feed.prefs.favorites_only;
    changed_filters(s);
}

fn changed_filters(s: &mut State) {
    prefs::save_filters(s);
    reload(s);
}

pub fn commit_search(s: &mut State, text: String) {
    s.features.feed.search.text = text.clone();
    s.features.feed.committed = text;
    reload(s);
}

/// Narrows to one world: the box shows its name, the query asks by its id.
pub fn commit_world(s: &mut State, world_id: String, name: String) {
    s.features.feed.search.text = name;
    s.features.feed.committed = world_id;
    reload(s);
}

pub fn set_scope(s: &mut State, user_ids: Vec<String>) {
    s.features.feed.scoped = user_ids;
    reload(s);
}

pub fn set_dates(s: &mut State, from: String, to: String) {
    s.features.feed.date_from = from;
    s.features.feed.date_to = to;
    reload(s);
}

/// Drops every filter.
pub fn clear_filters(s: &mut State) {
    let feed = &mut s.features.feed;
    feed.search = rune::TextEdit::default();
    feed.committed.clear();
    feed.scoped.clear();
    feed.date_from.clear();
    feed.date_to.clear();
    feed.prefs.kinds.clear();
    feed.prefs.favorites_only = false;
    changed_filters(s);
}

pub fn set_view(s: &mut State, view: View) {
    s.features.feed.prefs.view = view;
    prefs::save_view(s);
    s.ui.open = None;
    // Lists that already answer the right question stay, live entries and all.
    if !loaded(s) {
        reload(s);
    }
}

/// Whether every list the current view shows is there for the current filters.
fn loaded(s: &State) -> bool {
    let current = |stream: Option<&Stream>, query: Query| {
        stream.is_some_and(|stream| stream.load == Load::Ready && stream.query == query)
    };
    if s.features.feed.prefs.view != View::Columns {
        return current(Some(&s.features.feed.main), main_query(s));
    }
    s.features.feed.prefs.columns.iter().all(|column| {
        current(s.features.feed.column_streams.get(&column.id), column_query(s, column))
    })
}

/// Saves the columns and reloads them.
pub fn set_columns(s: &mut State, list: Vec<Column>) {
    s.features.feed.prefs.columns = list;
    prefs::save_columns(s);
    s.features.feed.column_streams.clear();
    reload(s);
}
