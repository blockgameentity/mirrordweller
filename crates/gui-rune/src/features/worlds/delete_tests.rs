//! Deleting and clearing against a database in a temporary folder: the calls the
//! pages make take the chosen rows and nothing else.

use serde_json::{Value, json};
use vrcx_0_contracts::browse_history::BrowseHistoryEntityKind as Kind;
use vrcx_0_contracts::game_log_query::{GameLogQuery, GameLogQueryOutput};
use vrcx_0_core::OwnerId;
use vrcx_0_persistence::DatabaseService;
use vrcx_0_persistence::browse_history as browse;
use vrcx_0_persistence::game_log::{self, GameLogWriteKind};

const ROOM: &str = "wrld_a:1";
const OTHER_ROOM: &str = "wrld_a:2";

fn database() -> (tempfile::TempDir, DatabaseService) {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let db = DatabaseService::new(&folder.path().join("test.sqlite3")).expect("a database");
    (folder, db)
}

fn add(db: &DatabaseService, owner: &str, kind: GameLogWriteKind, entries: Vec<Value>) {
    game_log::game_log_entries_add(db, &OwnerId::new(owner), kind, entries).expect("written");
}

/// `(row id, user)` of the join and leave rows of a room.
fn joins(db: &DatabaseService, owner: &str, location: &str) -> Vec<(i64, String)> {
    let query = GameLogQuery::PlayersFromInstanceRows { location: location.to_owned() };
    match game_log::game_log_query(db, &OwnerId::new(owner), query).expect("read") {
        GameLogQueryOutput::PlayersFromInstanceRows(rows) => {
            let mut rows: Vec<_> = rows.into_iter().map(|r| (r.row_id, r.user_id)).collect();
            rows.sort();
            rows
        }
        _ => panic!("another kind of answer"),
    }
}

#[test]
fn deleting_a_visit_takes_only_its_rows() {
    let (_folder, db) = database();
    let join = |minute: u32, user: &str, location: &str| {
        json!({ "created_at": format!("2026-03-05T10:{minute:02}:00.000Z"), "type": "OnPlayerJoined",
                "displayName": user, "location": location, "userId": user, "time": 0 })
    };
    add(&db, "usr_me", GameLogWriteKind::JoinLeave, vec![
        join(1, "usr_a", ROOM),
        join(2, "usr_a", ROOM),
        join(3, "usr_b", ROOM),
        join(4, "usr_a", OTHER_ROOM),
    ]);
    add(&db, "usr_other", GameLogWriteKind::JoinLeave, vec![join(5, "usr_a", ROOM)]);
    let before = joins(&db, "usr_me", ROOM);
    let other_room = joins(&db, "usr_me", OTHER_ROOM);
    let others = joins(&db, "usr_other", ROOM);
    assert_eq!((before.len(), other_room.len(), others.len()), (3, 1, 1));

    // The visit is its first row. Ids from another room or account do nothing.
    let chosen = vec![before[0].0, other_room[0].0, others[0].0];
    game_log::game_log_instance_delete(&db, &OwnerId::new("usr_me"), ROOM.to_owned(), chosen)
        .expect("deleted");

    assert_eq!(joins(&db, "usr_me", ROOM), before[1..]);
    assert_eq!(joins(&db, "usr_me", OTHER_ROOM), other_room);
    assert_eq!(joins(&db, "usr_other", ROOM), others);
}

#[test]
fn deleting_a_room_record_takes_only_that_room_of_that_account() {
    let (_folder, db) = database();
    let entry = |minute: u32, location: &str| {
        json!({ "created_at": format!("2026-03-05T10:{minute:02}:00.000Z"), "location": location,
                "worldId": "wrld_a", "worldName": "A", "time": 1000, "groupName": "" })
    };
    add(&db, "usr_me", GameLogWriteKind::Location, vec![entry(1, ROOM), entry(2, OTHER_ROOM)]);
    add(&db, "usr_other", GameLogWriteKind::Location, vec![entry(3, ROOM)]);
    let listed = |owner: &str| {
        let rows = game_log::get_previous_instances_by_world_id(&db, &OwnerId::new(owner), "wrld_a")
            .expect("read");
        let mut rooms: Vec<String> = rows.into_iter().map(|r| r.location).collect();
        rooms.sort();
        rooms
    };

    game_log::game_log_instance_delete_by_location(&db, &OwnerId::new("usr_me"), ROOM.to_owned())
        .expect("deleted");

    assert_eq!(listed("usr_me"), [OTHER_ROOM]);
    assert_eq!(listed("usr_other"), [ROOM]);
}

#[test]
fn recently_viewed_removes_one_entry_and_clears_one_kind() {
    let (_folder, db) = database();
    let record = |owner: &str, kind: &str, id: &str| {
        let input = json!({ "ownerUserId": owner, "entityKind": kind, "entityId": id, "title": id });
        browse::browse_history_record(&db, serde_json::from_value(input).expect("input"))
            .expect("recorded");
    };
    for owner in ["usr_me", "usr_other"] {
        record(owner, "world", "wrld_a");
        record(owner, "world", "wrld_b");
        record(owner, "avatar", "avtr_a");
        record(owner, "group", "grp_a");
    }
    let listed = |owner: &str| {
        let input = serde_json::from_value(json!({ "ownerUserId": owner, "limit": 50 }));
        let page = browse::browse_history_query(&db, input.expect("input")).expect("read");
        let mut ids: Vec<String> = page.items.into_iter().map(|item| item.entity_id).collect();
        ids.sort();
        ids
    };
    let all = ["avtr_a", "grp_a", "wrld_a", "wrld_b"];

    browse::browse_history_delete(&db, OwnerId::new("usr_me"), Kind::World, "wrld_a".to_owned())
        .expect("removed");
    assert_eq!(listed("usr_me"), ["avtr_a", "grp_a", "wrld_b"]);
    assert_eq!(listed("usr_other"), all);

    browse::browse_history_clear(&db, OwnerId::new("usr_me"), Some(Kind::World)).expect("cleared");
    assert_eq!(listed("usr_me"), ["avtr_a", "grp_a"]);

    browse::browse_history_clear(&db, OwnerId::new("usr_me"), None).expect("cleared");
    assert!(listed("usr_me").is_empty());
    assert_eq!(listed("usr_other"), all);
}
