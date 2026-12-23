//! Runtime events: new entries, corrected names, history filled in later.

use rune::Tx;
use serde::Deserialize;
use serde_json::Value;

use super::control;
use super::row::Row;
use super::stream::Delta;
use crate::backend::events::Event;
use crate::state::{Route, State};
use crate::store::Load;

/// How many live changes are kept for a query that is still running.
const REPLAY: usize = 100;

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Projection {
    owner_user_id: String,
    upserts: Vec<Upsert>,
    patches: Vec<Patch>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Upsert {
    sequence: i64,
    entry: Value,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Patch {
    sequence: i64,
    id: String,
    fields: Fields,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Fields {
    display_name: Option<String>,
    world_name: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Correction {
    stream: String,
    id: String,
    fields: Fields,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Sync {
    state: String,
    inserted: i64,
}

fn fix(id: String, fields: Fields) -> Delta {
    let text = |value: Option<String>| value.unwrap_or_default().trim().to_owned();
    Delta::Fix {
        id,
        display_name: text(fields.display_name),
        world_name: text(fields.world_name),
    }
}

/// The first route after signing in arrives without `opened`, and another
/// account may sign in while the feed is up: both are noticed by any event.
fn wake(s: &mut State, tx: &mut Tx) {
    if !crate::features::route_on_screen(s, Route::Feed) {
        return;
    }
    let feed = &s.features.feed;
    let asked = match feed.prefs.view {
        super::prefs::View::Columns => feed.column_streams.values().next(),
        _ => Some(&feed.main),
    };
    let stranger = !s.store.me().is_empty()
        && asked.is_some_and(|stream| stream.query.user_id != s.store.me());
    match feed.load {
        Load::Idle => control::open(s, tx),
        Load::Ready if stranger => control::reload(s),
        _ => {}
    }
}

pub fn on_event(s: &mut State, event: &Event, tx: &mut Tx) {
    wake(s, tx);
    match event.name.as_str() {
        "realtimeFeedProjection" => {
            let Some(projection) = event.decode::<Projection>() else { return };
            let mut deltas: Vec<(i64, Delta)> = projection
                .upserts
                .into_iter()
                .filter_map(|upsert| {
                    let row = Row::from_live(&upsert.entry, &projection.owner_user_id)?;
                    Some((upsert.sequence, Delta::Add(Box::new(row))))
                })
                .collect();
            deltas.extend(
                projection.patches.into_iter().map(|p| (p.sequence, fix(p.id, p.fields))),
            );
            deltas.sort_by_key(|(sequence, _)| *sequence);
            apply(s, deltas);
        }
        "realtimeEntryCorrection" => {
            let Some(correction) = event.decode::<Correction>() else { return };
            if correction.stream != "feed" {
                return;
            }
            if let Delta::Fix { id, display_name, world_name } =
                fix(correction.id, correction.fields)
            {
                let feed = &mut s.features.feed;
                feed.main.correct(&id, &display_name, &world_name);
                for stream in feed.column_streams.values_mut() {
                    stream.correct(&id, &display_name, &world_name);
                }
            }
        }
        // Entries recorded while the app was closed have just arrived.
        "feedLoggerSync" => {
            let filled = event
                .decode::<Sync>()
                .is_some_and(|sync| sync.state == "finished" && sync.inserted > 0);
            if filled && s.features.feed.load == Load::Ready {
                control::reload(s);
            }
        }
        _ => {
            // Favourites narrow several lists; follow them when they change.
            let feed = &s.features.feed;
            let stale = feed.load == Load::Ready
                && crate::features::route_on_screen(s, Route::Feed)
                && feed.favorites_seen != s.store.favorites.revision;
            if stale && uses_favorites(s) {
                control::reload(s);
            }
        }
    }
}

fn uses_favorites(s: &State) -> bool {
    let prefs = &s.features.feed.prefs;
    prefs.view == super::prefs::View::Columns || prefs.favorites_only
}

fn apply(s: &mut State, deltas: Vec<(i64, Delta)>) {
    let limits = control::limits(s);
    let mut fresh = Vec::new();
    let feed = &mut s.features.feed;
    for (sequence, delta) in deltas {
        if let Delta::Add(row) = &delta {
            if feed.main.query.matches(row) && !feed.main.query.is_search() {
                fresh.push(row.id());
            }
        }
        feed.main.apply(sequence, &delta, limits);
        for stream in feed.column_streams.values_mut() {
            stream.apply(sequence, &delta, limits);
        }
        feed.replay.push((sequence, delta));
    }
    let excess = feed.replay.len().saturating_sub(REPLAY);
    feed.replay.drain(..excess);
    if !fresh.is_empty() && crate::features::route_on_screen(s, Route::Feed) {
        feed_fade(s, fresh);
    }
    super::names::resolve(s, None);
    let columns: Vec<String> = s.features.feed.column_streams.keys().cloned().collect();
    for column in columns {
        super::names::resolve(s, Some(&column));
    }
}

/// Tints new rows, then lets them settle.
fn feed_fade(s: &mut State, ids: Vec<String>) {
    s.features.feed.fresh.extend(ids.iter().cloned());
    s.backend.call(
        "feed_new_row_fade",
        |_host| async {
            tokio::time::sleep(std::time::Duration::from_millis(1600)).await;
            Ok::<_, String>(())
        },
        move |s, _result, _tx| {
            for id in &ids {
                s.features.feed.fresh.remove(id);
            }
        },
    );
}
