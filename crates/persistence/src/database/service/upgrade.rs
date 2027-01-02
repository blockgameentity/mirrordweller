use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Utc;
use vrcx_0_store_fjall::FjallStore;

use crate::Error;

use super::{
    open_fjall_store, DatabaseMode, DatabaseService, DatabaseUpgradeStatus, UpgradeSession,
};

impl DatabaseService {
    #[cfg(test)]
    pub fn begin_upgrade(&self, from_version: i64, to_version: i64) -> Result<(), Error> {
        self.begin_upgrade_with_progress(from_version, to_version, None, None, None, |_, _| {})
    }

    pub fn begin_upgrade_with_progress(
        &self,
        from_version: i64,
        to_version: i64,
        app_version: Option<&str>,
        stage: Option<&str>,
        operation: Option<&str>,
        mut on_progress: impl FnMut(u64, u64),
    ) -> Result<(), Error> {
        let mut inner = self
            .inner
            .write()
            .map_err(|e| Error::Database(e.to_string()))?;

        let main = match &*inner {
            DatabaseMode::Main(store) => Arc::clone(store),
            DatabaseMode::Upgrade(_) => {
                return Err(Error::Database(
                    "A database upgrade is already running.".into(),
                ));
            }
            DatabaseMode::Closed => {
                return Err(Error::Database(
                    "Database connection is temporarily unavailable.".into(),
                ));
            }
        };

        if let Some(status) = self.get_failed_upgrade()? {
            return Err(Error::Database(format!(
                "A previous database upgrade did not finish. Work database: {}",
                status.work_db_path
            )));
        }

        self.remove_upgrade_dir()?;
        fs::create_dir_all(&self.upgrade_dir)?;

        let archive_path = self.upgrade_dir.join("work-snapshot.tar.zst");
        main.export_archive(&archive_path)?;
        on_progress(1, 2);

        let work_dir = self.work_db_path(from_version, to_version);
        FjallStore::restore_archive(&archive_path, &work_dir)?;
        let _ = fs::remove_file(&archive_path);
        on_progress(2, 2);

        let work_store = open_fjall_store(&work_dir)?;
        let status = DatabaseUpgradeStatus {
            from_version,
            to_version,
            work_db_path: work_dir.to_string_lossy().into_owned(),
            started_at: Utc::now().to_rfc3339(),
            app_version: app_version.map(str::to_owned),
            stage: stage.map(str::to_owned),
            operation: operation.map(str::to_owned),
            failed_at: None,
            reason: None,
        };

        self.write_status(&self.active_status_path(), &status)?;
        *inner = DatabaseMode::Upgrade(UpgradeSession {
            store: work_store,
            status,
        });
        Ok(())
    }

    pub fn set_upgrade_context(&self, stage: &str, operation: &str) -> Result<(), Error> {
        let status = {
            let mut inner = self
                .inner
                .write()
                .map_err(|e| Error::Database(e.to_string()))?;
            let DatabaseMode::Upgrade(session) = &mut *inner else {
                return Err(Error::Database("No database upgrade is running.".into()));
            };
            session.status.stage = Some(stage.to_string());
            session.status.operation = Some(operation.to_string());
            session.status.clone()
        };
        self.write_status(&self.active_status_path(), &status)
    }

    pub fn commit_upgrade(&self) -> Result<(), Error> {
        let mut inner = self
            .inner
            .write()
            .map_err(|e| Error::Database(e.to_string()))?;

        let status = match &*inner {
            DatabaseMode::Upgrade(session) => session.status.clone(),
            _ => return Err(Error::Database("No database upgrade is running.".into())),
        };

        if let DatabaseMode::Upgrade(session) = &*inner {
            ensure_upgrade_version_written(&session.store, status.to_version)?;
            session.store.checkpoint()?;
        }

        let session = match std::mem::replace(&mut *inner, DatabaseMode::Closed) {
            DatabaseMode::Upgrade(session) => session,
            _ => unreachable!(),
        };
        let work_dir = PathBuf::from(&session.status.work_db_path);
        drop(session);

        let pre_upgrade_dir = pre_upgrade_database_path(&self.upgrade_dir);
        if let Err(error) = replace_dir(&work_dir, &self.fjall_path, &pre_upgrade_dir) {
            if self.fjall_path.exists() {
                if let Ok(store) = open_fjall_store(&self.fjall_path) {
                    *inner = DatabaseMode::Main(store);
                }
            }
            return Err(error);
        }

        match open_fjall_store(&self.fjall_path) {
            Ok(store) => {
                *inner = DatabaseMode::Main(store);
            }
            Err(error) => {
                let mut reason = format!(
                    "Database upgrade replaced the main database, but reopening it failed: {error}"
                );
                if let Err(rollback_error) =
                    rollback_dir(&self.fjall_path, &work_dir, &pre_upgrade_dir)
                {
                    reason = format!(
                        "{reason} Restoring the original database failed: {rollback_error}"
                    );
                } else if let Ok(store) = open_fjall_store(&self.fjall_path) {
                    *inner = DatabaseMode::Main(store);
                }
                let mut failed_status = status;
                failed_status.failed_at = Some(Utc::now().to_rfc3339());
                failed_status.reason = Some(reason.clone());
                if let Err(write_error) =
                    self.write_status(&self.failed_status_path(), &failed_status)
                {
                    tracing::warn!(error = %write_error, "failed to write upgrade failure status during rollback");
                }
                let _ = self.remove_file_if_exists(&self.active_status_path());
                return Err(Error::Database(reason));
            }
        }

        let _ = self.remove_file_if_exists(&self.active_status_path());
        if pre_upgrade_dir.exists() {
            let _ = fs::remove_dir_all(&pre_upgrade_dir);
        }
        if let Err(error) = self.remove_upgrade_dir() {
            tracing::warn!("Failed to clean database upgrade directory: {error}");
        }
        Ok(())
    }

    pub fn fail_upgrade(&self, reason: String) -> Result<(), Error> {
        let mut inner = self
            .inner
            .write()
            .map_err(|e| Error::Database(e.to_string()))?;

        let reopen_main = matches!(&*inner, DatabaseMode::Upgrade(_));
        let mut status = match std::mem::replace(&mut *inner, DatabaseMode::Closed) {
            DatabaseMode::Upgrade(session) => {
                if let Err(checkpoint_error) = session.store.checkpoint() {
                    tracing::warn!(error = %checkpoint_error, "failed to checkpoint upgrade session before aborting");
                }
                let status = session.status;
                drop(session.store);
                status
            }
            other => {
                *inner = other;
                if let Some(status) = read_status_if_exists(&self.active_status_path())? {
                    status
                } else {
                    return Ok(());
                }
            }
        };

        status.failed_at = Some(Utc::now().to_rfc3339());
        status.reason = Some(reason);
        self.write_status(&self.failed_status_path(), &status)?;
        self.remove_file_if_exists(&self.active_status_path())?;

        if reopen_main {
            match open_fjall_store(&self.fjall_path) {
                Ok(store) => {
                    *inner = DatabaseMode::Main(store);
                }
                Err(error) => {
                    tracing::warn!("Failed to reopen database after upgrade failure: {error}");
                }
            }
        }
        Ok(())
    }

    pub fn get_failed_upgrade(&self) -> Result<Option<DatabaseUpgradeStatus>, Error> {
        unfinished_upgrade_status(&self.upgrade_dir)
    }

    pub fn discard_failed_upgrade(&self) -> Result<(), Error> {
        let inner = self
            .inner
            .write()
            .map_err(|error| Error::Database(error.to_string()))?;
        if !matches!(&*inner, DatabaseMode::Main(_)) {
            return Err(Error::Database(
                "A failed database upgrade can only be discarded while the main database is open."
                    .into(),
            ));
        }
        self.remove_upgrade_dir()
    }

    pub fn archive_main_database_and_create_fresh_database(&self) -> Result<PathBuf, Error> {
        let mut inner = self
            .inner
            .write()
            .map_err(|error| Error::Database(error.to_string()))?;
        if matches!(&*inner, DatabaseMode::Upgrade(_)) {
            return Err(Error::Database(
                "A fresh database cannot be created while an upgrade is running.".into(),
            ));
        }

        let recovery_dir = self.create_upgrade_recovery_dir()?;
        let fjall_name = self
            .fjall_path
            .file_name()
            .ok_or_else(|| Error::Database("Database path has no file name.".into()))?;
        let archived_fjall_path = recovery_dir.join(fjall_name);
        let archived_upgrade_dir = recovery_dir.join("db-upgrade");

        let previous = std::mem::replace(&mut *inner, DatabaseMode::Closed);
        drop(previous);

        let mut moved_fjall = false;
        let mut moved_upgrade = false;
        let result = (|| -> Result<Arc<FjallStore>, Error> {
            if self.fjall_path.exists() {
                fs::rename(&self.fjall_path, &archived_fjall_path)?;
                moved_fjall = true;
            }
            if self.upgrade_dir.exists() {
                fs::rename(&self.upgrade_dir, &archived_upgrade_dir)?;
                moved_upgrade = true;
            }
            open_fjall_store(&self.fjall_path)
        })();

        match result {
            Ok(store) => {
                *inner = DatabaseMode::Main(store);
                Ok(recovery_dir)
            }
            Err(error) => {
                if moved_upgrade && archived_upgrade_dir.exists() {
                    if let Err(rename_error) = fs::rename(&archived_upgrade_dir, &self.upgrade_dir)
                    {
                        tracing::warn!(error = %rename_error, "failed to restore upgrade directory after fresh-database failure");
                    }
                }
                if moved_fjall && archived_fjall_path.exists() {
                    if self.fjall_path.exists() {
                        let _ = fs::remove_dir_all(&self.fjall_path);
                    }
                    if let Err(rename_error) = fs::rename(&archived_fjall_path, &self.fjall_path) {
                        tracing::warn!(error = %rename_error, "failed to restore Fjall store after fresh-database failure");
                    }
                }
                if let Ok(store) = open_fjall_store(&self.fjall_path) {
                    *inner = DatabaseMode::Main(store);
                }
                Err(error)
            }
        }
    }

    fn create_upgrade_recovery_dir(&self) -> Result<PathBuf, Error> {
        let app_data = self
            .db_path
            .parent()
            .ok_or_else(|| Error::Database("Database path has no parent directory.".into()))?;
        let root = app_data.join("database-upgrade-recovery");
        fs::create_dir_all(&root)?;
        let timestamp = Utc::now().format("%Y%m%d-%H%M%S");
        for suffix in 0..1000 {
            let name = if suffix == 0 {
                timestamp.to_string()
            } else {
                format!("{timestamp}-{suffix}")
            };
            let candidate = root.join(name);
            match fs::create_dir(&candidate) {
                Ok(()) => return Ok(candidate),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error.into()),
            }
        }
        Err(Error::Database(
            "Could not allocate a database upgrade recovery directory.".into(),
        ))
    }

    fn work_db_path(&self, from_version: i64, to_version: i64) -> PathBuf {
        self.upgrade_dir.join(format!(
            "VRCX-0-upgrade-{from_version}-to-{to_version}.fjall"
        ))
    }

    pub(super) fn active_status_path(&self) -> PathBuf {
        active_status_file(&self.upgrade_dir)
    }

    pub(super) fn failed_status_path(&self) -> PathBuf {
        failed_status_file(&self.upgrade_dir)
    }

    fn write_status(&self, path: &Path, status: &DatabaseUpgradeStatus) -> Result<(), Error> {
        fs::create_dir_all(&self.upgrade_dir)?;
        let json = serde_json::to_string_pretty(status)?;
        let temporary_path = status_temporary_path(path)?;
        let result = (|| {
            let mut file = fs::OpenOptions::new()
                .create(true)
                .truncate(true)
                .write(true)
                .open(&temporary_path)?;
            file.write_all(json.as_bytes())?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary_path, path)?;
            sync_directory(&self.upgrade_dir)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary_path);
        }
        result
    }

    fn remove_upgrade_dir(&self) -> Result<(), Error> {
        if self.upgrade_dir.exists() {
            fs::remove_dir_all(&self.upgrade_dir)?;
        }
        Ok(())
    }

    fn remove_file_if_exists(&self, path: &Path) -> Result<(), Error> {
        if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }
}

fn ensure_upgrade_version_written(store: &FjallStore, expected_version: i64) -> Result<(), Error> {
    let key = crate::config::resolve_config_key(crate::VRCX0_SCHEMA_VERSION_KEY);
    let repo = vrcx_0_store_fjall::repos::ConfigRepo::new(store);
    let current = repo
        .get_raw(&key)?
        .and_then(|v| v.trim().parse::<i64>().ok())
        .unwrap_or(0);
    if current != expected_version {
        return Err(Error::Database(format!(
            "Upgrade target version mismatch: expected {expected_version}, found {current}"
        )));
    }
    Ok(())
}

fn replace_dir(work_dir: &Path, target_dir: &Path, backup_dir: &Path) -> Result<(), Error> {
    if backup_dir.exists() {
        fs::remove_dir_all(backup_dir)?;
    }
    let had_target = target_dir.exists();
    if had_target {
        fs::rename(target_dir, backup_dir)?;
    }
    if let Err(err) = fs::rename(work_dir, target_dir) {
        if had_target {
            if let Err(restore_error) = fs::rename(backup_dir, target_dir) {
                tracing::warn!(error = %restore_error, "failed to restore backup directory after rename error");
            }
        }
        return Err(err.into());
    }
    Ok(())
}

fn rollback_dir(target_dir: &Path, work_dir: &Path, backup_dir: &Path) -> Result<(), Error> {
    if target_dir.exists() && !work_dir.exists() {
        fs::rename(target_dir, work_dir)?;
    }
    if !backup_dir.exists() {
        return Err(Error::Database(
            "Original database backup is missing during upgrade rollback.".into(),
        ));
    }
    if target_dir.exists() {
        fs::remove_dir_all(target_dir)?;
    }
    fs::rename(backup_dir, target_dir)?;
    Ok(())
}

fn pre_upgrade_database_path(upgrade_dir: &Path) -> PathBuf {
    upgrade_dir.join("VRCX-0-before-upgrade.fjall")
}

fn active_status_file(upgrade_dir: &Path) -> PathBuf {
    upgrade_dir.join("upgrade-active.json")
}

fn failed_status_file(upgrade_dir: &Path) -> PathBuf {
    upgrade_dir.join("upgrade-failed.json")
}

fn read_status_if_exists(path: &Path) -> Result<Option<DatabaseUpgradeStatus>, Error> {
    let temporary_path = status_temporary_path(path)?;
    if path.exists() {
        match read_upgrade_status(path) {
            Ok(status) => return Ok(Some(status)),
            Err(error) if !temporary_path.exists() => return Err(error),
            Err(_) => {}
        }
    }
    if temporary_path.exists() {
        return Ok(Some(read_upgrade_status(&temporary_path)?));
    }
    Ok(None)
}

fn unfinished_upgrade_status(upgrade_dir: &Path) -> Result<Option<DatabaseUpgradeStatus>, Error> {
    if let Some(status) = read_status_if_exists(&failed_status_file(upgrade_dir))? {
        if Path::new(&status.work_db_path).exists() {
            return Ok(Some(status));
        }
    }
    if let Some(mut status) = read_status_if_exists(&active_status_file(upgrade_dir))? {
        if Path::new(&status.work_db_path).exists() {
            status.reason = Some(unfinished_upgrade_reason(&status));
            return Ok(Some(status));
        }
    }
    Ok(None)
}

pub(super) fn restore_interrupted_replacement(
    fjall_path: &Path,
    upgrade_dir: &Path,
) -> Result<(), Error> {
    let pre_upgrade_path = pre_upgrade_database_path(upgrade_dir);
    if !pre_upgrade_path.exists() || !upgrade_status_recorded(upgrade_dir)? {
        return Ok(());
    }
    if fjall_path.exists() && !matches!(unfinished_upgrade_status(upgrade_dir), Ok(Some(_))) {
        return Ok(());
    }
    if fjall_path.exists() {
        let _ = fs::remove_dir_all(fjall_path);
    }
    fs::rename(&pre_upgrade_path, fjall_path)?;
    tracing::warn!(
        "Restored the pre-upgrade database after an interrupted upgrade replacement: {}",
        fjall_path.display()
    );
    Ok(())
}

fn upgrade_status_recorded(upgrade_dir: &Path) -> Result<bool, Error> {
    for path in [
        active_status_file(upgrade_dir),
        failed_status_file(upgrade_dir),
    ] {
        if path.exists() || status_temporary_path(&path)?.exists() {
            return Ok(true);
        }
    }
    Ok(false)
}

fn unfinished_upgrade_reason(status: &DatabaseUpgradeStatus) -> String {
    let stopped_at = match status.stage.as_deref() {
        Some(stage) => format!("during '{stage}'"),
        None => "before its first stage finished".to_owned(),
    };
    format!(
        "Upgrade stopped {stopped_at} (started {}); the app likely crashed, lost power, or was force-closed before it could finish.",
        status.started_at
    )
}

pub(super) fn status_temporary_path(path: &Path) -> Result<PathBuf, Error> {
    let file_name = path
        .file_name()
        .ok_or_else(|| Error::Database("Database upgrade status path has no file name.".into()))?
        .to_string_lossy();
    Ok(path.with_file_name(format!(".{file_name}.tmp")))
}

fn read_upgrade_status(path: &Path) -> Result<DatabaseUpgradeStatus, Error> {
    let content = fs::read_to_string(path)?;
    Ok(serde_json::from_str(&content)?)
}

#[cfg(unix)]
fn sync_directory(path: &Path) -> Result<(), Error> {
    fs::File::open(path)?.sync_all()?;
    Ok(())
}

#[cfg(not(unix))]
fn sync_directory(_path: &Path) -> Result<(), Error> {
    Ok(())
}
