//! Tests for the feed column presets.

use super::*;

#[test]
fn the_default_columns_match_the_web_presets() {
    let columns = default_config();
    assert_eq!(columns.len(), 4);
    assert_eq!(columns[0].id, "fav");
    assert_eq!(columns[0].config.friend_scope.kind, "favorites");
    assert_eq!(columns[0].config.feed_types.len(), ALL_FEED_TYPES.len());
    // The three preset columns exclude the favorites group by default.
    for column in &columns[1..] {
        assert_eq!(
            column.config.friend_scope.excluded_favorite_group_keys,
            Some(GroupSelection::All)
        );
    }
    assert_eq!(columns[1].config.feed_types, vec!["GPS".to_owned()]);
    assert_eq!(columns[3].config.feed_types, vec!["Online".to_owned(), "Offline".to_owned()]);
}

#[test]
fn widths_are_clamped_and_bad_values_fall_back() {
    assert_eq!(sanitize_width(Some("100")), MIN_COLUMN_WIDTH);
    assert_eq!(sanitize_width(Some("9999")), MAX_COLUMN_WIDTH);
    assert_eq!(sanitize_width(Some(" 350 ")), 350);
    assert_eq!(sanitize_width(Some("wide")), DEFAULT_COLUMN_WIDTH);
    assert_eq!(sanitize_width(Some("")), DEFAULT_COLUMN_WIDTH);
    assert_eq!(sanitize_width(None), DEFAULT_COLUMN_WIDTH);
}

#[test]
fn unknown_and_repeated_types_are_dropped() {
    let types = vec![
        "GPS".to_owned(),
        "GPS".to_owned(),
        "Nonsense".to_owned(),
        "Bio".to_owned(),
    ];
    assert_eq!(sanitize_feed_types(&types), vec!["GPS".to_owned(), "Bio".to_owned()]);
    assert!(sanitize_feed_types(&[]).is_empty());
}

#[test]
fn a_column_without_a_title_or_a_known_type_is_dropped() {
    let types = vec!["GPS".to_owned()];
    assert!(sanitize_column(Some("x"), Some(""), None, &types, FriendScope::default()).is_none());
    assert!(sanitize_column(Some("x"), Some("X"), None, &[], FriendScope::default()).is_none());
    let column = sanitize_column(Some("fav"), Some("Fav"), Some("400"), &types, FriendScope::default())
        .expect("accepted");
    assert_eq!(column.title, "Favorites");
    assert_eq!(column.width, 400);
    // A missing id falls back to `fav`.
    let column = sanitize_column(None, Some("Mine"), None, &types, FriendScope::default())
        .expect("accepted");
    assert_eq!(column.id, "fav");
    assert_eq!(column.title, "Mine");
}

#[test]
fn the_view_mode_and_density_fall_back_to_their_defaults() {
    assert_eq!(sanitize_view_mode(Some("columns")), "columns");
    assert_eq!(sanitize_view_mode(Some("table")), "table");
    assert_eq!(sanitize_view_mode(None), "table");
    assert_eq!(Density::sanitize(Some("dense")), Density::Dense);
    assert_eq!(Density::sanitize(Some("nonsense")), Density::Compact);
    assert_eq!(Density::config(Density::Compact).row_height, 60.0);
    assert_eq!(Density::config(Density::Compact).avatar_size, 32.0);
    assert_eq!(Density::config(Density::Dense).row_height, 48.0);
    assert!(!Density::config(Density::Dense).show_avatar);
}

#[test]
fn a_layout_keeps_at_most_eight_columns() {
    let one = default_config().remove(0);
    let columns = clamp_columns(vec![one; MAX_COLUMNS + 2]);
    assert_eq!(columns.len(), MAX_COLUMNS);
    assert!(clamp_columns(Vec::new()).is_empty());
}

#[test]
fn a_new_column_defaults_its_title_and_types() {
    let column = create_column(None, None, None, &[], FriendScope::default(), "col_1");
    assert_eq!(column.id, "col_1");
    assert_eq!(column.title, "New Column");
    assert_eq!(column.width, DEFAULT_COLUMN_WIDTH);
    assert_eq!(column.config.feed_types.len(), ALL_FEED_TYPES.len());
    // A patch narrows the types and keeps the given title.
    let column = create_column(
        Some(" col_2 "),
        Some(" Gaston "),
        Some("300"),
        &["GPS".to_owned(), "Bogus".to_owned()],
        FriendScope::default(),
        "unused",
    );
    assert_eq!(column.id, "col_2");
    assert_eq!(column.title, "Gaston");
    assert_eq!(column.width, 300);
    assert_eq!(column.config.feed_types, vec!["GPS".to_owned()]);
}

#[test]
fn toggling_a_value_adds_it_once_and_then_removes_it() {
    let values: Vec<String> = Vec::new();
    let values = toggle_value(&values, &"GPS".to_owned());
    assert_eq!(values, vec!["GPS".to_owned()]);
    let values = toggle_value(&values, &"Bio".to_owned());
    assert_eq!(values, vec!["GPS".to_owned(), "Bio".to_owned()]);
    let values = toggle_value(&values, &"GPS".to_owned());
    assert_eq!(values, vec!["Bio".to_owned()]);
}

#[test]
fn the_manager_pickers_read_the_scope() {
    let all = FriendScope::default();
    assert_eq!(scope_select_value(&all), "all");
    assert_eq!(excluded_select_value(&all), "exclude-none");
    let favorites_all = FriendScope {
        kind: "favorites".to_owned(),
        group_keys: Some(GroupSelection::All),
        excluded_favorite_group_keys: None,
    };
    assert_eq!(scope_select_value(&favorites_all), "favorites-all");
    let selected = FriendScope {
        kind: "favorites".to_owned(),
        group_keys: Some(GroupSelection::Groups(vec!["local:1".to_owned()])),
        excluded_favorite_group_keys: Some(GroupSelection::Groups(vec!["g".to_owned()])),
    };
    assert_eq!(scope_select_value(&selected), "favorites-selected");
    assert_eq!(excluded_select_value(&selected), "exclude-selected");
    // An empty key list is the same as no exclusion at all.
    let empty = with_excluded(&all, Some(GroupSelection::Groups(Vec::new())));
    assert_eq!(excluded_select_value(&empty), "exclude-none");
    let excluded_all = with_excluded(&all, Some(GroupSelection::All));
    assert_eq!(excluded_select_value(&excluded_all), "exclude-all");
    // Clearing the exclusion restores the plain scope.
    let cleared = with_excluded(&excluded_all, None);
    assert_eq!(excluded_select_value(&cleared), "exclude-none");
}


#[test]
fn a_column_describes_its_scope_exclusion_and_types() {
    let labels = ScopeLabels::defaults();
    let columns = default_config();
    // The favorites column: every favorite, every type.
    let described = describe_column(&columns[0], &labels);
    assert!(described.starts_with("view.feed.columns.all_favorites"));
    assert!(described.contains("view.feed.filters.GPS"));
    assert!(!described.contains("except"));
    // The location column excludes all favorites and shows one type.
    let described = describe_column(&columns[1], &labels);
    assert!(described.contains("view.feed.columns.all_friends"));
    assert!(described.contains("view.feed.columns.except_all_favorites"));
    assert!(described.ends_with("view.feed.filters.GPS"));
    assert_eq!(described.matches(" · ").count(), 2);
}

#[test]
fn a_keyed_scope_counts_its_groups() {
    let labels = ScopeLabels::defaults();
    let mut column = default_config().remove(0);
    column.config.friend_scope.group_keys =
        Some(GroupSelection::Groups(vec!["a".to_owned(), "b".to_owned()]));
    column.config.friend_scope.excluded_favorite_group_keys =
        Some(GroupSelection::Groups(vec!["c".to_owned()]));
    let described = describe_column(&column, &labels);
    assert!(described.contains("view.feed.columns.groups_count=2"));
    assert!(described.contains("view.feed.columns.except_groups_count=1"));
    // An empty exclusion list says nothing at all.
    column.config.friend_scope.excluded_favorite_group_keys =
        Some(GroupSelection::Groups(Vec::new()));
    let described = describe_column(&column, &labels);
    assert!(!described.contains("except_groups_count"));
}

#[test]
fn picking_a_scope_keeps_the_previous_exclusion() {
    let previous = with_excluded(&FriendScope::default(), Some(GroupSelection::All));
    let next = scope_for_value("favorites-all", &previous, &[]);
    assert_eq!(next.kind, "favorites");
    assert_eq!(next.group_keys, Some(GroupSelection::All));
    assert_eq!(next.excluded_favorite_group_keys, Some(GroupSelection::All));
    // `favorites-selected` stores the picked keys.
    let next = scope_for_value("favorites-selected", &previous, &["local:1".to_owned()]);
    assert_eq!(
        next.group_keys,
        Some(GroupSelection::Groups(vec!["local:1".to_owned()]))
    );
    // `all`, and anything unknown, is the plain scope.
    for value in ["all", "nonsense", ""] {
        let next = scope_for_value(value, &previous, &["local:1".to_owned()]);
        // `{ kind: 'all' }` leaves the group keys unset, which reads as "all".
        assert_eq!(next.kind, "all");
        assert!(next.group_keys.is_none() || next.group_keys == Some(GroupSelection::All));
        assert_eq!(next.excluded_favorite_group_keys, Some(GroupSelection::All));
    }
    assert_eq!(SCOPE_OPTIONS.len(), 3);
    assert_eq!(EXCLUSION_OPTIONS.len(), 3);
}

#[test]
fn a_blank_title_keeps_the_previous_one() {
    let column = default_config().remove(0);
    assert_eq!(with_title(&column, "Mine").title, "Mine");
    assert_eq!(with_title(&column, "  ").title, column.title);
    assert_eq!(with_title(&column, "").title, column.title);
    // The rest of the column is untouched.
    let renamed = with_title(&column, "Mine");
    assert_eq!(renamed.id, column.id);
    assert_eq!(renamed.width, column.width);
}

#[test]
fn the_manager_draft_adds_deletes_and_restores() {
    let mut draft = ManagerDraft::open(&default_config(), "");
    assert_eq!(draft.selected().map(|column| column.id.as_str()), Some("fav"));
    // Adding selects the new column, and the cap stops further adds.
    draft.add(create_column(None, None, None, &[], FriendScope::default(), "col_9"));
    assert_eq!(draft.selected_id, "col_9");
    while draft.columns.len() < MAX_COLUMNS {
        let id = format!("col_{}", draft.columns.len());
        draft.add(create_column(None, None, None, &[], FriendScope::default(), &id));
    }
    let at_cap = draft.columns.len();
    draft.add(create_column(None, None, None, &[], FriendScope::default(), "col_over"));
    assert_eq!(draft.columns.len(), at_cap);
    // Deleting a column that is not selected leaves the selection alone.
    draft.delete("col_9");
    assert!(!draft.columns.iter().any(|column| column.id == "col_9"));
    assert_ne!(draft.selected_id, draft.columns[0].id);
    // Deleting the selection picks the first column again.
    let selected = draft.selected_id.clone();
    draft.delete(&selected);
    assert!(!draft.columns.iter().any(|column| column.id == selected));
    assert_eq!(draft.selected_id, draft.columns[0].id);
    // Restoring the presets replaces the draft.
    draft.restore_presets();
    assert_eq!(draft.columns, default_config());
    assert_eq!(draft.selected_id, "fav");
}

#[test]
fn deleting_the_only_column_asks_to_restore_the_presets() {
    let mut columns = default_config();
    columns.truncate(1);
    let mut draft = ManagerDraft::open(&columns, "fav");
    draft.delete("fav");
    assert!(draft.restore_prompt);
    assert_eq!(draft.columns.len(), 1);
}

#[test]
fn the_draft_updates_only_the_selected_column() {
    let mut draft = ManagerDraft::open(&default_config(), "location");
    draft.update_selected(|column| column.title = "Places".to_owned());
    assert_eq!(draft.selected().map(|column| column.title.as_str()), Some("Places"));
    assert_eq!(draft.columns[0].title, "Favorites");
    // An unknown selection falls back to the first column.
    let mut draft = ManagerDraft::open(&default_config(), "nonsense");
    assert_eq!(draft.selected().map(|column| column.id.as_str()), Some("fav"));
    draft.update_selected(|column| column.title = "First".to_owned());
    assert_eq!(draft.columns[0].title, "First");
}

#[test]
fn a_commit_keeps_a_valid_selection_and_repairs_an_invalid_one() {
    let draft = ManagerDraft::open(&default_config(), "presence");
    let (columns, selected) = draft.commit();
    assert_eq!(columns.len(), 4);
    assert_eq!(selected, "presence");
    let empty = ManagerDraft::open(&[], "");
    let (columns, selected) = empty.commit();
    assert!(columns.is_empty());
    assert_eq!(selected, "");
}

#[test]
fn the_picked_groups_read_empty_unless_the_scope_names_them() {
    let mut column = default_config().remove(0);
    assert!(selected_group_keys(&column).is_empty());
    assert!(selected_excluded_group_keys(&column).is_empty());
    column.config.friend_scope.group_keys =
        Some(GroupSelection::Groups(vec!["local:1".to_owned()]));
    column.config.friend_scope.excluded_favorite_group_keys =
        Some(GroupSelection::Groups(vec!["local:2".to_owned()]));
    assert_eq!(selected_group_keys(&column), vec!["local:1".to_owned()]);
    assert_eq!(selected_excluded_group_keys(&column), vec!["local:2".to_owned()]);
    // The `all` forms name no keys.
    column.config.friend_scope.group_keys = Some(GroupSelection::All);
    column.config.friend_scope.excluded_favorite_group_keys = Some(GroupSelection::All);
    assert!(selected_group_keys(&column).is_empty());
    assert!(selected_excluded_group_keys(&column).is_empty());
}

#[test]
fn the_exclusion_picker_sets_and_clears_the_exclusion() {
    let mut column = default_config().remove(1);
    column.config.friend_scope = exclusion_for_value("exclude-all", &column.config.friend_scope);
    assert_eq!(
        column.config.friend_scope.excluded_favorite_group_keys,
        Some(GroupSelection::All)
    );
    // A keyed exclusion keeps the keys the column already had.
    let keyed = with_excluded(
        &column.config.friend_scope,
        Some(GroupSelection::Groups(vec!["local:7".to_owned()])),
    );
    column.config.friend_scope = exclusion_for_value("exclude-selected", &keyed);
    assert_eq!(
        column.config.friend_scope.excluded_favorite_group_keys,
        Some(GroupSelection::Groups(vec!["local:7".to_owned()]))
    );
    // Choosing `exclude-selected` with no keys yet names one placeholder group,
    // so the picker never lands on an empty selection.
    column.config.friend_scope = exclusion_for_value("exclude-selected", &FriendScope::default());
    assert_eq!(
        column.config.friend_scope.excluded_favorite_group_keys,
        Some(GroupSelection::Groups(vec!["local:".to_owned()]))
    );
    // Clearing the exclusion, and an unknown value, both leave a plain scope.
    for value in ["exclude-none", "nonsense"] {
        let next = exclusion_for_value(value, &column.config.friend_scope);
        assert!(next.excluded_favorite_group_keys.is_none());
    }
    assert_eq!(EXCLUSION_OPTIONS.len(), 3);
    assert_eq!(DIALOG_LABELS.len(), 18);
}
