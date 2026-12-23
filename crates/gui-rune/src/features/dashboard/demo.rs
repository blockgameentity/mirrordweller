//! Two made-up dashboards with rows to read, for looking at the page offline.

use serde_json::{Value, json};

use super::data::{Cell, Line, Player, Query, Room};
use super::model::{Board, Row};
use crate::state::State;
use crate::store::Load;

fn row(id: &str, panels: Vec<Value>, vertical: bool) -> Row {
    Row { id: Some(id.to_owned()), panels, vertical }
}

fn friend(s: &State, at: usize) -> (String, String) {
    let id = format!("usr_00000000-0000-4000-8000-{at:012}");
    let name = s.store.roster.friends.get(&id).map_or("Friend", |f| f.name.as_str()).to_owned();
    (id, name)
}

fn line(s: &State, at: usize, kind: &str, minutes: i64, extra: Value) -> Line {
    let (id, name) = friend(s, at);
    let when = chrono::Utc::now() - chrono::Duration::minutes(minutes);
    let mut value = json!({
        "type": kind, "userId": id, "displayName": name,
        "created_at": when.to_rfc3339(),
    });
    if let (Some(value), Some(extra)) = (value.as_object_mut(), extra.as_object()) {
        value.extend(extra.clone());
    }
    Line::from_value(&value)
}

pub fn demo(s: &mut State) {
    let world = json!({
        "location": "wrld_4cf554b4-430c-4f8f-b53e-1f294eed230b:12345~region(eu)",
        "worldName": "The Great Pug",
    });
    let feed = vec![
        line(s, 0, "GPS", 2, world.clone()),
        line(s, 1, "Status", 9, json!({ "status": "busy", "statusDescription": "in a meeting" })),
        line(s, 2, "Online", 24, world.clone()),
        line(s, 3, "Avatar", 51, json!({ "avatarName": "Paper Fox" })),
        line(s, 4, "Bio", 75, json!({})),
        line(s, 5, "Offline", 26 * 60, json!({})),
        line(s, 0, "GPS", 27 * 60, world.clone()),
    ];
    let log = vec![
        line(s, 0, "OnPlayerJoined", 1, json!({})),
        line(s, 2, "OnPlayerLeft", 6, json!({})),
        line(s, 1, "VideoPlay", 12, json!({
            "videoName": "Lo-fi to build worlds to", "videoId": "YT",
            "videoUrl": "https://youtu.be/example",
        })),
        line(s, 3, "PortalSpawn", 30, world.clone()),
        Line::from_value(&json!({
            "type": "Location", "created_at": chrono::Utc::now().to_rfc3339(),
            "location": world["location"], "worldName": "The Great Pug",
        })),
    ];
    let now = chrono::Utc::now().timestamp_millis();
    let players = [(0, 41), (2, 17), (6, 3)]
        .map(|(at, minutes)| {
            let (user_id, name) = friend(s, at);
            Player { user_id, name, joined_ms: now - minutes * 60_000 }
        })
        .into_iter()
        .chain([Player { user_id: "usr_stranger".to_owned(), name: "Someone New".to_owned(), joined_ms: now }])
        .collect();
    let room = Room {
        location: "wrld_4cf554b4-430c-4f8f-b53e-1f294eed230b:12345~region(eu)".to_owned(),
        world_name: "The Great Pug".to_owned(),
        group_name: String::new(),
        created_at: chrono::Utc::now().to_rfc3339(),
        count: 4,
        players,
    };

    let owner = s.store.me().to_owned();
    let slice = &mut s.features.dashboard;
    slice.owner = owner;
    slice.load = Load::Ready;
    slice.boards = vec![
        Board {
            id: "demo-overview".to_owned(),
            name: "Overview".to_owned(),
            icon: crate::dashboard::DEFAULT_ICON.to_owned(),
            rows: vec![
                row("demo-a", vec![
                    json!({ "key": "widget:feed", "config": { "filters": [], "showType": true } }),
                    json!({ "key": "widget:game-log", "config": { "filters": [] } }),
                ], false),
                row("demo-b", vec![
                    json!({ "key": "widget:instance", "config": {
                        "columns": ["icon", "displayName", "rank", "timer", "platform", "status"],
                    } }),
                    json!("favorite-groups"),
                ], false),
            ],
        },
        Board {
            id: "demo-pages".to_owned(),
            name: "Pages".to_owned(),
            icon: crate::dashboard::DEFAULT_ICON.to_owned(),
            rows: vec![row("demo-c", vec![json!("feed")], false), row("demo-d", vec![Value::Null], false)],
        },
    ];
    slice.current = "demo-overview".to_owned();
    slice.data.insert(
        Query::Feed { filters: Vec::new(), favorites_only: false },
        Cell::ready(feed, Room::default()),
    );
    slice.data.insert(Query::Log { filters: Vec::new() }, Cell::ready(log, Room::default()));
    slice.data.insert(Query::Players, Cell::ready(Vec::new(), room));
}
