//! The friends feed: what friends have been doing, as sentences, a table or
//! side-by-side columns.

mod actions;
mod avatar;
mod columns;
mod control;
mod details;
mod kind;
mod layout;
mod live;
mod names;
mod prefs;
mod query;
mod row;
mod stream;
mod time;
mod view;

use std::collections::{BTreeMap, HashMap, HashSet};

use rune::{TextEdit, Tx};

pub use control::show_people;

use super::Feature;
use crate::state::{Route, State};
use crate::store::Load;

/// What this feature remembers.
#[derive(Debug, Clone)]
pub struct Slice {
    prefs: prefs::Prefs,
    load: Load,
    /// The list and table stream.
    main: stream::Stream,
    /// One stream per saved column, by column id.
    column_streams: BTreeMap<String, stream::Stream>,
    search: TextEdit,
    /// The search text that was committed with Enter.
    committed: String,
    scoped: Vec<String>,
    people_filter: TextEdit,
    date_from: String,
    date_to: String,
    /// The calendar while it is open.
    calendar: Option<view::Calendar>,
    /// Live changes, kept to put on top of a query that was still running.
    replay: Vec<(i64, stream::Delta)>,
    /// Open rows, by row id.
    expanded: HashSet<String>,
    worlds: details::Worlds,
    /// The avatar picture being looked at: title and address.
    preview: Option<(String, String)>,
    /// Rows that just arrived, tinted for a moment.
    fresh: HashSet<String>,
    table_page: usize,
    names: names::Names,
    avatars: HashMap<String, avatar::Info>,
    menu: Option<view::MenuAt>,
    manager: Option<view::Draft>,
    /// Counts minutes, so relative times move on.
    tick: u64,
    ticking: bool,
    favorites_seen: u64,
    /// Nobody has ever seen a feed row here: show how to import history.
    welcome: bool,
}

pub static FEATURE: Feature = Feature {
    page: view::page,
    actions: view::header_actions,
    overlays: view::overlays,
    opened,
    on_event: live::on_event,
    ..Feature::named("feed")
};

fn opened(s: &mut State, route: Route, tx: &mut Tx) {
    if route == Route::Feed {
        control::open(s, tx);
    }
}

#[cfg(test)]
mod tests;
impl Default for Slice { fn default() -> Self { demo(Self {
  prefs: Default::default(),
  load: Default::default(),
  main: Default::default(),
  column_streams: Default::default(),
  search: Default::default(),
  committed: Default::default(),
  scoped: Default::default(),
  people_filter: Default::default(),
  date_from: Default::default(),
  date_to: Default::default(),
  calendar: Default::default(),
  replay: Default::default(),
  expanded: Default::default(),
  worlds: Default::default(),
  preview: Default::default(),
  fresh: Default::default(),
  table_page: Default::default(),
  names: Default::default(),
  avatars: Default::default(),
  menu: Default::default(),
  manager: Default::default(),
  tick: Default::default(),
  ticking: Default::default(),
  favorites_seen: Default::default(),
  welcome: Default::default(),
}) } }
fn demo(mut feed: Slice) -> Slice {
    use kind::Kind;
    use row::Row;
    feed.load = Load::Ready;
    feed.main.load = Load::Ready;
    feed.main.at_top = true;
    let now = chrono::Utc::now().timestamp_millis();
    let row = |kind, id: i64, name: &str| Row {
        kind: Some(kind),
        row_id: Some(id),
        source_rank: Some(1),
        created_at: "2026-12-22T10:00:00.000Z".into(),
        at_ms: now - id * 3_600_000 * 5,
        user_id: format!("usr_{id}"),
        display_name: name.into(),
        location: "wrld_a:1~region(eu)".into(),
        world_name: "The Great Pug".into(),
        ..Row::default()
    };
    let mut gps = row(Kind::Gps, 1, "Mika");
    gps.previous_location = "wrld_b:2".into();
    let mut status = row(Kind::Status, 2, "A very long display name indeed");
    status.status = "busy".into();
    status.previous_status = "active".into();
    let mut bio = row(Kind::Bio, 3, "Ren");
    bio.previous_bio = "I like cats and long walks".into();
    bio.bio = "I like big dogs and long walks".into();
    let mut avatar = row(Kind::Avatar, 4, "Sol");
    avatar.avatar_name = "Fox v3".into();
    let online = row(Kind::Online, 5, "Juniper");
    feed.expanded.insert(bio.id());
    feed.main.rows = vec![gps, status, bio, avatar, online];
    feed
}
