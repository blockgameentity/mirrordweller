//! Tests moved out of `favorites.rs` so both files stay inside the
//! 400-line cap.

use super::*;



fn item(id: &str, title: &str, order: Option<i64>, custom: Option<i64>, players: Option<i64>) -> SortableItem {
    SortableItem {
        id: id.to_owned(),
        title: title.to_owned(),
        order_index: order,
        custom_index: custom,
        player_count: players,
    }
}

fn titles(items: &[SortableItem]) -> Vec<String> {
    items.iter().map(|i| i.title.clone()).collect()
}

#[test]
fn sort_values_are_gated_by_kind() {
    assert_eq!(normalize_sort_value(Kind::World, Some("players")), SortValue::Players);
    // Friends and avatars have no player count.
    assert_eq!(normalize_sort_value(Kind::Friend, Some("players")), SortValue::Date);
    assert_eq!(normalize_sort_value(Kind::Avatar, Some("players")), SortValue::Date);
    assert_eq!(normalize_sort_value(Kind::World, Some("custom")), SortValue::Custom);
    assert_eq!(normalize_sort_value(Kind::World, Some("  name ")), SortValue::Name);
    assert_eq!(normalize_sort_value(Kind::World, Some("nonsense")), SortValue::Date);
    assert_eq!(normalize_sort_value(Kind::World, None), SortValue::Date);
    assert_eq!(normalize_sort_value(Kind::World, Some("")), SortValue::Date);
}

#[test]
fn players_sort_is_descending_only() {
    let items = vec![
        item("a", "A", None, None, Some(5)),
        item("b", "B", None, None, Some(50)),
        item("c", "C", None, None, None),
    ];
    let sorted = sort_items(&items, SortValue::Players);
    assert_eq!(titles(&sorted), vec!["B", "A", "C"]);
    // Equal player counts keep input order (stable sort), no title tie-break.
    let tied = vec![
        item("z", "Zed", None, None, Some(1)),
        item("a", "Ada", None, None, Some(1)),
    ];
    assert_eq!(titles(&sort_items(&tied, SortValue::Players)), vec!["Zed", "Ada"]);
}

#[test]
fn custom_sort_uses_custom_index_then_order_then_title() {
    let items = vec![
        item("1", "B", Some(0), Some(2), None),
        item("2", "A", Some(0), Some(1), None),
        item("3", "C", Some(0), None, None),
    ];
    let sorted = sort_items(&items, SortValue::Custom);
    // customIndex 1, then 2, then the missing one (treated as -1... which is lowest)
    // `?? -1` puts a missing customIndex first.
    assert_eq!(titles(&sorted), vec!["C", "A", "B"]);
}

#[test]
fn date_sort_uses_order_index_then_title_then_id() {
    let items = vec![
        item("b", "Same", Some(5), None, None),
        item("a", "Same", Some(5), None, None),
        item("c", "Alpha", Some(1), None, None),
        item("d", "Zulu", None, None, None),
    ];
    let sorted = sort_items(&items, SortValue::Date);
    // order 1, then 5/5 alphabetical by id, then the missing order last.
    assert_eq!(
        sorted.iter().map(|i| i.id.clone()).collect::<Vec<_>>(),
        vec!["c", "a", "b", "d"]
    );
}

#[test]
fn name_sort_is_case_insensitive() {
    let items = vec![
        item("1", "banana", Some(9), None, None),
        item("2", "Apple", Some(9), None, None),
        item("3", "cherry", Some(9), None, None),
    ];
    let sorted = sort_items(&items, SortValue::Name);
    assert_eq!(titles(&sorted), vec!["Apple", "banana", "cherry"]);
}

#[test]
fn sorting_does_not_mutate_the_input_and_handles_empty() {
    let items = vec![item("1", "B", None, None, None), item("2", "A", None, None, None)];
    let sorted = sort_items(&items, SortValue::Name);
    assert_eq!(titles(&items), vec!["B", "A"]);
    assert_eq!(titles(&sorted), vec!["A", "B"]);
    assert!(sort_items(&[], SortValue::Date).is_empty());
}

#[test]
fn search_and_id_normalisation() {
    assert_eq!(normalize_search_value("  Ada  "), "ada");
    assert_eq!(normalize_search_value(""), "");
    assert_eq!(normalize_entity_id(Some("  wrld_1  ")), "wrld_1");
    assert_eq!(normalize_entity_id(None), "");
    assert_eq!(normalize_entity_id(Some("")), "");
}

#[test]
fn group_types_prefer_the_group_and_fall_back_to_the_kind() {
    assert_eq!(group_type(Kind::Friend, Some("world")), "world");
    assert_eq!(group_type(Kind::Friend, Some("vrcPlusWorld")), "vrcPlusWorld");
    assert_eq!(group_type(Kind::Avatar, Some("friend")), "friend");
    assert_eq!(group_type(Kind::Friend, None), "friend");
    assert_eq!(group_type(Kind::World, Some("nonsense")), "world");
    assert_eq!(group_type(Kind::Avatar, Some("")), "avatar");
}

#[test]
fn densities_default_per_kind_and_sanitise() {
    assert_eq!(default_density(Kind::Friend), Density::Compact);
    assert_eq!(default_density(Kind::World), Density::Standard);
    assert_eq!(default_density(Kind::Avatar), Density::Standard);

    assert_eq!(sanitize_density(Kind::World, Some("compact")), Density::Compact);
    assert_eq!(sanitize_density(Kind::World, Some("  standard ")), Density::Standard);
    assert_eq!(sanitize_density(Kind::Friend, Some("nonsense")), Density::Compact);
    assert_eq!(sanitize_density(Kind::Friend, None), Density::Compact);
    assert_eq!(sanitize_density(Kind::World, Some("")), Density::Standard);
    assert_eq!(DENSITY_OPTIONS.len(), 2);
}

#[test]
fn density_configs_match_the_web_values() {
    let friend_standard = density_config(Kind::Friend, Some("standard"));
    assert_eq!(friend_standard.layout(), "row");
    assert_eq!(friend_standard.grid_min_width(), 260.0);
    assert_eq!(friend_standard.grid_gap(), 10.0);

    let friend_compact = density_config(Kind::Friend, None);
    assert_eq!(friend_compact.value(), Density::Compact);
    assert_eq!(friend_compact.grid_gap(), 8.0);

    let world_standard = density_config(Kind::World, None);
    assert_eq!(world_standard.layout(), "cover");
    assert_eq!(world_standard.grid_min_width(), 220.0);

    let avatar_compact = density_config(Kind::Avatar, Some("compact"));
    assert_eq!(avatar_compact.layout(), "row");
    assert_eq!(avatar_compact.grid_min_width(), 240.0);
}

#[test]
fn card_heights_scale_for_covers_and_not_for_rows() {
    let cover = density_config(Kind::World, None);
    // 330 / (4/3) = 247.5 -> 248, plus 60 text.
    assert_eq!(card_height(cover, 330.0, false), 308.0);
    assert_eq!(card_height(cover, 330.0, true), 324.0);

    let row = density_config(Kind::Friend, None);
    assert_eq!(card_height(row, 500.0, false), 52.0);
    assert_eq!(card_height(row, 500.0, true), 68.0);
    // A zero-width column still yields a positive height.
    assert!(card_height(cover, 0.0, false) > 0.0);
}
