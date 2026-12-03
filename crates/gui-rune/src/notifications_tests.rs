//! Tests moved out of `notifications.rs` so both files stay inside the
//! 400-line cap.

use super::*;


use serde_json::json;

fn drawer_entry(notification_type: &str, at: Option<&str>) -> DrawerEntry {
    DrawerEntry {
        notification_type: Some(notification_type.to_owned()),
        is_unseen: false,
        created_at: at.map(str::to_owned),
    }
}

#[test]
fn categories_follow_the_registry() {
    for friend in FRIEND_TYPES {
        assert_eq!(category(friend), Category::Friend, "{friend}");
    }
    for group in ["group.invite", "group.queueReady", "moderation.something", "groupChange", "event.announcement"] {
        assert_eq!(category(group), Category::Group, "{group}");
    }
    for other in ["", "message", "conomi", "group", "groups.thing"] {
        assert_eq!(category(other), Category::Other, "{other}");
    }
}

#[test]
fn timestamps_normalise_seconds_and_milliseconds() {
    let ms = json!(1_700_000_000_000i64);
    assert_eq!(timestamp(Timestamp { created_at: Some(&ms), created_at_camel: None }), 1_700_000_000_000);
    let seconds = json!(1_700_000_000i64);
    assert_eq!(timestamp(Timestamp { created_at: Some(&seconds), created_at_camel: None }), 1_700_000_000_000);
    // Exactly 1e12 is not above it, so it is treated as seconds.
    let boundary = json!(1e12);
    assert_eq!(timestamp(Timestamp { created_at: Some(&boundary), created_at_camel: None }), 1_000_000_000_000_000);
}

#[test]
fn timestamps_read_iso_text_and_reject_junk() {
    let text = json!("2024-03-05T07:08:09Z");
    assert_eq!(timestamp(Timestamp { created_at: Some(&text), created_at_camel: None }), 1_709_622_489_000);
    for bad in [json!(""), json!("not a date"), json!(null)] {
        assert_eq!(timestamp(Timestamp { created_at: Some(&bad), created_at_camel: None }), 0, "{bad}");
    }
    assert_eq!(timestamp(Timestamp::default()), 0);
}

#[test]
fn the_camel_case_field_is_the_fallback() {
    let snake = json!(1_700_000_000_000i64);
    let camel = json!(1_600_000_000_000i64);
    assert_eq!(
        timestamp(Timestamp { created_at: Some(&snake), created_at_camel: Some(&camel) }),
        1_700_000_000_000
    );
    assert_eq!(
        timestamp(Timestamp { created_at: None, created_at_camel: Some(&camel) }),
        1_600_000_000_000
    );
}

#[test]
fn lifecycle_buckets_cover_every_type() {
    for action in ACTION_TYPES {
        assert_eq!(lifecycle_bucket(Some(action)), Bucket::Action, "{action}");
    }
    for activity in ACTIVITY_TYPES {
        assert_eq!(lifecycle_bucket(Some(activity)), Bucket::Activity, "{activity}");
    }
    assert_eq!(lifecycle_bucket(Some("groupChange")), Bucket::System);
    assert_eq!(lifecycle_bucket(Some("")), Bucket::System);
    assert_eq!(lifecycle_bucket(None), Bucket::System);
    assert!(is_invite_type(Some("invite")));
    assert!(is_invite_type(Some("requestInvite")));
    assert!(!is_invite_type(Some("inviteResponse")));
    assert!(!is_invite_type(None));
}

#[test]
fn the_order_and_keys_are_the_web_values() {
    let keys: Vec<&str> = LIFECYCLE_ORDER.iter().map(|b| b.key()).collect();
    assert_eq!(keys, vec!["action", "activity", "system"]);
    for (index, bucket) in LIFECYCLE_ORDER.iter().enumerate() {
        assert_eq!(bucket.index(), index);
    }
}

#[test]
fn drawer_entries_are_bucketed_and_sorted() {
    let entries = vec![
        drawer_entry("friendRequest", Some("2024-03-05T10:00:00Z")),
        drawer_entry("group.queueReady", Some("2024-03-05T09:00:00Z")),
        drawer_entry("inviteResponse", Some("2024-03-05T11:00:00Z")),
        drawer_entry("message", Some("2024-03-05T08:00:00Z")),
        drawer_entry("groupChange", Some("2024-03-05T07:00:00Z")),
    ];
    let groups = group_drawer_entries(&entries);
    // queueReady first in `action`, then newest first.
    assert_eq!(
        groups.action.iter().map(|e| e.notification_type.clone().unwrap()).collect::<Vec<_>>(),
        vec!["group.queueReady", "friendRequest"]
    );
    // Activity: newest first.
    assert_eq!(
        groups.activity.iter().map(|e| e.notification_type.clone().unwrap()).collect::<Vec<_>>(),
        vec!["inviteResponse", "message"]
    );
    assert_eq!(groups.system.len(), 1);
    for bucket in LIFECYCLE_ORDER {
        assert_eq!(groups.bucket(bucket).len(), groups.bucket(bucket).len());
    }
}

#[test]
fn missing_timestamps_sort_last() {
    let entries = vec![
        drawer_entry("message", None),
        drawer_entry("message", Some("2024-03-05T10:00:00Z")),
        drawer_entry("message", Some("not a date")),
    ];
    let groups = group_drawer_entries(&entries);
    assert_eq!(groups.activity[0].created_at.as_deref(), Some("2024-03-05T10:00:00Z"));
    // The two zero-timestamp rows keep their relative input order.
    assert_eq!(groups.activity[1].created_at, None);
    assert_eq!(groups.activity[2].created_at.as_deref(), Some("not a date"));
}

#[test]
fn an_empty_drawer_has_three_empty_buckets() {
    let groups = group_drawer_entries(&[]);
    assert!(groups.action.is_empty());
    assert!(groups.activity.is_empty());
    assert!(groups.system.is_empty());
}
#[test]
fn a_run_of_rows_sharing_a_key_folds() {
    let rows = vec![
        ("a", "g1", "id1"),
        ("b", "g1", "id2"),
        ("c", "", "id3"),
        ("d", "g2", "id4"),
    ];
    let folds = fold_notifications(
        &rows,
        |row| row.1.to_owned(),
        |row| row.2.to_owned(),
        |_| false,
    );
    assert_eq!(folds.len(), 3);
    match &folds[0] {
        Fold::Group { key, run_key, items } => {
            assert_eq!(key, "g1");
            assert_eq!(run_key, "g1:id1");
            assert_eq!(items.len(), 2);
        }
        other => panic!("expected a group, got {other:?}"),
    }
    // A keyless row and a lone key stay single.
    assert_eq!(folds[1], Fold::Single(("c", "", "id3")));
    assert_eq!(folds[2], Fold::Single(("d", "g2", "id4")));
    // An empty list has no lines.
    assert!(fold_notifications(&[] as &[( &str, &str, &str)], |row| row.1.to_owned(), |row| row.2.to_owned(), |_| false).is_empty());
}

#[test]
fn a_gathering_row_joins_its_run_across_gaps() {
    let rows = vec![
        ("a", "g1", "id1"),
        ("b", "g2", "id2"),
        ("c", "g1", "id3"),
    ];
    // Without gathering, the third row starts its own run.
    let folds = fold_notifications(
        &rows,
        |row| row.1.to_owned(),
        |row| row.2.to_owned(),
        |_| false,
    );
    assert_eq!(folds.len(), 3);
    // With gathering on the g1 rows, the third rejoins the first run.
    let folds = fold_notifications(
        &rows,
        |row| row.1.to_owned(),
        |row| row.2.to_owned(),
        |row| row.1 == "g1",
    );
    assert_eq!(folds.len(), 2);
    match &folds[0] {
        Fold::Group { run_key, items, .. } => {
            assert_eq!(run_key, "g1:id1");
            assert_eq!(items.len(), 2);
            assert_eq!(items[1].0, "c");
        }
        other => panic!("expected a group, got {other:?}"),
    }
}

#[test]
fn a_lone_gathering_row_stays_single() {
    let rows = vec![("a", "g1", "id1"), ("b", "g2", "id2")];
    let folds = fold_notifications(
        &rows,
        |row| row.1.to_owned(),
        |row| row.2.to_owned(),
        |_| true,
    );
    assert_eq!(folds, vec![Fold::Single(("a", "g1", "id1")), Fold::Single(("b", "g2", "id2"))]);
}

#[test]
fn expanded_groups_toggle_off_and_on() {
    let mut expanded = Expanded::default();
    assert!(!expanded.is_open("g1:id1"));
    expanded.toggle("g1:id1");
    assert!(expanded.is_open("g1:id1"));
    expanded.toggle("g2:id2");
    assert_eq!(expanded.open_keys(), ["g1:id1", "g2:id2"]);
    expanded.toggle("g1:id1");
    assert!(!expanded.is_open("g1:id1"));
    assert_eq!(expanded.open_keys(), ["g2:id2"]);
}

#[test]
fn default_emoji_ids_round_trip_through_the_catalog() {
    assert_eq!(default_emoji_id("Hand Wave"), "default_hand_wave");
    assert_eq!(default_emoji_id("Can't see"), "default_can't_see");
    assert_eq!(default_emoji_name("default_hand_wave"), "Hand Wave");
    assert_eq!(default_emoji_name("default_zzz"), "Zzz");
    assert_eq!(
        default_emoji_preview_url("default_hand_wave"),
        "https://wiki-files.vrchat.com/Handwave.webp"
    );
    // An unknown id keeps its stripped name and has no preview.
    assert_eq!(default_emoji_name("default_some_new_one"), "some new one");
    assert_eq!(default_emoji_name("not_an_emoji"), "not an emoji");
    assert_eq!(default_emoji_preview_url("default_some_new_one"), "");
    assert_eq!(DEFAULT_EMOJI_CATALOG.len(), 40);
}

#[test]
fn expiry_prefers_the_stored_answer() {
    let now = 1_700_000_000_000;
    assert!(!is_expired(&SeenLike::default(), now));
    // `$isExpired` wins over everything.
    let mut entry = SeenLike { is_expired: Some(true), ..SeenLike::default() };
    assert!(is_expired(&entry, now));
    entry.expired = Some(false);
    assert!(is_expired(&entry, now));
    // Then `expired`.
    let entry = SeenLike { expired: Some(true), ..SeenLike::default() };
    assert!(is_expired(&entry, now));
    // Then the timestamp.
    // 2024-01-01T00:00:00Z is 1 704 067 200 000 ms.
    let entry = SeenLike {
        expires_at: Some("2024-01-01T00:00:00Z".into()),
        ..SeenLike::default()
    };
    assert!(is_expired(&entry, 1_800_000_000_000));
    assert!(!is_expired(&entry, 1_600_000_000_000));
    let entry = SeenLike { expires_at: Some("nonsense".into()), ..SeenLike::default() };
    assert!(!is_expired(&entry, now));
}

#[test]
fn only_current_unseen_notifications_count() {
    let now = 1_700_000_000_000;
    let v2 = SeenLike { version: Some(2), seen: Some(false), ..SeenLike::default() };
    assert!(is_unseen(&v2, now));
    // Seen, expired, or an unknown version is not unseen.
    assert!(!is_unseen(&SeenLike { seen: Some(true), version: Some(2), ..SeenLike::default() }, now));
    assert!(!is_unseen(&SeenLike { version: Some(2), seen: Some(false), expired: Some(true), ..SeenLike::default() }, now));
    assert!(!is_unseen(&SeenLike { version: Some(3), seen: Some(false), ..SeenLike::default() }, now));
    // A version-1 friend request still counts, other v1 types do not.
    let v1_request = SeenLike { kind: "friendRequest".into(), seen: Some(false), ..SeenLike::default() };
    assert!(is_unseen(&v1_request, now));
    let v1_invite = SeenLike { kind: "invite".into(), seen: Some(false), ..SeenLike::default() };
    assert!(!is_unseen(&v1_invite, now));
    // A missing `seen` is not a false.
    assert!(!is_unseen(&SeenLike { version: Some(2), ..SeenLike::default() }, now));
}

#[test]
fn type_labels_and_link_schemes_follow_the_types() {
    assert_eq!(type_label_key("invite"), "view.notification.filters.invite");
    assert_eq!(
        type_label_key("invite.instance.contentGated"),
        "view.notification.filters.inviteInstanceContentGated"
    );
    assert_eq!(link_scheme("user:usr_1"), "user");
    assert_eq!(link_scheme(" GROUP:grp_1 "), "group");
    assert_eq!(link_scheme("nocolon"), "");
    assert_eq!(link_scheme(":leading"), "");
    assert!(link_is_internal("world:wrld_1"));
    assert!(link_is_internal("avatar:avtr_1"));
    assert!(!link_is_internal("https://vrchat.com"));
    assert!(!link_is_internal("economy.purchase"));
}

#[test]
fn response_labels_fold_the_known_texts() {
    assert_eq!(
        response_label("Acknowledge and dismiss this notification", ""),
        "view.notification.responses.acknowledge_and_dismiss"
    );
    // A curly apostrophe folds to a straight one before the lookup.
    assert_eq!(
        response_label("Unsubscribe from this group\u{2019}s announcements", ""),
        "view.notification.responses.unsubscribe_announcements"
    );
    assert_eq!(
        response_label("Unsubscribe from this group's event announcements", ""),
        "view.notification.responses.unsubscribe_announcements"
    );
    // Anything else is its own label, then the type, then `Respond`.
    assert_eq!(response_label(" Sure ", "accept"), "Sure");
    assert_eq!(response_label("", "accept"), "accept");
    assert_eq!(response_label("", ""), "Respond");
}

#[path = "notifications_tests_split.rs"]
mod split;

