//! Import from the legacy SQLite database (VRCX-0 and VRCX) into Fjall.
//!
//! The source database is opened read-only, so a user who tries VRCX-0 can keep
//! the old file untouched. Rows are stored as JSON objects under
//! `<table>/<primary key>`; a summary is written to [`Partition::Meta`] so an
//! import can be detected and repeated safely.

use std::path::Path;

use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Map, Value};

use crate::partition::Partition;
use crate::store::{FjallStore, Result, StoreError};

/// Marker key in [`Partition::Meta`] describing the last completed import.
pub const IMPORT_MARKER_KEY: &str = "legacy_import";

/// What an import did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    /// Source database that was read.
    pub source: String,
    /// Tables that were imported.
    pub tables: usize,
    /// Rows written.
    pub rows: usize,
    /// Rows that could not be read or written, with a one-line reason.
    pub failures: Vec<String>,
}

impl ImportReport {
    /// Whether every row was imported.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.failures.is_empty()
    }
}

/// Copies a legacy SQLite database into a [`FjallStore`].
#[derive(Debug, Clone, Copy)]
pub struct SqliteImporter;

impl SqliteImporter {
    /// Imports every user table of `sqlite_path` into `store`.
    ///
    /// Idempotent: importing the same file twice leaves the same rows, and the
    /// marker in [`Partition::Meta`] is overwritten with the newer report.
    ///
    /// # Errors
    ///
    /// Returns an error if the source cannot be opened read-only, or if the
    /// store fails at the keyspace level. Individual unreadable rows are
    /// collected in [`ImportReport::failures`] instead of aborting the import.
    pub fn import(sqlite_path: impl AsRef<Path>, store: &FjallStore) -> Result<ImportReport> {
        let sqlite_path = sqlite_path.as_ref();
        let conn = Connection::open_with_flags(
            sqlite_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
        )
        .map_err(sqlite_error)?;

        let tables = user_tables(&conn)?;
        let mut report = ImportReport {
            source: sqlite_path.display().to_string(),
            tables: 0,
            rows: 0,
            failures: Vec::new(),
        };

        for table in tables {
            match import_table(&conn, store, &table) {
                Ok(rows) => {
                    report.tables += 1;
                    report.rows += rows;
                }
                Err(failure) => report.failures.push(format!("{table}: {failure}")),
            }
        }

        store.flush(false)?;
        store.put(
            Partition::Meta,
            IMPORT_MARKER_KEY,
            &json!({
                "source": report.source,
                "tables": report.tables,
                "rows": report.rows,
                "failures": report.failures,
            }),
        )?;
        store.flush(false)?;
        Ok(report)
    }
}

fn sqlite_error(error: rusqlite::Error) -> StoreError {
    StoreError::Fjall(fjall::Error::Io(std::io::Error::other(error.to_string())))
}

/// Names of the ordinary tables in the source, skipping SQLite internals and
/// the virtual tables that back an FTS index.
fn user_tables(conn: &Connection) -> Result<Vec<String>> {
    let mut stmt = conn
        .prepare(
            "SELECT name FROM sqlite_master \
             WHERE type = 'table' \
               AND name NOT LIKE 'sqlite_%' \
             ORDER BY name",
        )
        .map_err(sqlite_error)?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(sqlite_error)?;
    let mut out = Vec::new();
    for row in rows {
        let name = row.map_err(sqlite_error)?;
        // FTS shadow tables are `<index>_data`, `_idx`, `_content`, `_docsize`, `_config`;
        // they are derived data and would only confuse a fresh database.
        if name.ends_with("_data")
            || name.ends_with("_idx")
            || name.ends_with("_content")
            || name.ends_with("_docsize")
        {
            continue;
        }
        out.push(name);
    }
    Ok(out)
}

/// Reads every row of `table` into `store`, returning how many rows were written.
fn import_table(conn: &Connection, store: &FjallStore, table: &str) -> std::result::Result<usize, String> {
    // `table` comes from sqlite_master, so it is a real identifier; still quote it
    // so a name with a space or a keyword works.
    let quoted = format!("\"{}\"", table.replace('"', "\"\""));
    let mut stmt = conn
        .prepare(&format!("SELECT rowid, * FROM {quoted}"))
        .map_err(|e| e.to_string())?;
    let columns: Vec<String> = stmt.column_names().map(str::to_owned).collect();
    // `SELECT rowid, *` yields the rowid first, then each table column.
    let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
    let partition = Partition::for_legacy_table(table);
    let mut written = 0usize;
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let rowid: i64 = row.get(0).map_err(|e| e.to_string())?;
        let mut object = Map::new();
        for (index, name) in columns.iter().enumerate() {
            // Index 0 is the synthetic rowid added by the SELECT.
            if index == 0 {
                continue;
            }
            let value = row.get_ref(index).map_err(|e| e.to_string())?;
            object.insert(name.clone(), value_ref_to_json(value));
        }
        let key = format!("{table}/{rowid}");
        store
            .put(partition, &key, &Value::Object(object))
            .map_err(|e| e.to_string())?;
        written += 1;
    }
    Ok(written)
}

fn value_ref_to_json(value: ValueRef<'_>) -> Value {
    match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => json!(i),
        ValueRef::Real(f) => serde_json::Number::from_f64(f).map_or(Value::Null, Value::Number),
        ValueRef::Text(bytes) => match std::str::from_utf8(bytes) {
            Ok(text) => Value::String(text.to_owned()),
            // Binary blobs stored in a text column: keep the bytes, do not guess.
            Err(_) => Value::String(format!("hex:{}", hex(bytes))),
        },
        ValueRef::Blob(bytes) => Value::String(format!("hex:{}", hex(bytes))),
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::partition::Partition;

    fn store() -> (tempfile::TempDir, FjallStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = FjallStore::open(dir.path().join("db")).expect("open");
        (dir, store)
    }

    fn legacy_db(dir: &Path) -> std::path::PathBuf {
        let path = dir.join("legacy.sqlite");
        let conn = Connection::open(&path).expect("open legacy");
        conn.execute_batch(
            "CREATE TABLE memos (user_id TEXT PRIMARY KEY, edited_at TEXT, memo TEXT);
             CREATE TABLE world_memos (world_id TEXT PRIMARY KEY, memo TEXT);
             CREATE TABLE vrcx0_favorite_group (id INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT);
             CREATE TABLE weird_thing (a INTEGER, b BLOB);",
        )
        .expect("schema");
        conn.execute(
            "INSERT INTO memos VALUES ('usr_1', '2024-01-01', 'hello')",
            [],
        )
        .expect("insert");
        conn.execute("INSERT INTO world_memos VALUES ('wrld_1', 'nice world')", [])
            .expect("insert");
        conn.execute("INSERT INTO vrcx0_favorite_group (kind) VALUES ('friend')", [])
            .expect("insert");
        conn.execute(
            "INSERT INTO weird_thing (a, b) VALUES (7, x'00ff10')",
            [],
        )
        .expect("insert");
        path
    }

    #[test]
    fn imports_rows_into_the_matching_partitions() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (_hold, store) = store();
        let source = legacy_db(dir.path());
        let report = SqliteImporter::import(&source, &store).expect("import");

        assert!(report.is_complete(), "failures: {:?}", report.failures);
        assert_eq!(report.tables, 4);
        assert_eq!(report.rows, 4);

        let memo = store
            .get(Partition::Memos, "memos/1")
            .expect("get")
            .expect("present");
        assert_eq!(memo["user_id"], json!("usr_1"));
        assert_eq!(memo["memo"], json!("hello"));

        // `world_memos` maps to the Worlds partition, not Memos.
        assert!(store.get(Partition::Worlds, "world_memos/1").expect("get").is_some());
        assert!(store.get(Partition::Memos, "world_memos/1").expect("get").is_none());

        assert!(store
            .get(Partition::Favorites, "vrcx0_favorite_group/1")
            .expect("get")
            .is_some());
        // Unknown tables keep their data in Meta.
        assert!(store.get(Partition::Meta, "weird_thing/1").expect("get").is_some());
    }

    #[test]
    fn keeps_integers_texts_nulls_and_blobs() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (_hold, store) = store();
        let path = dir.path().join("types.sqlite");
        let conn = Connection::open(&path).expect("open");
        conn.execute_batch(
            "CREATE TABLE misc (i INTEGER, t TEXT, n TEXT, b BLOB);
             INSERT INTO misc VALUES (42, 'text', NULL, x'0a0b');",
        )
        .expect("seed");
        drop(conn);

        SqliteImporter::import(&path, &store).expect("import");
        let stored = store
            .get(Partition::Meta, "misc/1")
            .expect("get")
            .expect("present");
        assert_eq!(stored["i"], json!(42));
        assert_eq!(stored["t"], json!("text"));
        assert_eq!(stored["n"], Value::Null);
        assert_eq!(stored["b"], json!("hex:0a0b"));
    }

    #[test]
    fn a_second_import_is_idempotent() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (_hold, store) = store();
        let source = legacy_db(dir.path());

        let first = SqliteImporter::import(&source, &store).expect("first");
        let after_first = store.len(Partition::Memos).expect("len");
        let second = SqliteImporter::import(&source, &store).expect("second");
        let after_second = store.len(Partition::Memos).expect("len");

        assert_eq!(first.rows, second.rows);
        assert_eq!(after_first, after_second);

        let marker = store
            .get(Partition::Meta, IMPORT_MARKER_KEY)
            .expect("get")
            .expect("marker");
        assert_eq!(marker["rows"], json!(second.rows));
    }

    #[test]
    fn an_empty_database_imports_nothing_and_still_marks() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (_hold, store) = store();
        let path = dir.path().join("empty.sqlite");
        Connection::open(&path).expect("create");
        let report = SqliteImporter::import(&path, &store).expect("import");
        assert_eq!(report.tables, 0);
        assert_eq!(report.rows, 0);
        assert!(report.is_complete());
        assert!(store
            .get(Partition::Meta, IMPORT_MARKER_KEY)
            .expect("get")
            .is_some());
    }

    #[test]
    fn a_missing_source_is_an_error_not_a_panic() {
        let (_hold, store) = store();
        assert!(SqliteImporter::import("/nonexistent/nope.sqlite", &store).is_err());
    }
}
