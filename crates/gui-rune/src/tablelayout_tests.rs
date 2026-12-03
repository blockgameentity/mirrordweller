//! Tests moved out of `tablelayout.rs` so both files stay inside the
//! 400-line cap.

use super::*;



fn column(id: &str) -> Column {
    Column {
        id: id.to_owned(),
        can_hide: true,
        meta_label: Some(format!("Label {id}")),
        ..Column::default()
    }
}

fn sort_row(row_id: i64, created_at: &str, kind: &str) -> SortRow {
    SortRow {
        row_id,
        created_at: created_at.to_owned(),
        kind: kind.to_owned(),
    }
}

fn sort(id: &str, desc: bool) -> Sort {
    Sort {
        id: id.to_owned(),
        desc,
    }
}

#[test]
fn only_the_two_known_columns_sort() {
    let rows = vec![sort_row(2, "2024-03-05T00:00:00Z", "b"), sort_row(1, "2024-03-04T00:00:00Z", "a")];
    // An unknown column leaves the order untouched.
    assert_eq!(sort_rows_by_date_and_type(&rows, &[sort("name", false)]), rows);
    assert_eq!(sort_rows_by_date_and_type(&rows, &[]), rows);
    // Created-at ascending puts the older row first.
    let sorted = sort_rows_by_date_and_type(&rows, &[sort("created_at", false)]);
    assert_eq!(sorted[0].row_id, 1);
    // Descending flips it.
    let sorted = sort_rows_by_date_and_type(&rows, &[sort("created_at", true)]);
    assert_eq!(sorted[0].row_id, 2);
}

#[test]
fn unparseable_dates_fall_back_to_the_row_id() {
    let rows = vec![sort_row(5, "nope", "a"), sort_row(3, "also nope", "b")];
    let sorted = sort_rows_by_date_and_type(&rows, &[sort("created_at", false)]);
    assert_eq!(sorted[0].row_id, 3);
    // Only one side parseable still falls back on the pair.
    let rows = vec![sort_row(5, "nope", "a"), sort_row(3, "2024-03-05T00:00:00Z", "b")];
    let sorted = sort_rows_by_date_and_type(&rows, &[sort("created_at", false)]);
    assert_eq!(sorted[0].row_id, 3);
}

#[test]
fn type_sorts_lexicographically_and_ties_keep_order() {
    let rows = vec![sort_row(1, "x", "b"), sort_row(2, "x", "a"), sort_row(3, "x", "b")];
    let sorted = sort_rows_by_date_and_type(&rows, &[sort("type", false)]);
    assert_eq!(
        sorted.iter().map(|r| r.row_id).collect::<Vec<_>>(),
        vec![2, 1, 3]
    );
}

#[test]
fn multi_column_sorts_apply_in_order() {
    let rows = vec![
        sort_row(1, "2024-03-05T00:00:00Z", "b"),
        sort_row(2, "2024-03-05T00:00:00Z", "a"),
        sort_row(3, "2024-03-04T00:00:00Z", "z"),
    ];
    let sorted = sort_rows_by_date_and_type(
        &rows,
        &[sort("type", false), sort("created_at", false)],
    );
    assert_eq!(
        sorted.iter().map(|r| r.row_id).collect::<Vec<_>>(),
        vec![2, 1, 3]
    );
}

#[test]
fn labels_resolve_through_meta_then_header_then_id() {
    let mut with_meta = column("a");
    with_meta.header = Some("Header".into());
    assert_eq!(resolve_column_label(Some(&with_meta)), "Label a");
    // A blank meta label falls through to the header.
    with_meta.meta_label = Some("   ".into());
    assert_eq!(resolve_column_label(Some(&with_meta)), "Header");
    // A blank header falls through to the id.
    with_meta.header = Some(String::new());
    assert_eq!(resolve_column_label(Some(&with_meta)), "a");
    assert_eq!(resolve_column_label(None), "");
}

#[test]
fn the_stretch_column_prefers_an_explicit_mark() {
    let mut columns = vec![column("a"), column("b")];
    columns[0].stretch = true;
    assert_eq!(stretch_column_id(&columns).as_deref(), Some("a"));
    // Otherwise the last usable column wins.
    columns[0].stretch = false;
    assert_eq!(stretch_column_id(&columns).as_deref(), Some("b"));
    // A spacer, an unbounded max and a disabled resize are all skipped.
    let mut columns = vec![column("a"), column("b"), column("c")];
    columns[2].is_spacer_meta = true;
    assert_eq!(stretch_column_id(&columns).as_deref(), Some("b"));
    columns[1].has_max_size = true;
    assert_eq!(stretch_column_id(&columns).as_deref(), Some("a"));
    columns[0].resizing_disabled = true;
    assert_eq!(stretch_column_id(&columns), None);
    assert_eq!(stretch_column_id(&[]), None);
}

#[test]
fn column_order_keeps_stored_positions_then_appends() {
    let columns = vec![column("a"), column("b"), column("c")];
    let order = column_order(&["c".into(), "gone".into(), "a".into()], &columns);
    assert_eq!(order, vec!["c", "a", "b"]);
    // An empty stored order is the leaf order.
    assert_eq!(column_order(&[], &columns), vec!["a", "b", "c"]);
    // The stored order is filtered, not deduplicated, so a repeated id stays
    // repeated — the web build only stops the *appended* ids repeating.
    assert_eq!(
        column_order(&["a".into(), "a".into()], &columns),
        vec!["a", "a", "b", "c"]
    );
    assert!(column_order(&[], &[]).is_empty());
}

#[test]
fn toggleability_needs_a_label_and_the_flag() {
    assert!(is_column_toggleable(Some(&column("a"))));
    let mut no_hide = column("a");
    no_hide.can_hide = false;
    assert!(!is_column_toggleable(Some(&no_hide)));
    let mut spacer = column("__spacer");
    assert!(!is_column_toggleable(Some(&spacer)));
    spacer = column("a");
    spacer.is_spacer_meta = true;
    assert!(!is_column_toggleable(Some(&spacer)));
    let mut no_label = column("a");
    no_label.meta_label = None;
    assert!(!is_column_toggleable(Some(&no_label)));
    let mut disabled = column("a");
    disabled.visibility_toggle_disabled = true;
    assert!(!is_column_toggleable(Some(&disabled)));
    assert!(!is_column_toggleable(None));
    assert_eq!(toggleable_columns(&[column("a")]).len(), 1);
}

#[test]
fn reorderability_ignores_can_hide() {
    let mut no_hide = column("a");
    no_hide.can_hide = false;
    assert!(is_column_reorderable(Some(&no_hide)));
    let mut disabled = column("a");
    disabled.reorder_disabled = true;
    assert!(!is_column_reorderable(Some(&disabled)));
    let mut no_label = column("a");
    no_label.meta_label = Some(String::new());
    assert!(!is_column_reorderable(Some(&no_label)));
    assert!(!is_column_reorderable(None));
}

#[test]
fn moving_a_column_places_it_at_the_target_index() {
    let order: Vec<String> = ["a", "b", "c"].iter().map(|s| (*s).to_owned()).collect();
    assert_eq!(
        move_column_to(&order, "a", "c").expect("moved"),
        vec!["b", "c", "a"]
    );
    assert_eq!(
        move_column_to(&order, "c", "a").expect("moved"),
        vec!["c", "a", "b"]
    );
    // No-ops and unknown ids change nothing.
    assert!(move_column_to(&order, "a", "a").is_none());
    assert!(move_column_to(&order, "", "a").is_none());
    assert!(move_column_to(&order, "a", "").is_none());
    assert!(move_column_to(&order, "z", "a").is_none());
    assert!(move_column_to(&[], "a", "b").is_none());
}

#[test]
fn adjacent_reorderable_ids_skip_unreorderable_columns() {
    let mut columns = vec![column("a"), column("b"), column("c")];
    columns[1].reorder_disabled = true;
    assert_eq!(adjacent_reorderable_column_id(&columns, "a", 1).as_deref(), Some("c"));
    assert_eq!(adjacent_reorderable_column_id(&columns, "c", -1).as_deref(), Some("a"));
    // The ends have no neighbour.
    assert_eq!(adjacent_reorderable_column_id(&columns, "a", -1), None);
    assert_eq!(adjacent_reorderable_column_id(&columns, "c", 1), None);
    // A column that is not reorderable has no neighbours either.
    assert_eq!(adjacent_reorderable_column_id(&columns, "b", 1), None);
}

#[test]
fn storage_keys_and_save_delay() {
    assert_eq!(data_table_storage_key("moderation"), "vrcx-0:table:moderation");
    assert_eq!(COLUMN_SIZING_SAVE_DELAY_MS, 300);
    assert_eq!(DATE_AND_TYPE_SORT_COLUMN_IDS, &["created_at", "type"]);
}

#[test]
fn sizing_needs_a_positive_integer() {
    let ids: Vec<String> = ["a", "b", "c", "d"].iter().map(|s| (*s).to_owned()).collect();
    let value = json!({ "a": 100, "b": "250px", "c": -5, "d": "nope", "gone": 42 });
    assert_eq!(
        sanitize_column_sizing(Some(&value), &ids),
        vec![("a".to_owned(), 100), ("b".to_owned(), 250)]
    );
    assert!(sanitize_column_sizing(None, &ids).is_empty());
    assert!(sanitize_column_sizing(Some(&json!([])), &ids).is_empty());
    // Zero and fractions parse to their integer prefix.
    let value = json!({ "a": 0, "b": 12.9, "c": "+7" });
    assert_eq!(
        sanitize_column_sizing(Some(&value), &ids),
        vec![("b".to_owned(), 12), ("c".to_owned(), 7)]
    );
}

#[test]
fn visibility_and_order_sanitise_their_shapes() {
    let ids: Vec<String> = ["a", "b"].iter().map(|s| (*s).to_owned()).collect();
    let value = json!({ "a": true, "b": "yes", "gone": false });
    assert_eq!(
        sanitize_column_visibility(Some(&value), &ids),
        vec![("a".to_owned(), true)]
    );
    assert!(sanitize_column_visibility(None, &ids).is_empty());

    let value = json!(["b", 7, "gone", "a"]);
    let fallback: Vec<String> = vec!["fallback".to_owned()];
    assert_eq!(sanitize_column_order(Some(&value), &ids, &fallback), vec!["b", "a"]);
    assert_eq!(sanitize_column_order(None, &ids, &fallback), fallback);
    assert_eq!(sanitize_column_order(Some(&json!({})), &ids, &fallback), fallback);
}

#[test]
fn persisted_state_merges_patches_and_stamps_the_time() {
    let state = read_persisted_state(Some(&json!({ "columnOrder": ["a"] })));
    assert_eq!(state.len(), 1);
    assert!(read_persisted_state(None).is_empty());
    assert!(read_persisted_state(Some(&json!("nope"))).is_empty());

    let next = write_persisted_state(&state, &json!({ "columnSizing": { "a": 10 } }), 1234);
    assert_eq!(next["columnOrder"], json!(["a"]));
    assert_eq!(next["columnSizing"]["a"], json!(10));
    assert_eq!(next["updatedAt"], json!(1234));
    // A non-object patch only stamps the time.
    let next = write_persisted_state(&state, &json!(42), 9);
    assert_eq!(next["updatedAt"], json!(9));
    assert_eq!(next["columnOrder"], json!(["a"]));
}

#[test]
fn the_persisted_layout_applies_the_stored_values() {
    let ids: Vec<String> = ["a", "b"].iter().map(|s| (*s).to_owned()).collect();
    let persisted = json!({
        "columnOrder": ["b", "a"],
        "columnOrderLocked": true,
        "columnSizing": { "a": 80 },
        "columnVisibility": { "b": false }
    });
    let state = read_persisted_state(Some(&persisted));
    let initial_visibility = vec![("a".to_owned(), true), ("b".to_owned(), true)];
    let layout = persisted_layout(&state, &ids, &["a".to_owned()], &initial_visibility);
    assert_eq!(layout.column_order, vec!["b", "a"]);
    assert!(layout.column_order_locked);
    assert_eq!(layout.column_sizing, vec![("a".to_owned(), 80)]);
    // The stored visibility overrides the initial value.
    assert_eq!(
        layout.column_visibility,
        vec![("a".to_owned(), true), ("b".to_owned(), false)]
    );

    // Nothing stored means the initial layout.
    let layout = persisted_layout(&Map::new(), &ids, &["b".to_owned()], &initial_visibility);
    assert_eq!(layout.column_order, vec!["b"]);
    assert!(!layout.column_order_locked);
    assert!(layout.column_sizing.is_empty());
    assert_eq!(layout.column_visibility, initial_visibility);
}
