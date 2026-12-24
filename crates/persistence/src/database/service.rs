use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, RwLock,
};

pub use vrcx_0_contracts::DatabaseUpgradeStatus;
use vrcx_0_store_fjall::{is_sqlite_file, FjallStore, SqliteImporter};

use crate::Error;

#[cfg(test)]
mod tests;
mod upgrade;

struct UpgradeSession {
    store: Arc<FjallStore>,
    status: DatabaseUpgradeStatus,
}

enum DatabaseMode {
    Main(Arc<FjallStore>),
    Upgrade(UpgradeSession),
    Closed,
}

pub struct DatabaseService {
    db_path: PathBuf,
    fjall_path: PathBuf,
    upgrade_dir: PathBuf,
    inner: RwLock<DatabaseMode>,
    config_generation: AtomicU64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FrozenDatabase {
    pub db_path: PathBuf,
    pub db_bytes: u64,
    pub wal_path: Option<PathBuf>,
    pub wal_bytes: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WalCheckpointResult {
    pub busy: bool,
    pub log_frames: i64,
    pub checkpointed_frames: i64,
}

impl WalCheckpointResult {
    pub fn is_complete(self) -> bool {
        !self.busy && self.log_frames == self.checkpointed_frames
    }
}

/// Derives the deterministic Fjall directory path from a logical database path
/// (e.g. `VRCX-0.sqlite3` -> `VRCX-0.fjall`).
pub fn fjall_path_for(db_path: &Path) -> PathBuf {
    db_path.with_extension("fjall")
}

impl DatabaseService {
    pub fn new(db_path: &Path) -> Result<Self, Error> {
        let fjall_path = fjall_path_for(db_path);
        let upgrade_dir = db_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("db-upgrade");
        upgrade::restore_interrupted_replacement(&fjall_path, &upgrade_dir)?;
        let store = open_and_migrate_store(db_path, &fjall_path)?;

        Ok(Self {
            db_path: db_path.to_path_buf(),
            fjall_path,
            upgrade_dir,
            inner: RwLock::new(DatabaseMode::Main(store)),
            config_generation: AtomicU64::new(0),
        })
    }

    pub fn config_generation(&self) -> u64 {
        self.config_generation.load(Ordering::Acquire)
    }

    pub(crate) fn bump_config_generation(&self) {
        self.config_generation.fetch_add(1, Ordering::AcqRel);
    }

    /// Best-effort flush to release buffered memtable memory without blocking active reads.
    pub fn shrink_memory(&self) {
        let Ok(inner) = self.inner.try_read() else {
            return;
        };
        if let DatabaseMode::Main(store) = &*inner {
            if let Err(error) = store.flush(false) {
                tracing::debug!(error = %error, "best-effort memtable flush failed during shrink_memory");
            }
        }
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    pub fn fjall_path(&self) -> &Path {
        &self.fjall_path
    }

    pub fn is_main_mode(&self) -> bool {
        self.inner
            .read()
            .map(|inner| matches!(&*inner, DatabaseMode::Main(_)))
            .unwrap_or(false)
    }

    pub(crate) fn store(&self) -> Result<Arc<FjallStore>, Error> {
        let inner = self
            .inner
            .read()
            .map_err(|error| Error::Database(error.to_string()))?;
        match &*inner {
            DatabaseMode::Main(store) => Ok(Arc::clone(store)),
            DatabaseMode::Upgrade(session) => Ok(Arc::clone(&session.store)),
            DatabaseMode::Closed => Err(Error::Database(
                "Database connection is temporarily unavailable.".into(),
            )),
        }
    }

    pub(crate) fn with_store<T>(
        &self,
        f: impl FnOnce(&FjallStore) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let store = self.store()?;
        f(&store)
    }

    pub fn freeze_for_migration(&self) -> Result<FrozenDatabase, Error> {
        let mut inner = self
            .inner
            .write()
            .map_err(|error| Error::Database(error.to_string()))?;
        let store = match &*inner {
            DatabaseMode::Main(store) => store,
            DatabaseMode::Upgrade(_) => {
                return Err(Error::Database(
                    "Database migration is unavailable while an upgrade is running.".into(),
                ));
            }
            DatabaseMode::Closed => {
                return Err(Error::Database(
                    "Database connection is temporarily unavailable.".into(),
                ));
            }
        };
        store.checkpoint()?;
        let snapshot_path = self.db_path.with_extension("fjall.migration-snapshot");
        if snapshot_path.exists() {
            let _ = fs::remove_file(&snapshot_path);
        }
        store.export_archive(&snapshot_path)?;
        let db_bytes = fs::metadata(&snapshot_path)?.len();

        let previous = std::mem::replace(&mut *inner, DatabaseMode::Closed);
        drop(previous);
        Ok(FrozenDatabase {
            db_path: snapshot_path,
            db_bytes,
            wal_path: None,
            wal_bytes: None,
        })
    }

    pub fn reopen_after_migration_abort(&self) -> Result<(), Error> {
        let mut inner = self
            .inner
            .write()
            .map_err(|error| Error::Database(error.to_string()))?;
        if !matches!(&*inner, DatabaseMode::Closed) {
            return Err(Error::Database(
                "Database can only reopen after an aborted migration.".into(),
            ));
        }
        let snapshot_path = self.db_path.with_extension("fjall.migration-snapshot");
        if snapshot_path.exists() {
            let _ = fs::remove_file(&snapshot_path);
        }
        *inner = DatabaseMode::Main(open_fjall_store(&self.fjall_path)?);
        Ok(())
    }

    pub fn vacuum_into(&self, dest: &Path) -> Result<(), Error> {
        let store = {
            let inner = self
                .inner
                .read()
                .map_err(|error| Error::Database(error.to_string()))?;
            match &*inner {
                DatabaseMode::Main(store) => Arc::clone(store),
                _ => {
                    return Err(Error::Database(
                        "Database snapshot is unavailable in the current mode.".into(),
                    ));
                }
            }
        };
        if dest.exists() {
            fs::remove_file(dest)?;
        }
        store.export_archive(dest)?;
        Ok(())
    }

    pub(crate) fn checkpoint_and_vacuum(&self) -> Result<(), Error> {
        self.checkpoint_wal()
    }

    pub fn checkpoint_wal(&self) -> Result<(), Error> {
        self.with_store(|store| {
            store.checkpoint()?;
            Ok(())
        })
    }

    pub fn checkpoint_wal_passive(&self) -> Result<WalCheckpointResult, Error> {
        self.with_store(|store| {
            store.flush(false)?;
            Ok(WalCheckpointResult {
                busy: false,
                log_frames: 0,
                checkpointed_frames: 0,
            })
        })
    }

    pub fn truncate_wal(&self) -> Result<WalCheckpointResult, Error> {
        self.with_store(|store| {
            store.checkpoint()?;
            Ok(WalCheckpointResult {
                busy: false,
                log_frames: 0,
                checkpointed_frames: 0,
            })
        })
    }
}

pub fn optimize_database(db: &DatabaseService) -> Result<(), Error> {
    db.with_store(|store| {
        store.flush(false)?;
        Ok(())
    })
}

pub(super) fn open_fjall_store(fjall_path: &Path) -> Result<Arc<FjallStore>, Error> {
    Ok(Arc::new(FjallStore::open(fjall_path)?))
}

fn open_and_migrate_store(db_path: &Path, fjall_path: &Path) -> Result<Arc<FjallStore>, Error> {
    let store = open_fjall_store(fjall_path)?;
    if is_sqlite_file(db_path) && SqliteImporter::needs_migration(db_path, &store)? {
        if let Some(report) = SqliteImporter::migrate_if_needed(db_path, &store)? {
            tracing::info!(
                source = %report.source,
                tables = report.tables,
                rows = report.rows,
                failures = report.failures.len(),
                "Migrated SQLite database into Fjall store"
            );
            if !report.failures.is_empty() {
                for failure in &report.failures {
                    tracing::warn!(failure = %failure, "SQLite migration warning");
                }
            }
        }
    }
    Ok(store)
}

/// Computes total regular file bytes inside `dir` recursively.
pub(crate) fn directory_size_bytes(dir: &Path) -> u64 {
    let mut total = 0u64;
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if let Ok(meta) = fs::metadata(&path) {
            if meta.is_dir() {
                total = total.saturating_add(directory_size_bytes(&path));
            } else if meta.is_file() {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}
