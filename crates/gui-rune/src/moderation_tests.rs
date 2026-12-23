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
    // Ascending flips it.
    let asc = visible_rows(&rows, &[], "", &[Sort { id: "created".into(), desc: false }]);
    let ids: Vec<&str> = asc.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["m1", "m3", "m2"]);
    // An unknown sort id leaves the row key order.
    let keyed = visible_rows(&rows, &[], "", &[Sort { id: "spacer".into(), desc: false }]);
    let ids: Vec<&str> = keyed.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["m1", "m2", "m3"]);
}
