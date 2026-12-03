//! Tests moved out of `sidepanel.rs` so both files stay inside the
//! 400-line cap.

use super::*;


use serde_json::json;

#[test]
fn the_default_layout_is_friends_then_groups() {
    let layout = default_layout();
    assert_eq!(layout.len(), 2);
    assert_eq!(layout[0].id(), "friends");
    assert_eq!(layout[1].id(), "groups");
    assert_eq!(layout[1].icon(), "lucide:UsersRound");
}

#[test]
fn the_two_system_tabs_are_always_present() {
    // An empty or nonsense value normalises to the default layout.
    for value in [json!([]), json!(""), json!("not json"), json!(null), json!({})] {
        let layout = normalize_layout(&value);
        assert_eq!(layout.len(), 2, "{value}");
        assert_eq!(layout[0].id(), "friends");
        assert_eq!(layout[1].id(), "groups");
    }
    // Friends is inserted first and groups last even when the stored order
    // puts something between them.
    let stored = json!([
        { "type": "favoriteCollection", "id": "c1", "name": "Mine" },
        { "type": "system", "systemTab": "groups", "visible": false }
    ]);
    let layout = normalize_layout(&stored);
    assert_eq!(layout.len(), 3);
    assert_eq!(layout[0].id(), "friends");
    assert_eq!(layout[1].id(), "c1");
    assert_eq!(layout[2].id(), "groups");
    // The friends tab cannot be hidden.
    let stored = json!([{ "type": "system", "systemTab": "friends", "visible": false }]);
    assert!(normalize_layout(&stored)[0].visible());
}

#[test]
fn items_are_validated_and_deduplicated() {
    let stored = json!([
        { "type": "favoriteCollection", "id": "c1", "name": "One" },
        { "type": "favoriteCollection", "id": "c1", "name": "Duplicate" },
        { "type": "favoriteCollection", "id": "" },
        { "type": "worldRooms", "id": "w1", "worldId": "wrld_a" },
        { "type": "worldRooms", "id": "w2", "worldId": "wrld_a" },
        { "type": "worldRooms", "id": "w3", "worldId": "not a world" },
        { "type": "nonsense" },
        "not an object"
    ]);
    let layout = normalize_layout(&stored);
    let ids: Vec<&str> = layout.iter().map(TabItem::id).collect();
    assert!(ids.contains(&"c1"));
    assert!(ids.contains(&"w1"));
    assert!(!ids.contains(&"w2"), "a world appears once");
    assert!(!ids.contains(&"w3"), "a world id must start wrld_");
    assert_eq!(ids.len(), 4, "friends, c1, w1, groups");
    // A nameless item falls back to its kind's default.
    let stored = json!([{ "type": "favoriteCollection", "id": "c2", "name": "  " }]);
    assert_eq!(normalize_layout(&stored)[1].label(), "Favorite Collection");
    let stored = json!([{ "type": "worldRooms", "id": "w4", "worldId": "wrld_b" }]);
    assert_eq!(normalize_layout(&stored)[1].label(), "wrld_b");
}

#[test]
fn a_stored_string_round_trips() {
    let layout = normalize_layout(&json!([
        { "type": "system", "systemTab": "groups", "visible": false }
    ]));
    let stored = serialize_layout(&layout);
    let again = normalize_layout(&json!(stored));
    assert_eq!(again.len(), 2);
    assert!(!again[1].visible());
    // The layout can also be stored as an object with an array inside.
    assert_eq!(normalize_layout(&json!("[]")).len(), 2);
}

#[test]
fn tabs_move_and_visibility_filters() {
    let layout = normalize_layout(&json!([
        { "type": "favoriteCollection", "id": "c1", "name": "One" }
    ]));
    let moved = move_tab(&layout, 1, 2);
    assert_eq!(moved[2].id(), "c1");
    // Out-of-range or equal indices change nothing.
    assert_eq!(move_tab(&layout, 0, 0), layout);
    assert_eq!(move_tab(&layout, 9, 0), layout);
    assert_eq!(move_tab(&layout, 0, 9), layout);
    let mut hidden = layout.clone();
    hidden[1].set_visible(false);
    assert_eq!(visible_tabs(&hidden).len(), 2);
}

#[test]
fn a_new_collection_gets_a_unique_id() {
    let mut layout = default_layout();
    let first = create_favorite_collection(&layout, "Mine");
    assert_eq!(first.label(), "Mine");
    layout.push(first.clone());
    let second = create_favorite_collection(&layout, "");
    assert_ne!(first.id(), second.id());
    assert_eq!(second.label(), "Favorite Collection");
}

#[test]
fn a_world_room_tab_is_reused_by_world() {
    let layout = default_layout();
    let (next, id) = upsert_world_rooms(&layout, "wrld_a", "Home");
    assert_eq!(id, "world-rooms-wrld_a");
    assert!(next.iter().any(|item| item.id() == id));
    // The same world reuses the tab and clears its hidden flag.
    let mut hidden = next.clone();
    for item in &mut hidden {
        if item.id() == id {
            item.set_visible(false);
        }
    }
    let (again, same_id) = upsert_world_rooms(&hidden, "wrld_a", "Home");
    assert_eq!(same_id, id);
    assert!(again.iter().find(|item| item.id() == id).expect("tab").visible());
    // A different world gets its own.
    let (_, other) = upsert_world_rooms(&again, "wrld_b", "");
    assert_ne!(other, id);
}

#[test]
fn the_filter_matches_names_and_ids() {
    let friend = FriendRow {
        id: "usr_1".into(),
        display_name: "Ada".into(),
        platform: "PC".into(),
        ..FriendRow::default()
    };
    assert!(friend_matches(&friend, ""));
    assert!(friend_matches(&friend, "ada"));
    assert!(friend_matches(&friend, "pc"));
    assert!(!friend_matches(&friend, "bo"));
    assert_eq!(normalize_filter("  ADA "), "ada");
}

#[test]
fn the_active_tab_falls_back_to_the_first_visible_one() {
    let layout = normalize_layout(&json!([
        { "type": "system", "systemTab": "groups", "visible": false }
    ]));
    assert_eq!(active_tab(&layout, "groups", true), "groups");
    assert_eq!(active_tab(&layout, "missing", false), "friends");
    assert_eq!(active_tab(&layout, "friends", false), "friends");
    // An empty layout still resolves, since the systems are always there.
    assert_eq!(active_tab(&[], "groups", false), "friends");
}

#[test]
fn the_placeholder_follows_the_tab() {
    let layout = normalize_layout(&json!([
        { "type": "worldRooms", "id": "w1", "worldId": "wrld_a" }
    ]));
    assert_eq!(filter_placeholder(&layout, "groups"), "side_panel.filter_groups");
    assert_eq!(filter_placeholder(&layout, "w1"), "side_panel.filter_instances");
    assert_eq!(filter_placeholder(&layout, "friends"), "side_panel.filter_friends");
    assert!(is_world_rooms(&layout, "w1"));
    assert!(!is_world_rooms(&layout, "friends"));
}

#[test]
fn the_list_sorts_online_friends_first() {
    let mut state = State::default();
    state.friends = vec![
        FriendRow { id: "off".into(), display_name: "Zed".into(), status: "offline".into(), ..FriendRow::default() },
        FriendRow { id: "on".into(), display_name: "Ada".into(), status: "active".into(), ..FriendRow::default() },
    ];
    let listed = listed_friends(&state);
    assert_eq!(listed[0].id, "on");
    state.side_panel_filter.text = "zed".into();
    assert_eq!(listed_friends(&state).len(), 1);
    assert_eq!(listed_friends(&state)[0].id, "off");
}

#[test]
fn the_panel_builds_with_both_lists() {
    use crate::theme;
    let p = theme::palette(true);
    let mut state = State::default();
    state.side_panel_self_name = "Me".into();
    let _ = panel(&state, &p);
    state.side_panel_tab = "groups".into();
    state.group_rows = vec![crate::state::GroupRow {
        id: "grp_1".into(),
        display_name: "Group".into(),
        members: 3,
    }];
    let _ = panel(&state, &p);
    state.side_panel_compact = true;
    let _ = panel(&state, &p);
}
