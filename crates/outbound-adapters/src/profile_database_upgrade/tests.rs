use std::path::PathBuf;

use super::*;
use vrcx_0_persistence::migration::migration_version;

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

    fn db_path(&self) -> PathBuf {
        self.path.join("VRCX-0.sqlite3")
    }

    fn database(&self) -> DatabaseService {
        DatabaseService::new(&self.db_path()).unwrap()
    }
}

#[test]
fn stage_label_matches_the_ipc_camel_case_name() {
    assert_eq!(stage_label(DatabaseUpgradeStage::Preflight), "preflight");
    assert_eq!(
        stage_label(DatabaseUpgradeStage::LegacySchemaMigration),
        "legacySchemaMigration"
    );
    assert_eq!(stage_label(DatabaseUpgradeStage::Commit), "commit");
}

#[test]
fn sqlite_categories_use_stable_labels() {
    for (category, expected) in [
        (Some(SqliteErrorCategory::Malformed), "malformed"),
        (Some(SqliteErrorCategory::DiskFull), "disk_full"),
        (Some(SqliteErrorCategory::Locked), "locked"),
        (Some(SqliteErrorCategory::IoError), "io_error"),
        (None, "unclassified"),
    ] {
        let error = Error::Sqlite {
            message: "injected SQLite failure".into(),
            category,
        };
        assert_eq!(sqlite_category_label(&error), expected);
    }
    assert_eq!(
        sqlite_category_label(&Error::Custom("injected non-SQLite failure".into())),
        "none"
    );
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn set_version(db: &DatabaseService, version: i64) {
    write_vrcx0_schema_version(db, version).unwrap();
}

fn target_migration_version() -> i64 {
    migrations()
        .last()
        .map(|migration| migration.version)
        .unwrap_or(0)
}

fn set_migration_version_at(db_path: &std::path::Path, version: i64) {
    let store = vrcx_0_store_fjall::FjallStore::open(db_path.with_extension("fjall")).unwrap();
    store
        .put_bytes(
            vrcx_0_store_fjall::Partition::Meta,
            b"migration_version",
            &version.to_be_bytes(),
        )
        .unwrap();
}

#[test]
fn preflight_reports_current_upgrade_and_newer_spans() {
    use DatabaseUpgradePreflightStatus::{Current, NewerSchema, UpgradeRequired};

    let target = target_migration_version();
    let schema = VRCX0_SCHEMA_VERSION;
    for (schema_version, migration, expected, span) in [
        (0, target, UpgradeRequired, (0, schema)),
        (16, target, UpgradeRequired, (16, schema)),
        (schema, target, Current, (schema, schema)),
        (schema + 1, target, NewerSchema, (schema + 1, schema)),
        (schema, target + 1, NewerSchema, (target + 1, target)),
    ] {
        let dir = TestDir::new(&format!(
            "database-upgrade-preflight-{schema_version}-{migration}"
        ));
        set_migration_version_at(&dir.db_path(), migration);
        let db = dir.database();
        if schema_version > 0 {
            set_version(&db, schema_version);
        }

        let preflight = database_upgrade_preflight(&db).unwrap();

        assert_eq!(preflight.status, expected);
        assert_eq!((preflight.from_version, preflight.to_version), span);
    }
}

#[test]
fn preflight_ignores_the_upstream_schema_version() {
    let dir = TestDir::new("database-upgrade-preflight-upstream-line");
    let db = dir.database();
    write_upstream_schema_version(&db, VRCX0_SCHEMA_VERSION + 1).unwrap();

    let preflight = database_upgrade_preflight(&db).unwrap();

    assert_eq!(
        preflight.status,
        DatabaseUpgradePreflightStatus::UpgradeRequired
    );
}

#[test]
fn upgrades_every_supported_old_version_span_and_is_idempotent() {
    for version in [0, 15, 16, 17] {
        let dir = TestDir::new(&format!("database-upgrade-span-{version}"));
        let db = dir.database();
        if version > 0 {
            set_version(&db, version);
        }

        let upgraded = run_database_upgrade(&db);

        assert_eq!(upgraded.status, DatabaseUpgradeRunStatus::Upgraded);
        assert_eq!(upgraded.from_version, version);
        assert_eq!(upgraded.to_version, VRCX0_SCHEMA_VERSION);
        assert_eq!(migration_version(&db).unwrap(), target_migration_version());
        assert_eq!(
            read_vrcx0_schema_version(&db).unwrap(),
            VRCX0_SCHEMA_VERSION
        );
        assert_eq!(
            read_upstream_schema_version(&db).unwrap(),
            UPSTREAM_CLEANUP_SCHEMA_VERSION
        );
        for (key, _) in ONE_TIME_DATA_REPAIRS {
            assert_eq!(
                vrcx_0_persistence::config::get_string(&db, key, "").unwrap(),
                "1"
            );
        }

        let repeated = run_database_upgrade(&db);
        assert_eq!(repeated.status, DatabaseUpgradeRunStatus::Current);
        assert_eq!(repeated.from_version, VRCX0_SCHEMA_VERSION);
    }
}

#[test]
fn reports_determinate_work_copy_progress_and_indeterminate_schema_stages() {
    let dir = TestDir::new("database-upgrade-progress");
    let db = dir.database();
    set_version(&db, 17);
    let mut progress = Vec::new();

    let result = run_database_upgrade_with_progress(&db, |snapshot| progress.push(snapshot));

    assert_eq!(result.status, DatabaseUpgradeRunStatus::Upgraded);
    assert!(progress.iter().any(|snapshot| {
        snapshot.stage == DatabaseUpgradeStage::CreateWorkCopy
            && snapshot.total_units.is_some_and(|total| total > 0)
            && snapshot.completed_units == snapshot.total_units
    }));
    assert!(progress.iter().any(|snapshot| {
        snapshot.stage == DatabaseUpgradeStage::NotificationPerformanceIndexes
            && snapshot.total_units.is_none()
    }));
}

#[test]
fn legacy_upgrade_repairs_rows_that_match_old_cleanup_rules() {
    use vrcx_0_store_fjall::{FjallStore, FriendLogEventRecord, FriendsRepo};

    let dir = TestDir::new("database-upgrade-repairs-legacy-rows");
    let fjall_path = dir.db_path().with_extension("fjall");
    {
        let store = FjallStore::open(&fjall_path).unwrap();
        let repo = FriendsRepo::new(&store);
        repo.append_history(
            "usr_test",
            FriendLogEventRecord {
                seq: 1,
                created_at: "2026-01-01T00:00:00Z".into(),
                created_at_ms: 1767225600000,
                event_type: "TrustLevel".into(),
                user_id: "usr_glitch".into(),
                trust_level: "Veteran User".into(),
                previous_trust_level: "Trusted User".into(),
                ..FriendLogEventRecord::default()
            },
        )
        .unwrap();
        repo.append_history(
            "usr_test",
            FriendLogEventRecord {
                seq: 2,
                created_at: "2026-01-01T00:00:00Z".into(),
                created_at_ms: 1767225600000,
                event_type: "CancelFriendRequst".into(),
                user_id: "usr_typo".into(),
                ..FriendLogEventRecord::default()
            },
        )
        .unwrap();
    }

    let db = dir.database();
    write_upstream_schema_version(&db, 15).unwrap();
    let result = run_database_upgrade(&db);
    assert_eq!(result.status, DatabaseUpgradeRunStatus::Upgraded);
    assert_eq!(
        read_upstream_schema_version(&db).unwrap(),
        UPSTREAM_CLEANUP_SCHEMA_VERSION
    );
    drop(db);

    let store = FjallStore::open(&fjall_path).unwrap();
    let events = store
        .scan_prefix_typed::<FriendLogEventRecord>(
            vrcx_0_store_fjall::Partition::Friends,
            vrcx_0_store_fjall::keys::tagged_ts_prefix(b'h', "usr_test"),
        )
        .unwrap();
    assert!(!events.iter().any(|(_, r)| r.user_id == "usr_glitch"));
    let typo = events
        .iter()
        .find(|(_, r)| r.user_id == "usr_typo")
        .expect("usr_typo record");
    assert_eq!(typo.1.event_type, "CancelFriendRequest");
}

#[test]
fn upstream_import_carries_the_hmd_position_and_timeout_over_once() {
    let config =
        |db: &DatabaseService, key: &str| vrcx_0_persistence::config::get_raw(db, key).unwrap();
    for (position, timeout, expected_position, expected_timeout) in [
        ("topRight", "60000", Some("top"), Some("30000")),
        ("centerLeft", "0", Some("center"), None),
        ("bottom", "8000", Some("bottom"), Some("8000")),
        ("topCenter", "abc", Some("top"), None),
        ("", "1500", None, Some("1500")),
    ] {
        let dir = TestDir::new("database-upgrade-upstream-hmd-notifications");
        let db = dir.database();
        write_upstream_schema_version(&db, 17).unwrap();
        vrcx_0_persistence::config::set_string(&db, "VRCX_notificationPosition", position).unwrap();
        vrcx_0_persistence::config::set_string(&db, "VRCX_notificationTimeout", timeout).unwrap();

        assert_eq!(
            run_database_upgrade(&db).status,
            DatabaseUpgradeRunStatus::Upgraded
        );
        assert_eq!(
            config(&db, "hmdNotificationPosition").as_deref(),
            expected_position
        );
        assert_eq!(
            config(&db, "hmdNotificationTimeout").as_deref(),
            expected_timeout
        );
    }

    let dir = TestDir::new("database-upgrade-own-database-hmd-notifications");
    let db = dir.database();
    write_upstream_schema_version(&db, 17).unwrap();
    set_version(&db, VRCX0_SCHEMA_VERSION - 1);
    vrcx_0_persistence::config::set_string(&db, "VRCX_notificationPosition", "topLeft").unwrap();
    vrcx_0_persistence::config::set_string(&db, "VRCX_notificationTimeout", "8000").unwrap();

    assert_eq!(
        run_database_upgrade(&db).status,
        DatabaseUpgradeRunStatus::Upgraded
    );
    assert_eq!(config(&db, "hmdNotificationPosition"), None);
    assert_eq!(config(&db, "hmdNotificationTimeout"), None);
}

#[test]
fn upstream_import_keeps_hmd_settings_that_are_already_saved() {
    let dir = TestDir::new("database-upgrade-upstream-hmd-notifications-saved");
    let db = dir.database();
    write_upstream_schema_version(&db, 17).unwrap();
    vrcx_0_persistence::config::set_string(&db, "VRCX_notificationPosition", "topLeft").unwrap();
    vrcx_0_persistence::config::set_string(&db, "VRCX_notificationTimeout", "8000").unwrap();
    vrcx_0_persistence::config::set_string(&db, "hmdNotificationPosition", "center").unwrap();
    vrcx_0_persistence::config::set_string(&db, "hmdNotificationTimeout", "4000").unwrap();

    run_database_upgrade(&db);

    assert_eq!(
        vrcx_0_persistence::config::get_raw(&db, "hmdNotificationPosition")
            .unwrap()
            .as_deref(),
        Some("center")
    );
    assert_eq!(
        vrcx_0_persistence::config::get_raw(&db, "hmdNotificationTimeout")
            .unwrap()
            .as_deref(),
        Some("4000")
    );
}

#[test]
fn preserves_failed_work_copy_and_blocks_reentry() {
    let dir = TestDir::new("database-upgrade-failed-copy");
    let db = dir.database();
    set_version(&db, 17);
    write_upstream_schema_version(&db, 17).unwrap();
    db.begin_upgrade_with_progress(
        17,
        VRCX0_SCHEMA_VERSION,
        None,
        Some("repairData"),
        Some("injected"),
        |_, _| {},
    )
    .unwrap();
    db.fail_upgrade("injected upgrade failure".into()).unwrap();

    let failed_upgrade = db
        .get_failed_upgrade()
        .unwrap()
        .expect("failed upgrade status");
    assert_eq!(failed_upgrade.operation.as_deref(), Some("injected"));
    assert!(std::path::Path::new(&failed_upgrade.work_db_path).exists());
    assert!(db.is_main_mode());
    assert_eq!(read_vrcx0_schema_version(&db).unwrap(), 17);

    let blocked = run_database_upgrade(&db);
    assert_eq!(blocked.status, DatabaseUpgradeRunStatus::Blocked);
    assert_eq!(blocked.from_version, 17);
    assert_eq!(blocked.to_version, VRCX0_SCHEMA_VERSION);
}

#[test]
fn refuses_to_modify_a_newer_schema() {
    let dir = TestDir::new("database-upgrade-newer-schema");
    let db = dir.database();
    set_version(&db, VRCX0_SCHEMA_VERSION + 1);

    let result = run_database_upgrade(&db);

    assert_eq!(result.status, DatabaseUpgradeRunStatus::NewerSchema);
    assert_eq!(
        read_vrcx0_schema_version(&db).unwrap(),
        VRCX0_SCHEMA_VERSION + 1
    );
    assert!(db.get_failed_upgrade().unwrap().is_none());
}

#[test]
fn preflight_reports_pending_one_time_repairs_until_they_complete() {
    let dir = TestDir::new("database-upgrade-repair-pending");
    set_migration_version_at(&dir.db_path(), target_migration_version());
    let db = dir.database();
    set_version(&db, VRCX0_SCHEMA_VERSION);
    ensure_required_database_schema(&db).unwrap();

    let before = database_upgrade_preflight(&db).unwrap();
    assert_eq!(before.status, DatabaseUpgradePreflightStatus::Current);
    assert!(before.repair_pending);

    let mut stages = Vec::new();
    let result = run_database_upgrade_with_progress(&db, |progress| stages.push(progress.stage));
    assert_eq!(result.status, DatabaseUpgradeRunStatus::Current);
    assert!(stages.contains(&DatabaseUpgradeStage::RepairData));

    assert!(!database_upgrade_preflight(&db).unwrap().repair_pending);
    let mut rerun_stages = Vec::new();
    run_database_upgrade_with_progress(&db, |progress| rerun_stages.push(progress.stage));
    assert!(!rerun_stages.contains(&DatabaseUpgradeStage::RepairData));
}

#[test]
fn one_time_repair_marks_expired_legacy_notifications_seen() {
    use vrcx_0_store_fjall::{FjallStore, NotificationRecord, NotificationsRepo};

    let dir = TestDir::new("database-upgrade-expired-notification-repair");
    let db_path = dir.db_path();
    let fjall_path = db_path.with_extension("fjall");
    set_migration_version_at(&db_path, target_migration_version());
    {
        let store = FjallStore::open(&fjall_path).unwrap();
        NotificationsRepo::new(&store)
            .upsert(
                "usrself",
                NotificationRecord {
                    id: "expired".into(),
                    created_at: "2026-08-20T10:00:00Z".into(),
                    notification_type: "friendRequest".into(),
                    expired: true,
                    seen: false,
                    ..NotificationRecord::default()
                },
            )
            .unwrap();
    }

    let db = dir.database();
    set_version(&db, VRCX0_SCHEMA_VERSION);
    ensure_required_database_schema(&db).unwrap();
    run_database_upgrade(&db);
    drop(db);

    let store = FjallStore::open(&fjall_path).unwrap();
    let rec = NotificationsRepo::new(&store)
        .get("usrself", "expired")
        .unwrap()
        .expect("expired notification");
    assert!(rec.seen);
}

#[test]
fn one_time_repair_respects_completed_marker() {
    let dir = TestDir::new("database-upgrade-repair-skipped");
    set_migration_version_at(&dir.db_path(), target_migration_version());
    let db = dir.database();
    set_version(&db, VRCX0_SCHEMA_VERSION);
    vrcx_0_persistence::config::set_string(&db, COPRESENCE_DURATION_REPAIR_KEY, "1").unwrap();

    let skipped = run_database_upgrade(&db);

    assert_eq!(skipped.status, DatabaseUpgradeRunStatus::Current);
    assert!(skipped.repair_warning.is_none());
    assert_eq!(
        vrcx_0_persistence::config::get_string(&db, COPRESENCE_DURATION_REPAIR_KEY, "").unwrap(),
        "1"
    );
}
