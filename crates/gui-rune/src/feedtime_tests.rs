//! Tests moved out of `feedtime.rs` so both files stay inside the
//! 400-line cap.

use super::*;

const NOW: i64 = 1_700_000_000_000;

#[test]
fn timestamps_parse_from_iso_seconds_and_milliseconds() {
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
    // A missing or unparseable value is a dash.
    assert_eq!(relative_time(None, NOW), "-");
    assert_eq!(relative_time(Some("nonsense"), NOW), "-");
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

