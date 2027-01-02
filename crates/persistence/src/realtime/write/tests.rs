use std::path::PathBuf;

use serde_json::json;
use vrcx_0_store_fjall::keys::tagged_entity_prefix;
use vrcx_0_store_fjall::{
    AvatarHistoryRecord, AvatarWearLogRecord, FeedKind, FeedQuery, FeedRecord, FeedRepo,
    FriendCurrentRecord, FriendLogEventRecord, FriendsRepo, GameLogKind, GameLogQuery,
    GameLogRecord, GameLogRepo, NotificationRecord, NotificationsRepo, Partition,
};

use crate::database::DatabaseService;
use crate::game_log::{GameLogLocationEntry, GameLogLocationTimeUpdate};

use super::super::normalize_user_table_prefix;
use super::{
    write_realtime_batch, AvatarTimeSpentUpsert, FriendLogDelete, FriendLogUpsert,
    NotificationExpiration, NotificationV2Update, RealtimePersistenceBatch, SelfProfileField,
    SelfProfileObservation,
};
use crate::ownership::OwnerId;
use vrcx_0_contracts::feed_live::FeedLiveEntry;

const AVATAR_TAG_HISTORY: u8 = b'h';
const AVATAR_TAG_WEAR: u8 = b'w';

fn friend_current(db: &DatabaseService, owner: &str, user_id: &str) -> Option<FriendCurrentRecord> {
    db.with_store(|store| Ok(FriendsRepo::new(store).get_current(owner, user_id)?))
        .unwrap()
}

fn friend_history(
    db: &DatabaseService,
    owner: &str,
    user_id: &str,
    event_type: &str,
) -> Vec<FriendLogEventRecord> {
    db.with_store(|store| {
        let mut rows: Vec<_> = FriendsRepo::new(store)
            .query_history(owner, &[], "", 1000)?
            .into_iter()
            .filter(|r| r.user_id == user_id && r.event_type == event_type)
            .collect();
        rows.sort_by_key(|r| r.seq);
        Ok(rows)
    })
    .unwrap()
}

fn friend_current_count(db: &DatabaseService, owner: &str) -> usize {
    db.with_store(|store| Ok(FriendsRepo::new(store).list_current(owner)?.len()))
        .unwrap()
}

fn friend_history_count(db: &DatabaseService, owner: &str) -> usize {
    db.with_store(|store| {
        Ok(FriendsRepo::new(store)
            .query_history(owner, &[], "", 1000)?
            .len())
    })
    .unwrap()
}

fn feed_rows(db: &DatabaseService, owner: &str, kind: FeedKind) -> Vec<FeedRecord> {
    db.with_store(|store| {
        let mut rows = FeedRepo::new(store)
            .query(
                owner,
                &FeedQuery {
                    kinds: vec![kind],
                    limit: 1000,
                    ..FeedQuery::default()
                },
            )?
            .items;
        rows.sort_by(|a, b| a.created_at.cmp(&b.created_at).then(a.seq.cmp(&b.seq)));
        Ok(rows)
    })
    .unwrap()
}

fn game_log_locations(db: &DatabaseService, owner: &str) -> Vec<GameLogRecord> {
    db.with_store(|store| {
        let mut rows = GameLogRepo::new(store).query(
            owner,
            &GameLogQuery {
                kinds: vec![GameLogKind::Location],
                limit: 1000,
                ..GameLogQuery::default()
            },
        )?;
        rows.sort_by(|a, b| a.created_at.cmp(&b.created_at).then(a.seq.cmp(&b.seq)));
        Ok(rows)
    })
    .unwrap()
}

fn notif(db: &DatabaseService, owner: &str, id: &str) -> Option<NotificationRecord> {
    db.with_store(|store| Ok(NotificationsRepo::new(store).get(owner, id)?))
        .unwrap()
}

fn online_entry(created_at: &str, location: &str, world_name: &str) -> FeedLiveEntry {
    FeedLiveEntry::Online {
        created_at: created_at.into(),
        user_id: "usr_friend".into(),
        display_name: "Friend".into(),
        location: location.into(),
        world_name: world_name.into(),
        group_name: String::new(),
        time: None,
        world_id: None,
        display_location: None,
        owner_user_id: String::new(),
    }
}

fn relationship_entry(created_at: &str, unfriend: bool) -> FeedLiveEntry {
    let created_at = created_at.to_string();
    let user_id = "usr_friend".to_string();
    let display_name = "Friend".to_string();
    if unfriend {
        FeedLiveEntry::Unfriend {
            created_at,
            user_id,
            display_name,
            owner_user_id: String::new(),
        }
    } else {
        FeedLiveEntry::Friend {
            created_at,
            user_id,
            display_name,
            owner_user_id: String::new(),
        }
    }
}

fn trust_level_entry(created_at: &str, friend_number: i64) -> FeedLiveEntry {
    FeedLiveEntry::TrustLevel {
        created_at: created_at.into(),
        user_id: "usr_friend".into(),
        display_name: "Friend".into(),
        trust_level: "Trusted User".into(),
        previous_trust_level: "Known User".into(),
        friend_number,
        owner_user_id: String::new(),
    }
}

fn untabled_entry(created_at: &str) -> FeedLiveEntry {
    FeedLiveEntry::OnPlayerJoining {
        created_at: created_at.into(),
        user_id: "usr_friend".into(),
        display_name: "Friend".into(),
        location: "traveling".into(),
        traveling_to_location: "wrld_1:123".into(),
        world_name: None,
        world_id: None,
        display_location: None,
        owner_user_id: String::new(),
    }
}

struct TestDir {
    path: PathBuf,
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

#[test]
fn normalizes_user_table_prefix_like_frontend() {
    assert_eq!(
        normalize_user_table_prefix("usr_123-abc").unwrap(),
        "usr123abc"
    );
    assert_eq!(normalize_user_table_prefix("123").unwrap(), "_123");
}

#[test]
fn rejects_empty_or_injection_user_table_prefix() {
    for user_id in [
        "",
        "   ",
        "usr_self;DROP TABLE usrself_feed_gps",
        "usr_self feed_gps",
        "usr_self.feed_gps",
        "usr_self/feed_gps",
    ] {
        assert!(
            normalize_user_table_prefix(user_id).is_err(),
            "{user_id:?} must not become a table prefix"
        );
    }
}

#[test]
fn friends_added_in_one_batch_get_numbers_of_their_own() -> Result<(), crate::Error> {
    let dir = TestDir::new("realtime-friend-numbers");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    let added = |id: &str| FriendLogUpsert {
        target_user_id: id.into(),
        display_name: id.into(),
        trust_level: "Known".into(),
        friend_number: 0,
        created_at: "2026-05-15T00:00:00Z".into(),
        force_history: false,
    };
    write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            friend_log_upserts: vec![added("usr_a"), added("usr_b"), added("usr_c")],
            ..RealtimePersistenceBatch::default()
        },
    )?;
    let number = |id: &str| friend_current(&db, "usr_self", id).unwrap().friend_number;
    assert_eq!(
        [number("usr_a"), number("usr_b"), number("usr_c")],
        [1, 2, 3]
    );
    Ok(())
}

#[test]
fn writes_friend_log_and_feed_rows() -> Result<(), crate::Error> {
    let dir = TestDir::new("realtime-persistence");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    let counts = write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            friend_log_upserts: vec![FriendLogUpsert {
                target_user_id: "usr_friend".into(),
                display_name: "Friend".into(),
                trust_level: "Known".into(),
                friend_number: 12,
                created_at: "2026-05-15T00:00:00Z".into(),
                force_history: false,
            }],
            feed_entries: vec![online_entry("2026-05-15T00:00:00Z", "wrld_1:123", "wrld_1")],
            ..RealtimePersistenceBatch::default()
        },
    )?;
    assert_eq!(counts.affected_count, 3);
    assert_eq!(counts.game_log_affected_count, 0);

    let current = friend_current(&db, "usr_self", "usr_friend").unwrap();
    assert_eq!(current.display_name, "Friend");
    assert_eq!(current.friend_number, 12);
    let feed = feed_rows(&db, "usr_self", FeedKind::OnlineOffline);
    assert_eq!(feed[0].event_type, "Online");
    assert_eq!(feed[0].location, "wrld_1:123");

    let location_counts = write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            game_log_locations: vec![GameLogLocationEntry {
                created_at: "2026-05-15T00:00:05Z".into(),
                location: "wrld_1:123".into(),
                world_id: "wrld_1".into(),
                world_name: "World".into(),
                time: 0,
                group_name: "".into(),
            }],
            ..RealtimePersistenceBatch::default()
        },
    )?;
    assert_eq!(location_counts.affected_count, 1);
    assert_eq!(location_counts.game_log_affected_count, 1);
    Ok(())
}

#[test]
fn writes_bio_feed_rows() -> Result<(), crate::Error> {
    let dir = TestDir::new("realtime-feed-bio");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    let counts = write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            feed_entries: vec![FeedLiveEntry::Bio {
                created_at: "2026-09-18T00:00:00Z".into(),
                user_id: "usr_friend".into(),
                display_name: "Friend".into(),
                bio: "new bio".into(),
                previous_bio: "old bio".into(),
                owner_user_id: String::new(),
            }],
            ..RealtimePersistenceBatch::default()
        },
    )?;
    assert_eq!(counts.affected_count, 1);

    let feed = feed_rows(&db, "usr_self", FeedKind::Bio);
    assert_eq!(feed[0].created_at, "2026-09-18T00:00:00Z");
    assert_eq!(feed[0].display_name, "Friend");
    assert_eq!(feed[0].bio, "new bio");
    assert_eq!(feed[0].previous_bio, "old bio");
    Ok(())
}

#[test]
fn writes_remote_location_intervals_and_allows_same_location_after_closed_interval(
) -> Result<(), crate::Error> {
    let dir = TestDir::new("realtime-remote-location-interval");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    let first_location = GameLogLocationEntry {
        created_at: "2026-05-15T00:00:00Z".into(),
        location: "wrld_remote:456".into(),
        world_id: "wrld_remote".into(),
        world_name: "Remote World".into(),
        time: 0,
        group_name: "".into(),
    };

    write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            game_log_locations: vec![first_location.clone()],
            ..RealtimePersistenceBatch::default()
        },
    )?;
    let close_counts = write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            game_log_location_time_updates: vec![GameLogLocationTimeUpdate {
                created_at: first_location.created_at,
                time: 180_000,
            }],
            ..RealtimePersistenceBatch::default()
        },
    )?;
    let restart_counts = write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            game_log_locations: vec![GameLogLocationEntry {
                created_at: "2026-05-15T00:03:20Z".into(),
                ..first_location
            }],
            ..RealtimePersistenceBatch::default()
        },
    )?;

    assert_eq!(close_counts.game_log_affected_count, 1);
    assert_eq!(restart_counts.game_log_affected_count, 1);
    let rows = game_log_locations(&db, "usr_self");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].created_at, "2026-05-15T00:00:00Z");
    assert_eq!(rows[0].location, "wrld_remote:456");
    assert_eq!(rows[0].time_ms, 180_000);
    assert_eq!(rows[1].created_at, "2026-05-15T00:03:20Z");
    assert_eq!(rows[1].location, "wrld_remote:456");
    assert_eq!(rows[1].time_ms, 0);
    Ok(())
}

#[test]
fn friend_and_unfriend_feed_markers_are_skipped_not_persisted_as_feed_rows(
) -> Result<(), crate::Error> {
    let dir = TestDir::new("realtime-friend-unfriend-feed-marker");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;

    write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            friend_log_upserts: vec![FriendLogUpsert {
                target_user_id: "usr_friend".into(),
                display_name: "Friend".into(),
                trust_level: "Known".into(),
                friend_number: 1,
                created_at: "2026-05-15T00:00:00Z".into(),
                force_history: false,
            }],
            feed_entries: vec![relationship_entry("2026-05-15T00:00:00Z", false)],
            ..RealtimePersistenceBatch::default()
        },
    )?;
    assert_eq!(
        friend_history(&db, "usr_self", "usr_friend", "Friend").len(),
        1
    );

    write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            friend_log_deletes: vec![FriendLogDelete {
                target_user_id: "usr_friend".into(),
                created_at: "2026-05-15T00:00:01Z".into(),
            }],
            feed_entries: vec![relationship_entry("2026-05-15T00:00:01Z", true)],
            ..RealtimePersistenceBatch::default()
        },
    )?;
    assert!(friend_current(&db, "usr_self", "usr_friend").is_none());
    assert_eq!(
        friend_history(&db, "usr_self", "usr_friend", "Unfriend").len(),
        1
    );
    Ok(())
}

#[test]
fn force_history_false_skips_friend_history_on_update() -> Result<(), crate::Error> {
    let dir = TestDir::new("realtime-force-history-false");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;

    let upsert = |name: &str| RealtimePersistenceBatch {
        friend_log_upserts: vec![FriendLogUpsert {
            target_user_id: "usr_friend".into(),
            display_name: name.into(),
            trust_level: "Known".into(),
            friend_number: 12,
            created_at: "2026-05-15T00:00:00Z".into(),
            force_history: false,
        }],
        ..RealtimePersistenceBatch::default()
    };

    write_realtime_batch(&db, &OwnerId::new("usr_self"), &upsert("Friend"))?;
    write_realtime_batch(&db, &OwnerId::new("usr_self"), &upsert("Friend Renamed"))?;

    assert_eq!(
        friend_history(&db, "usr_self", "usr_friend", "Friend").len(),
        1
    );
    Ok(())
}

#[test]
fn display_name_change_on_update_writes_display_name_history() -> Result<(), crate::Error> {
    let dir = TestDir::new("realtime-display-name-change");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;

    let upsert = |name: &str, trust: &str| RealtimePersistenceBatch {
        friend_log_upserts: vec![FriendLogUpsert {
            target_user_id: "usr_friend".into(),
            display_name: name.into(),
            trust_level: trust.into(),
            friend_number: 12,
            created_at: "2026-05-15T00:00:00Z".into(),
            force_history: false,
        }],
        ..RealtimePersistenceBatch::default()
    };

    write_realtime_batch(&db, &OwnerId::new("usr_self"), &upsert("Friend", "Known"))?;
    write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &upsert("Friend Renamed", ""),
    )?;

    let history = friend_history(&db, "usr_self", "usr_friend", "DisplayName");
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].display_name, "Friend Renamed");
    assert_eq!(history[0].previous_display_name, "Friend");

    let current = friend_current(&db, "usr_self", "usr_friend").unwrap();
    assert_eq!(current.display_name, "Friend Renamed");
    assert_eq!(current.trust_level, "Known");
    Ok(())
}

#[test]
fn trust_change_on_update_writes_trust_history() -> Result<(), crate::Error> {
    let dir = TestDir::new("realtime-trust-change");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    let upsert = |name: &str, trust: &str, created_at: &str| RealtimePersistenceBatch {
        friend_log_upserts: vec![FriendLogUpsert {
            target_user_id: "usr_friend".into(),
            display_name: name.into(),
            trust_level: trust.into(),
            friend_number: 12,
            created_at: created_at.into(),
            force_history: false,
        }],
        ..RealtimePersistenceBatch::default()
    };

    write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &upsert("Friend", "Known User", "2026-05-15T00:00:00Z"),
    )?;
    write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &upsert("Friend", "Trusted User", "2026-05-15T00:00:01Z"),
    )?;

    let history = friend_history(&db, "usr_self", "usr_friend", "TrustLevel");
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].display_name, "Friend");
    assert_eq!(history[0].trust_level, "Trusted User");
    assert_eq!(history[0].previous_trust_level, "Known User");
    assert_eq!(history[0].friend_number, 12);
    Ok(())
}

#[test]
fn simultaneous_name_and_trust_change_writes_both_histories() -> Result<(), crate::Error> {
    let dir = TestDir::new("realtime-name-trust-change");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    let batch = |name: &str, trust: &str, created_at: &str| RealtimePersistenceBatch {
        friend_log_upserts: vec![FriendLogUpsert {
            target_user_id: "usr_friend".into(),
            display_name: name.into(),
            trust_level: trust.into(),
            friend_number: 12,
            created_at: created_at.into(),
            force_history: false,
        }],
        ..RealtimePersistenceBatch::default()
    };

    write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &batch("Old Name", "Known User", "2026-05-15T00:00:00Z"),
    )?;
    write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &batch("New Name", "Trusted User", "2026-05-15T00:00:01Z"),
    )?;

    assert_eq!(
        friend_history(&db, "usr_self", "usr_friend", "DisplayName").len(),
        1
    );
    assert_eq!(
        friend_history(&db, "usr_self", "usr_friend", "TrustLevel").len(),
        1
    );
    Ok(())
}

#[test]
fn empty_same_and_legacy_equivalent_trust_values_skip_history() -> Result<(), crate::Error> {
    let dir = TestDir::new("realtime-trust-skip");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    let batch = |trust: &str| RealtimePersistenceBatch {
        friend_log_upserts: vec![FriendLogUpsert {
            target_user_id: "usr_friend".into(),
            display_name: "Friend".into(),
            trust_level: trust.into(),
            friend_number: 12,
            created_at: "2026-05-15T00:00:00Z".into(),
            force_history: false,
        }],
        ..RealtimePersistenceBatch::default()
    };

    write_realtime_batch(&db, &OwnerId::new("usr_self"), &batch("Trusted User"))?;
    write_realtime_batch(&db, &OwnerId::new("usr_self"), &batch(""))?;
    write_realtime_batch(&db, &OwnerId::new("usr_self"), &batch("Trusted User"))?;
    write_realtime_batch(&db, &OwnerId::new("usr_self"), &batch("Veteran User"))?;

    assert!(friend_history(&db, "usr_self", "usr_friend", "TrustLevel").is_empty());
    assert_eq!(
        friend_current(&db, "usr_self", "usr_friend")
            .unwrap()
            .trust_level,
        "Veteran User"
    );
    Ok(())
}

#[test]
fn failed_trust_batch_rolls_back_current_and_history() -> Result<(), crate::Error> {
    let dir = TestDir::new("realtime-trust-rollback");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            friend_log_upserts: vec![FriendLogUpsert {
                target_user_id: "usr_friend".into(),
                display_name: "Friend".into(),
                trust_level: "Known User".into(),
                friend_number: 12,
                created_at: "2026-05-15T00:00:00Z".into(),
                force_history: false,
            }],
            ..RealtimePersistenceBatch::default()
        },
    )?;

    let result = write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            friend_log_upserts: vec![FriendLogUpsert {
                target_user_id: "usr_friend".into(),
                display_name: "Friend".into(),
                trust_level: "Trusted User".into(),
                friend_number: 12,
                created_at: "2026-05-15T00:00:01Z".into(),
                force_history: false,
            }],
            feed_entries: vec![untabled_entry("2026-05-15T00:00:01Z")],
            ..RealtimePersistenceBatch::default()
        },
    );
    assert!(result.is_err());

    assert_eq!(
        friend_current(&db, "usr_self", "usr_friend")
            .unwrap()
            .trust_level,
        "Known User"
    );
    assert!(friend_history(&db, "usr_self", "usr_friend", "TrustLevel").is_empty());
    Ok(())
}

#[test]
fn unchanged_or_unknown_display_name_skips_display_name_history() -> Result<(), crate::Error> {
    let dir = TestDir::new("realtime-display-name-skip");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;

    let upsert = |name: &str| RealtimePersistenceBatch {
        friend_log_upserts: vec![FriendLogUpsert {
            target_user_id: "usr_friend".into(),
            display_name: name.into(),
            trust_level: "Known".into(),
            friend_number: 12,
            created_at: "2026-05-15T00:00:00Z".into(),
            force_history: false,
        }],
        ..RealtimePersistenceBatch::default()
    };

    write_realtime_batch(&db, &OwnerId::new("usr_self"), &upsert(""))?;
    write_realtime_batch(&db, &OwnerId::new("usr_self"), &upsert("First Known Name"))?;
    write_realtime_batch(&db, &OwnerId::new("usr_self"), &upsert("First Known Name"))?;
    write_realtime_batch(&db, &OwnerId::new("usr_self"), &upsert(""))?;
    write_realtime_batch(&db, &OwnerId::new("usr_self"), &upsert("Unknown"))?;

    assert!(friend_history(&db, "usr_self", "usr_friend", "DisplayName").is_empty());
    assert_eq!(
        friend_current(&db, "usr_self", "usr_friend")
            .unwrap()
            .display_name,
        "First Known Name"
    );
    Ok(())
}

#[test]
fn blank_display_name_persists_unknown_not_user_id() -> Result<(), crate::Error> {
    let dir = TestDir::new("realtime-unknown-display-name");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;

    write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            friend_log_upserts: vec![FriendLogUpsert {
                target_user_id: "usr_friend".into(),
                display_name: String::new(),
                trust_level: "Known".into(),
                friend_number: 12,
                created_at: "2026-05-15T00:00:00Z".into(),
                force_history: false,
            }],
            ..RealtimePersistenceBatch::default()
        },
    )?;

    assert_eq!(
        friend_current(&db, "usr_self", "usr_friend")
            .unwrap()
            .display_name,
        "Unknown"
    );
    Ok(())
}

#[test]
fn rejects_trust_feed_without_matching_friend_log_upsert() {
    let dir = TestDir::new("realtime-unpaired-trust-feed");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3")).unwrap();

    let error = write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            feed_entries: vec![trust_level_entry("2026-05-15T00:00:00Z", 7)],
            ..RealtimePersistenceBatch::default()
        },
    )
    .unwrap_err();

    assert!(matches!(error, crate::Error::InvalidData(_)));
}

#[test]
fn rejects_display_name_feed_without_matching_friend_log_upsert() {
    let dir = TestDir::new("realtime-unpaired-display-name-feed");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3")).unwrap();

    let error = write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            feed_entries: vec![FeedLiveEntry::DisplayName {
                created_at: "2026-05-15T00:00:00Z".into(),
                user_id: "usr_friend".into(),
                display_name: "New Name".into(),
                previous_display_name: "Old Name".into(),
                friend_number: 7,
                owner_user_id: String::new(),
            }],
            ..RealtimePersistenceBatch::default()
        },
    )
    .unwrap_err();

    assert!(matches!(error, crate::Error::InvalidData(_)));
}

#[test]
fn rolls_back_friend_log_rows_when_later_feed_entry_fails() -> Result<(), crate::Error> {
    let dir = TestDir::new("realtime-rollback-feed");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;

    let error = write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            friend_log_upserts: vec![FriendLogUpsert {
                target_user_id: "usr_friend".into(),
                display_name: "Friend".into(),
                trust_level: "Known".into(),
                friend_number: 1,
                created_at: "2026-05-15T00:00:00Z".into(),
                force_history: false,
            }],
            feed_entries: vec![untabled_entry("2026-05-15T00:00:01Z")],
            ..RealtimePersistenceBatch::default()
        },
    )
    .unwrap_err();
    assert!(matches!(error, crate::Error::InvalidData(_)));

    assert_eq!(friend_current_count(&db, "usr_self"), 0);
    assert_eq!(friend_history_count(&db, "usr_self"), 0);
    Ok(())
}

#[test]
fn expiring_a_v1_notification_marks_it_seen() -> Result<(), crate::Error> {
    let dir = TestDir::new("realtime-notification-v1-expire-seen");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    let owner = OwnerId::new("usr_self");
    write_realtime_batch(
        &db,
        &owner,
        &RealtimePersistenceBatch {
            notification_v1_upserts: vec![json!({
                "id": "notif_v1",
                "createdAt": "2026-05-15T00:00:00Z",
                "type": "friendRequest",
                "senderUserId": "usr_sender",
            })],
            ..RealtimePersistenceBatch::default()
        },
    )?;

    write_realtime_batch(
        &db,
        &owner,
        &RealtimePersistenceBatch {
            notification_expirations: vec![NotificationExpiration {
                id: "notif_v1".into(),
                expired_at: "2026-05-15T01:00:00Z".into(),
            }],
            ..RealtimePersistenceBatch::default()
        },
    )?;

    let rec = notif(&db, "usr_self", "notif_v1").unwrap();
    assert!(rec.expired);
    assert!(rec.seen);
    Ok(())
}

#[test]
fn writes_notification_v1_and_v2_schema_columns() -> Result<(), crate::Error> {
    let dir = TestDir::new("realtime-notification-columns");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;

    write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            notification_v1_upserts: vec![json!({
                "id": "notif_v1",
                "createdAt": "2026-05-15T00:00:00Z",
                "type": "invite",
                "senderUserId": "usr_sender",
                "senderUsername": "Sender",
                "receiverUserId": "usr_self",
                "message": "Join me",
                "imageUrl": "https://images.example/fallback.png",
                "$isExpired": true,
                "details": {
                    "worldId": "wrld_invite",
                    "worldName": "Invite World",
                    "imageUrl": "https://images.example/details.png",
                    "inviteMessage": "Invite text",
                    "requestMessage": "Request text",
                    "responseMessage": "Response text"
                }
            })],
            notification_v2_upserts: vec![json!({
                "id": "notif_v2",
                "createdAt": "2026-05-15T00:01:00Z",
                "updatedAt": "2026-05-15T00:01:01Z",
                "expiresAt": "2026-05-16T00:01:00Z",
                "type": "friendRequest",
                "link": "https://vrchat.com/home/user/usr_sender",
                "linkText": "Open user",
                "message": "Add me",
                "title": "Friend request",
                "imageUrl": "https://images.example/v2.png",
                "seen": true,
                "senderUserId": "usr_sender_v2",
                "senderUsername": "Sender Two",
                "data": { "groupName": "Group Alpha" },
                "responses": [{ "type": "accept" }],
                "details": { "worldId": "wrld_v2", "worldName": "V2 World" }
            })],
            ..RealtimePersistenceBatch::default()
        },
    )?;

    let v1 = notif(&db, "usr_self", "notif_v1").unwrap();
    assert_eq!(v1.created_at, "2026-05-15T00:00:00Z");
    assert_eq!(v1.notification_type, "invite");
    assert_eq!(v1.sender_user_id, "usr_sender");
    assert_eq!(v1.sender_username, "Sender");
    assert_eq!(v1.receiver_user_id, "usr_self");
    assert_eq!(v1.message, "Join me");
    assert_eq!(v1.world_id, "wrld_invite");
    assert_eq!(v1.world_name, "Invite World");
    assert_eq!(v1.image_url, "https://images.example/details.png");
    assert_eq!(v1.invite_message, "Invite text");
    assert_eq!(v1.request_message, "Request text");
    assert_eq!(v1.response_message, "Response text");
    assert!(v1.expired);
    assert!(v1.seen);

    let v2 = notif(&db, "usr_self", "notif_v2").unwrap();
    assert_eq!(v2.created_at, "2026-05-15T00:01:00Z");
    assert_eq!(v2.updated_at, "2026-05-15T00:01:01Z");
    assert_eq!(v2.expires_at, "2026-05-16T00:01:00Z");
    assert_eq!(v2.notification_type, "friendRequest");
    assert_eq!(v2.link, "https://vrchat.com/home/user/usr_sender");
    assert_eq!(v2.link_text, "Open user");
    assert_eq!(v2.message, "Add me");
    assert_eq!(v2.title, "Friend request");
    assert_eq!(v2.image_url, "https://images.example/v2.png");
    assert!(v2.seen);
    assert_eq!(v2.sender_user_id, "usr_sender_v2");
    assert_eq!(v2.sender_username, "Sender Two");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&v2.data_json)?,
        json!({ "groupName": "Group Alpha" })
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&v2.responses_json)?,
        json!([{ "type": "accept" }])
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&v2.details_json)?,
        json!({ "worldId": "wrld_v2", "worldName": "V2 World" })
    );
    Ok(())
}

#[test]
fn notification_v2_update_falls_back_to_upsert_with_received_timestamp() -> Result<(), crate::Error>
{
    let dir = TestDir::new("realtime-notification-update-fallback");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;

    write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            notification_v2_updates: vec![NotificationV2Update {
                id: "notif_update".into(),
                received_at: "2026-05-15T00:02:00Z".into(),
                updates: json!({
                    "type": "invite",
                    "message": "Fallback insert",
                    "seen": true,
                    "data": { "groupName": "Inserted" },
                    "responses": [],
                    "details": { "worldId": "wrld_inserted" }
                }),
            }],
            ..RealtimePersistenceBatch::default()
        },
    )?;

    let inserted = notif(&db, "usr_self", "notif_update").unwrap();
    assert_eq!(inserted.created_at, "2026-05-15T00:02:00Z");
    assert_eq!(inserted.notification_type, "invite");
    assert_eq!(inserted.message, "Fallback insert");
    assert!(inserted.seen);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&inserted.data_json)?,
        json!({ "groupName": "Inserted" })
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&inserted.details_json)?,
        json!({ "worldId": "wrld_inserted" })
    );
    Ok(())
}

#[test]
fn notification_v2_realtime_upsert_does_not_make_seen_rows_unseen() -> Result<(), crate::Error> {
    let dir = TestDir::new("realtime-notification-seen-monotonic");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    let notification = |seen| {
        json!({
            "id": "notif_seen",
            "createdAt": "2026-07-22T00:00:00Z",
            "type": "inviteResponse",
            "seen": seen
        })
    };

    for seen in [true, false] {
        write_realtime_batch(
            &db,
            &OwnerId::new("usr_self"),
            &RealtimePersistenceBatch {
                notification_v2_upserts: vec![notification(seen)],
                ..RealtimePersistenceBatch::default()
            },
        )?;
    }

    assert!(notif(&db, "usr_self", "notif_seen").unwrap().seen);
    Ok(())
}

#[test]
fn rejects_notifications_missing_required_fields() {
    let dir = TestDir::new("realtime-invalid-notification");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3")).unwrap();

    let v1_error = write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            notification_v1_upserts: vec![json!({
                "id": "not_1",
                "createdAt": "2026-05-15T00:00:00Z",
            })],
            ..RealtimePersistenceBatch::default()
        },
    )
    .unwrap_err();
    assert!(matches!(v1_error, crate::Error::InvalidData(_)));

    let v2_error = write_realtime_batch(
        &db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            notification_v2_upserts: vec![json!({
                "id": "not_2",
                "type": "invite",
            })],
            ..RealtimePersistenceBatch::default()
        },
    )
    .unwrap_err();
    assert!(matches!(v2_error, crate::Error::InvalidData(_)));
}

fn self_profile_log_rows(db: &DatabaseService) -> Vec<(String, String, String, String)> {
    feed_rows(db, "usr_self", FeedKind::SelfProfile)
        .into_iter()
        .map(|r| (r.created_at, r.event_type, r.bio, r.previous_bio))
        .collect()
}

fn self_profile_observation(
    observed_at: &str,
    field: SelfProfileField,
    value: &str,
) -> SelfProfileObservation {
    SelfProfileObservation {
        observed_at: observed_at.to_string(),
        field,
        value: value.to_string(),
    }
}

fn write_self_profile_observations(
    db: &DatabaseService,
    observations: Vec<SelfProfileObservation>,
) {
    write_realtime_batch(
        db,
        &OwnerId::new("usr_self"),
        &RealtimePersistenceBatch {
            self_profile_observations: observations,
            ..RealtimePersistenceBatch::default()
        },
    )
    .unwrap();
}

#[test]
fn self_profile_observations_log_only_values_that_differ_from_the_latest_row() {
    let dir = TestDir::new("self-profile-changes");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3")).unwrap();

    for (observed_at, bio) in [
        ("2026-05-15T00:00:00Z", "old bio"),
        ("2026-05-16T00:00:00Z", "old bio"),
        ("2026-05-17T00:00:00Z", "new bio"),
        ("2026-05-18T00:00:00Z", "new bio"),
    ] {
        write_self_profile_observations(
            &db,
            vec![
                self_profile_observation(observed_at, SelfProfileField::Status, "join me"),
                self_profile_observation(observed_at, SelfProfileField::Bio, bio),
            ],
        );
    }

    assert_eq!(
        self_profile_log_rows(&db),
        vec![
            (
                "2026-05-15T00:00:00Z".into(),
                "status".into(),
                "join me".into(),
                "".into()
            ),
            (
                "2026-05-15T00:00:00Z".into(),
                "bio".into(),
                "old bio".into(),
                "".into()
            ),
            (
                "2026-05-17T00:00:00Z".into(),
                "bio".into(),
                "new bio".into(),
                "old bio".into()
            ),
        ]
    );
}

#[test]
fn checkpointed_avatar_wear_extends_one_log_row_and_adds_only_the_new_time(
) -> Result<(), crate::Error> {
    let dir = TestDir::new("avatar-wear-checkpoint");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    let started_at_ms = 1_790_863_200_000;
    for (time_spent, ended_after_ms) in [(60_000, 60_000), (30_000, 90_000)] {
        write_realtime_batch(
            &db,
            &OwnerId::new("usr_self"),
            &RealtimePersistenceBatch {
                avatar_time_spent_upserts: vec![AvatarTimeSpentUpsert {
                    avatar_id: "avtr_worn".into(),
                    created_at: "2026-10-01T14:00:00.000Z".into(),
                    time_spent,
                    started_at_ms,
                    ended_at_ms: started_at_ms + ended_after_ms,
                }],
                ..RealtimePersistenceBatch::default()
            },
        )?;
    }

    let wear_rows = db.with_store(|store| {
        Ok(store.scan_prefix_typed::<AvatarWearLogRecord>(
            Partition::Avatars,
            tagged_entity_prefix(AVATAR_TAG_WEAR, "usr_self"),
        )?)
    })?;
    assert_eq!(wear_rows.len(), 1);
    assert_eq!(wear_rows[0].1.started_at, "2026-10-01T14:00:00.000Z");
    assert_eq!(wear_rows[0].1.ended_at, "2026-10-01T14:01:30.000Z");
    assert_eq!(wear_rows[0].1.time_ms, 90_000);
    let history = db.with_store(|store| {
        Ok(store.scan_prefix_typed::<AvatarHistoryRecord>(
            Partition::Avatars,
            tagged_entity_prefix(AVATAR_TAG_HISTORY, "usr_self"),
        )?)
    })?;
    let worn = history
        .into_iter()
        .find(|(_, r)| r.avatar_id == "avtr_worn")
        .unwrap()
        .1;
    assert_eq!(worn.time_ms, 90_000);
    Ok(())
}
