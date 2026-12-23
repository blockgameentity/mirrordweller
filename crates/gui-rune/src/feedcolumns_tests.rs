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
    assert_eq!(Density::config(Density::Compact).row_height, 60.0);
    assert_eq!(Density::config(Density::Compact).avatar_size, 32.0);
    assert_eq!(Density::config(Density::Dense).row_height, 48.0);
    assert!(!Density::config(Density::Dense).show_avatar);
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
}

