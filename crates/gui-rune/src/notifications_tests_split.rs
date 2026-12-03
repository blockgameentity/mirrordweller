use super::*;

#[test]
pub(super) fn decline_and_delete_log_follow_the_type() {
    // Plain invites can be declined.
    assert!(can_decline("invite", "user:usr_1"));
    assert!(can_decline("friendRequest", ""));
    // Responses, messages, boops and the group/instance families cannot.
    for kind in ["requestInviteResponse", "inviteResponse", "message", "boop", "groupChange"] {
        assert!(!can_decline(kind, ""), "{kind}");
    }
    assert!(!can_decline("group.invite", ""));
    assert!(!can_decline("moderation.ban", ""));
    assert!(!can_decline("instance.closed", ""));
    // An economy link is never declinable, whatever the type.
    assert!(!can_decline("invite", "economy.purchase"));
    let now = 1_700_000_000_000;
    // A friend request only shows the delete log once expired.
    let fresh = SeenLike { kind: "friendRequest".into(), ..SeenLike::default() };
    assert!(!should_show_delete_log(&fresh, now));
    let expired = SeenLike { kind: "friendRequest".into(), expired: Some(true), ..SeenLike::default() };
    assert!(should_show_delete_log(&expired, now));
    let ignored = SeenLike { kind: "ignoredFriendRequest".into(), ..SeenLike::default() };
    assert!(!should_show_delete_log(&ignored, now));
    // Every other type always shows it.
    assert!(should_show_delete_log(&SeenLike { kind: "invite".into(), ..SeenLike::default() }, now));
}

pub(super) fn row() -> RowFields {
    RowFields {
        title: "Ada invited you".into(),
        body: "".into(),
        invite_message: "come join".into(),
        request_message: "".into(),
        response_message: "".into(),
        world_name: "Home".into(),
        sender_display_name: "Ada".into(),
        sender_username: "ada".into(),
        sender_user_icon: "default_icon".into(),
        image_url: "thumb.png".into(),
        group_name: "".into(),
        kind: "invite".into(),
        link: "user:usr_1".into(),
    }
}

#[test]
pub(super) fn the_message_joins_its_parts() {
    let entry = row();
    assert_eq!(message_text(&entry, "with a note"), "Ada invited you with a note come join Home");
    // Empty parts are dropped, and the body is trimmed.
    assert_eq!(message_text(&entry, "  "), "Ada invited you come join Home");
    let bare = RowFields::default();
    assert_eq!(message_text(&bare, ""), "");
}

#[test]
pub(super) fn the_sender_name_falls_through_the_fields() {
    let mut entry = row();
    assert_eq!(sender_name(&entry), "Ada");
    entry.sender_display_name = "  ".into();
    assert_eq!(sender_name(&entry), "ada");
    entry.sender_username = "".into();
    assert_eq!(sender_name(&entry), "Ada invited you");
    entry.title = "".into();
    entry.group_name = "Group".into();
    assert_eq!(sender_name(&entry), "Group");
    assert_eq!(sender_name(&RowFields::default()), "");
}

#[test]
pub(super) fn the_image_skips_the_default_icon() {
    let mut entry = row();
    assert_eq!(notification_image_url(&entry), "thumb.png");
    entry.image_url = " default_x ".into();
    assert_eq!(notification_image_url(&entry), "", "both are placeholders");
    entry.image_url = "".into();
    entry.sender_user_icon = "icon.png".into();
    assert_eq!(notification_image_url(&entry), "icon.png");
    assert_eq!(notification_image_url(&RowFields::default()), "");
}

#[test]
pub(super) fn the_search_and_filter_narrow_the_rows() {
    let entries = vec![
        row(),
        RowFields { kind: "message".into(), title: "Bo says hi".into(), ..RowFields::default() },
    ];
    assert!(matches_search(&entries[0], ""));
    assert!(matches_search(&entries[0], "  ADA "));
    assert!(matches_search(&entries[0], "home"));
    assert!(matches_search(&entries[0], "come join"));
    assert!(!matches_search(&entries[0], "nobody"));
    assert_eq!(filter_rows(&entries, &[], "").len(), 2);
    assert_eq!(filter_rows(&entries, &["message".to_owned()], "").len(), 1);
    assert_eq!(filter_rows(&entries, &[], "bo says").len(), 1);
    assert!(filter_rows(&entries, &[], "nobody").is_empty());
    assert!(filter_rows(&[], &[], "").is_empty());
}

#[test]
pub(super) fn the_world_target_comes_from_the_location() {
    // A real instance gives its tag.
    let tag = normalize_world_target("wrld_1:12345~private(usr_1)");
    assert_eq!(tag, "12345~private(usr_1)");
    // A world with no instance gives the world id.
    assert_eq!(normalize_world_target("wrld_2"), "wrld_2");
    // Anything else is the text before the first colon.
    assert_eq!(normalize_world_target("plain"), "plain");
    // Two colon-separated halves parse as a real instance, so the tag wins.
    assert_eq!(normalize_world_target("  a:b  "), "b");
    assert_eq!(normalize_world_target("  a b  "), "a b");
    assert_eq!(normalize_world_target(""), "");
}

#[test]
pub(super) fn cached_instances_map_by_their_location() {
    let instances = vec![
        CachedInstance {
            location: "wrld_1:1".into(),
            instance_id: "1".into(),
            nested_location: "".into(),
            closed_at: None,
        },
        CachedInstance {
            location: "".into(),
            instance_id: "2".into(),
            nested_location: "wrld_2:2".into(),
            closed_at: None,
        },
        CachedInstance {
            location: "".into(),
            instance_id: "3".into(),
            nested_location: "".into(),
            closed_at: None,
        },
        // A duplicate location keeps the first instance.
        CachedInstance {
            location: "wrld_1:1".into(),
            instance_id: "9".into(),
            nested_location: "".into(),
            closed_at: None,
        },
    ];
    let map = cached_instance_map(&instances);
    // The third instance has no location but does have an id, which is its
    // key; the duplicate `wrld_1:1` keeps the first instance.
    assert_eq!(map.len(), 3);
    assert_eq!(map[0].0, "wrld_1:1");
    assert_eq!(map[0].1.instance_id, "1");
    assert_eq!(map[1].0, "wrld_2:2");
    assert_eq!(map[2].0, "3");
    assert!(cached_instance_map(&[]).is_empty());
    assert_eq!(cached_instance_location(&instances[1]), "wrld_2:2");
    assert_eq!(cached_instance_location(&CachedInstance::default()), "");
}

#[test]
pub(super) fn templates_follow_the_known_types() {
    assert_eq!(template_of("invite"), "compact");
    assert_eq!(template_of("group.announcement"), "broadcast");
    assert_eq!(template_of("group.event.created"), "broadcast");
    assert_eq!(template_of("group.event.starting"), "broadcast");
    // An unknown or empty type falls back.
    assert_eq!(template_of("nonsense"), "fallback");
    assert_eq!(template_of(""), "fallback");
    assert!(is_broadcast_type("group.event.created"));
    assert!(!is_broadcast_type("group.invite"));
    assert!(is_group_event_type("group.event.starting"));
    assert!(!is_group_event_type("group.announcement"));
    assert!(is_invite_view_type("friendRequest"));
    assert!(!is_invite_view_type("boop"));
    assert!(is_person_type("boop"));
    assert!(is_person_type("message"));
    assert!(!is_person_type("invite"));
    assert_eq!(KNOWN_TYPES.len(), 40);
}

#[test]
pub(super) fn the_body_comes_from_the_key_or_the_message() {
    assert_eq!(body_text("instance.closed", Some("x"), "y"), "");
    assert_eq!(body_text("invite", Some("key"), "y"), "key");
    assert_eq!(body_text("invite", Some(""), "  y  "), "y");
    assert_eq!(body_text("invite", None, "y"), "y");
    assert_eq!(body_text("invite", None, ""), "");
}

#[test]
pub(super) fn a_group_sender_is_recognised_by_the_id_or_the_type() {
    assert!(is_group_sender("grp_1", "invite"));
    assert!(is_group_sender("usr_1", "event.announcement"));
    assert!(is_group_sender("usr_1", "groupChange"));
    assert!(is_group_sender("usr_1", "group.invite"));
    assert!(is_group_sender("usr_1", "moderation.ban"));
    assert!(!is_group_sender("usr_1", "invite"));
    assert!(!is_group_sender("", ""));
}

#[test]
pub(super) fn a_default_emoji_suffix_is_stripped_from_a_boop() {
    // The suffix is the id without its `default_` prefix.
    assert_eq!(boop_body("boop hand_wave", Some("default_hand_wave")), "boop");
    // A message that already carries the prefixed id keeps it.
    assert_eq!(
        boop_body("boop default_hand_wave", Some("default_hand_wave")),
        "boop default_hand_wave"
    );
    // A custom emoji still uses its bare id as the suffix, so a message
    // without it is left alone.
    assert_eq!(boop_body("boop", Some("custom_1")), "boop");
    assert_eq!(boop_body("hi custom_1", Some("custom_1")), "hi");
    assert_eq!(boop_body("boop", None), "boop");
    // A message without the suffix stays, trimmed.
    assert_eq!(boop_body("  hi  ", Some("default_wave")), "hi");
    assert_eq!(boop_body("", Some("default_wave")), "");
}

#[test]
pub(super) fn a_link_response_names_its_group() {
    let responses = vec![
        ("text".to_owned(), "event:grp_1,123".to_owned()),
        ("link".to_owned(), " event:grp_2,x ".to_owned()),
    ];
    assert_eq!(event_response_group_id(&responses), "grp_2");
    // A link without a group id, or no link at all, has none.
    assert_eq!(
        event_response_group_id(&[("link".to_owned(), "event:usr_1".to_owned())]),
        ""
    );
    assert_eq!(event_response_group_id(&[]), "");
    assert_eq!(
        event_response_group_id(&[("link".to_owned(), "user:usr_1".to_owned())]),
        ""
    );
}

#[test]
pub(super) fn the_session_unread_set_only_grows_with_unseen_rows() {
    let now = 1_700_000_000_000;
    let unseen = SeenLike { version: Some(2), seen: Some(false), ..SeenLike::default() };
    let seen = SeenLike { version: Some(2), seen: Some(true), ..SeenLike::default() };
    let mut session = SessionUnread::default();
    session.observe(
        &[
            ("n1".to_owned(), unseen.clone()),
            ("n2".to_owned(), seen),
            ("".to_owned(), unseen.clone()),
        ],
        now,
    );
    assert_eq!(session.keys(), ["n1"]);
    assert!(session.is_new("n1"));
    assert!(!session.is_new("n2"));
    assert!(!session.is_new(""));
    // A later row that is already seen does not arrive.
    session.observe(&[("n1".to_owned(), unseen.clone()), ("n3".to_owned(), unseen)], now);
    assert_eq!(session.keys(), ["n1", "n3"]);
}
