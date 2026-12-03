//! Tests moved out of `gamelog.rs` so both files stay inside the
//! 400-line cap.

use super::*;



fn duration_row(user_id: &str, display_name: &str, time: i64) -> DurationRow {
    DurationRow {
        display_name: display_name.to_owned(),
        user_id: user_id.to_owned(),
        time,
    }
}

fn identity(user_id: &str, display_name: &str) -> Identity {
    Identity {
        display_name: display_name.to_owned(),
        user_id: user_id.to_owned(),
    }
}

#[test]
fn keys_prefer_the_user_id_then_the_uppercased_name() {
    assert_eq!(player_duration_key(Some(&identity("usr_1", "Ada"))), "id:usr_1");
    assert_eq!(player_duration_key(Some(&identity("  ", " Ada "))), "name:ADA");
    assert_eq!(player_duration_key(Some(&identity("", "   "))), "");
    assert_eq!(player_duration_key(None), "");
    // A padded user id trims to the same key as a clean one.
    assert_eq!(
        player_duration_key(Some(&identity(" usr_1 ", "Ada"))),
        "id:usr_1"
    );
}

#[test]
fn durations_accumulate_per_player() {
    let details = build_duration_details(&[
        duration_row("usr_1", "Ada", 1_000),
        duration_row("usr_1", "Ada", 500),
        duration_row("usr_2", "Bo", 3_000),
    ]);
    assert_eq!(details.duration_by_key["id:usr_1"], 1_500);
    assert_eq!(details.duration_by_key["id:usr_2"], 3_000);
    assert_eq!(details.max_duration_ms, 3_000);
}

#[test]
fn non_positive_and_keyless_rows_are_skipped() {
    let details = build_duration_details(&[
        duration_row("usr_1", "Ada", 0),
        duration_row("usr_1", "Ada", -5),
        duration_row("", "", 1_000),
    ]);
    assert!(details.duration_by_key.is_empty());
    assert_eq!(details.max_duration_ms, 0);
}

#[test]
fn a_name_only_player_folds_case_insensitively() {
    let details = build_duration_details(&[
        duration_row("", "Ada", 100),
        duration_row("", "ada", 200),
        duration_row("", " A DA", 50),
    ]);
    assert_eq!(details.duration_by_key["name:ADA"], 300);
}

#[test]
fn lookups_return_zero_for_unknown_players() {
    let details = build_duration_details(&[duration_row("usr_1", "Ada", 1_000)]);
    assert_eq!(
        session_player_duration(&details.duration_by_key, Some(&identity("usr_1", "Ada"))),
        1_000
    );
    assert_eq!(
        session_player_duration(&details.duration_by_key, Some(&identity("usr_x", "Nope"))),
        0
    );
    assert_eq!(session_player_duration(&details.duration_by_key, None), 0);
    assert_eq!(
        session_player_duration(&details.duration_by_key, Some(&identity("", ""))),
        0
    );
}

#[test]
fn an_empty_input_has_an_empty_result() {
    let details = build_duration_details(&[]);
    assert!(details.duration_by_key.is_empty());
    assert_eq!(details.max_duration_ms, 0);
}
fn rows() -> Vec<SortableRow> {
    vec![
        SortableRow { row_id: 1, created_at: "2024-01-01T00:00:00Z".into(), kind: "OnPlayerJoined".into() },
        SortableRow { row_id: 2, created_at: "2024-03-01T00:00:00Z".into(), kind: "Location".into() },
        SortableRow { row_id: 3, created_at: "2024-02-01T00:00:00Z".into(), kind: "Left".into() },
    ]
}

#[test]
fn the_table_defaults_to_newest_first() {
    assert_eq!(
        default_sorting(),
        vec![Sort { id: "created_at".to_owned(), desc: true }]
    );
    assert_eq!(COLUMN_IDS.len(), 6);
    assert_eq!(SORT_COLUMN_IDS.len(), 2);
    assert_eq!(SESSION_DATE_RANGE_MAX_DAYS, 7);
    assert_eq!(STORAGE_KEY, "vrcx-0:table:gameLog");
    assert_eq!(DEFAULT_PAGE_SIZES[1], 15);
}

#[test]
fn sorting_needs_both_fields_and_a_sortable_id() {
    let value = serde_json::json!([
        { "id": "created_at", "desc": false },
        { "id": "type" },
        { "id": "displayName", "desc": true },
        { "id": "type", "desc": true }
    ]);
    assert_eq!(
        sanitize_sorting(&value),
        vec![
            Sort { id: "created_at".to_owned(), desc: false },
            Sort { id: "type".to_owned(), desc: true }
        ]
    );
    // A missing `desc` is refused outright, unlike the moderation table.
    assert_eq!(sanitize_sorting(&serde_json::json!([{ "id": "type" }])), default_sorting());
    assert_eq!(sanitize_sorting(&serde_json::json!(null)), default_sorting());
    assert_eq!(sanitize_sorting(&serde_json::json!([])), default_sorting());
}

#[test]
fn page_sizes_are_positive_bounded_deduplicated_and_sorted() {
    let sizes = sanitize_page_sizes(&serde_json::json!([50, "10", 50, 0, -3, 1000, 1001, "x"]));
    assert_eq!(sizes, vec![10, 50, 1000]);
    assert!(sanitize_page_sizes(&serde_json::json!([])).is_empty() == false);
    assert_eq!(sanitize_page_sizes(&serde_json::json!([])), DEFAULT_PAGE_SIZES.to_vec());
    assert_eq!(sanitize_page_sizes(&serde_json::json!({})), DEFAULT_PAGE_SIZES.to_vec());
    assert_eq!(sanitize_page_sizes(&serde_json::json!([0, -1])), DEFAULT_PAGE_SIZES.to_vec());
}

#[test]
fn the_column_order_keeps_the_spacer_first() {
    let order = sanitize_column_order(&serde_json::json!(["type", "spacer", "created_at", "type", "nope"]));
    assert_eq!(order[0], "spacer");
    assert_eq!(order[1], "type");
    assert_eq!(order[2], "created_at");
    assert_eq!(order.len(), COLUMN_IDS.len());
    assert_eq!(sanitize_column_order(&serde_json::json!("nope")), COLUMN_IDS);
    // The spacer is moved to the front even when stored last.
    let order = sanitize_column_order(&serde_json::json!(["type", "created_at", "spacer"]));
    assert_eq!(order[0], "spacer");
}

#[test]
fn the_page_size_resolves_to_the_nearest_offered_size() {
    let sizes = [10u32, 20, 50];
    assert_eq!(resolve_page_size(&serde_json::json!(20), &sizes, None), 20);
    // 13 is nearer 10 than 20.
    assert_eq!(resolve_page_size(&serde_json::json!(13), &sizes, None), 10);
    assert_eq!(resolve_page_size(&serde_json::json!(19), &sizes, None), 20);
    assert_eq!(resolve_page_size(&serde_json::json!(999), &sizes, None), 50);
    // A missing or nonsense candidate falls back, nearest first.
    assert_eq!(resolve_page_size(&serde_json::json!(null), &sizes, None), 10);
    assert_eq!(resolve_page_size(&serde_json::json!("x"), &sizes, Some(50)), 50);
    assert_eq!(resolve_page_size(&serde_json::json!("x"), &sizes, Some(30)), 20);
    assert_eq!(resolve_page_size(&serde_json::json!("-5"), &sizes, Some(10)), 10);
    // No offered sizes at all uses the defaults.
    assert_eq!(resolve_page_size(&serde_json::json!(5), &[], None), DEFAULT_PAGE_SIZES[0]);
}

#[test]
fn the_group_events_report_as_player_events() {
    assert_eq!(resolve_filter_type("JoinGroup"), "OnPlayerJoined");
    assert_eq!(resolve_filter_type("LeftGroup"), "OnPlayerLeft");
    assert_eq!(resolve_filter_type("Location"), "Location");
    assert_eq!(resolve_filter_type(""), "");
}

#[test]
fn a_row_filter_target_carries_the_world_only_when_it_has_one() {
    let location = row_filter_target(&FilterRow {
        kind: "Location".into(),
        user_id: " usr_1 ".into(),
        display_name: "Ada".into(),
        world_id: " wrld_1 ".into(),
        world_name: "Home".into(),
    });
    assert_eq!(location.user_id, "usr_1");
    assert_eq!(location.type_label_key, "view.game_log.filters.Location");
    assert_eq!(location.world_id, "wrld_1");
    assert_eq!(location.world_name, "Home");
    // A portal spawn has a world too.
    let portal = row_filter_target(&FilterRow { kind: "PortalSpawn".into(), ..FilterRow::default() });
    assert!(portal.type_label_key.ends_with("PortalSpawn"));
    // Any other event drops the world, and a nameless kind has no label.
    let joined = row_filter_target(&FilterRow {
        kind: "JoinGroup".into(),
        world_id: "wrld_1".into(),
        ..FilterRow::default()
    });
    assert!(joined.world_id.is_empty());
    assert!(joined.world_name.is_empty());
    assert_eq!(joined.type_label_key, "view.game_log.filters.OnPlayerJoined");
    let bare = row_filter_target(&FilterRow::default());
    assert!(bare.type_label_key.is_empty());
    assert!(bare.kind.is_empty());
}

#[test]
fn the_date_and_type_sort_orders_and_ties_on_the_row_id() {
    let rows = rows();
    // Newest first by default.
    let sorted = sort_rows_by_date_and_type(&rows, &default_sorting());
    let ids: Vec<i64> = sorted.iter().map(|row| row.row_id).collect();
    assert_eq!(ids, vec![2, 3, 1]);
    // Ascending flips it.
    let sorted = sort_rows_by_date_and_type(
        &rows,
        &[Sort { id: "created_at".into(), desc: false }],
    );
    let ids: Vec<i64> = sorted.iter().map(|row| row.row_id).collect();
    assert_eq!(ids, vec![1, 3, 2]);
    // Sorting by type compares the kind text, ascending.
    let sorted = sort_rows_by_date_and_type(&rows, &[Sort { id: "type".into(), desc: false }]);
    let kinds: Vec<&str> = sorted.iter().map(|row| row.kind.as_str()).collect();
    assert_eq!(kinds, vec!["Left", "Location", "OnPlayerJoined"]);
    // A column that cannot sort leaves the order alone.
    let sorted = sort_rows_by_date_and_type(&rows, &[Sort { id: "detail".into(), desc: true }]);
    let ids: Vec<i64> = sorted.iter().map(|row| row.row_id).collect();
    assert_eq!(ids, vec![1, 2, 3]);
    assert!(sort_rows_by_date_and_type(&rows, &[]).len() == rows.len());
    // Two equal dates tie on the row id, and `desc` reverses that tie too,
    // exactly as `desc ? -comparison : comparison` does in the web build.
    let tied = vec![
        SortableRow { row_id: 9, created_at: "2024-01-01T00:00:00Z".into(), kind: "A".into() },
        SortableRow { row_id: 4, created_at: "2024-01-01T00:00:00Z".into(), kind: "B".into() },
    ];
    let sorted = sort_rows_by_date_and_type(&tied, &default_sorting());
    let ids: Vec<i64> = sorted.iter().map(|row| row.row_id).collect();
    assert_eq!(ids, vec![9, 4]);
    let asc = sort_rows_by_date_and_type(&tied, &[Sort { id: "created_at".into(), desc: false }]);
    let ids: Vec<i64> = asc.iter().map(|row| row.row_id).collect();
    assert_eq!(ids, vec![4, 9]);
    // An unparseable date falls back to the row id the same way.
    let unparsed = vec![
        SortableRow { row_id: 2, created_at: "x".into(), kind: "A".into() },
        SortableRow { row_id: 1, created_at: "y".into(), kind: "B".into() },
    ];
    let sorted = sort_rows_by_date_and_type(&unparsed, &default_sorting());
    let ids: Vec<i64> = sorted.iter().map(|row| row.row_id).collect();
    assert_eq!(ids, vec![2, 1]);
}
