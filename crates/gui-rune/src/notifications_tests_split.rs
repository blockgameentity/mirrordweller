use super::*;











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
    assert_eq!(boop_body("Ami Booped You!", None), "");
    assert_eq!(boop_body("Ami Booped You! hearts", Some("default_hearts")), "");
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

