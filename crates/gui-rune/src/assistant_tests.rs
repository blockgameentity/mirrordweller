//! Tests moved out of `assistant.rs` so both files stay inside the
//! 400-line cap.

use super::*;



fn entity(kind: EntityKind, id: &str, name: &str) -> Entity {
    Entity {
        kind,
        id: id.to_owned(),
        display_name: name.to_owned(),
    }
}

#[test]
fn entity_hrefs_round_trip_and_reject_others() {
    let href = entity_href(EntityKind::User, "usr_1");
    assert_eq!(href, "vrcx-0://user/open?id=usr_1");
    assert_eq!(
        parse_entity_href(&href),
        Some((EntityKind::User, "usr_1".to_owned()))
    );
    assert_eq!(
        parse_entity_href("vrcx-0://world/open?id=wrld_1"),
        Some((EntityKind::World, "wrld_1".to_owned()))
    );
    // The id stops at a query separator or whitespace.
    assert_eq!(
        parse_entity_href("vrcx-0://user/open?id=usr_1&x=1"),
        Some((EntityKind::User, "usr_1".to_owned()))
    );
    assert!(parse_entity_href("vrcx-0://group/open?id=g1").is_none());
    assert!(parse_entity_href("vrcx-0://user/open?id=").is_none());
    assert!(parse_entity_href("https://vrchat.com/?id=x").is_none());
    assert!(parse_entity_href("").is_none());
}

#[test]
fn short_and_ambiguous_names_are_not_linkable() {
    let entities = vec![
        entity(EntityKind::User, "usr_1", "Ada"),
        entity(EntityKind::User, "usr_2", "Bo"),
        entity(EntityKind::World, "wrld_1", "Ada"),
        entity(EntityKind::World, "wrld_2", "Cosmic"),
        entity(EntityKind::User, "usr_3", "Cosmic"),
        entity(EntityKind::User, "usr_4", " Z "),
    ];
    let names = linkable_names(&entities);
    // `Z` alone is too short, and the two `Ada`s and two `Cosmic`s
    // disagree about their href so neither links; only `Bo` survives.
    assert_eq!(names.len(), 1, "{names:?}");
    assert_eq!(names[0], ("Bo".to_owned(), "vrcx-0://user/open?id=usr_2".to_owned()));
    let entities = vec![
        entity(EntityKind::User, "usr_1", "Ada"),
        entity(EntityKind::World, "wrld_1", "Cosmic"),
    ];
    let names = linkable_names(&entities);
    assert_eq!(names.len(), 2);
    assert_eq!(names[0].0, "Ada");
    // A repeated entity keeps its link.
    let entities = vec![
        entity(EntityKind::User, "usr_1", "Ada"),
        entity(EntityKind::User, "usr_1", "Ada"),
    ];
    assert_eq!(linkable_names(&entities).len(), 1);
}

#[test]
fn a_mention_token_escapes_the_name() {
    assert_eq!(
        mention_token(EntityKind::User, "usr_1", "Ada"),
        "[@Ada](vrcx-0://user/open?id=usr_1)"
    );
    assert_eq!(
        mention_token(EntityKind::World, "wrld_1", "a[b](c)"),
        "[@a\\[b\\]\\(c\\)](vrcx-0://world/open?id=wrld_1)"
    );
}

#[test]
fn encoding_picks_the_longest_name() {
    let mentions = vec![
        ("Ada".to_owned(), EntityKind::User, "usr_1".to_owned()),
        ("Ada Lovelace".to_owned(), EntityKind::User, "usr_2".to_owned()),
    ];
    assert_eq!(
        encode_mentions("hi @Ada Lovelace and @Ada", &mentions),
        "hi [@Ada Lovelace](vrcx-0://user/open?id=usr_2) and [@Ada](vrcx-0://user/open?id=usr_1)"
    );
    // No names leaves the text alone, and an empty name is ignored.
    assert_eq!(encode_mentions("plain", &[]), "plain");
    let one = vec![("".to_owned(), EntityKind::User, "usr_1".to_owned())];
    assert_eq!(encode_mentions("plain", &one), "plain");
    // An `@` with no match stays as text.
    assert_eq!(
        encode_mentions("mail @bob", &mentions),
        "mail @bob"
    );
}

#[test]
fn splitting_undoes_the_encoding() {
    let text = "hi [@Ada Lovelace](vrcx-0://user/open?id=usr_2) and [@Bo](vrcx-0://world/open?id=wrld_1)!";
    assert_eq!(
        split_mentions(text),
        vec![
            Segment::Text("hi ".to_owned()),
            Segment::Mention {
                kind: EntityKind::User,
                id: "usr_2".to_owned(),
                name: "Ada Lovelace".to_owned()
            },
            Segment::Text(" and ".to_owned()),
            Segment::Mention {
                kind: EntityKind::World,
                id: "wrld_1".to_owned(),
                name: "Bo".to_owned()
            },
            Segment::Text("!".to_owned())
        ]
    );
    assert_eq!(split_mentions("plain"), vec![Segment::Text("plain".to_owned())]);
    assert!(split_mentions("").is_empty());
    // A marker with no opening bracket has no name, so it stays text.
    assert_eq!(
        split_mentions("](vrcx-0://user/open?id=usr_1)"),
        vec![Segment::Text("](vrcx-0://user/open?id=usr_1)".to_owned())]
    );
    // An escaped name comes back unescaped.
    assert_eq!(
        split_mentions("[@a\\[b\\]](vrcx-0://user/open?id=usr_1)"),
        vec![Segment::Mention {
            kind: EntityKind::User,
            id: "usr_1".to_owned(),
            name: "a[b]".to_owned()
        }]
    );
    // Round trip through token, encode and split.
    let token = mention_token(EntityKind::User, "usr_9", "Zed");
    assert_eq!(
        split_mentions(&token),
        vec![Segment::Mention {
            kind: EntityKind::User,
            id: "usr_9".to_owned(),
            name: "Zed".to_owned()
        }]
    );
}

#[test]
fn the_mention_query_needs_a_word_boundary() {
    assert_eq!(find_mention_query("hi @ad", 6), Some((3, "ad".to_owned())));
    assert_eq!(find_mention_query("@ad", 3), Some((0, "ad".to_owned())));
    assert_eq!(find_mention_query("hi @", 4), Some((3, String::new())));
    // No at-sign, or one inside a word, is not a query.
    assert!(find_mention_query("hi there", 8).is_none());
    assert!(find_mention_query("mail@ad", 7).is_none());
    // A newline, another at-sign or an over-long query ends it.
    assert!(find_mention_query("hi @a\nb", 7).is_none());
    assert!(find_mention_query("hi @a@b", 7).is_none());
    let long = format!("hi @{}", "a".repeat(MENTION_QUERY_LIMIT + 1));
    assert!(find_mention_query(&long, long.len()).is_none());
    let limit = format!("hi @{}", "a".repeat(MENTION_QUERY_LIMIT));
    assert!(find_mention_query(&limit, limit.len()).is_some());
    // A caret past the end clamps rather than panicking.
    assert_eq!(find_mention_query("hi @a", 99), Some((3, "a".to_owned())));
}

#[test]
fn sessions_fall_into_the_date_buckets() {
    let today = 1_700_000_000_000i64;
    let session = |id: &str, pinned: bool, updated: i64| Session {
        id: id.to_owned(),
        title: id.to_owned(),
        pinned,
        updated_at: updated,
    };
    let bucket = |pinned: bool, updated: i64| group_of(&session("a", pinned, updated), today);
    assert_eq!(bucket(true, 0), GroupKey::Pinned);
    assert_eq!(bucket(false, today), GroupKey::Today);
    assert_eq!(bucket(false, today - 1), GroupKey::Yesterday);
    assert_eq!(bucket(false, today - DAY_MS), GroupKey::Yesterday);
    assert_eq!(bucket(false, today - 2 * DAY_MS), GroupKey::Week);
    assert_eq!(bucket(false, today - 6 * DAY_MS), GroupKey::Week);
    assert_eq!(bucket(false, today - 7 * DAY_MS), GroupKey::Older);
    let sessions = vec![
        session("old", false, today - 30 * DAY_MS),
        session("pin", true, today - 30 * DAY_MS),
        session("now", false, today),
        session("yday", false, today - DAY_MS),
        session("week", false, today - 3 * DAY_MS),
    ];
    let groups = group_sessions(&sessions, today);
    let keys: Vec<&str> = groups.iter().map(|(key, _)| key.key()).collect();
    assert_eq!(keys, vec!["pinned", "today", "yesterday", "week", "older"]);
    assert_eq!(groups[0].1[0].id, "pin");
    // An empty bucket is left out entirely.
    let only_today = group_sessions(&[session("now", false, today)], today);
    assert_eq!(only_today.len(), 1);
    assert!(group_sessions(&[], today).is_empty());
}

#[test]
fn the_chat_sends_encodes_and_cancels() {
    let mut chat = Chat {
        sessions: vec![Session {
            id: "s1".into(),
            title: "One".into(),
            ..Session::default()
        }],
        ..Chat::default()
    };
    chat.open_session("s1");
    assert_eq!(chat.active, "s1");
    chat.open_session("missing");
    assert_eq!(chat.active, "s1", "an unknown session is refused");
    // An empty draft sends nothing.
    chat.send(&[]);
    assert!(chat.transcript.is_empty());
    chat.draft.text = "  hi @Ada  ".into();
    let mentions = vec![("Ada".to_owned(), EntityKind::User, "usr_1".to_owned())];
    chat.send(&mentions);
    assert_eq!(chat.transcript.len(), 1);
    assert_eq!(
        chat.transcript[0].1,
        "hi [@Ada](vrcx-0://user/open?id=usr_1)"
    );
    assert!(chat.draft.text.is_empty());
    // A running turn refuses another and can be cancelled.
    chat.busy = true;
    chat.draft.text = "again".into();
    chat.send(&[]);
    assert_eq!(chat.transcript.len(), 1);
    chat.cancel();
    assert!(!chat.busy);
    chat.send(&[]);
    assert_eq!(chat.transcript.len(), 2);
}

#[test]
fn the_health_falls_back_without_an_endpoint() {
    assert_eq!(Health::resolve(Health::Ok, false), Health::Unconfigured);
    assert_eq!(Health::resolve(Health::Ok, true), Health::Ok);
    assert_eq!(Health::resolve(Health::Error, true), Health::Error);
    assert_eq!(Health::default(), Health::Unconfigured);
    assert_eq!(Health::Checking.key(), "checking");
    let chat = Chat::default();
    assert_eq!(chat.header_health(), Health::Unconfigured);
}

#[test]
fn the_dialog_builds() {
    use crate::theme;
    let p = theme::palette(true);
    let state = crate::State::default();
    let _ = dialog(&state, &p);
    let mut chat = crate::State::default();
    chat.assistant.sessions = vec![Session {
        id: "s1".into(),
        title: "One".into(),
        pinned: true,
        updated_at: 0,
    }];
    chat.assistant.transcript = vec![(true, "hi".into()), (false, "hello".into())];
    chat.assistant.entity_panel_open = true;
    let _ = dialog(&chat, &p);
}
