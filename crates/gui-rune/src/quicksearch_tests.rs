//! Tests moved out of `quicksearch.rs` so both files stay inside the
//! 400-line cap.

use super::*;



fn hit(id: &str, name: &str, kind: EntityType) -> Result {
    Result {
        id: id.to_owned(),
        kind,
        name: name.to_owned(),
        ..Result::default()
    }
}

#[test]
fn entity_types_round_trip_and_refuse_others() {
    for kind in [EntityType::Friend, EntityType::Avatar, EntityType::World, EntityType::Group] {
        assert_eq!(EntityType::parse(kind.key()), Some(kind));
    }
    assert_eq!(EntityType::parse("fvrt"), None);
    assert_eq!(EntityType::default(), EntityType::Friend);
    assert_eq!(EntityType::Group.label(), "Group");
}

#[test]
fn queries_fold_confusables_and_lowercase() {
    assert_eq!(normalize_query("  ADA  "), "ada");
    // Fullwidth text folds to ASCII.
    assert_eq!(normalize_query("ＡＤＡ"), "ada");
    // Circled, parenthesised and superscript digits fold too.
    assert_eq!(normalize_query("①②⑶"), "123");
    assert_eq!(normalize_query("⁴₅"), "45");
    // Whitespace inside a query is dropped, as the web build does.
    assert_eq!(normalize_query("a b"), "ab");
    assert_eq!(remove_confusables("plain"), "plain");
    assert_eq!(normalize_value("  x  "), "x");
}

#[test]
fn results_rank_prefix_matches_first_then_by_name() {
    let rows = vec![
        hit("1", "Alphabet", EntityType::World),
        hit("2", "Beta alp", EntityType::World),
        hit("3", "Alpha", EntityType::World),
        hit("4", "Unrelated", EntityType::World),
    ];
    let found = filter_results(&rows, "alp", RESULT_LIMIT);
    assert_eq!(found.len(), 3);
    assert_eq!(found[0].name, "Alpha");
    assert_eq!(found[1].name, "Alphabet");
    assert_eq!(found[2].name, "Beta alp");
    // The limit truncates, and an empty query matches everything.
    assert_eq!(filter_results(&rows, "alp", 1).len(), 1);
    assert_eq!(filter_results(&rows, "", 2).len(), 2);
    assert!(filter_results(&[], "alp", RESULT_LIMIT).is_empty());
}

#[test]
fn a_nameless_row_falls_back_to_its_type() {
    let mut row = hit("g1", "", EntityType::Group);
    assert_eq!(row.display(), "Group");
    row.subtitle = "instances".into();
    assert_eq!(row.kind, EntityType::Group);
}

#[test]
fn the_overview_shows_below_the_minimum_query() {
    assert!(shows_overview(""));
    assert!(!shows_overview("a"));
    assert_eq!(USER_QUERY_MIN_LENGTH, 1);
    assert_eq!(DETAIL_QUERY_MIN_LENGTH, 2);
    assert_eq!(RESULT_LIMIT, 8);
}

#[test]
fn history_refuses_bad_entries() {
    assert!(HistoryEntry::parse("", Some("world"), "x", None).is_none());
    assert!(HistoryEntry::parse("fvrt_1", Some("world"), "x", None).is_none());
    assert!(HistoryEntry::parse("wrld_1", Some("nonsense"), "x", None).is_none());
    assert!(HistoryEntry::parse("wrld_1", None, "x", None).is_none());
    let entry = HistoryEntry::parse(" wrld_1 ", Some("world"), "World", Some("a.png"))
        .expect("valid");
    assert_eq!(entry.id, "wrld_1");
    assert_eq!(entry.to_result().source, "history");
}

#[test]
fn promoting_moves_to_the_front_and_caps_the_list() {
    let entries: Vec<HistoryEntry> = (0..7)
        .map(|n| HistoryEntry {
            id: format!("w{n}"),
            kind: EntityType::World,
            name: format!("W{n}"),
            image_url: String::new(),
        })
        .collect();
    let promoted = promote(&entries, entries[4].clone());
    assert_eq!(promoted.len(), HISTORY_LIMIT);
    assert_eq!(promoted[0].id, "w4");
    // One row per (type, id): the same id under another type stays.
    let mut other_kind = entries[0].clone();
    other_kind.kind = EntityType::Avatar;
    let promoted = promote(&entries, other_kind);
    assert_eq!(promoted.iter().filter(|entry| entry.id == "w0").count(), 2);
    assert_eq!(promoted.len(), HISTORY_LIMIT);
}

#[test]
fn account_keys_trim_both_halves() {
    assert_eq!(account_key(" https://vrchat.com ", " usr_1 "), "[\"https://vrchat.com\",\"usr_1\"]");
    assert_eq!(account_key("", ""), "[\"\",\"\"]");
    assert_eq!(HISTORY_VERSION, 1);
}

#[test]
fn the_dialog_refreshes_and_remembers_a_selection() {
    let pool = vec![hit("w1", "Alpha", EntityType::World)];
    let mut state = State::default();
    assert!(!state.open);
    state.open();
    assert!(state.open);
    // An empty query shows the (empty) history.
    state.refresh(&pool);
    assert!(state.results.is_empty());
    state.query.text = "alp".into();
    state.refresh(&pool);
    assert_eq!(state.results.len(), 1);
    let picked = state.results[0].clone();
    state.select(&picked);
    assert!(!state.open);
    assert!(state.query.text.is_empty());
    assert_eq!(state.history.len(), 1);
}
