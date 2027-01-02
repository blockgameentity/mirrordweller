use super::*;
use crate::database::DatabaseService;
use crate::Error;
use vrcx_0_store_fjall::{FjallStore, Partition};

struct TestDir {
    path: std::path::PathBuf,
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn test_db(name: &str) -> (TestDir, DatabaseService) {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("vrcx0-migration-{name}-{nonce}"));
    std::fs::create_dir_all(&path).unwrap();
    let db = DatabaseService::new(&path.join("test.sqlite3")).unwrap();
    (TestDir { path }, db)
}

fn set_migration_version(db: &DatabaseService, version: i64) {
    db.with_store(|store| {
        store.put_bytes(
            Partition::Meta,
            b"migration_version",
            &version.to_be_bytes(),
        )?;
        Ok(())
    })
    .unwrap();
}

fn marker_key(name: &str) -> Vec<u8> {
    format!("test_marker:{name}").into_bytes()
}

fn marker_exists(db: &DatabaseService, name: &str) -> bool {
    db.with_store(|store| {
        Ok(store
            .get_bytes(Partition::Meta, &marker_key(name))?
            .is_some())
    })
    .unwrap()
}

fn create_marker(version: i64) -> Migration {
    Migration::new(version, "create marker").step(move |store: &FjallStore| {
        store.put_bytes(
            Partition::Meta,
            &marker_key(&format!("marker_{version}")),
            b"1",
        )?;
        Ok(())
    })
}

#[test]
fn applies_pending_migrations_and_advances_version() {
    let (_dir, db) = test_db("apply");

    let report = run(&db, &[create_marker(1), create_marker(2)], &NoopProgress).unwrap();

    assert_eq!(report.from_version, 0);
    assert_eq!(report.to_version, 2);
    assert_eq!(report.applied, vec![1, 2]);
    assert!(marker_exists(&db, "marker_1"));
    assert!(marker_exists(&db, "marker_2"));
    assert_eq!(migration_version(&db).unwrap(), 2);
}

#[test]
fn skips_migrations_at_or_below_current_version() {
    let (_dir, db) = test_db("skip");
    set_migration_version(&db, 1);

    let report = run(&db, &[create_marker(1), create_marker(2)], &NoopProgress).unwrap();

    assert_eq!(report.applied, vec![2]);
    assert!(!marker_exists(&db, "marker_1"));
    assert!(marker_exists(&db, "marker_2"));
}

#[test]
fn rerunning_is_a_noop() {
    let (_dir, db) = test_db("noop");
    let migrations = || vec![create_marker(1)];

    run(&db, &migrations(), &NoopProgress).unwrap();
    let second = run(&db, &migrations(), &NoopProgress).unwrap();

    assert!(second.applied.is_empty());
    assert_eq!(second.to_version, 1);
}

#[test]
fn failed_step_keeps_previous_version() {
    let (_dir, db) = test_db("rollback");

    let broken = create_marker(1).step(|_store| Err(Error::Database("step failed".into())));

    let error = run(&db, &[broken], &NoopProgress).unwrap_err();

    assert!(matches!(error, Error::Database(_)));
    assert_eq!(migration_version(&db).unwrap(), 0);
}

#[test]
fn failed_verify_keeps_previous_version() {
    let (_dir, db) = test_db("verify");

    let migration =
        create_marker(1).verify(|_store| Err(Error::Database("verification failed".into())));

    let error = run(&db, &[migration], &NoopProgress).unwrap_err();

    assert!(matches!(error, Error::Database(_)));
    assert_eq!(migration_version(&db).unwrap(), 0);
}

#[test]
fn stops_at_first_failure_and_keeps_earlier_versions() {
    let (_dir, db) = test_db("stop");

    let error = run(
        &db,
        &[
            create_marker(1),
            Migration::new(2, "broken").step(|_store| Err(Error::Database("boom".into()))),
            create_marker(3),
        ],
        &NoopProgress,
    )
    .unwrap_err();

    assert!(matches!(error, Error::Database(_)));
    assert!(marker_exists(&db, "marker_1"));
    assert!(!marker_exists(&db, "marker_3"));
    assert_eq!(migration_version(&db).unwrap(), 1);
}

#[test]
fn runs_inside_an_upgrade_work_copy() {
    let (_dir, db) = test_db("work-copy");
    crate::write_vrcx0_schema_version(&db, crate::VRCX0_SCHEMA_VERSION).unwrap();
    db.begin_upgrade_with_progress(
        crate::VRCX0_SCHEMA_VERSION,
        crate::VRCX0_SCHEMA_VERSION,
        None,
        None,
        None,
        |_, _| {},
    )
    .unwrap();

    run(&db, &[create_marker(1)], &NoopProgress).unwrap();

    assert!(marker_exists(&db, "marker_1"));
    assert_eq!(migration_version(&db).unwrap(), 1);

    db.commit_upgrade().unwrap();

    assert!(marker_exists(&db, "marker_1"));
    assert_eq!(migration_version(&db).unwrap(), 1);
}

#[test]
fn preview_reports_pending_without_touching_the_database() {
    let (_dir, db) = test_db("preview");

    let result = preview(&db, &[create_marker(1), create_marker(2)]).unwrap();

    assert_eq!(result.status, PreviewStatus::Pending);
    assert_eq!(result.current_version, 0);
    assert_eq!(result.target_version, 2);
    assert_eq!(
        result
            .pending
            .iter()
            .map(|entry| entry.version)
            .collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert!(!marker_exists(&db, "marker_1"));
}

#[test]
fn preview_detects_newer_schema() {
    let (_dir, db) = test_db("newer");
    set_migration_version(&db, 30);

    let result = preview(&db, &[create_marker(1)]).unwrap();

    assert_eq!(result.status, PreviewStatus::NewerSchema);
    assert!(result.pending.is_empty());
}

#[test]
fn run_rejects_a_database_newer_than_the_list() {
    let (_dir, db) = test_db("newer-run");
    set_migration_version(&db, 30);

    let error = run(&db, &[create_marker(1)], &NoopProgress).unwrap_err();

    assert!(matches!(error, Error::Database(_)));
    assert_eq!(migration_version(&db).unwrap(), 30);
}

#[test]
fn rejects_migration_versions_below_one() {
    let (_dir, db) = test_db("below-one");

    for list in [
        vec![create_marker(0), create_marker(1)],
        vec![create_marker(-1)],
    ] {
        assert!(matches!(
            run(&db, &list, &NoopProgress).unwrap_err(),
            Error::Database(_)
        ));
        assert!(matches!(
            preview(&db, &list).unwrap_err(),
            Error::Database(_)
        ));
    }
    assert!(!marker_exists(&db, "marker_1"));
}

#[test]
fn rejects_unordered_migration_list() {
    let (_dir, db) = test_db("unordered");

    let error = preview(&db, &[create_marker(2), create_marker(1)]).unwrap_err();

    assert!(matches!(error, Error::Database(_)));
}
