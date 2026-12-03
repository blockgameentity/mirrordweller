//! Tests moved out of `moderation.rs` so both files stay inside the
//! 400-line cap.

use super::*;


use serde_json::json;

fn sample_row() -> Row {
    Row {
        id: "mod_1".into(),
        moderation_type: "block".into(),
        source_display_name: "Ada".into(),
        target_display_name: "Bo".into(),
        source_user_id: "usr_a".into(),
        target_user_id: "usr_b".into(),
        created: "2024-03-05".into(),
    }
}

#[test]
fn type_labels_fall_back_through_the_layers() {
    // A real translation wins.
    assert_eq!(
        type_label("block", |key| Some(format!("translated {key}"))),
        "translated view.moderation.filters.block"
    );
    // A missing translation falls to the English label.
    assert_eq!(type_label("block", |_| None), "Block");
    assert_eq!(type_label("muteChat", |_| None), "Mute Chat");
    // A translation that is just the key falls through too.
    assert_eq!(type_label("unmute", |key| Some(key.to_owned())), "Unmute");
    // An unknown type keeps its own name.
    assert_eq!(type_label("weird", |_| None), "weird");
    assert_eq!(type_label("", |_| None), "");
    assert_eq!(type_label("block", |_| Some(String::new())), "Block");
}

#[test]
fn sorting_is_filtered_to_sortable_columns() {
    let value = json!([
        { "id": "created", "desc": false },
        { "id": "sourceDisplayName", "desc": true },
        { "id": "nope", "desc": true },
        { "id": "type" }
    ]);
    let sorting = sanitize_sorting(Some(&value));
    assert_eq!(
        sorting,
        vec![
            Sort { id: "created".into(), desc: false },
            Sort { id: "type".into(), desc: false },
        ]
    );
    assert!(!sorting_column_ids().contains(&"targetDisplayName"));
}

#[test]
fn sorting_falls_back_when_nothing_survives() {
    assert_eq!(sanitize_sorting(None), default_sorting());
    assert_eq!(sanitize_sorting(Some(&json!("nope"))), default_sorting());
    assert_eq!(sanitize_sorting(Some(&json!([]))), default_sorting());
    assert_eq!(
        sanitize_sorting(Some(&json!([{ "id": "sourceDisplayName" }]))),
        default_sorting()
    );
    // Non-object entries are skipped.
    assert_eq!(
        sanitize_sorting(Some(&json!(["created", 42, { "id": "created" }]))),
        vec![Sort { id: "created".into(), desc: false }]
    );
}

#[test]
fn visibility_keeps_known_boolean_columns_only() {
    let value = json!({ "created": true, "type": false, "nope": true, "action": "yes" });
    assert_eq!(
        sanitize_visibility(Some(&value)),
        vec![
            ("created".to_owned(), true),
            ("type".to_owned(), false),
        ]
    );
    assert!(sanitize_visibility(None).is_empty());
    assert!(sanitize_visibility(Some(&json!([]))).is_empty());
}

#[test]
fn column_order_appends_whatever_is_missing() {
    let value = json!(["trailing", "nope", "created", "trailing"]);
    let order = sanitize_column_order(Some(&value));
    assert_eq!(order.len(), COLUMN_IDS.len());
    assert_eq!(order[0], "trailing");
    assert_eq!(order[1], "created");
    // Every column appears exactly once.
    let mut unique = order.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), COLUMN_IDS.len());

    assert_eq!(
        sanitize_column_order(None),
        COLUMN_IDS.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>()
    );
    assert_eq!(sanitize_column_order(Some(&json!([1, 2]))).len(), COLUMN_IDS.len());
}

#[test]
fn selected_types_accept_known_values_only() {
    let value = json!(["block", "nope", "mute", 7]);
    assert_eq!(
        normalize_selected_types(Some(&value)),
        vec!["block".to_owned(), "mute".to_owned()]
    );
    assert!(normalize_selected_types(None).is_empty());
    assert!(normalize_selected_types(Some(&json!("block"))).is_empty());
    // Every known type round-trips.
    let all: Vec<String> = TYPES.iter().map(|t| (*t).to_owned()).collect();
    let json_all = serde_json::Value::Array(all.iter().map(|t| json!(t)).collect());
    assert_eq!(normalize_selected_types(Some(&json_all)).len(), TYPES.len());
}

#[test]
fn stored_type_json_is_parsed_or_ignored() {
    assert_eq!(
        parse_selected_types(Some("[\"block\",\"mute\"]")),
        vec!["block".to_owned(), "mute".to_owned()]
    );
    assert_eq!(parse_selected_types(Some("[]")), Vec::<String>::new());
    assert_eq!(parse_selected_types(Some("not json")), Vec::<String>::new());
    assert_eq!(parse_selected_types(Some("{\"a\":1}")), Vec::<String>::new());
    assert_eq!(parse_selected_types(None), Vec::<String>::new());
}

#[test]
fn search_matches_either_display_name() {
    let row = sample_row();
    assert!(matches_search(&row, ""));
    assert!(matches_search(&row, "   "));
    assert!(matches_search(&row, "ada"));
    assert!(matches_search(&row, "ADA"));
    assert!(matches_search(&row, "bo"));
    assert!(matches_search(&row, " a "));
    assert!(!matches_search(&row, "cy"));
    // The user ids are not searched.
    assert!(!matches_search(&row, "usr_a"));
}

#[test]
fn row_keys_prefer_the_id() {
    assert_eq!(row_key(&sample_row()), "mod_1:block");
    let mut without_id = sample_row();
    without_id.id = String::new();
    assert_eq!(row_key(&without_id), "block:usr_a:usr_b:2024-03-05");
}

#[test]
fn the_storage_keys_match_the_web_strings() {
    assert_eq!(TYPE_FILTERS_CONFIG_KEY, "VRCX_playerModerationTableFilters");
    assert_eq!(data_table_storage_key("moderation"), STORAGE_KEY);
    assert_eq!(TYPES.len(), TYPE_LABELS.len());
    assert!(TYPES.iter().all(|t| TYPE_LABELS.iter().any(|(name, _)| name == t)));
}
fn entry(id: &str, kind: &str, source: &str, target: &str, created: &str) -> Row {
    Row {
        id: id.to_owned(),
        moderation_type: kind.to_owned(),
        source_display_name: source.to_owned(),
        target_display_name: target.to_owned(),
        source_user_id: "usr_a".to_owned(),
        target_user_id: "usr_b".to_owned(),
        created: created.to_owned(),
    }
}

#[test]
fn the_type_filter_shows_everything_when_empty() {
    let entry = entry("m1", "block", "Ada", "Bo", "x");
    assert!(matches_type(&entry, &[]));
    assert!(matches_type(&entry, &["block".to_owned()]));
    assert!(!matches_type(&entry, &["mute".to_owned()]));
    assert!(matches_type(&entry, &["mute".to_owned(), "block".to_owned()]));
}

#[test]
fn visible_rows_filter_sort_and_stay_stable() {
    let rows = vec![
        entry("m1", "block", "Ada", "Bo", "2024-01-01"),
        entry("m2", "mute", "Cy", "Di", "2024-03-01"),
        entry("m3", "block", "Ada", "Eve", "2024-02-01"),
    ];
    // Newest first by default.
    let visible = visible_rows(&rows, &[], "", &default_sorting());
    let ids: Vec<&str> = visible.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["m2", "m3", "m1"]);
    // Ascending flips it.
    let asc = visible_rows(&rows, &[], "", &[Sort { id: "created".into(), desc: false }]);
    let ids: Vec<&str> = asc.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["m1", "m3", "m2"]);
    // The type filter and the search narrow it.
    assert_eq!(visible_rows(&rows, &["block".to_owned()], "", &default_sorting()).len(), 2);
    let eve = visible_rows(&rows, &[], "eve", &default_sorting());
    assert_eq!(eve.len(), 1);
    assert_eq!(eve[0].id, "m3");
    assert!(visible_rows(&rows, &[], "nobody", &default_sorting()).is_empty());
    // An unknown sort id leaves the row key order.
    let keyed = visible_rows(&rows, &[], "", &[Sort { id: "spacer".into(), desc: false }]);
    let ids: Vec<&str> = keyed.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["m1", "m2", "m3"]);
    assert!(visible_rows(&[], &[], "", &default_sorting()).is_empty());
}
