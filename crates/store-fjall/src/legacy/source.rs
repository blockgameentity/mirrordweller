//! Reading the old database: its tables, whose rows they are, and one row at a time.

use std::collections::HashMap;

use rusqlite::types::ValueRef;
use rusqlite::{Connection, Row};
use serde_json::{json, Value};

use crate::keys::user_table_prefix;
use crate::store::{FjallStore, Result, StoreError};

/// One row on its way out of the old database, with what is needed to place it.
#[derive(Clone, Copy)]
pub(super) struct SourceRow<'r> {
    pub(super) store: &'r FjallStore,
    pub(super) owners: &'r OwnerContext,
    pub(super) cols: &'r RowCols<'r>,
    pub(super) row: &'r Row<'r>,
    pub(super) rowid: i64,
    /// The name of the table in lower case.
    pub(super) lower: &'r str,
}

/// Resolves SQLite numeric `owner_id` rows and legacy `usr...` table prefixes
/// to canonical VRChat owner user IDs (e.g. `usr_abc-def`).
pub(super) struct OwnerContext {
    by_row_id: HashMap<i64, String>,
    by_prefix: HashMap<String, String>,
}

impl OwnerContext {
    pub(super) fn load(conn: &Connection, tables: &[String]) -> Self {
        let mut by_row_id = HashMap::new();
        let mut by_prefix = HashMap::new();

        if tables.iter().any(|t| t == "owners") {
            if let Ok(mut stmt) = conn.prepare("SELECT id, user_id FROM owners") {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                }) {
                    for row in rows.flatten() {
                        by_prefix.insert(user_table_prefix(&row.1), row.1.clone());
                        by_row_id.insert(row.0, row.1);
                    }
                }
            }
        }

        if tables.iter().any(|t| t == "browse_history") {
            if let Ok(mut stmt) =
                conn.prepare("SELECT DISTINCT owner_user_id FROM browse_history")
            {
                if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
                    for uid in rows.flatten() {
                        if !uid.trim().is_empty() {
                            by_prefix.entry(user_table_prefix(&uid)).or_insert(uid);
                        }
                    }
                }
            }
        }

        Self {
            by_row_id,
            by_prefix,
        }
    }

    pub(super) fn owner_for_row_id(&self, owner_id: i64) -> &str {
        if owner_id <= 0 {
            return "";
        }
        self.by_row_id.get(&owner_id).map_or("", String::as_str)
    }

    pub(super) fn owner_for_prefix(&self, prefix: &str) -> String {
        self.by_prefix
            .get(prefix)
            .cloned()
            .unwrap_or_else(|| prefix.to_owned())
    }
}

/// Deterministic table tags so migrated rows never collide across tables.
pub(super) mod table_tag {
    pub const FEED_GPS: u16 = 1;
    pub const FEED_STATUS: u16 = 2;
    pub const FEED_BIO: u16 = 3;
    pub const FEED_AVATAR: u16 = 4;
    pub const FEED_ONLINE_OFFLINE: u16 = 5;
    pub const SELF_PROFILE_LOG: u16 = 6;
    pub const FRIEND_LOG_HISTORY: u16 = 7;
    pub const NOTIF_V1: u16 = 8;
    pub const NOTIF_V2: u16 = 9;
    pub const APP_NOTIF_LOG: u16 = 10;
    pub const GL_LOCATION: u16 = 11;
    pub const GL_JOIN_LEAVE: u16 = 12;
    pub const GL_PORTAL_SPAWN: u16 = 13;
    pub const GL_VIDEO_PLAY: u16 = 14;
    pub const GL_RESOURCE_LOAD: u16 = 15;
    pub const GL_EVENT: u16 = 16;
    pub const GL_EXTERNAL: u16 = 17;
    pub const AVATAR_WEAR_LOG: u16 = 18;
    pub const ACTIVITY_SESSION: u16 = 19;
}

/// Helper to read typed fields from a SQLite row by column name, gracefully
/// returning defaults when a column is missing (older VRCX schemas) or NULL.
pub(super) struct RowCols<'a> {
    pub(super) map: &'a HashMap<String, usize>,
}

impl<'a> RowCols<'a> {
    pub(super) fn from_names(names: Vec<String>) -> HashMap<String, usize> {
        let mut map = HashMap::with_capacity(names.len());
        for (idx, name) in names.into_iter().enumerate() {
            map.insert(name.to_ascii_lowercase(), idx);
        }
        map
    }

    pub(super) fn text(&self, row: &Row<'_>, col: &str) -> String {
        let Some(&idx) = self.map.get(col) else {
            return String::new();
        };
        match row.get_ref(idx) {
            Ok(ValueRef::Text(b)) => String::from_utf8_lossy(b).into_owned(),
            Ok(ValueRef::Integer(i)) => i.to_string(),
            Ok(ValueRef::Real(f)) => f.to_string(),
            _ => String::new(),
        }
    }

    pub(super) fn opt_text(&self, row: &Row<'_>, col: &str) -> Option<String> {
        let &idx = self.map.get(col)?;
        match row.get_ref(idx) {
            Ok(ValueRef::Text(b)) => Some(String::from_utf8_lossy(b).into_owned()),
            Ok(ValueRef::Null) => None,
            Ok(ValueRef::Integer(i)) => Some(i.to_string()),
            Ok(ValueRef::Real(f)) => Some(f.to_string()),
            _ => None,
        }
    }

    pub(super) fn i64(&self, row: &Row<'_>, col: &str) -> i64 {
        let Some(&idx) = self.map.get(col) else {
            return 0;
        };
        match row.get_ref(idx) {
            Ok(ValueRef::Integer(i)) => i,
            Ok(ValueRef::Real(f)) => f as i64,
            Ok(ValueRef::Text(b)) => std::str::from_utf8(b)
                .ok()
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(0),
            _ => 0,
        }
    }

    pub(super) fn opt_i64(&self, row: &Row<'_>, col: &str) -> Option<i64> {
        let &idx = self.map.get(col)?;
        match row.get_ref(idx) {
            Ok(ValueRef::Integer(i)) => Some(i),
            Ok(ValueRef::Real(f)) => Some(f as i64),
            Ok(ValueRef::Null) => None,
            Ok(ValueRef::Text(b)) => std::str::from_utf8(b)
                .ok()
                .and_then(|s| s.trim().parse().ok()),
            _ => None,
        }
    }

    pub(super) fn has(&self, col: &str) -> bool {
        self.map.contains_key(col)
    }

    pub(super) fn bool(&self, row: &Row<'_>, col: &str) -> bool {
        self.i64(row, col) != 0
    }
}

pub(super) fn user_tables(conn: &Connection) -> Result<Vec<String>> {
    let mut stmt = conn
        .prepare(
            "SELECT name FROM sqlite_master \
             WHERE type = 'table' \
               AND name NOT LIKE 'sqlite_%' \
             ORDER BY name",
        )
        .map_err(|e| StoreError::Sqlite(e.to_string()))?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|e| StoreError::Sqlite(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        let name = row.map_err(|e| StoreError::Sqlite(e.to_string()))?;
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

pub(super) fn split_prefixed<'a>(table: &'a str, suffix: &str) -> Option<&'a str> {
    table
        .strip_suffix(suffix)
        .filter(|prefix| !prefix.is_empty())
}

pub(super) fn value_ref_to_json(value: ValueRef<'_>) -> Value {
    match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => json!(i),
        ValueRef::Real(f) => serde_json::Number::from_f64(f).map_or(Value::Null, Value::Number),
        ValueRef::Text(bytes) => match std::str::from_utf8(bytes) {
            Ok(text) => Value::String(text.to_owned()),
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
