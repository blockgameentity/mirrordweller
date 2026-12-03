//! Tests moved out of `favoritespage.rs` so both files stay inside the
//! 400-line cap.

use super::*;



fn row(id: &str, title: &str, group: &str, tags: &[&str]) -> FavoriteRow {
    FavoriteRow {
        id: id.to_owned(),
        title: title.to_owned(),
        kind: Kind::World,
        group: group.to_owned(),
        tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
        ..FavoriteRow::default()
    }
}

#[test]
fn sorts_are_listed_per_kind() {
    assert_eq!(
        sort_options(Kind::World),
        vec![SortValue::Name, SortValue::Date, SortValue::Custom, SortValue::Players]
    );
    assert_eq!(
        sort_options(Kind::Friend),
        vec![SortValue::Name, SortValue::Date, SortValue::Custom]
    );
    assert_eq!(sort_label(SortValue::Players), "view.favorite.label.sort_by_players");
}

#[test]
fn search_modes_parse_their_keys() {
    assert_eq!(SearchMode::parse("tag"), SearchMode::Tag);
    assert_eq!(SearchMode::parse(" name "), SearchMode::Name);
    assert_eq!(SearchMode::parse("nonsense"), SearchMode::Name);
    assert_eq!(SearchMode::default(), SearchMode::Name);
}

#[test]
fn the_search_matches_the_title_or_the_tags() {
    let entry = row("w1", "The Great Pug", "", &["hangout", "bar"]);
    assert!(matches(&entry, SearchMode::Name, ""));
    assert!(matches(&entry, SearchMode::Name, "  GREAT "));
    assert!(!matches(&entry, SearchMode::Name, "bar"));
    assert!(matches(&entry, SearchMode::Tag, "BAR"));
    assert!(!matches(&entry, SearchMode::Tag, "great"));
}

#[test]
fn the_rail_lists_each_group_once_and_skips_blanks() {
    let rows = vec![
        row("a", "A", "Worlds", &[]),
        row("b", "B", "", &[]),
        row("c", "C", "Avatars", &[]),
        row("d", "D", "Worlds", &[]),
    ];
    assert_eq!(group_rail(&rows), vec!["Worlds", "Avatars"]);
    assert!(group_rail(&[]).is_empty());
}

#[test]
fn the_page_filters_by_group_and_search_and_sorts() {
    let mut state = State::default();
    state.favorite_rows = vec![
        FavoriteRow { title: "Zeta".into(), player_count: Some(2), ..row("w1", "Zeta", "Worlds", &[]) },
        FavoriteRow { title: "Alpha".into(), player_count: Some(9), ..row("w2", "Alpha", "Worlds", &[]) },
        row("w3", "Other", "Avatars", &[]),
    ];
    // Every group, the default date sort.
    assert_eq!(visible_rows(&state, Kind::World).len(), 3);
    state.favorite_group = "Worlds".into();
    let world = visible_rows(&state, Kind::World);
    assert_eq!(world.len(), 2);
    // Date order falls back to the title, so Alpha sorts before Zeta.
    assert_eq!(world[0].id, "w2");
    // Players sorts descending.
    state.favorite_sort = "players".into();
    assert_eq!(visible_rows(&state, Kind::World)[0].id, "w2");
    // The search narrows further.
    state.favorite_group = "*".into();
    state.favorite_search = "alp".into();
    assert_eq!(visible_rows(&state, Kind::World).len(), 1);
    // A kind with no rows draws none.
    assert!(visible_rows(&state, Kind::Friend).is_empty());
}

#[test]
fn the_card_height_follows_the_density() {
    use crate::theme;
    let p = theme::palette(true);
    let mut state = State::default();
    let entry = row("w1", "Zeta", "", &[]);
    let cover = favorites::density_config(Kind::World, Some("standard"));
    let el = card(&state, &p, &entry, cover, 220.0);
    assert_eq!(
        favorites::card_height(cover, 220.0, false),
        (220.0f32 / (4.0 / 3.0)).round() + 60.0
    );
    let _ = el;
    state.favorite_selected.push("w1".into());
    let _ = card(&state, &p, &entry, cover, 220.0);
    let compact = favorites::density_config(Kind::World, Some("compact"));
    assert_eq!(favorites::card_height(compact, 220.0, false), 60.0);
}

#[test]
fn the_selection_bar_only_shows_with_a_selection() {
    use crate::theme;
    let p = theme::palette(true);
    let mut state = State::default();
    let visible: Vec<crate::state::FavoriteRow> = Vec::new();
    assert!(selection_bar(&state, &p, &visible).is_none());
    state.favorite_selected = vec!["a".into(), "b".into()];
    assert!(selection_bar(&state, &p, &visible).is_some());
}

#[test]
fn an_empty_page_draws_the_empty_state() {
    use crate::theme;
    let p = theme::palette(true);
    let state = State::default();
    let rows = page(&state, &p, Kind::Avatar);
    // Toolbar, rail, empty state.
    assert_eq!(rows.len(), 3);
}
