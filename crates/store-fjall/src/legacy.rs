//! Complete, schema-aware, streaming, idempotent SQLite -> Fjall migrator.
//!
//! Supports both VRCX-0 databases (`VRCX-0.sqlite3`) and legacy upstream VRCX
//! databases (`VRCX.sqlite3`, including prefixed tables such as
//! `usr..._feed_gps`, `gamelog_*`, `configs`/`config`, `memos`, etc.).
//!
//! The source SQLite file is always opened strictly read-only. Known tables
//! are decoded directly into their typed Fjall repositories with
//! reverse-chronological keys, secondary indexes, and copresence rollups.
//! Unknown tables are preserved losslessly as JSON in [`Partition::Meta`].

mod file;
mod history_tables;
mod kept_tables;
mod shared_tables;
mod source;

use std::collections::BTreeMap;
use std::path::Path;

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub use file::{
    backup_sqlite_to_path, has_sqlite_table, is_sqlite_file, quick_check_sqlite,
    read_sqlite_config_value,
};
use history_tables::{import_feed, import_friends_and_notifications};
use kept_tables::{import_activity, import_kept};
use shared_tables::{import_game_log, import_shared};
use source::{user_tables, value_ref_to_json, OwnerContext, RowCols, SourceRow};

use crate::partition::Partition;
use crate::repos::config::{ConfigEntry, ConfigRepo};
use crate::store::{FjallStore, Result, StoreError, WriteBatch};

/// Marker key in [`Partition::Meta`] describing the last completed import.
pub const IMPORT_MARKER_KEY: &str = "legacy_import";

/// Bounded batch size for streaming SQLite rows into Fjall write batches.
const BATCH_SIZE: usize = 512;

/// Per-table import summary.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableImportStats {
    pub table: String,
    pub rows: usize,
    pub failed_rows: usize,
}

/// Persisted migration marker stored in [`Partition::Meta`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationStatus {
    pub source: String,
    pub source_size_bytes: u64,
    pub completed_at: String,
    pub tables: usize,
    pub rows: usize,
    pub table_stats: Vec<TableImportStats>,
    pub failures: Vec<String>,
}

/// Report returned by [`SqliteImporter::import`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    /// Source database path that was read.
    pub source: String,
    /// Number of tables imported.
    pub tables: usize,
    /// Total rows written across all tables.
    pub rows: usize,
    /// Per-table statistics.
    pub table_stats: Vec<TableImportStats>,
    /// Non-fatal per-table or per-row failure descriptions.
    pub failures: Vec<String>,
}

impl ImportReport {
    /// Whether every table and row imported cleanly with zero failures.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.failures.is_empty()
    }
}

/// Migrates a VRCX-0 or legacy VRCX SQLite database into a [`FjallStore`].
#[derive(Debug, Clone, Copy)]
pub struct SqliteImporter;

impl SqliteImporter {
    /// Returns the persisted migration status marker, if one exists.
    pub fn migration_status(store: &FjallStore) -> Result<Option<MigrationStatus>> {
        let Some(value) = store.get(Partition::Meta, IMPORT_MARKER_KEY)? else {
            return Ok(None);
        };
        let status: MigrationStatus = serde_json::from_value(value)?;
        Ok(Some(status))
    }

    /// Returns `true` if `sqlite_path` exists and has not yet been imported, its
    /// file size changed since then, or some of its tables did not import.
    ///
    /// Where the file lies does not matter: the marker moves along with the data
    /// folder, and a second import would put old rows over newer ones.
    pub fn needs_migration(sqlite_path: impl AsRef<Path>, store: &FjallStore) -> Result<bool> {
        let sqlite_path = sqlite_path.as_ref();
        let Ok(meta) = std::fs::metadata(sqlite_path) else {
            return Ok(false);
        };
        let Some(status) = Self::migration_status(store)? else {
            return Ok(true);
        };
        Ok(status.source_size_bytes != meta.len() || !status.failures.is_empty())
    }

    /// Imports only if [`Self::needs_migration`] returns `true`. When the same file
    /// was read before, only the tables that failed then are read again.
    pub fn migrate_if_needed(
        sqlite_path: impl AsRef<Path>,
        store: &FjallStore,
    ) -> Result<Option<ImportReport>> {
        let sqlite_path = sqlite_path.as_ref();
        if !Self::needs_migration(sqlite_path, store)? {
            return Ok(None);
        }
        let size = std::fs::metadata(sqlite_path).map(|m| m.len()).unwrap_or(0);
        let earlier =
            Self::migration_status(store)?.filter(|status| status.source_size_bytes == size);
        Ok(Some(Self::import_missing(sqlite_path, store, earlier)?))
    }

    /// Imports every user table of `sqlite_path` into `store` in bounded
    /// streaming batches. The source database is opened read-only and never
    /// modified. Re-running the import is idempotent.
    pub fn import(sqlite_path: impl AsRef<Path>, store: &FjallStore) -> Result<ImportReport> {
        Self::import_missing(sqlite_path.as_ref(), store, None)
    }

    fn import_missing(
        sqlite_path: &Path,
        store: &FjallStore,
        earlier: Option<MigrationStatus>,
    ) -> Result<ImportReport> {
        let source_size_bytes = std::fs::metadata(sqlite_path).map(|m| m.len()).unwrap_or(0);
        let conn = Connection::open_with_flags(
            sqlite_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
        )
        .map_err(|e| StoreError::Sqlite(e.to_string()))?;

        let tables = user_tables(&conn)?;
        let owner_ctx = OwnerContext::load(&conn, &tables);

        let done = earlier.map(|status| status.table_stats).unwrap_or_default();
        let mut report = ImportReport {
            source: sqlite_path.display().to_string(),
            tables: done.len(),
            rows: done.iter().map(|stats| stats.rows).sum(),
            table_stats: done,
            failures: Vec::new(),
        };

        for table in tables {
            if report.table_stats.iter().any(|stats| stats.table == table) {
                continue;
            }
            match import_table(&conn, store, &owner_ctx, &table) {
                Ok(stats) => {
                    report.tables += 1;
                    report.rows += stats.rows;
                    report.table_stats.push(stats);
                }
                Err(failure) => report.failures.push(format!("{table}: {failure}")),
            }
        }

        let status = MigrationStatus {
            source: report.source.clone(),
            source_size_bytes,
            completed_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            tables: report.tables,
            rows: report.rows,
            table_stats: report.table_stats.clone(),
            failures: report.failures.clone(),
        };
        store.put(
            Partition::Meta,
            IMPORT_MARKER_KEY,
            &serde_json::to_value(&status)?,
        )?;
        store.flush(false)?;
        Ok(report)
    }
}

fn flush_batch_if_full<'a>(store: &'a FjallStore, batch: &mut WriteBatch<'a>) -> Result<()> {
    if batch.len() >= BATCH_SIZE {
        let pending = std::mem::replace(batch, store.batch());
        pending.commit()?;
    }
    Ok(())
}

fn import_table(
    conn: &Connection,
    store: &FjallStore,
    owner_ctx: &OwnerContext,
    table: &str,
) -> std::result::Result<TableImportStats, String> {
    let lower = table.to_ascii_lowercase();
    let quoted = format!("\"{}\"", table.replace('"', "\"\""));
    let mut stmt = conn
        .prepare(&format!("SELECT rowid, * FROM {quoted}"))
        .map_err(|e| e.to_string())?;
    let all_names: Vec<String> = stmt.column_names().map(str::to_owned).collect();
    let col_map = RowCols::from_names(all_names.clone());
    let cols = RowCols { map: &col_map };
    let mut rows = stmt.query([]).map_err(|e| e.to_string())?;

    let mut stats = TableImportStats {
        table: table.to_owned(),
        rows: 0,
        failed_rows: 0,
    };

    // Fast path for ConfigRepo (bumping generation once).
    if lower == "configs" || lower == "config" {
        let config_repo = ConfigRepo::new(store);
        let mut chunk = Vec::with_capacity(BATCH_SIZE);
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            let key = cols.text(row, "key");
            if key.is_empty() {
                stats.failed_rows += 1;
                continue;
            }
            chunk.push(ConfigEntry {
                key,
                value: cols.text(row, "value"),
            });
            stats.rows += 1;
            if chunk.len() >= BATCH_SIZE {
                config_repo.set_many(&chunk).map_err(|e| e.to_string())?;
                chunk.clear();
            }
        }
        if !chunk.is_empty() {
            config_repo.set_many(&chunk).map_err(|e| e.to_string())?;
        }
        return Ok(stats);
    }
    let mut batch = store.batch();

    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let rowid: i64 = row.get(0).map_err(|e| e.to_string())?;
        let source = SourceRow {
            store,
            owners: owner_ctx,
            cols: &cols,
            row,
            rowid,
            lower: &lower,
        };
        let known = import_shared(&source, &mut batch).and_then(|known| {
            Ok(known
                || import_game_log(&source, &mut batch)?
                || import_feed(&source, &mut batch)?
                || import_friends_and_notifications(&source, &mut batch)?
                || import_kept(&source, &mut batch)?
                || import_activity(&source, &mut batch)?)
        });
        let res = known.and_then(|known| {
            if known {
                return Ok(());
            }
            keep_unknown(&source, table, &all_names, &mut batch)
        });

        match res {
            Ok(()) => {
                stats.rows += 1;
                flush_batch_if_full(store, &mut batch).map_err(|e| e.to_string())?;
            }
            Err(_) => {
                stats.failed_rows += 1;
            }
        }
    }

    batch.commit().map_err(|e| e.to_string())?;
    Ok(stats)
}

/// Preserves a row of any unknown or auxiliary table losslessly as JSON.
fn keep_unknown(
    source: &SourceRow<'_>,
    table: &str,
    names: &[String],
    batch: &mut WriteBatch<'_>,
) -> Result<()> {
    let mut object = Map::new();
    for (index, name) in names.iter().enumerate() {
        if index == 0 {
            continue;
        }
        let value = source
            .row
            .get_ref(index)
            .map_err(|e| StoreError::Sqlite(e.to_string()))?;
        object.insert(name.clone(), value_ref_to_json(value));
    }
    let key = format!("{table}/{}", source.rowid);
    let partition = if source.lower == "owners" {
        Partition::Meta
    } else {
        Partition::for_legacy_table(table)
    };
    batch.put_json(partition, key.as_bytes(), &Value::Object(object))
}

#[must_use]
pub fn stats_by_table(report: &ImportReport) -> BTreeMap<&str, usize> {
    report
        .table_stats
        .iter()
        .map(|s| (s.table.as_str(), s.rows))
        .collect()
}
