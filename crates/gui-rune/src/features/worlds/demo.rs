//! Made-up history, visits and search results for offline snapshots.

use chrono::{Duration, Utc};
use serde_json::{Value, json};
use vrcx_0_contracts::AvatarWearSegment;
use vrcx_0_contracts::browse_history::{BrowseHistoryEntityKind as Kind, BrowseHistoryItemOutput};

use super::discover::hot::{Feed, HotWorld};
use super::visit::{self, Details, Player, Stay};
use super::visited::day::Activity;
use super::{Slice, util};
use crate::state::State;
use crate::store::Load;

const WORLDS: [(&str, &str); 4] = [
    ("wrld_00000000-0000-4000-8000-000000000001", "The Great Pug"),
    ("wrld_00000000-0000-4000-8000-000000000002", "Midnight Rooftop"),
    ("wrld_00000000-0000-4000-8000-000000000003", "Quiet Library"),
    ("wrld_00000000-0000-4000-8000-000000000004", "A World With A Very Long Name That Has To Be Cut"),
];

const MINUTE: i64 = 60_000;

fn location(world: usize, room: usize) -> String {
    let owner = "usr_00000000-0000-4000-8000-000000000001";
    let tag = match room % 3 {
        0 => format!("~hidden({owner})~region(use)"),
        1 => format!("~friends({owner})~region(eu)"),
        _ => "~group(grp_00000000-0000-4000-8000-000000000001)~groupAccessType(plus)~region(jp)"
            .to_owned(),
    };
    format!("{}:{}{tag}", WORLDS[world].0, 1000 + room)
}

fn iso(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|at| at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
        .unwrap_or_default()
}

/// A stay that started `ago` minutes back and lasted `length`.
fn visit(now: i64, room: usize, ago: i64, length: i64) -> visit::Visit {
    let world = room % WORLDS.len();
    visit::Visit {
        created_at: iso(now - ago * MINUTE),
        location: location(world, room),
        time: length * MINUTE,
        world_name: WORLDS[world].1.to_owned(),
        group_name: if room % 3 == 2 { "Night Owls".to_owned() } else { String::new() },
        events: vec![i64::try_from(room).unwrap_or(0)],
        last_ts: now - (ago - length) * MINUTE,
    }
}

fn recent(s: &mut State, now: i64) {
    let item = |kind, id: String, title: &str, ago: i64, count| BrowseHistoryItemOutput {
        entity_kind: kind,
        entity_id: id,
        title: title.to_owned(),
        image_url: String::new(),
        first_viewed_at: iso(now - ago * MINUTE),
        last_viewed_at: iso(now - ago * MINUTE),
        view_count: count,
    };
    let page = &mut s.features.worlds.recent;
    page.load = Load::Ready;
    page.items = vec![
        item(Kind::World, WORLDS[0].0.to_owned(), WORLDS[0].1, 12, 4),
        item(Kind::User, "usr_00000000-0000-4000-8000-000000000001".to_owned(), "Kestrel", 40, 1),
        item(Kind::Avatar, "avtr_1".to_owned(), "Paper Fox", 95, 2),
        item(Kind::Group, "grp_1".to_owned(), "Night Owls", 26 * 60, 1),
        item(Kind::World, WORLDS[3].0.to_owned(), WORLDS[3].1, 28 * 60, 7),
        item(Kind::User, "usr_00000000-0000-4000-8000-000000000002".to_owned(), "Oda", 75 * 60, 3),
    ];
}

fn visited(s: &mut State, now: i64) {
    let page = &mut s.features.worlds.visited;
    page.load = Load::Ready;
    page.scope_range(true, now);
    page.rows = (0..14)
        .map(|i| {
            let n = i64::try_from(i).unwrap_or(0);
            // One was left at once, so it has no duration.
            visit(now, i, 100 + n * 700, if n == 3 { 0 } else { 20 + (n * 37) % 90 })
        })
        .collect();
}

/// One day of the Visited page, with the chart filled.
pub fn demo_day(s: &mut State) {
    let now = Utc::now().timestamp_millis();
    let day = (chrono::Local::now() - Duration::days(1)).date_naive();
    let start = util::day_start(day);
    // `(room, hour, minutes)` of each stay that day.
    let stays = [(0, 9, 50), (1, 11, 25), (2, 13, 95), (3, 16, 40), (4, 18, 70), (5, 21, 110)];
    let me = s.store.me().to_owned();
    let pals: Vec<String> = s.store.roster.friends.keys().take(3).cloned().collect();
    let mut visits = Vec::new();
    let mut rows = Vec::new();
    for (room, hour, minutes) in stays {
        let from = start + hour * 60 * MINUTE;
        let ago = (now - from) / MINUTE;
        visits.push(visit(now, room, ago, minutes));
        let location = location(room % WORLDS.len(), room);
        for user in std::iter::once(&me).chain(&pals) {
            rows.push(Activity {
                user_id: user.clone(),
                location: location.clone(),
                left_ms: from + minutes * MINUTE,
                time: minutes * MINUTE,
            });
        }
    }
    visits.reverse();
    let page = &mut s.features.worlds.visited;
    page.day_mode = true;
    page.rows = visits;
    page.day.rows = rows;
    page.day.worlds =
        WORLDS.iter().map(|(id, name)| ((*id).to_owned(), (*name).to_owned())).collect();
    page.day.days = vec![day, day - Duration::days(1), day - Duration::days(4)];
    page.day.selected = Some(day);
    page.day.month = super::dates::month_of(day);
    page.day.days_load = Load::Ready;
    page.day.load = Load::Ready;
}

/// The details of the first visit, with players, avatars and a timeline.
pub fn demo_visit(s: &mut State) {
    let Some(chosen) = s.features.worlds.visited.rows.first().cloned() else { return };
    let from = chosen.joined_ms();
    let to = from + chosen.time;
    let me = s.store.me().to_owned();
    let mut people: Vec<(String, String)> = vec![(me, "You".to_owned())];
    people.extend(
        s.store.roster.by_name().into_iter().take(5).map(|f| (f.id.clone(), f.name.clone())),
    );
    // A line logged by name only.
    people.push((String::new(), "Passer-by".to_owned()));
    let mut players = Vec::new();
    let mut stays = Vec::new();
    for (i, (id, name)) in people.into_iter().enumerate() {
        let i = i64::try_from(i).unwrap_or(0);
        let joined = from + (to - from) * i / 12;
        let left = to - (to - from) * (i % 3) / 8;
        players.push(Player {
            user_id: id.clone(),
            name: name.clone(),
            visits: 1 + i % 2,
            joined_ms: joined,
            left_ms: left,
            time: left - joined,
        });
        if !id.is_empty() {
            stays.push(Stay { user_id: id, name, from_ms: joined, to_ms: left });
        }
    }
    let worn = |id: &str, name: &str, a: i64, b: i64| AvatarWearSegment {
        avatar_id: id.to_owned(),
        name: name.to_owned(),
        thumbnail_image_url: String::new(),
        image_url: String::new(),
        started_at_ms: from + (to - from) * a / 4,
        ended_at_ms: from + (to - from) * b / 4,
    };
    s.features.worlds.visited.details = Some(Details {
        visit: chosen,
        load: Load::Ready,
        players,
        stays,
        avatars: vec![
            worn("avtr_1", "Paper Fox", 0, 2),
            worn("avtr_2", "Lantern", 2, 3),
            worn("avtr_1", "Paper Fox", 3, 4),
        ],
        ..Details::default()
    });
}

fn answer(rows: Vec<Value>) -> super::discover::Results {
    super::discover::Results {
        rows,
        query: Some("night".to_owned()),
        load: Load::Ready,
        ..super::discover::Results::default()
    }
}

fn discover(s: &mut State) {
    let users = [
        ("Miru", "system_trust_veteran", "music worlds, late nights", "language_eng"),
        ("Kestrel", "system_trust_trusted", "photos of quiet places", "language_jpn"),
        ("Oda", "system_trust_known", "hello!", "language_deu"),
        ("Nim", "system_trust_basic", "", "language_eng"),
        ("Somebody with a really long display name indeed", "", "new here", "language_fra"),
    ];
    let users = users
        .iter()
        .enumerate()
        .map(|(i, (name, trust, bio, language))| {
            json!({ "id": format!("usr_demo_{i}"), "displayName": name, "bio": bio,
                    "tags": [trust, language] })
        })
        .collect();
    let thing = |prefix: &str, i: usize| {
        let (_, name) = WORLDS[i % WORLDS.len()];
        json!({ "id": format!("{prefix}_demo_{i}"), "name": name, "authorName": "Studio Lumen",
                "occupants": 120 - i * 13, "capacity": 32 })
    };
    let groups = (0..6)
        .map(|i| {
            json!({ "id": format!("grp_demo_{i}"), "name": format!("Night Owls {i}"),
                    "shortCode": "OWLS", "discriminator": format!("{i:04}"), "memberCount": 40 + i,
                    "description": "Late-night hangouts and world hopping." })
        })
        .collect();
    let hot = WORLDS
        .iter()
        .cycle()
        .take(9)
        .enumerate()
        .map(|(i, (id, name))| HotWorld {
            id: format!("{id}-{i}"),
            name: (*name).to_owned(),
            author: "Studio Lumen".to_owned(),
            description: "A place to sit by the fire and talk until morning.".to_owned(),
            users: i64::try_from(240 - i * 23).unwrap_or(0),
            instances: 12 - i,
            ..HotWorld::default()
        })
        .collect();
    let page = &mut s.features.worlds.discover;
    page.ready = true;
    page.text = rune::TextEdit::new("night".to_owned());
    page.users = answer(users);
    page.worlds = answer((0..8).map(|i| thing("wrld", i)).collect());
    page.avatars = answer((0..8).map(|i| thing("avtr", i)).collect());
    page.groups = answer(groups);
    page.hot.feeds[0] = Feed { worlds: hot, load: Load::Ready, ..Feed::default() };
}

/// Fills the three pages as a signed-in account would see them.
pub fn fill(s: &mut State) {
    s.features.worlds = Slice { account: s.store.me().to_owned(), ..Slice::default() };
    let now = Utc::now().timestamp_millis();
    recent(s, now);
    visited(s, now);
    discover(s);
}
