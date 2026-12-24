use super::*;

#[test]
fn migrated_database_check_rejects_a_target_without_a_usable_database() -> Result<()> {
    let dir = TestDir::new("migrated-database");
    let target = dir.path.join("target");
    let database = target.join("VRCX-0.sqlite3");
    fs::create_dir(&target)?;
    assert!(ensure_migrated_database_present(&target).is_err());

    fs::create_dir(&database)?;
    assert!(ensure_migrated_database_present(&target).is_err());

    fs::remove_dir(&database)?;
    fs::write(&database, b"truncated")?;
    assert!(ensure_migrated_database_present(&target).is_err());
    assert!(!target.join("VRCX-0.fjall").exists());

    fs::create_dir(target.join("VRCX-0.fjall"))?;
    ensure_migrated_database_present(&target)
}
