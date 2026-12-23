//! Made-up entries about the made-up friends of `crate::demo`, for offline
//! snapshots.

use super::control;
use super::kind::Kind;
use super::row::Row;
use crate::state::State;
use crate::store::Load;

const HOUR: i64 = 3_600_000;
const LIBRARY: &str = "wrld_00000000-0000-4000-8000-000000000003:222~ageGate~strict~region(eu)";

fn entry(s: &State, kind: Kind, id: i64, name: &str, minutes_ago: i64) -> Row {
    let user_id = s
        .store
        .roster
        .friends
        .values()
        .find(|friend| friend.name == name)
        .map(|friend| friend.id.clone())
        .unwrap_or_default();
    let at_ms = chrono::Utc::now().timestamp_millis() - minutes_ago * HOUR / 60;
    let created_at = chrono::DateTime::from_timestamp_millis(at_ms)
        .map(|time| time.to_rfc3339())
        .unwrap_or_default();
    Row {
        kind: Some(kind),
        row_id: Some(id),
        source_rank: Some(1),
        created_at,
        at_ms,
        user_id,
        display_name: name.to_owned(),
        ..Row::default()
    }
}

fn at(mut row: Row, location: &str, world: &str) -> Row {
    row.location = location.to_owned();
    row.world_name = world.to_owned();
    row
}

fn rows(s: &State) -> Vec<Row> {
    let location = |name: &str| {
        let friend = s.store.roster.friends.values().find(|friend| friend.name == name);
        friend.and_then(|friend| friend.instance()).unwrap_or_default().to_owned()
    };
    let (pug, rooftop) = (location("Miru"), location("Nim"));

    let mut joined = at(entry(s, Kind::Gps, 1, "Miru", 4), &pug, "The Great Pug");
    joined.previous_location = LIBRARY.to_owned();
    joined.time = Some(HOUR + 12 * HOUR / 60);
    let online = at(entry(s, Kind::Online, 2, "Kestrel", 18), &pug, "The Great Pug");
    let mut status = entry(s, Kind::Status, 3, "Juno", 41);
    status.previous_status = "active".into();
    status.status = "busy".into();
    status.status_description = "in a meeting".into();
    let mut bio = entry(s, Kind::Bio, 4, "Oda", 95);
    bio.previous_bio = "I make small worlds.\nAsk me about cats.".into();
    bio.bio = "I make cosy worlds.\nAsk me about big dogs.".into();
    let mut avatar = entry(s, Kind::Avatar, 5, "Tavi", 150);
    avatar.avatar_name = "Paper Fox".into();
    avatar.previous_avatar_name = "Robot".into();
    let photos = at(entry(s, Kind::Gps, 6, "Nim", 26 * 60), &rooftop, "Midnight Rooftop");
    let mut words = entry(s, Kind::Status, 7, "Tavi", 27 * 60);
    words.status = "ask me".into();
    words.previous_status = "ask me".into();
    words.status_description = "drawing, come say hi".into();
    let offline = at(entry(s, Kind::Offline, 8, "Basil", 30 * 60), LIBRARY, "Quiet Library");
    let pilot = "Pilot with a really long display name";
    let far = at(entry(s, Kind::Gps, 9, pilot, 31 * 60), &pug, "The Great Pug");
    vec![joined, online, status, bio, avatar, photos, words, offline, far]
}

/// Fills the list, the table and every column.
pub fn demo(s: &mut State) {
    let rows = rows(s);
    s.features.feed.load = Load::Ready;
    s.features.feed.prefs.welcome_seen = true;
    s.store.closed.learn(&serde_json::json!({ "location": LIBRARY, "closedAt": "2026-01-01" }));

    let query = control::main_query(s);
    let main = &mut s.features.feed.main;
    main.restart(query);
    main.rows = rows.clone();
    main.load = Load::Ready;
    main.at_top = true;

    for column in s.features.feed.prefs.columns.clone() {
        let query = control::column_query(s, &column);
        let stream = s.features.feed.column_streams.entry(column.id).or_default();
        stream.restart(query.clone());
        stream.rows = rows.iter().filter(|row| query.matches(row)).cloned().collect();
        stream.load = Load::Ready;
        stream.at_top = true;
    }
}
