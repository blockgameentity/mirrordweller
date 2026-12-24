use chrono::{DateTime, Utc};
use vrcx_0_store_fjall::keys::parse_iso_to_ms;
use vrcx_0_store_fjall::{
    FeedKind, FeedRecord, FeedRepo, GameLogKind, GameLogQuery as StoreGameLogQuery, GameLogRecord,
    GameLogRepo, NotificationRecord, NotificationsRepo,
};

use crate::realtime::ensure_realtime_tables;

use super::*;

struct TestDir {
    path: std::path::PathBuf,
}

impl TestDir {
    fn new(name: &str) -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("vrcx-0-{name}-{}-{nonce}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self { path }
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn insert_join_leave(
    db: &DatabaseService,
    created_at: &str,
    event_type: &str,
    display_name: &str,
    location: &str,
    user_id: &str,
    time: i64,
) {
    db.with_store(|store| {
        GameLogRepo::new(store).append(
            "",
            GameLogRecord {
                kind: Some(GameLogKind::JoinLeave),
                created_at: created_at.into(),
                created_at_ms: parse_iso_to_ms(created_at),
                event_type: event_type.into(),
                display_name: display_name.into(),
                location: location.into(),
                user_id: user_id.into(),
                time_ms: time,
                ..GameLogRecord::default()
            },
        )?;
        Ok(())
    })
    .unwrap();
}

fn insert_location(db: &DatabaseService, created_at: &str, location: &str, time: i64) {
    db.with_store(|store| {
        GameLogRepo::new(store).append(
            "",
            GameLogRecord {
                kind: Some(GameLogKind::Location),
                created_at: created_at.into(),
                created_at_ms: parse_iso_to_ms(created_at),
                location: location.into(),
                time_ms: time,
                ..GameLogRecord::default()
            },
        )?;
        Ok(())
    })
    .unwrap();
}

fn query_join_leave(db: &DatabaseService) -> Vec<GameLogRecord> {
    db.with_store(|store| {
        Ok(GameLogRepo::new(store).query(
            "",
            &StoreGameLogQuery {
                kinds: vec![GameLogKind::JoinLeave],
                limit: 1000,
                ..StoreGameLogQuery::default()
            },
        )?)
    })
    .unwrap()
}

fn leave_time(db: &DatabaseService, user_id: &str) -> i64 {
    query_join_leave(db)
        .into_iter()
        .find(|row| row.user_id == user_id && row.event_type == "OnPlayerLeft")
        .map(|row| row.time_ms)
        .unwrap()
}

fn leave_time_at(db: &DatabaseService, created_at: &str) -> i64 {
    query_join_leave(db)
        .into_iter()
        .find(|row| row.created_at == created_at && row.event_type == "OnPlayerLeft")
        .map(|row| row.time_ms)
        .unwrap()
}

fn insert_feed_avatar(db: &DatabaseService, prefix: &str, user_id: &str, created_at: &str) {
    db.with_store(|store| {
        FeedRepo::new(store).append(
            prefix,
            FeedRecord {
                kind: Some(FeedKind::Avatar),
                created_at: created_at.into(),
                created_at_ms: parse_iso_to_ms(created_at),
                user_id: user_id.into(),
                ..FeedRecord::default()
            },
        )?;
        Ok(())
    })
    .unwrap();
}

fn feed_avatar_rows(db: &DatabaseService, prefix: &str) -> Vec<FeedRecord> {
    db.with_store(|store| {
        Ok(FeedRepo::new(store)
            .query(
                prefix,
                &vrcx_0_store_fjall::FeedQuery {
                    kinds: vec![FeedKind::Avatar],
                    limit: 1000,
                    ..vrcx_0_store_fjall::FeedQuery::default()
                },
            )?
            .items)
    })
    .unwrap()
}

fn cleanup_test_db(name: &str) -> Result<(TestDir, DatabaseService), Error> {
    let dir = TestDir::new(name);
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    Ok((dir, db))
}

#[test]
fn avatar_auto_cleanup_disables_off_and_invalid_retention() -> Result<(), Error> {
    let (_dir, db) = cleanup_test_db("avatar-cleanup-disabled")?;
    let now = DateTime::parse_from_rfc3339("2026-07-17T12:00:00Z")
        .unwrap()
        .with_timezone(&Utc);

    avatar_auto_cleanup_run(&db, "usr_self", now)?;
    assert_eq!(
        crate::config::get_string(&db, "lastAvatarCleanupDate_usr_self", "")?,
        ""
    );

    for value in ["invalid", "1", "31", "9223372036854775807"] {
        crate::config::set_string(&db, "VRCX_avatarAutoCleanup", value)?;
        avatar_auto_cleanup_run(&db, "usr_self", now)?;
        assert_eq!(
            crate::config::get_string(&db, "lastAvatarCleanupDate_usr_self", "")?,
            ""
        );
    }
    Ok(())
}

#[test]
fn avatar_auto_cleanup_skips_when_last_run_is_less_than_seven_days_old() -> Result<(), Error> {
    let (_dir, db) = cleanup_test_db("avatar-cleanup-not-due")?;
    crate::config::set_string(&db, "VRCX_avatarAutoCleanup", "30")?;
    crate::config::set_string(
        &db,
        "lastAvatarCleanupDate_usr_self",
        "2026-07-12T12:00:00Z",
    )?;
    let now = DateTime::parse_from_rfc3339("2026-07-17T12:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    let prefix = normalize_user_table_prefix("usr_self")?;
    ensure_realtime_tables(&db, &prefix)?;
    insert_feed_avatar(&db, "usr_self", "usr_old", "2026-05-01T00:00:00Z");

    avatar_auto_cleanup_run(&db, "usr_self", now)?;

    assert_eq!(feed_avatar_rows(&db, "usr_self").len(), 1);
    assert_eq!(
        crate::config::get_string(&db, "lastAvatarCleanupDate_usr_self", "")?,
        "2026-07-12T12:00:00Z"
    );
    Ok(())
}

#[test]
fn avatar_auto_cleanup_treats_invalid_last_date_as_due_and_commits_delete_with_flag(
) -> Result<(), Error> {
    let (_dir, db) = cleanup_test_db("avatar-cleanup-runs")?;
    crate::config::set_string(&db, "VRCX_avatarAutoCleanup", "30")?;
    crate::config::set_string(&db, "lastAvatarCleanupDate_usr_self", "not-a-date")?;
    let prefix = normalize_user_table_prefix("usr_self")?;
    ensure_realtime_tables(&db, &prefix)?;
    insert_feed_avatar(&db, "usr_self", "usr_old", "2026-05-01T00:00:00Z");
    let now = DateTime::parse_from_rfc3339("2026-07-17T12:00:00Z")
        .unwrap()
        .with_timezone(&Utc);

    avatar_auto_cleanup_run(&db, "usr_self", now)?;

    assert_eq!(feed_avatar_rows(&db, "usr_self").len(), 0);
    assert_eq!(
        crate::config::get_string(&db, "lastAvatarCleanupDate_usr_self", "")?,
        "2026-07-17T12:00:00.000Z"
    );
    Ok(())
}

#[test]
fn avatar_auto_cleanup_runs_when_last_completion_is_in_the_future() -> Result<(), Error> {
    let (_dir, db) = cleanup_test_db("avatar-cleanup-future-completion")?;
    crate::config::set_string(&db, "VRCX_avatarAutoCleanup", "30")?;
    crate::config::set_string(
        &db,
        "lastAvatarCleanupDate_usr_self",
        "2027-07-17T12:00:00Z",
    )?;
    let prefix = normalize_user_table_prefix("usr_self")?;
    ensure_realtime_tables(&db, &prefix)?;
    insert_feed_avatar(&db, "usr_self", "usr_old", "2026-05-01T00:00:00Z");
    let now = DateTime::parse_from_rfc3339("2026-07-17T12:00:00Z")
        .unwrap()
        .with_timezone(&Utc);

    avatar_auto_cleanup_run(&db, "usr_self", now)?;
    assert_eq!(
        crate::config::get_string(&db, "lastAvatarCleanupDate_usr_self", "")?,
        "2026-07-17T12:00:00.000Z"
    );
    Ok(())
}

#[test]
fn avatar_cleanup_compares_mixed_timestamp_formats_by_instant() -> Result<(), Error> {
    let (_dir, db) = cleanup_test_db("avatar-cleanup-timestamps")?;
    crate::config::set_string(&db, "VRCX_avatarAutoCleanup", "30")?;
    let prefix = normalize_user_table_prefix("usr_self")?;
    ensure_realtime_tables(&db, &prefix)?;
    for (user_id, created_at) in [
        ("old", "2026-06-17T11:59:59+00:00"),
        ("old-positive-offset", "2026-06-18T01:59:59+14:00"),
        ("equal", "2026-06-17T12:00:00+00:00"),
        ("equal-positive-offset", "2026-06-18T02:00:00+14:00"),
        ("new-space", "2026-06-17 12:00:01"),
        ("invalid", "not-a-date"),
    ] {
        insert_feed_avatar(&db, "usr_self", user_id, created_at);
    }
    let now = DateTime::parse_from_rfc3339("2026-07-17T12:00:00Z")
        .unwrap()
        .with_timezone(&Utc);

    avatar_auto_cleanup_run(&db, "usr_self", now)?;
    let mut remaining_ids = feed_avatar_rows(&db, "usr_self")
        .into_iter()
        .map(|row| row.user_id)
        .collect::<Vec<_>>();
    remaining_ids.sort();
    assert_eq!(
        remaining_ids,
        vec!["equal", "equal-positive-offset", "invalid", "new-space"]
    );
    Ok(())
}

#[test]
fn repair_zero_copresence_durations_pairs_leave_with_join() -> Result<(), Error> {
    let dir = TestDir::new("gamelog-repair-durations");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    ensure_game_log_tables(&db)?;

    insert_join_leave(
        &db,
        "2026-06-30T16:00:10.000Z",
        "OnPlayerJoined",
        "Alice",
        "wrld_x:1",
        "usr_alice",
        0,
    );
    insert_join_leave(
        &db,
        "2026-06-30T16:40:10.000Z",
        "OnPlayerLeft",
        "Alice",
        "wrld_x:1",
        "usr_alice",
        0,
    );
    insert_join_leave(
        &db,
        "2026-06-30T16:40:10.000Z",
        "OnPlayerLeft",
        "Bob",
        "wrld_x:1",
        "usr_bob",
        0,
    );
    insert_join_leave(
        &db,
        "2026-06-30T16:05:00.000Z",
        "OnPlayerJoined",
        "Carol",
        "wrld_x:1",
        "usr_carol",
        0,
    );
    insert_join_leave(
        &db,
        "2026-06-30T16:20:00.000Z",
        "OnPlayerLeft",
        "Carol",
        "traveling",
        "usr_carol",
        0,
    );

    database_maintenance_run(&db, DatabaseMaintenanceTask::RepairZeroCopresenceDurations)?;

    assert_eq!(leave_time(&db, "usr_alice"), 2_400_000);
    assert_eq!(leave_time(&db, "usr_bob"), 0);
    assert_eq!(leave_time(&db, "usr_carol"), 0);
    Ok(())
}

#[test]
fn empty_leave_location_repair_restores_the_instance_the_session_started_in() -> Result<(), Error> {
    let dir = TestDir::new("gamelog-repair-empty-leave-location");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    ensure_game_log_tables(&db)?;
    for (created_at, location) in [
        ("2026-08-13T10:00:00.000Z", "wrld_a:1~friends(usr_x)"),
        ("2026-08-13T12:00:00.000Z", "wrld_b:2~hidden(usr_x)"),
    ] {
        insert_location(&db, created_at, location, 0);
    }
    let minutes = |value: i64| value * 60 * 1000;
    for (created_at, location, user_id, time) in [
        ("2026-08-13T11:30:00.000Z", "", "usr_inside", minutes(85)),
        ("2026-08-13T13:00:00.000Z", "", "usr_boundary", minutes(60)),
        ("2026-08-13T12:30:00.000Z", "", "usr_crossed", minutes(150)),
        ("2026-08-13T09:30:00.000Z", "", "usr_before", minutes(10)),
        ("2026-08-13T11:00:00.000Z", "", "usr_zero", 0),
        (
            "2026-08-13T11:00:00.000Z",
            "wrld_c:3",
            "usr_known",
            minutes(30),
        ),
        ("2026-08-13 11:30:00", "", "usr_unnormalized", minutes(85)),
    ] {
        insert_join_leave(
            &db,
            created_at,
            "OnPlayerLeft",
            user_id,
            location,
            user_id,
            time,
        );
    }

    database_maintenance_run(&db, DatabaseMaintenanceTask::RepairEmptyLeaveLocations)?;

    let rows = query_join_leave(&db);
    let leave_location = |user_id: &str| {
        rows.iter()
            .find(|row| row.user_id == user_id)
            .map(|row| row.location.clone())
            .unwrap()
    };
    assert_eq!(leave_location("usr_inside"), "wrld_a:1~friends(usr_x)");
    assert_eq!(leave_location("usr_boundary"), "wrld_b:2~hidden(usr_x)");
    assert_eq!(leave_location("usr_crossed"), "");
    assert_eq!(leave_location("usr_before"), "");
    assert_eq!(leave_location("usr_zero"), "");
    assert_eq!(leave_location("usr_known"), "wrld_c:3");
    assert_eq!(leave_location("usr_unnormalized"), "");
    Ok(())
}

#[test]
fn empty_leave_location_repair_skips_a_previous_location_stay_that_ended_before_the_join(
) -> Result<(), Error> {
    let dir = TestDir::new("gamelog-repair-empty-leave-location-stale");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    ensure_game_log_tables(&db)?;
    for (created_at, location, time) in [
        ("2026-08-10T20:00:00.000Z", "wrld_old:1", 60 * 60 * 1000),
        ("2026-08-13T10:00:00.000Z", "wrld_open:2", 0),
    ] {
        insert_location(&db, created_at, location, time);
    }
    for (created_at, user_id) in [
        ("2026-08-12T12:00:00.000Z", "usr_missing_session"),
        ("2026-08-13T11:00:00.000Z", "usr_open_session"),
    ] {
        insert_join_leave(
            &db,
            created_at,
            "OnPlayerLeft",
            user_id,
            "",
            user_id,
            30 * 60 * 1000,
        );
    }

    database_maintenance_run(&db, DatabaseMaintenanceTask::RepairEmptyLeaveLocations)?;

    let mut locations = query_join_leave(&db)
        .into_iter()
        .map(|row| (row.user_id, row.location))
        .collect::<Vec<_>>();
    locations.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        locations,
        [
            ("usr_missing_session".to_string(), String::new()),
            ("usr_open_session".to_string(), "wrld_open:2".to_string()),
        ]
    );
    Ok(())
}

#[test]
fn empty_leave_location_repair_skips_when_the_matching_join_recorded_another_instance(
) -> Result<(), Error> {
    let dir = TestDir::new("gamelog-repair-empty-leave-location-join-conflict");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    ensure_game_log_tables(&db)?;
    insert_location(&db, "2026-08-13T10:00:00.000Z", "wrld_prev:1", 0);
    let joined_at = "2026-08-13T11:00:00.000Z";
    let left_at = "2026-08-13T11:30:00.000Z";
    for (display_name, user_id, join_location) in [
        ("Moved", "usr_moved", "wrld_missing:9"),
        ("Stayed", "usr_stayed", "wrld_prev:1"),
        ("Untracked", "usr_untracked", ""),
        ("Nameless", "", "wrld_missing:9"),
    ] {
        insert_join_leave(
            &db,
            joined_at,
            "OnPlayerJoined",
            display_name,
            join_location,
            user_id,
            0,
        );
        insert_join_leave(
            &db,
            left_at,
            "OnPlayerLeft",
            display_name,
            "",
            user_id,
            30 * 60 * 1000,
        );
    }

    database_maintenance_run(&db, DatabaseMaintenanceTask::RepairEmptyLeaveLocations)?;

    let mut locations = query_join_leave(&db)
        .into_iter()
        .filter(|row| row.event_type == "OnPlayerLeft")
        .map(|row| (row.display_name, row.location))
        .collect::<Vec<_>>();
    locations.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        locations,
        [
            ("Moved".to_string(), String::new()),
            ("Nameless".to_string(), String::new()),
            ("Stayed".to_string(), "wrld_prev:1".to_string()),
            ("Untracked".to_string(), "wrld_prev:1".to_string()),
        ]
    );
    Ok(())
}

#[test]
fn copresence_repair_uses_the_latest_matching_join_in_the_same_instance() -> Result<(), Error> {
    let dir = TestDir::new("gamelog-repair-latest-matching-join");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    ensure_game_log_tables(&db)?;

    for (created_at, location, user_id) in [
        ("2026-08-13T10:00:00.000Z", "wrld_a:1", "usr_alice"),
        ("2026-08-13T10:10:00.000Z", "wrld_a:1", "usr_alice"),
        ("2026-08-13T10:20:00.000Z", "wrld_a:1", "usr_other"),
        ("2026-08-13T10:25:00.000Z", "wrld_b:1", "usr_alice"),
    ] {
        insert_join_leave(
            &db,
            created_at,
            "OnPlayerJoined",
            "Alice",
            location,
            user_id,
            0,
        );
    }
    insert_join_leave(
        &db,
        "2026-08-13T10:30:00.000Z",
        "OnPlayerLeft",
        "Alice",
        "wrld_a:1",
        "usr_alice",
        0,
    );

    database_maintenance_run(&db, DatabaseMaintenanceTask::RepairZeroCopresenceDurations)?;

    assert_eq!(leave_time(&db, "usr_alice"), 20 * 60 * 1000);
    Ok(())
}

#[test]
fn copresence_repair_uses_latest_display_name_match_for_legacy_rows_without_user_id(
) -> Result<(), Error> {
    let dir = TestDir::new("gamelog-repair-legacy-name");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    ensure_game_log_tables(&db)?;

    insert_join_leave(
        &db,
        "2026-08-13T11:00:00.000Z",
        "OnPlayerJoined",
        "Legacy Player",
        "wrld_a:1",
        "",
        0,
    );
    insert_join_leave(
        &db,
        "2026-08-13T11:10:00.000Z",
        "OnPlayerJoined",
        "Legacy Player",
        "wrld_a:1",
        "usr_known",
        0,
    );
    insert_join_leave(
        &db,
        "2026-08-13T11:15:00.000Z",
        "OnPlayerLeft",
        "Legacy Player",
        "wrld_a:1",
        "",
        0,
    );
    insert_join_leave(
        &db,
        "2026-08-13T11:20:00.000Z",
        "OnPlayerLeft",
        "Legacy Player",
        "wrld_a:1",
        "usr_missing",
        0,
    );

    database_maintenance_run(&db, DatabaseMaintenanceTask::RepairZeroCopresenceDurations)?;

    assert_eq!(
        leave_time_at(&db, "2026-08-13T11:15:00.000Z"),
        5 * 60 * 1000
    );
    assert_eq!(leave_time(&db, "usr_missing"), 0);
    Ok(())
}

#[test]
fn copresence_repair_preserves_recorded_and_rejects_implausible_history() -> Result<(), Error> {
    let dir = TestDir::new("gamelog-repair-history-guards");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    ensure_game_log_tables(&db)?;

    for (created_at, event_type, user_id, time) in [
        ("2026-08-12T12:00:00.000Z", "OnPlayerJoined", "usr_day", 0),
        ("2026-08-13T12:00:00.000Z", "OnPlayerLeft", "usr_day", 0),
        ("2026-08-12T11:59:59.999Z", "OnPlayerJoined", "usr_over", 0),
        ("2026-08-13T12:00:00.000Z", "OnPlayerLeft", "usr_over", 0),
        (
            "2026-08-13T11:00:00.000Z",
            "OnPlayerJoined",
            "usr_recorded",
            0,
        ),
        (
            "2026-08-13T12:00:00.000Z",
            "OnPlayerLeft",
            "usr_recorded",
            1234,
        ),
        (
            "2026-08-13T11:00:00.000Z",
            "OnPlayerJoined",
            "usr_invalid",
            0,
        ),
        ("not-a-timestamp", "OnPlayerLeft", "usr_invalid", 0),
    ] {
        insert_join_leave(
            &db, created_at, event_type, user_id, "wrld_a:1", user_id, time,
        );
    }

    database_maintenance_run(&db, DatabaseMaintenanceTask::RepairZeroCopresenceDurations)?;

    assert_eq!(leave_time(&db, "usr_day"), 24 * 60 * 60 * 1000);
    assert_eq!(leave_time(&db, "usr_over"), 0);
    assert_eq!(leave_time(&db, "usr_recorded"), 1234);
    assert_eq!(leave_time(&db, "usr_invalid"), 0);
    Ok(())
}

#[test]
fn fix_broken_game_log_display_names_skips_unique_key_collisions() -> Result<(), Error> {
    let dir = TestDir::new("gamelog-display-name-collision");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    ensure_game_log_tables(&db)?;

    insert_join_leave(
        &db,
        "2026-07-03T12:00:00.000Z",
        "OnPlayerJoined",
        "Alice (usr_a)",
        "wrld_x:1",
        "usr_a",
        0,
    );
    insert_join_leave(
        &db,
        "2026-07-03T12:00:00.000Z",
        "OnPlayerJoined",
        "Alice (usr_b)",
        "wrld_x:1",
        "usr_b",
        0,
    );

    database_maintenance_run(&db, DatabaseMaintenanceTask::FixBrokenGameLogDisplayNames)?;

    let mut rows = query_join_leave(&db);
    rows.sort_by_key(|row| row.seq);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].display_name, "Alice");
    assert_eq!(rows[1].display_name, "Alice (usr_b)");
    Ok(())
}

#[test]
fn vacuum_runs_cleanly_on_fjall_store() -> Result<(), Error> {
    let dir = TestDir::new("vacuum-fjall");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;

    let _ = database_vacuum_if_fragmented(&db)?;
    Ok(())
}

#[test]
fn repair_expired_notifications_seen_marks_every_user_table() -> Result<(), Error> {
    let dir = TestDir::new("notification-expired-seen-repair");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    for prefix in ["usra", "usrb"] {
        ensure_realtime_tables(&db, prefix)?;
        db.with_store(|store| {
            let repo = NotificationsRepo::new(store);
            repo.upsert(
                prefix,
                NotificationRecord {
                    id: "active".into(),
                    created_at: "2026-08-20T11:00:00Z".into(),
                    created_at_ms: parse_iso_to_ms("2026-08-20T11:00:00Z"),
                    notification_type: "friendRequest".into(),
                    expired: false,
                    seen: false,
                    ..NotificationRecord::default()
                },
            )?;
            repo.upsert(
                prefix,
                NotificationRecord {
                    id: "expired".into(),
                    created_at: "2026-08-20T10:00:00Z".into(),
                    created_at_ms: parse_iso_to_ms("2026-08-20T10:00:00Z"),
                    notification_type: "friendRequest".into(),
                    expired: true,
                    seen: false,
                    ..NotificationRecord::default()
                },
            )?;
            Ok(())
        })?;
    }

    database_maintenance_run(&db, DatabaseMaintenanceTask::RepairExpiredNotificationsSeen)?;

    for prefix in ["usra", "usrb"] {
        let mut items = db.with_store(|store| {
            Ok(store
                .scan_prefix_typed::<NotificationRecord>(
                    Partition::Notifications,
                    vrcx_0_store_fjall::keys::tagged_entity_prefix(tags::IDX_FILE, prefix),
                )?
                .into_iter()
                .map(|(_, rec)| (rec.id, rec.seen))
                .collect::<Vec<_>>())
        })?;
        items.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            items,
            vec![("active".to_string(), false), ("expired".to_string(), true)]
        );
    }
    Ok(())
}
