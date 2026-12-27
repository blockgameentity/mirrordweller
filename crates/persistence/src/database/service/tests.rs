use super::upgrade::status_temporary_path;
use super::*;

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

fn put_config(db: &DatabaseService, key: &str, value: &str) -> Result<(), Error> {
    db.with_store(|store| {
        vrcx_0_store_fjall::ConfigRepo::new(store).set_string(key, value)?;
        Ok(())
    })
}

fn get_config(db: &DatabaseService, key: &str) -> Result<String, Error> {
    db.with_store(|store| {
        Ok(vrcx_0_store_fjall::ConfigRepo::new(store).get_string(key, "")?)
    })
}

#[test]
fn derives_fjall_dir_from_db_path_and_round_trips_data() -> Result<(), Error> {
    let dir = TestDir::new("fjall-round-trip");
    let db_path = dir.path.join("VRCX-0.sqlite3");
    {
        let db = DatabaseService::new(&db_path)?;
        assert_eq!(db.db_path(), db_path.as_path());
        assert_eq!(db.fjall_path(), dir.path.join("VRCX-0.fjall").as_path());
        put_config(&db, "greeting", "hello")?;
    }
    let reopened = DatabaseService::new(&db_path)?;
    assert_eq!(get_config(&reopened, "greeting")?, "hello");
    Ok(())
}

#[test]
fn auto_migrates_legacy_sqlite_file_on_startup_once() -> Result<(), Error> {
    let dir = TestDir::new("auto-sqlite-migration");
    let db_path = dir.path.join("VRCX-0.sqlite3");
    {
        let conn = rusqlite::Connection::open(&db_path).expect("create sqlite fixture");
        conn.execute_batch(
            "CREATE TABLE configs (key TEXT PRIMARY KEY, value TEXT);
             INSERT INTO configs (key, value) VALUES ('config:vrcx_auto_migrated_key', 'from-sqlite');",
        )
        .expect("seed sqlite fixture");
    }

    let db = DatabaseService::new(&db_path)?;
    assert_eq!(
        crate::config::get_string(&db, "auto_migrated_key", "")?,
        "from-sqlite"
    );
    crate::config::set_string(&db, "auto_migrated_key", "updated-in-fjall")?;
    drop(db);

    // Reopening must be idempotent and NOT overwrite Fjall with stale SQLite data.
    let reopened = DatabaseService::new(&db_path)?;
    assert_eq!(
        crate::config::get_string(&reopened, "auto_migrated_key", "")?,
        "updated-in-fjall"
    );
    drop(reopened);

    // A data folder that was moved keeps what the app wrote since.
    let moved = TestDir::new("auto-sqlite-migration-moved");
    for name in ["VRCX-0.sqlite3", "VRCX-0.fjall"] {
        std::fs::rename(dir.path.join(name), moved.path.join(name)).expect("move the data folder");
    }
    let elsewhere = DatabaseService::new(&moved.path.join("VRCX-0.sqlite3"))?;
    assert_eq!(
        crate::config::get_string(&elsewhere, "auto_migrated_key", "")?,
        "updated-in-fjall"
    );
    Ok(())
}

#[test]
fn profile_backup_vacuum_into_exports_archive_and_replaces_existing_destination(
) -> Result<(), Error> {
    let dir = TestDir::new("profile-backup-vacuum");
    let db_path = dir.path.join("VRCX-0.sqlite3");
    let snapshot_path = dir.path.join("snapshot.tar.zst");
    let db = DatabaseService::new(&db_path)?;
    put_config(&db, "snapshot_item", "complete")?;
    fs::write(&snapshot_path, b"replace me")?;

    db.vacuum_into(&snapshot_path)?;

    assert!(snapshot_path.is_file());
    let restore_dir = dir.path.join("restored.fjall");
    vrcx_0_store_fjall::FjallStore::restore_archive(&snapshot_path, &restore_dir)?;
    let restored = vrcx_0_store_fjall::FjallStore::open(&restore_dir)?;
    assert_eq!(
        vrcx_0_store_fjall::ConfigRepo::new(&restored).get_string("snapshot_item", "")?,
        "complete"
    );
    Ok(())
}

#[test]
fn profile_backup_vacuum_into_rejects_upgrade_mode() -> Result<(), Error> {
    let dir = TestDir::new("profile-backup-upgrade-mode");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    put_config(&db, "config:vrcx_0_databaseversion", "18")?;
    db.begin_upgrade(18, 18)?;

    let result = db.vacuum_into(&dir.path.join("snapshot.tar.zst"));

    assert!(result.is_err());
    db.fail_upgrade("test complete".into())?;
    Ok(())
}

#[test]
fn data_dir_migration_freeze_closes_and_abort_reopens_main_database() -> Result<(), Error> {
    let dir = TestDir::new("data-dir-migration-freeze");
    let db_path = dir.path.join("VRCX-0.sqlite3");
    let db = DatabaseService::new(&db_path)?;
    put_config(&db, "migration_item", "before-freeze")?;

    let frozen = db.freeze_for_migration()?;

    assert_eq!(
        frozen.db_path,
        db.db_path().with_extension("fjall.migration-snapshot")
    );
    assert!(frozen.db_bytes > 0);
    assert!(!db.is_main_mode());
    assert!(get_config(&db, "migration_item").is_err());

    db.reopen_after_migration_abort()?;

    assert!(db.is_main_mode());
    assert_eq!(get_config(&db, "migration_item")?, "before-freeze");
    put_config(&db, "migration_item", "after-reopen")?;
    assert_eq!(get_config(&db, "migration_item")?, "after-reopen");
    Ok(())
}

#[test]
fn data_dir_migration_freeze_rejects_upgrade_without_changing_mode() -> Result<(), Error> {
    let dir = TestDir::new("data-dir-migration-upgrade-mode");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    put_config(&db, "config:vrcx_0_databaseversion", "18")?;
    db.begin_upgrade(18, 18)?;

    assert!(db.freeze_for_migration().is_err());
    assert!(!db.is_main_mode());
    put_config(&db, "upgrade-session", "active")?;
    db.fail_upgrade("test complete".into())?;
    assert!(db.is_main_mode());
    Ok(())
}

#[test]
fn checkpoint_methods_succeed_in_main_mode() -> Result<(), Error> {
    let dir = TestDir::new("fjall-checkpoint-modes");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    put_config(&db, "checkpoint_item", "ok")?;

    db.checkpoint_wal()?;
    assert!(db.checkpoint_wal_passive()?.is_complete());
    assert!(db.truncate_wal()?.is_complete());
    Ok(())
}

#[test]
fn discarding_failed_upgrade_preserves_main_database_and_allows_retry() -> Result<(), Error> {
    let dir = TestDir::new("database-upgrade-discard-failed");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    put_config(&db, "recovery_item", "original")?;
    db.begin_upgrade(17, 18)?;
    put_config(&db, "recovery_item", "upgraded")?;
    db.fail_upgrade("injected failure".into())?;

    let failed = db.get_failed_upgrade()?.expect("failed upgrade status");
    assert!(Path::new(&failed.work_db_path).exists());

    db.discard_failed_upgrade()?;

    assert!(db.get_failed_upgrade()?.is_none());
    assert!(!dir.path.join("db-upgrade").exists());
    assert_eq!(get_config(&db, "recovery_item")?, "original");

    db.begin_upgrade(17, 18)?;
    db.fail_upgrade("test cleanup".into())?;
    Ok(())
}

#[test]
fn set_upgrade_context_persists_the_in_flight_operation_for_diagnosing_a_crash() -> Result<(), Error>
{
    let dir = TestDir::new("database-upgrade-stage-crash");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    db.begin_upgrade(17, 18)?;

    db.set_upgrade_context(
        "legacySchemaMigration",
        "database_maintenance_run:fixNegativeGPS",
    )?;

    let blocked = db.get_failed_upgrade()?.expect("unfinished upgrade status");
    assert_eq!(blocked.stage.as_deref(), Some("legacySchemaMigration"));
    assert_eq!(
        blocked.operation.as_deref(),
        Some("database_maintenance_run:fixNegativeGPS")
    );
    let reason = blocked.reason.expect("reason for the unfinished upgrade");
    assert!(
        reason.contains("during 'legacySchemaMigration'"),
        "{reason}"
    );

    db.fail_upgrade("test cleanup".into())?;
    Ok(())
}

#[test]
fn get_failed_upgrade_reports_no_stage_when_the_process_died_before_the_first_stage(
) -> Result<(), Error> {
    let dir = TestDir::new("database-upgrade-stage-missing");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    db.begin_upgrade(17, 18)?;

    let blocked = db.get_failed_upgrade()?.expect("unfinished upgrade status");
    assert_eq!(blocked.stage, None);
    let reason = blocked.reason.expect("reason for the unfinished upgrade");
    assert!(
        reason.contains("before its first stage finished"),
        "{reason}"
    );

    db.fail_upgrade("test cleanup".into())?;
    Ok(())
}

#[test]
fn set_upgrade_context_fails_when_no_upgrade_is_running() -> Result<(), Error> {
    let dir = TestDir::new("database-upgrade-stage-no-session");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;

    assert!(db
        .set_upgrade_context("preflight", "database_upgrade_preflight")
        .is_err());
    Ok(())
}

#[test]
fn fresh_database_archives_the_main_database_and_failed_work_copy() -> Result<(), Error> {
    let dir = TestDir::new("database-upgrade-fresh-start");
    let db_path = dir.path.join("VRCX-0.sqlite3");
    let db = DatabaseService::new(&db_path)?;
    put_config(&db, "recovery_item", "original")?;
    db.begin_upgrade(17, 18)?;
    db.fail_upgrade("injected failure".into())?;

    let recovery_dir = db.archive_main_database_and_create_fresh_database()?;

    assert!(db.is_main_mode());
    assert!(db.fjall_path().is_dir());
    assert!(recovery_dir.join("VRCX-0.fjall").is_dir());
    assert!(recovery_dir.join("db-upgrade").is_dir());
    assert!(db.get_failed_upgrade()?.is_none());
    assert_eq!(get_config(&db, "recovery_item")?, "");
    let archived = vrcx_0_store_fjall::FjallStore::open(&recovery_dir.join("VRCX-0.fjall"))?;
    assert_eq!(
        vrcx_0_store_fjall::ConfigRepo::new(&archived).get_string("recovery_item", "")?,
        "original"
    );
    Ok(())
}

#[test]
fn fresh_database_can_recover_while_the_database_service_is_closed() -> Result<(), Error> {
    let dir = TestDir::new("database-upgrade-fresh-start-closed");
    let db_path = dir.path.join("VRCX-0.sqlite3");
    let db = DatabaseService::new(&db_path)?;
    put_config(&db, "recovery_item", "original")?;
    db.freeze_for_migration()?;

    let recovery_dir = db.archive_main_database_and_create_fresh_database()?;

    assert!(db.is_main_mode());
    assert!(recovery_dir.join("VRCX-0.fjall").is_dir());
    assert_eq!(get_config(&db, "recovery_item")?, "");
    Ok(())
}

#[test]
fn status_reader_recovers_a_synced_temporary_journal() -> Result<(), Error> {
    let dir = TestDir::new("database-upgrade-temporary-status");
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    db.begin_upgrade_with_progress(
        17,
        18,
        Some("2.23.0"),
        Some("createWorkCopy"),
        Some("begin_upgrade_with_progress"),
        |_, _| {},
    )?;
    let active_path = db.active_status_path();
    let temporary_path = status_temporary_path(&active_path)?;
    fs::rename(&active_path, &temporary_path)?;

    let status = db.get_failed_upgrade()?.expect("temporary active status");

    assert_eq!(status.from_version, 17);
    assert_eq!(status.to_version, 18);
    assert_eq!(status.app_version.as_deref(), Some("2.23.0"));
    assert_eq!(status.stage.as_deref(), Some("createWorkCopy"));
    assert_eq!(
        status.operation.as_deref(),
        Some("begin_upgrade_with_progress")
    );
    assert!(Path::new(&status.work_db_path).exists());
    db.fail_upgrade("test complete".into())?;
    Ok(())
}
