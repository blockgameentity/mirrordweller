//! Small questions about an old SQLite file, and copying one safely.

use std::path::Path;

use rusqlite::{Connection, OpenFlags};

use crate::store::{Result, StoreError};

/// Returns `true` if `path` exists as a regular file and starts with the SQLite 3 magic header.
#[must_use]
pub fn is_sqlite_file(path: &Path) -> bool {
    use std::io::Read as _;
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() < 16 {
        return false;
    }
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut header = [0u8; 16];
    if file.read_exact(&mut header).is_err() {
        return false;
    }
    &header == b"SQLite format 3\0"
}

/// Returns `true` if `sqlite_path` contains a table named `table` (opened read-only).
pub fn has_sqlite_table(sqlite_path: &Path, table: &str) -> Result<bool> {
    let conn = Connection::open_with_flags(sqlite_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| StoreError::Sqlite(e.to_string()))?;
    let exists: i64 = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
            [table],
            |row| row.get(0),
        )
        .map_err(|e| StoreError::Sqlite(e.to_string()))?;
    Ok(exists != 0)
}

/// Reads a single `value` from the `configs` table of `sqlite_path` (opened read-only).
pub fn read_sqlite_config_value(sqlite_path: &Path, key: &str) -> Result<Option<String>> {
    use rusqlite::OptionalExtension as _;
    let conn = Connection::open_with_flags(sqlite_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| StoreError::Sqlite(e.to_string()))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| StoreError::Sqlite(e.to_string()))?;
    conn.query_row(
        "SELECT value FROM configs WHERE key = ?1 LIMIT 1",
        [key],
        |row| row.get(0),
    )
    .optional()
    .map_err(|e| StoreError::Sqlite(e.to_string()))
}

/// Runs `PRAGMA quick_check` on `sqlite_path` (opened read-only).
/// Returns `Ok(Ok(()))` when healthy, or `Ok(Err(detail))` when corrupted.
pub fn quick_check_sqlite(sqlite_path: &Path) -> Result<std::result::Result<(), String>> {
    let conn = Connection::open_with_flags(sqlite_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| StoreError::Sqlite(e.to_string()))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| StoreError::Sqlite(e.to_string()))?;
    let status: String = conn
        .query_row("PRAGMA quick_check", [], |row| row.get(0))
        .map_err(|e| StoreError::Sqlite(e.to_string()))?;
    if status == "ok" {
        Ok(Ok(()))
    } else {
        Ok(Err(status))
    }
}

/// Creates a consistent backup copy of `source_path` at `dest_path` using SQLite's
/// online backup API while keeping the source strictly read-only.
pub fn backup_sqlite_to_path(
    source_path: &Path,
    dest_path: &Path,
    mut on_progress: impl FnMut(u64, u64),
) -> Result<()> {
    use rusqlite::backup::{Backup, StepResult};
    use std::time::{Duration, Instant};

    const PAGES_PER_STEP: i32 = 256;
    const PAUSE_BETWEEN_STEPS: Duration = Duration::from_millis(5);
    const MAX_STALL_DURATION: Duration = Duration::from_secs(30);

    let result = (|| -> Result<()> {
        let source = Connection::open_with_flags(source_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|e| StoreError::Sqlite(e.to_string()))?;
        source
            .busy_timeout(Duration::from_secs(5))
            .map_err(|e| StoreError::Sqlite(e.to_string()))?;
        let source_snapshot = source
            .unchecked_transaction()
            .map_err(|e| StoreError::Sqlite(e.to_string()))?;
        source_snapshot
            .query_row("SELECT COUNT(*) FROM sqlite_schema", [], |_| Ok(()))
            .map_err(|e| StoreError::Sqlite(e.to_string()))?;
        let mut destination =
            Connection::open(dest_path).map_err(|e| StoreError::Sqlite(e.to_string()))?;
        let backup = Backup::new(&source_snapshot, &mut destination)
            .map_err(|e| StoreError::Sqlite(e.to_string()))?;
        let mut last_progress = None;
        let mut last_progress_at = Instant::now();

        loop {
            let step = backup
                .step(PAGES_PER_STEP)
                .map_err(|e| StoreError::Sqlite(e.to_string()))?;
            let progress = backup.progress();
            let total_pages = progress.pagecount.max(0) as u64;
            let remaining_pages = progress.remaining.max(0) as u64;
            let completed_pages = total_pages.saturating_sub(remaining_pages);
            let current_progress = (completed_pages, total_pages);
            if last_progress != Some(current_progress) {
                last_progress = Some(current_progress);
                last_progress_at = Instant::now();
            } else if last_progress_at.elapsed() >= MAX_STALL_DURATION {
                return Err(StoreError::Sqlite(
                    "SQLite online backup made no progress for 30 seconds.".into(),
                ));
            }
            on_progress(completed_pages, total_pages);
            if step == StepResult::Done {
                break;
            }
            std::thread::sleep(PAUSE_BETWEEN_STEPS);
        }

        drop(backup);
        drop(source_snapshot);
        drop(destination);
        std::fs::OpenOptions::new()
            .write(true)
            .open(dest_path)?
            .sync_all()?;
        Ok(())
    })();

    if result.is_err() {
        let _ = std::fs::remove_file(dest_path);
    }
    result
}
