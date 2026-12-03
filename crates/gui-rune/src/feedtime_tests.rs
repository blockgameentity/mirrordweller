//! Tests moved out of `feedtime.rs` so both files stay inside the
//! 400-line cap.

use super::*;



const NOW: i64 = 1_700_000_000_000;

#[test]
fn timestamps_parse_from_iso_seconds_and_milliseconds() {
    let iso = format_iso(NOW);
    assert_eq!(parse_timestamp(&iso), Some(NOW));
    assert_eq!(parse_timestamp(&format!(" {iso} ")), Some(NOW));
    // A bare second count is scaled, a millisecond count is not.
    assert_eq!(parse_timestamp("1700000000"), Some(NOW));
    assert_eq!(parse_timestamp("1700000000000"), Some(NOW));
    assert_eq!(parse_timestamp("-1700000000"), Some(-1_700_000_000_000));
    // Nonsense and empty values have no timestamp.
    assert_eq!(parse_timestamp(""), None);
    assert_eq!(parse_timestamp("   "), None);
    assert_eq!(parse_timestamp("not a date"), None);
}

#[test]
fn the_relative_column_uses_whole_units() {
    // Under a minute is "now", in either direction.
    assert_eq!(relative_time(Some(&format_iso(NOW)), NOW), "now");
    assert_eq!(relative_time(Some(&format_iso(NOW + 30_000)), NOW), "now");
    // Minutes, hours, days, months and years, past and future.
    assert_eq!(relative_time(Some(&format_iso(NOW - 5 * MINUTE_MS)), NOW), "5 min ago");
    assert_eq!(relative_time(Some(&format_iso(NOW - 90 * MINUTE_MS)), NOW), "1 hr ago");
    assert_eq!(
        relative_time(Some(&format_iso(NOW - 3 * 24 * 60 * MINUTE_MS)), NOW),
        "3 days ago"
    );
    assert_eq!(
        relative_time(Some(&format_iso(NOW - 45 * 24 * 60 * MINUTE_MS)), NOW),
        "1 mths ago"
    );
    assert_eq!(
        relative_time(Some(&format_iso(NOW - 400 * 24 * 60 * MINUTE_MS)), NOW),
        "1 yrs ago"
    );
    assert_eq!(relative_time(Some(&format_iso(NOW + 5 * MINUTE_MS)), NOW), "in 5 min");
    // A missing or unparseable value is a dash.
    assert_eq!(relative_time(None, NOW), "-");
    assert_eq!(relative_time(Some("nonsense"), NOW), "-");
}

#[test]
fn the_exact_column_shows_the_stored_text() {
    let iso = format_iso(NOW);
    assert_eq!(exact_time(Some(&iso), false), iso);
    assert_eq!(exact_time(Some("plain text"), true), "plain text");
    assert_eq!(exact_time(None, false), "-");
    assert_eq!(exact_time(Some("   "), false), "-");
}

#[test]
fn the_column_is_sized_from_its_widest_sample() {
    // Wide characters count two columns.
    assert_eq!(text_width_in_ch("abc"), 3);
    assert_eq!(text_width_in_ch("日本"), 4);
    assert_eq!(text_width_in_ch(""), 0);
    let width = relative_time_min_width(NOW);
    assert!(width.ends_with("ch"), "{width}");
    let numeric: usize = width.trim_end_matches("ch").parse().expect("number");
    // The widest sample is the 99-year one, at least "1 yrs ago".
    assert!(numeric >= "1 yrs ago".len(), "{width}");
    // Every sample fits, so the width is stable across calls.
    assert_eq!(relative_time_min_width(NOW), width);
}

#[test]
fn a_group_selection_normalises_its_keys() {
    assert!(GroupSelection::All.is_all());
    assert!(GroupSelection::All.keys().is_empty());
    let keys = GroupSelection::Groups(vec![" a ".into(), "".into(), "b".into()]).keys();
    assert_eq!(keys, vec!["a", "b"]);
    assert!(!GroupSelection::Groups(Vec::new()).is_all());
}

#[test]
fn favorite_ids_come_from_both_sources() {
    let remote = vec![
        RemoteFavorite {
            group_key: "g1".into(),
            favorite_id: "usr_1".into(),
            kind: "friend".into(),
        },
        RemoteFavorite {
            group_key: "g2".into(),
            favorite_id: "usr_2".into(),
            kind: "friend".into(),
        },
        RemoteFavorite {
            group_key: "g1".into(),
            favorite_id: "wrld_1".into(),
            kind: "world".into(),
        },
        RemoteFavorite {
            group_key: "g1".into(),
            favorite_id: "  ".into(),
            kind: "friend".into(),
        },
    ];
    let local = vec![
        ("local-1".to_owned(), vec!["usr_3".to_owned(), " usr_1 ".to_owned()]),
        ("local-2".to_owned(), vec!["usr_4".to_owned()]),
    ];
    // Everything, deduplicated, worlds excluded.
    let all = favorite_ids_for_selection(&GroupSelection::All, &local, &remote);
    assert_eq!(all, vec!["usr_1", "usr_2", "usr_3", "usr_4"]);
    // One remote group.
    let one = favorite_ids_for_selection(
        &GroupSelection::Groups(vec!["g2".into()]),
        &local,
        &remote,
    );
    assert_eq!(one, vec!["usr_2"]);
    // One local group is named by `local:<id>`.
    let local_one = favorite_ids_for_selection(
        &GroupSelection::Groups(vec!["local:local-2".into()]),
        &local,
        &remote,
    );
    assert_eq!(local_one, vec!["usr_4"]);
    // A key nobody matches yields nothing.
    assert!(favorite_ids_for_selection(
        &GroupSelection::Groups(vec!["nope".into()]),
        &local,
        &remote
    )
    .is_empty());
    assert!(favorite_ids_for_selection(&GroupSelection::All, &[], &[]).is_empty());
}

fn column(kind: &str, groups: Option<GroupSelection>) -> ColumnConfig {
    ColumnConfig {
        friend_scope: FriendScope {
            kind: kind.to_owned(),
            group_keys: groups,
            excluded_favorite_group_keys: None,
        },
        feed_types: vec!["GPS".into(), "Online".into()],
    }
}

#[test]
fn only_a_favorites_column_builds_ids() {
    let remote = vec![RemoteFavorite {
        group_key: "g1".into(),
        favorite_id: "usr_1".into(),
        kind: "friend".into(),
    }];
    assert!(column_favorite_ids(&column("all", None), &[], &remote).is_empty());
    assert_eq!(
        column_favorite_ids(&column("favorites", Some(GroupSelection::All)), &[], &remote),
        vec!["usr_1"]
    );
    // A favourites column with no selection reads as `all`.
    assert_eq!(
        column_favorite_ids(&column("favorites", None), &[], &remote),
        vec!["usr_1"]
    );
}

#[test]
fn exclusions_are_opt_in() {
    let remote = vec![RemoteFavorite {
        group_key: "g1".into(),
        favorite_id: "usr_1".into(),
        kind: "friend".into(),
    }];
    let mut with_exclusion = column("favorites", Some(GroupSelection::All));
    assert!(column_excluded_ids(&with_exclusion, &[], &remote).is_empty());
    with_exclusion.friend_scope.excluded_favorite_group_keys =
        Some(GroupSelection::Groups(Vec::new()));
    assert!(column_excluded_ids(&with_exclusion, &[], &remote).is_empty());
    with_exclusion.friend_scope.excluded_favorite_group_keys = Some(GroupSelection::All);
    assert_eq!(column_excluded_ids(&with_exclusion, &[], &remote), vec!["usr_1"]);
    with_exclusion.friend_scope.excluded_favorite_group_keys =
        Some(GroupSelection::Groups(vec!["g1".into()]));
    assert_eq!(column_excluded_ids(&with_exclusion, &[], &remote), vec!["usr_1"]);
}

#[test]
fn the_scope_description_joins_its_parts() {
    fn count(n: usize) -> String {
        format!("{n} groups")
    }
    fn excluded(n: usize) -> String {
        format!("-{n}")
    }
    fn kinds(kind: &str) -> String {
        kind.to_uppercase()
    }
    let labels = ScopeLabels {
        all_favorites: "All favorites".into(),
        all_friends: "All friends".into(),
        excluded_all_favorites: "except all favorites".into(),
        excluded_group_count: Some(excluded),
        group_count: count,
        type_label: kinds,
    };
    // All friends with no exclusion.
    let mut entry = column("all", None);
    assert_eq!(describe_scope(&entry, &labels), "All friends · GPS, ONLINE");
    // Favourites with `all` and no exclusion.
    entry = column("favorites", Some(GroupSelection::All));
    assert_eq!(
        describe_scope(&entry, &labels),
        "All favorites · GPS, ONLINE"
    );
    // A group count, and the exclusion label.
    entry = column("favorites", Some(GroupSelection::Groups(vec!["a".into(), "b".into()])));
    entry.friend_scope.excluded_favorite_group_keys = Some(GroupSelection::Groups(vec!["c".into()]));
    assert_eq!(
        describe_scope(&entry, &labels),
        "2 groups · -1 · GPS, ONLINE"
    );
    entry.friend_scope.excluded_favorite_group_keys = Some(GroupSelection::All);
    assert_eq!(
        describe_scope(&entry, &labels),
        "2 groups · except all favorites · GPS, ONLINE"
    );
    // A caller without the exclusion label drops that part.
    let bare = ScopeLabels {
        excluded_group_count: None,
        ..labels.clone()
    };
    let mut entry = column("all", None);
    entry.friend_scope.excluded_favorite_group_keys = Some(GroupSelection::Groups(vec!["c".into()]));
    assert_eq!(describe_scope(&entry, &bare), "All friends · GPS, ONLINE");
    // No feed types leaves the two scope parts.
    let mut entry = column("all", None);
    entry.feed_types.clear();
    assert_eq!(describe_scope(&entry, &labels), "All friends");
    // An empty favourites selection reads as `all`, as the web code does
    // for an absent `groupKeys`.
    let mut entry = column("favorites", Some(GroupSelection::Groups(Vec::new())));
    entry.feed_types.clear();
    assert_eq!(describe_scope(&entry, &labels), "0 groups");
}

#[test]
fn a_row_timestamp_prefers_the_snake_case_field() {
    use serde_json::json;
    assert_eq!(
        row_timestamp(&json!({ "created_at": "a", "createdAt": "b" })),
        Some("a".to_owned())
    );
    assert_eq!(row_timestamp(&json!({ "createdAt": "b" })), Some("b".to_owned()));
    assert_eq!(row_timestamp(&json!({ "timestamp": "c" })), Some("c".to_owned()));
    // A blank field falls through to the next spelling.
    assert_eq!(
        row_timestamp(&json!({ "created_at": "  ", "createdAt": "b" })),
        Some("b".to_owned())
    );
    assert_eq!(row_timestamp(&json!({})), None);
    assert_eq!(row_timestamp(&json!({ "created_at": 3 })), None);
}
