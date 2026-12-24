use super::test_support::*;
use super::*;
use crate::ownership::OwnerId;
use vrcx_0_store_fjall::keys::parse_iso_to_ms;
use vrcx_0_store_fjall::{
    FriendCurrentRecord, FriendLogEventRecord, FriendsRepo, GameLogKind, GameLogRecord,
    GameLogRepo, LocalModerationRecord, LocalModerationRepo,
};

#[test]
fn copresence_summary_groups_minutes_days_instances_and_access_type() {
    let (_dir, db) = test_db("copresence");
    create_game_log_tables(&db);
    for (created_at, display_name, user_id, location, millis) in [
        (
            "2026-06-01T10:00:00Z",
            "Alice",
            "usr_alice",
            "wrld_a:1~private(usr_self)",
            600_000,
        ),
        (
            "2026-06-02T11:00:00Z",
            "Alice",
            "usr_alice",
            "wrld_b:2~group(grp_a)~groupAccessType(plus)",
            300_000,
        ),
        ("2026-06-02T12:00:00Z", "Bob", "usr_bob", "wrld_c:3", 60_000),
    ] {
        insert_join_leave(
            &db,
            created_at,
            "OnPlayerLeft",
            display_name,
            user_id,
            location,
            millis,
        );
    }

    let output = get_copresence_summary(
        &db,
        CopresenceSummaryInput {
            time_window: TimeWindow {
                from: Some("2026-06-01T00:00:00Z".into()),
                to: Some("2026-06-03T00:00:00Z".into()),
            },
            group_by: CopresenceGroupBy::Friend,
            min_minutes: Some(2),
            limit: None,
            owner_user_id: None,
            audience: CopresenceAudience::Everyone,
            order_by: CopresenceOrderBy::default(),
            utc_offset_minutes: None,
            world_id: None,
            target_user_id: None,
        },
    )
    .unwrap();

    assert_eq!(output.rows.len(), 1);
    assert_eq!(output.total_rows, 1);
    assert_eq!(output.returned_rows, 1);
    assert!(!output.truncated);
    let row = &output.rows[0];
    assert_eq!(row.user_id, "usr_alice");
    assert_eq!(row.display_name, "Alice");
    assert_eq!(row.total_minutes, 15);
    assert_eq!(row.co_days, 2);
    assert_eq!(row.instances, 2);
    assert_eq!(row.last_seen_together, "2026-06-02T11:00:00Z");
    assert_eq!(row.minutes_by_access.get("invite"), Some(&10));
    assert_eq!(row.minutes_by_access.get("group"), Some(&5));
    assert!(output.summary.contains("Alice"));
    assert!(output
        .caveats
        .iter()
        .any(|caveat| caveat.contains("relative sorting")));
}

#[test]
fn copresence_is_account_scoped_and_includes_shared_history() {
    let (_dir, db) = test_db("copresence-owner-scope");
    for (owner_user_id, created_at, display_name, user_id, millis) in [
        ("", "2026-06-01T10:00:00Z", "Shared", "usr_shared", 60_000),
        (
            "usr_a",
            "2026-06-01T10:01:00Z",
            "Account A",
            "usr_a_friend",
            120_000,
        ),
        (
            "usr_b",
            "2026-06-01T10:02:00Z",
            "Account B",
            "usr_b_friend",
            180_000,
        ),
    ] {
        crate::game_log::write_batch(
            &db,
            &OwnerId::new(owner_user_id),
            &crate::game_log::GameLogWriteBatch {
                join_leave: vec![crate::game_log::GameLogJoinLeaveEntry {
                    created_at: created_at.into(),
                    event_type: "OnPlayerLeft".into(),
                    display_name: display_name.into(),
                    location: "wrld_scope:1".into(),
                    user_id: user_id.into(),
                    world_name: String::new(),
                    time: millis,
                }],
                ..Default::default()
            },
        )
        .unwrap();
    }

    let visible_names = |owner_user_id: &OwnerId| {
        get_copresence_summary(
            &db,
            CopresenceSummaryInput {
                time_window: TimeWindow::all(),
                group_by: CopresenceGroupBy::Friend,
                min_minutes: None,
                limit: None,
                owner_user_id: Some(owner_user_id.clone()),
                audience: CopresenceAudience::Everyone,
                order_by: CopresenceOrderBy::default(),
                utc_offset_minutes: None,
                world_id: None,
                target_user_id: None,
            },
        )
        .unwrap()
        .rows
        .into_iter()
        .map(|row| row.display_name)
        .collect::<std::collections::HashSet<_>>()
    };
    assert_eq!(
        visible_names(&OwnerId::new("usr_a")),
        std::collections::HashSet::from(["Shared".into(), "Account A".into()])
    );
    assert_eq!(
        visible_names(&OwnerId::new("usr_b")),
        std::collections::HashSet::from(["Shared".into(), "Account B".into()])
    );
}

#[test]
fn copresence_summary_applies_limit_after_ranking() {
    let (_dir, db) = test_db("copresence-limit");
    create_game_log_tables(&db);
    for (display_name, user_id, millis) in [
        ("Alice", "usr_alice", 600_000),
        ("Bob", "usr_bob", 1_800_000),
        ("Carol", "usr_carol", 1_200_000),
    ] {
        insert_join_leave(
            &db,
            "2026-06-01T10:00:00Z",
            "OnPlayerLeft",
            display_name,
            user_id,
            "wrld_a:1",
            millis,
        );
    }

    let output = get_copresence_summary(
        &db,
        CopresenceSummaryInput {
            time_window: TimeWindow::all(),
            group_by: CopresenceGroupBy::Friend,
            min_minutes: None,
            limit: Some(2),
            owner_user_id: None,
            audience: CopresenceAudience::Everyone,
            order_by: CopresenceOrderBy::default(),
            utc_offset_minutes: None,
            world_id: None,
            target_user_id: None,
        },
    )
    .unwrap();

    assert_eq!(output.total_rows, 3);
    assert_eq!(output.returned_rows, 2);
    assert!(output.truncated);
    let names = output
        .rows
        .iter()
        .map(|row| row.display_name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, ["Bob", "Carol"]);

    let target = get_copresence_summary(
        &db,
        CopresenceSummaryInput {
            time_window: TimeWindow::all(),
            group_by: CopresenceGroupBy::Friend,
            min_minutes: None,
            limit: Some(1),
            owner_user_id: None,
            audience: CopresenceAudience::Everyone,
            order_by: CopresenceOrderBy::default(),
            utc_offset_minutes: None,
            world_id: None,
            target_user_id: Some("usr_alice".into()),
        },
    )
    .unwrap();
    assert_eq!(target.total_rows, 1);
    assert_eq!(target.rows[0].display_name, "Alice");
    assert_eq!(target.rows[0].total_minutes, 10);
}

#[test]
fn copresence_merges_renamed_user_into_one_row() {
    let (_dir, db) = test_db("copresence-renamed");
    create_game_log_tables(&db);
    insert_join_leave(
        &db,
        "2026-06-01T20:00:00Z",
        "OnPlayerLeft",
        "AliceOld",
        "usr_alice",
        "wrld_a:1",
        600_000,
    );
    insert_join_leave(
        &db,
        "2026-06-02T20:00:00Z",
        "OnPlayerLeft",
        "AliceNew",
        "usr_alice",
        "wrld_a:1",
        300_000,
    );

    let output = get_copresence_summary(
        &db,
        CopresenceSummaryInput {
            time_window: TimeWindow::all(),
            group_by: CopresenceGroupBy::Friend,
            min_minutes: None,
            limit: None,
            owner_user_id: None,
            audience: CopresenceAudience::Everyone,
            order_by: CopresenceOrderBy::default(),
            utc_offset_minutes: None,
            world_id: None,
            target_user_id: None,
        },
    )
    .unwrap();

    assert_eq!(output.total_rows, 1);
    assert_eq!(output.rows.len(), 1);
    let row = &output.rows[0];
    assert_eq!(row.user_id, "usr_alice");
    assert_eq!(row.display_name, "AliceNew");
    assert_eq!(row.total_minutes, 15);
    assert_eq!(row.co_days, 2);
    assert_eq!(row.last_seen_together, "2026-06-02T20:00:00Z");
}

#[test]
fn copresence_keeps_distinct_name_only_strangers_separate() {
    let (_dir, db) = test_db("copresence-name-only");
    create_game_log_tables(&db);
    for display_name in ["Stranger One", "Stranger Two"] {
        insert_join_leave(
            &db,
            "2026-06-01T20:00:00Z",
            "OnPlayerLeft",
            display_name,
            "",
            "wrld_a:1",
            600_000,
        );
    }

    let output = get_copresence_summary(
        &db,
        CopresenceSummaryInput {
            time_window: TimeWindow::all(),
            group_by: CopresenceGroupBy::Friend,
            min_minutes: None,
            limit: None,
            owner_user_id: None,
            audience: CopresenceAudience::Everyone,
            order_by: CopresenceOrderBy::default(),
            utc_offset_minutes: None,
            world_id: None,
            target_user_id: None,
        },
    )
    .unwrap();

    assert_eq!(output.total_rows, 2);
    assert_eq!(output.rows.len(), 2);
    let names = output
        .rows
        .iter()
        .map(|row| row.display_name.as_str())
        .collect::<Vec<_>>();
    assert!(names.contains(&"Stranger One"));
    assert!(names.contains(&"Stranger Two"));
    assert!(output.rows.iter().all(|row| row.user_id.is_empty()));
}

#[test]
fn copresence_renamed_user_does_not_inflate_total_rows() {
    let (_dir, db) = test_db("copresence-renamed-total-rows");
    create_game_log_tables(&db);
    for (created_at, display_name, user_id, millis) in [
        ("2026-06-01T20:00:00Z", "AliceOld", "usr_alice", 1_200_000),
        ("2026-06-02T20:00:00Z", "AliceNew", "usr_alice", 2_400_000),
        ("2026-06-02T21:00:00Z", "Bob", "usr_bob", 1_800_000),
    ] {
        insert_join_leave(
            &db,
            created_at,
            "OnPlayerLeft",
            display_name,
            user_id,
            "wrld_a:1",
            millis,
        );
    }

    let output = get_copresence_summary(
        &db,
        CopresenceSummaryInput {
            time_window: TimeWindow::all(),
            group_by: CopresenceGroupBy::Friend,
            min_minutes: None,
            limit: Some(1),
            owner_user_id: None,
            audience: CopresenceAudience::Everyone,
            order_by: CopresenceOrderBy::default(),
            utc_offset_minutes: None,
            world_id: None,
            target_user_id: None,
        },
    )
    .unwrap();

    assert_eq!(output.total_rows, 2);
    assert_eq!(output.returned_rows, 1);
    assert!(output.truncated);
    assert_eq!(output.rows[0].user_id, "usr_alice");
    assert_eq!(output.rows[0].display_name, "AliceNew");
    assert_eq!(output.rows[0].total_minutes, 60);
}

#[test]
fn copresence_marks_is_friend_against_current_friends() {
    let (_dir, db) = test_db("copresence-is-friend");
    create_game_log_tables(&db);
    ensure_realtime_tables(&db, "usrself").unwrap();
    db.with_store(|store| {
        FriendsRepo::new(store).upsert_current(
            "usr_self",
            &FriendCurrentRecord {
                user_id: "usr_alice".into(),
                display_name: "Alice".into(),
                trust_level: "Trusted".into(),
                friend_number: 1,
                ..FriendCurrentRecord::default()
            },
        )?;
        Ok(())
    })
    .unwrap();
    for (display_name, user_id, millis) in [
        ("Alice", "usr_alice", 1_200_000),
        ("Stranger", "usr_stranger", 600_000),
    ] {
        insert_join_leave(
            &db,
            "2026-06-01T20:00:00Z",
            "OnPlayerLeft",
            display_name,
            user_id,
            "wrld_a:1",
            millis,
        );
    }

    let output = get_copresence_summary(
        &db,
        CopresenceSummaryInput {
            time_window: TimeWindow::all(),
            group_by: CopresenceGroupBy::Friend,
            min_minutes: None,
            limit: None,
            owner_user_id: Some(OwnerId::new("usr_self")),
            audience: CopresenceAudience::Everyone,
            order_by: CopresenceOrderBy::default(),
            utc_offset_minutes: None,
            world_id: None,
            target_user_id: None,
        },
    )
    .unwrap();

    let alice = output
        .rows
        .iter()
        .find(|row| row.user_id == "usr_alice")
        .unwrap();
    assert!(alice.is_friend);
    let stranger = output
        .rows
        .iter()
        .find(|row| row.user_id == "usr_stranger")
        .unwrap();
    assert!(!stranger.is_friend);
}

#[test]
fn copresence_enriches_world_name_from_game_log_location() {
    let (_dir, db) = test_db("copresence-world-name");
    create_game_log_tables(&db);
    insert_join_leave(
        &db,
        "2026-06-01T20:00:00Z",
        "OnPlayerLeft",
        "Alice",
        "usr_alice",
        "wrld_party:1",
        600_000,
    );
    db.with_store(|store| {
        GameLogRepo::new(store).append(
            "",
            GameLogRecord {
                kind: Some(GameLogKind::Location),
                created_at: "2026-06-01T19:59:00Z".into(),
                created_at_ms: parse_iso_to_ms("2026-06-01T19:59:00Z"),
                location: "wrld_party:1".into(),
                world_id: "wrld_party".into(),
                world_name: "Party World".into(),
                time_ms: 600_000,
                ..GameLogRecord::default()
            },
        )?;
        Ok(())
    })
    .unwrap();

    let output = get_copresence_summary(
        &db,
        CopresenceSummaryInput {
            time_window: TimeWindow::all(),
            group_by: CopresenceGroupBy::FriendWorld,
            min_minutes: None,
            limit: None,
            owner_user_id: None,
            audience: CopresenceAudience::Everyone,
            order_by: CopresenceOrderBy::default(),
            utc_offset_minutes: None,
            world_id: None,
            target_user_id: None,
        },
    )
    .unwrap();

    let row = output
        .rows
        .iter()
        .find(|row| row.world_id.as_deref() == Some("wrld_party"))
        .unwrap();
    assert_eq!(row.world_name.as_deref(), Some("Party World"));
}

#[test]
fn copresence_friend_world_keeps_tied_worlds_separate() {
    let (_dir, db) = test_db("copresence-world-tie");
    create_game_log_tables(&db);
    // Same friend, two worlds with identical total time, each split across two
    // access buckets. The streaming fold must keep each world's rows contiguous.
    for (created_at, location, millis) in [
        ("2026-06-01T10:00:00Z", "wrld_a:1", 300_000),
        ("2026-06-01T11:00:00Z", "wrld_a:1~friends(usr_x)", 300_000),
        ("2026-06-01T12:00:00Z", "wrld_b:1", 300_000),
        ("2026-06-01T13:00:00Z", "wrld_b:1~friends(usr_x)", 300_000),
    ] {
        insert_join_leave(
            &db,
            created_at,
            "OnPlayerLeft",
            "Alice",
            "usr_alice",
            location,
            millis,
        );
    }

    let output = get_copresence_summary(
        &db,
        CopresenceSummaryInput {
            time_window: TimeWindow::all(),
            group_by: CopresenceGroupBy::FriendWorld,
            min_minutes: None,
            limit: None,
            owner_user_id: None,
            audience: CopresenceAudience::Everyone,
            order_by: CopresenceOrderBy::default(),
            utc_offset_minutes: None,
            world_id: None,
            target_user_id: None,
        },
    )
    .unwrap();

    assert_eq!(output.total_rows, 2);
    assert_eq!(output.rows.len(), 2);
    let world_ids = output
        .rows
        .iter()
        .map(|row| row.world_id.as_deref())
        .collect::<Vec<_>>();
    assert_eq!(world_ids, [Some("wrld_a"), Some("wrld_b")]);
    for row in &output.rows {
        assert_eq!(row.total_minutes, 10);
        assert_eq!(row.minutes_by_access.get("public"), Some(&5));
        assert_eq!(row.minutes_by_access.get("friends"), Some(&5));
    }
}

#[test]
fn copresence_summary_excludes_owner_self_rows() {
    let (_dir, db) = test_db("copresence-exclude-self");
    create_game_log_tables(&db);
    // The owner's own OnPlayerLeft rows have the longest stay, so without the
    // data-layer exclusion they would rank first.
    for (display_name, user_id, millis) in [
        ("Self", "usr_self", 3_600_000),
        ("Alice", "usr_alice", 600_000),
    ] {
        insert_join_leave(
            &db,
            "2026-06-01T10:00:00Z",
            "OnPlayerLeft",
            display_name,
            user_id,
            "wrld_a:1",
            millis,
        );
    }
    // Name-only legacy row (empty user_id) must survive the owner exclusion.
    insert_join_leave(
        &db,
        "2026-06-01T10:00:00Z",
        "OnPlayerLeft",
        "Mallory",
        "",
        "wrld_a:1",
        900_000,
    );

    let output = get_copresence_summary(
        &db,
        CopresenceSummaryInput {
            time_window: TimeWindow::all(),
            group_by: CopresenceGroupBy::Friend,
            min_minutes: None,
            limit: None,
            owner_user_id: Some(OwnerId::new("usr_self")),
            audience: CopresenceAudience::Everyone,
            order_by: CopresenceOrderBy::default(),
            utc_offset_minutes: None,
            world_id: None,
            target_user_id: None,
        },
    )
    .unwrap();

    assert_eq!(output.total_rows, 2);
    assert!(output.rows.iter().all(|row| row.user_id != "usr_self"));
    assert!(output.rows.iter().any(|row| row.user_id == "usr_alice"));
    assert!(output
        .rows
        .iter()
        .any(|row| row.user_id.is_empty() && row.display_name == "Mallory"));
}

#[test]
fn copresence_strangers_exclude_current_past_and_blocked_friends() {
    let (_dir, db) = test_db("copresence-strangers");
    create_game_log_tables(&db);
    db.with_store(|store| {
        let friends = FriendsRepo::new(store);
        friends.upsert_current(
            "usr_self",
            &FriendCurrentRecord {
                user_id: "usr_friend".into(),
                display_name: "Friend".into(),
                trust_level: "Known".into(),
                friend_number: 1,
                ..FriendCurrentRecord::default()
            },
        )?;
        friends.append_history(
            "usr_self",
            FriendLogEventRecord {
                created_at: "2026-05-01T10:00:00Z".into(),
                created_at_ms: parse_iso_to_ms("2026-05-01T10:00:00Z"),
                event_type: "Unfriend".into(),
                user_id: "usr_former".into(),
                display_name: "Former".into(),
                trust_level: "Known".into(),
                friend_number: 2,
                ..FriendLogEventRecord::default()
            },
        )?;
        friends.append_history(
            "usr_self",
            FriendLogEventRecord {
                created_at: "2026-05-01T10:00:00Z".into(),
                created_at_ms: parse_iso_to_ms("2026-05-01T10:00:00Z"),
                event_type: "TrustLevel".into(),
                user_id: "usr_stranger".into(),
                display_name: "Stranger".into(),
                trust_level: "Known".into(),
                previous_trust_level: "User".into(),
                ..FriendLogEventRecord::default()
            },
        )?;
        let moderation = LocalModerationRepo::new(store);
        moderation.set(
            "usr_self",
            &LocalModerationRecord {
                user_id: "usr_blocked".into(),
                updated_at: "2026-05-01T10:00:00Z".into(),
                display_name: "Blocked".into(),
                block: true,
                mute: false,
            },
        )?;
        moderation.set(
            "usr_self",
            &LocalModerationRecord {
                user_id: "usr_muted".into(),
                updated_at: "2026-05-01T10:00:00Z".into(),
                display_name: "Muted".into(),
                block: false,
                mute: true,
            },
        )?;
        Ok(())
    })
    .unwrap();
    for (created_at, display_name, user_id) in [
        ("2026-06-01T10:00:00Z", "Friend", "usr_friend"),
        ("2026-06-01T10:00:00Z", "Former", "usr_former"),
        ("2026-06-01T10:00:00Z", "Blocked", "usr_blocked"),
        ("2026-06-01T10:00:00Z", "Nameless", ""),
        ("2026-06-01T10:00:00Z", "Muted", "usr_muted"),
        ("2026-06-01T10:00:00Z", "Stranger", "usr_stranger"),
        ("2026-06-02T10:00:00Z", "Stranger", "usr_stranger"),
    ] {
        insert_join_leave(
            &db,
            created_at,
            "OnPlayerLeft",
            display_name,
            user_id,
            "wrld_a:1",
            600_000,
        );
    }

    let output = get_copresence_summary(
        &db,
        CopresenceSummaryInput {
            time_window: TimeWindow {
                from: None,
                to: None,
            },
            group_by: CopresenceGroupBy::Friend,
            min_minutes: None,
            limit: None,
            owner_user_id: Some(OwnerId::new("usr_self")),
            audience: CopresenceAudience::Strangers,
            order_by: CopresenceOrderBy::CoDays,
            utc_offset_minutes: None,
            world_id: None,
            target_user_id: None,
        },
    )
    .unwrap();

    let rows = output
        .rows
        .iter()
        .map(|row| (row.user_id.as_str(), row.co_days, row.is_friend))
        .collect::<Vec<_>>();
    assert_eq!(
        rows,
        vec![("usr_stranger", 2, false), ("usr_muted", 1, false)]
    );
}

#[test]
fn copresence_summary_keeps_only_the_requested_world() {
    let (_dir, db) = test_db("copresence-world");
    create_game_log_tables(&db);
    for (user_id, location, millis) in [
        ("usr_alice", "wrld_pier:1~friends(usr_host)", 600_000),
        ("usr_alice", "wrld_pier_two:1", 900_000),
        ("usr_bob", "wrld_loft:2", 1_200_000),
        ("usr_carol", "wrld_pier", 300_000),
    ] {
        insert_join_leave(
            &db,
            "2026-06-01T20:00:00Z",
            "OnPlayerLeft",
            user_id,
            user_id,
            location,
            millis,
        );
    }

    let output = get_copresence_summary(
        &db,
        CopresenceSummaryInput {
            time_window: TimeWindow::all(),
            group_by: CopresenceGroupBy::Friend,
            min_minutes: None,
            limit: None,
            owner_user_id: None,
            audience: CopresenceAudience::Everyone,
            order_by: CopresenceOrderBy::default(),
            utc_offset_minutes: None,
            world_id: Some("wrld_pier".into()),
            target_user_id: None,
        },
    )
    .unwrap();

    let rows = output
        .rows
        .iter()
        .map(|row| (row.user_id.as_str(), row.total_minutes))
        .collect::<Vec<_>>();
    assert_eq!(rows, [("usr_alice", 10), ("usr_carol", 5)]);
}
