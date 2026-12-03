//! Tests moved out of `hydrate.rs` so both files stay inside the
//! 400-line cap.

use super::*;


use serde_json::json;

#[test]
fn the_store_path_honours_the_override_and_the_platform() {
    // The override wins, and an empty one falls through.
    let previous = std::env::var("VRCX_0_DB_PATH").ok();
    std::env::set_var("VRCX_0_DB_PATH", "/tmp/vrcx-test");
    assert_eq!(store_path(), std::path::PathBuf::from("/tmp/vrcx-test/vrcx-0"));
    std::env::set_var("VRCX_0_DB_PATH", "   ");
    assert!(store_path().ends_with("vrcx-0"));
    match previous {
        Some(value) => std::env::set_var("VRCX_0_DB_PATH", value),
        None => std::env::remove_var("VRCX_0_DB_PATH"),
    }
    // Without the override the path still ends in the app's directory.
    assert!(store_path().ends_with("vrcx-0"));
}

#[test]
fn loading_a_missing_database_gives_the_empty_state() {
    // A path under a directory that does not exist cannot open, so the
    // shell starts empty rather than panicking.
    let dir = tempfile::tempdir().expect("temp dir");
    let previous = std::env::var("VRCX_0_DB_PATH").ok();
    std::env::set_var("VRCX_0_DB_PATH", dir.path().join("db"));
    let state = load();
    assert!(state.friends.is_empty());
    assert!(state.feed_rows.is_empty());
    match previous {
        Some(value) => std::env::set_var("VRCX_0_DB_PATH", value),
        None => std::env::remove_var("VRCX_0_DB_PATH"),
    }
}

#[test]
fn friend_rows_prefer_the_display_name() {
    let row = friend_row(&json!({
        "id": "usr_1",
        "displayName": "Ada",
        "username": "ada",
        "status": "active",
        "location": "wrld_1:1",
        "platform": "PC"
    }));
    assert_eq!(row.display_name, "Ada");
    assert_eq!(row.status, "active");
    // A record with no display name falls back to the username.
    let row = friend_row(&json!({ "id": "usr_2", "displayName": "", "username": "bo" }));
    assert_eq!(row.display_name, "bo");
    assert_eq!(row.platform, "");
    // A non-string id is rendered as JSON text rather than dropped.
    assert_eq!(friend_row(&json!({ "id": 7 })).id, "7");
    assert!(friend_row(&json!({})).display_name.is_empty());
}

#[test]
fn feed_rows_fall_back_to_the_user_id_and_either_timestamp() {
    let row = feed_row(&json!({
        "displayName": "Ada",
        "type": "GPS",
        "created_at": "2024-03-05T00:00:00Z"
    }));
    assert_eq!(row.primary, "Ada");
    assert_eq!(row.secondary, "GPS");
    assert_eq!(row.meta, "2024-03-05T00:00:00Z");
    assert_eq!(feed_row(&json!({ "userId": "usr_1", "createdAt": "x" })).meta, "x");
    assert_eq!(feed_row(&json!({ "userId": "usr_1" })).primary, "usr_1");
}

#[test]
fn game_log_minutes_come_from_milliseconds() {
    let row = game_log_row(&json!({
        "displayName": "Ada",
        "worldId": "wrld_1",
        "location": "wrld_1:1",
        "time": 5_400_000
    }));
    assert_eq!(row.minutes, 90);
    assert_eq!(row.secondary, "wrld_1");
    // A missing or short time rounds down to whole minutes.
    assert_eq!(game_log_row(&json!({ "time": 59_999 })).minutes, 0);
    assert_eq!(game_log_row(&json!({})).minutes, 0);
}

#[test]
fn favorite_kinds_follow_the_type() {
    assert_eq!(favorite_row(&json!({ "type": "world" })).kind, crate::favorites::Kind::World);
    assert_eq!(
        favorite_row(&json!({ "type": "vrcPlusWorld" })).kind,
        crate::favorites::Kind::World
    );
    assert_eq!(favorite_row(&json!({ "type": "avatar" })).kind, crate::favorites::Kind::Avatar);
    assert_eq!(favorite_row(&json!({ "type": "friend" })).kind, crate::favorites::Kind::Friend);
    assert_eq!(favorite_row(&json!({})).kind, crate::favorites::Kind::Friend);
    let row = favorite_row(&json!({
        "id": "w1",
        "displayName": "Zeta",
        "type": "world",
        "orderIndex": 2,
        "customIndex": 5,
        "playerCount": 9,
        "groupName": "Worlds",
        "tags": ["bar", 3, "hangout"],
        "authorName": "Ada",
        "unavailable": true
    }));
    assert_eq!(row.title, "Zeta");
    assert_eq!(row.group, "Worlds");
    assert_eq!(row.tags, vec!["bar", "hangout"]);
    assert_eq!(row.detail, "Ada");
    assert!(row.unavailable);
    assert_eq!(row.player_count, Some(9));
}

#[test]
fn notifications_read_unseen_and_both_timestamp_spellings() {
    let row = notification_row(&json!({
        "message": "Ada invited you",
        "type": "invite",
        "created_at": "2024-03-05T10:00:00Z"
    }));
    assert_eq!(row.title, "Ada invited you");
    assert!(row.unseen);
    assert_eq!(row.at, "2024-03-05T10:00:00Z");
    let seen = notification_row(&json!({ "type": "message", "createdAt": "x", "seen": true }));
    assert_eq!(seen.title, "message");
    assert!(!seen.unseen);
    assert_eq!(seen.at, "x");
}

#[test]
fn groups_and_avatars_read_their_counts() {
    let group = group_row(&json!({ "id": "grp_1", "name": "Group", "memberCount": 12 }));
    assert_eq!(group.members, 12);
    assert_eq!(group.display_name, "Group");
    // A negative count clamps to zero rather than wrapping.
    assert_eq!(group_row(&json!({ "memberCount": -4 })).members, 0);
    let avatar = avatar_row(&json!({
        "id": "avtr_1",
        "name": "Fox",
        "current": true,
        "unityPackages": [{ "platform": "standalonewindows" }]
    }));
    assert!(avatar.current);
    assert!(avatar.unity_packages.is_some());
    assert!(!avatar_row(&json!({})).current);
}

#[test]
fn moderation_rows_read_either_type_spelling() {
    let entry = moderation_entry(&json!({
        "id": "mod_1",
        "type": "block",
        "sourceDisplayName": "Ada",
        "targetDisplayName": "Bo",
        "sourceUserId": "usr_a",
        "targetUserId": "usr_b",
        "created_at": "2024-03-05"
    }));
    assert_eq!(entry.row.moderation_type, "block");
    assert_eq!(entry.row.source_display_name, "Ada");
    assert_eq!(entry.row.created, "2024-03-05");
    let other = moderation_entry(&json!({ "moderationType": "mute", "createdAt": "x" }));
    assert_eq!(other.row.moderation_type, "mute");
    assert_eq!(other.row.created, "x");
}

#[test]
fn themes_read_their_four_fields() {
    let theme = theme_row(&json!({
        "id": "t1",
        "name": "Night",
        "author": "Ada",
        "color": "#112233"
    }));
    assert_eq!(theme.name, "Night");
    assert_eq!(theme.color, "#112233");
    assert!(theme_row(&json!({})).author.is_empty());
}

#[test]
fn hydrating_fills_every_page_from_its_partition() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = FjallStore::open(dir.path().join("db")).expect("open");
    store
        .put(Partition::Friends, "usr_1", &json!({ "id": "usr_1", "displayName": "Ada" }))
        .expect("put");
    store
        .put(Partition::Feed, "f1", &json!({ "displayName": "Ada", "type": "GPS" }))
        .expect("put");
    store
        .put(Partition::GameLog, "g1", &json!({ "displayName": "Ada", "time": 60_000 }))
        .expect("put");
    store
        .put(Partition::Favorites, "w1", &json!({ "id": "w1", "type": "world" }))
        .expect("put");
    store
        .put(Partition::Notifications, "n1", &json!({ "message": "Hi", "type": "invite" }))
        .expect("put");
    store
        .put(Partition::Avatars, "avtr_1", &json!({ "id": "avtr_1", "name": "Fox" }))
        .expect("put");
    store
        .put(Partition::Moderation, "m1", &json!({ "id": "m1", "type": "block" }))
        .expect("put");
    store
        .put(Partition::Memos, "t1", &json!({ "kind": "theme", "name": "Night" }))
        .expect("put");
    store
        .put(Partition::Memos, "note", &json!({ "kind": "memo", "body": "x" }))
        .expect("put");

    let mut state = State::default();
    hydrate(&mut state, &store);
    assert_eq!(state.friends.len(), 1);
    assert_eq!(state.feed_rows.len(), 1);
    assert_eq!(state.game_log_rows.len(), 1);
    assert_eq!(state.instance_rows.len(), 1);
    assert_eq!(state.favorite_rows.len(), 1);
    assert_eq!(state.notification_rows.len(), 1);
    assert_eq!(state.avatar_rows.len(), 1);
    assert_eq!(state.moderation_rows.len(), 1);
    // Only the theme memo reaches the theme list.
    assert_eq!(state.community_themes.len(), 1);
    assert_eq!(state.community_themes[0].name, "Night");

    // An empty database leaves the shell's own defaults alone.
    let empty_dir = tempfile::tempdir().expect("temp dir");
    let empty = FjallStore::open(empty_dir.path().join("db")).expect("open");
    let mut untouched = State::default();
    untouched.friends = vec![FriendRow { id: "keep".into(), ..FriendRow::default() }];
    hydrate(&mut untouched, &empty);
    assert_eq!(untouched.friends.len(), 1);
    assert!(untouched.feed_rows.is_empty());
    assert!(partition_records(&empty, Partition::Feed).is_empty());
}
