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

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags, Row};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::keys::{migrated_seq, parse_iso_to_ms, user_table_prefix, world_id_from_location};
use crate::partition::Partition;
use crate::repos::activity::{
    ActivityBucketCacheRecord, ActivityPageCacheRecord, ActivitySessionRecord,
    ActivitySyncStateRecord,
};
use crate::repos::cache_entities::{
    AvatarHistoryRecord, AvatarTagRecord, AvatarWearLogRecord, AvatarsRepo, BrowseHistoryKind,
    BrowseHistoryRecord, CacheEntityRecord, FriendCurrentRecord, FriendLogEventRecord, FriendsRepo,
    MutualGraphMetaRecord, MutualGraphRepo, ProfileBioRecord,
};
use crate::repos::config::{ConfigEntry, ConfigRepo};
use crate::repos::cookies::CookiesRepo;
use crate::repos::favorites::{
    FavoriteGroupRecord, FavoriteItemRecord, FavoriteKind, FavoritesRepo,
    SavedGroupCollectionRecord,
};
use crate::repos::feed::{FeedKind, FeedRecord, FeedRepo};
use crate::repos::game_log::{GameLogKind, GameLogRecord, GameLogRepo};
use crate::repos::local_moderation::LocalModerationRecord;
use crate::repos::memos::{MemoRecord, UserNoteRecord};
use crate::repos::notifications::{NotificationRecord, NotificationVersion, NotificationsRepo};
use crate::repos::screenshot_cache::{
    ScreenshotFileRecord, ScreenshotMetaCacheRecord, ScreenshotThumbnailRecord,
};
use crate::repos::screenshot_favorites::ScreenshotFavoriteRecord;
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

    /// Returns `true` if `sqlite_path` exists and has not yet been imported
    /// (or its file size changed since the last completed import).
    pub fn needs_migration(sqlite_path: impl AsRef<Path>, store: &FjallStore) -> Result<bool> {
        let sqlite_path = sqlite_path.as_ref();
        let Ok(meta) = std::fs::metadata(sqlite_path) else {
            return Ok(false);
        };
        let Some(status) = Self::migration_status(store)? else {
            return Ok(true);
        };
        let src_str = sqlite_path.display().to_string();
        Ok(status.source != src_str || status.source_size_bytes != meta.len() || !status.failures.is_empty())
    }

    /// Runs [`Self::import`] only if [`Self::needs_migration`] returns `true`.
    pub fn migrate_if_needed(
        sqlite_path: impl AsRef<Path>,
        store: &FjallStore,
    ) -> Result<Option<ImportReport>> {
        let sqlite_path = sqlite_path.as_ref();
        if !Self::needs_migration(sqlite_path, store)? {
            return Ok(None);
        }
        Ok(Some(Self::import(sqlite_path, store)?))
    }

    /// Imports every user table of `sqlite_path` into `store` in bounded
    /// streaming batches. The source database is opened read-only and never
    /// modified. Re-running the import is idempotent.
    pub fn import(sqlite_path: impl AsRef<Path>, store: &FjallStore) -> Result<ImportReport> {
        let sqlite_path = sqlite_path.as_ref();
        let source_size_bytes = std::fs::metadata(sqlite_path).map(|m| m.len()).unwrap_or(0);
        let conn = Connection::open_with_flags(
            sqlite_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
        )
        .map_err(|e| StoreError::Sqlite(e.to_string()))?;

        let tables = user_tables(&conn)?;
        let owner_ctx = OwnerContext::load(&conn, &tables);

        let mut report = ImportReport {
            source: sqlite_path.display().to_string(),
            tables: 0,
            rows: 0,
            table_stats: Vec::new(),
            failures: Vec::new(),
        };

        for table in tables {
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

/// Resolves SQLite numeric `owner_id` rows and legacy `usr...` table prefixes
/// to canonical VRChat owner user IDs (e.g. `usr_abc-def`).
struct OwnerContext {
    by_row_id: HashMap<i64, String>,
    by_prefix: HashMap<String, String>,
}

impl OwnerContext {
    fn load(conn: &Connection, tables: &[String]) -> Self {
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

    fn owner_for_row_id(&self, owner_id: i64) -> &str {
        if owner_id <= 0 {
            return "";
        }
        self.by_row_id.get(&owner_id).map_or("", String::as_str)
    }

    fn owner_for_prefix(&self, prefix: &str) -> String {
        self.by_prefix
            .get(prefix)
            .cloned()
            .unwrap_or_else(|| prefix.to_owned())
    }
}

/// Deterministic table tags so migrated rows never collide across tables.
mod table_tag {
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
struct RowCols<'a> {
    map: &'a HashMap<String, usize>,
}

impl<'a> RowCols<'a> {
    fn from_names(names: Vec<String>) -> HashMap<String, usize> {
        let mut map = HashMap::with_capacity(names.len());
        for (idx, name) in names.into_iter().enumerate() {
            map.insert(name.to_ascii_lowercase(), idx);
        }
        map
    }

    fn text(&self, row: &Row<'_>, col: &str) -> String {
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

    fn opt_text(&self, row: &Row<'_>, col: &str) -> Option<String> {
        let &idx = self.map.get(col)?;
        match row.get_ref(idx) {
            Ok(ValueRef::Text(b)) => Some(String::from_utf8_lossy(b).into_owned()),
            Ok(ValueRef::Null) => None,
            Ok(ValueRef::Integer(i)) => Some(i.to_string()),
            Ok(ValueRef::Real(f)) => Some(f.to_string()),
            _ => None,
        }
    }

    fn i64(&self, row: &Row<'_>, col: &str) -> i64 {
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

    fn opt_i64(&self, row: &Row<'_>, col: &str) -> Option<i64> {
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

    fn bool(&self, row: &Row<'_>, col: &str) -> bool {
        self.i64(row, col) != 0
    }
}

fn user_tables(conn: &Connection) -> Result<Vec<String>> {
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

fn split_prefixed<'a>(table: &'a str, suffix: &str) -> Option<&'a str> {
    table
        .strip_suffix(suffix)
        .filter(|prefix| !prefix.is_empty())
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

    let feed_repo = FeedRepo::new(store);
    let notif_repo = NotificationsRepo::new(store);
    let gamelog_repo = GameLogRepo::new(store);
    let friends_repo = FriendsRepo::new(store);
    let fav_repo = FavoritesRepo::new(store);
    let cookies_repo = CookiesRepo::new(store);
    let mut batch = store.batch();

    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let rowid: i64 = row.get(0).map_err(|e| e.to_string())?;
        let res: Result<()> = (|| {
            // --- Global VRCX-0 tables ---
            if lower == "cookies" {
                let key = cols.text(row, "key");
                let val = cols.text(row, "value");
                cookies_repo.set(&key, &val)?;
                return Ok(());
            }
            if lower == "cache_world" {
                let rec = read_cache_entity(&cols, row);
                if !rec.id.is_empty() {
                    batch.put_typed(Partition::Worlds, rec.id.as_bytes(), &rec)?;
                }
                return Ok(());
            }
            if lower == "cache_avatar" {
                let rec = read_cache_entity(&cols, row);
                if !rec.id.is_empty() {
                    batch.put_typed(
                        Partition::Avatars,
                        crate::keys::tagged_entity_key(crate::keys::tags::PRIMARY, "", &rec.id),
                        &rec,
                    )?;
                }
                return Ok(());
            }
            if lower == "avatar_tags" {
                let rec = AvatarTagRecord {
                    avatar_id: cols.text(row, "avatar_id"),
                    tag: cols.text(row, "tag"),
                    color: cols.opt_text(row, "color"),
                };
                AvatarsRepo::new(store).set_tag(&rec)?;
                return Ok(());
            }
            if lower == "memos" {
                let rec = MemoRecord {
                    id: cols.text(row, "user_id"),
                    edited_at: cols.text(row, "edited_at"),
                    memo: cols.text(row, "memo"),
                };
                batch.put_typed(
                    Partition::Memos,
                    crate::keys::tagged_entity_key(b'u', "", &rec.id),
                    &rec,
                )?;
                return Ok(());
            }
            if lower == "world_memos" {
                let rec = MemoRecord {
                    id: cols.text(row, "world_id"),
                    edited_at: cols.text(row, "edited_at"),
                    memo: cols.text(row, "memo"),
                };
                batch.put_typed(
                    Partition::Memos,
                    crate::keys::tagged_entity_key(b'w', "", &rec.id),
                    &rec,
                )?;
                return Ok(());
            }
            if lower == "avatar_memos" {
                let rec = MemoRecord {
                    id: cols.text(row, "avatar_id"),
                    edited_at: cols.text(row, "edited_at"),
                    memo: cols.text(row, "memo"),
                };
                batch.put_typed(
                    Partition::Memos,
                    crate::keys::tagged_entity_key(b'a', "", &rec.id),
                    &rec,
                )?;
                return Ok(());
            }
            if lower == "favorite_screenshot" {
                let rec = ScreenshotFavoriteRecord {
                    path: cols.text(row, "path"),
                    size_bytes: cols.i64(row, "size_bytes"),
                    sha256: cols.text(row, "sha256"),
                    created_at: cols.text(row, "created_at"),
                };
                batch.put_typed(Partition::ScreenshotFavorites, rec.path.as_bytes(), &rec)?;
                return Ok(());
            }
            if lower == "cache" {
                let rec = ScreenshotMetaCacheRecord {
                    file_path: cols.text(row, "file_path"),
                    metadata: cols.opt_text(row, "metadata"),
                    cached_at: cols.i64(row, "cached_at"),
                };
                batch.put_typed(
                    Partition::ScreenshotCache,
                    crate::keys::tagged_entity_key(b'c', "", &rec.file_path),
                    &rec,
                )?;
                return Ok(());
            }
            if lower == "screenshot_files" {
                let rec = ScreenshotFileRecord {
                    path: cols.text(row, "path"),
                    scan_root: cols.text(row, "scan_root"),
                    folder_path: cols.text(row, "folder_path"),
                    file_name: cols.text(row, "file_name"),
                    size_bytes: cols.i64(row, "size_bytes"),
                    modified_at: cols.i64(row, "modified_at"),
                    created_at: cols.opt_i64(row, "created_at"),
                    width: cols.opt_i64(row, "width").map(|v| v as i32),
                    height: cols.opt_i64(row, "height").map(|v| v as i32),
                    world_id: cols.opt_text(row, "world_id"),
                    world_name: cols.opt_text(row, "world_name"),
                    captured_at: cols.opt_text(row, "captured_at"),
                    captured_at_ms: cols.i64(row, "captured_at_ms"),
                    metadata_json: cols.opt_text(row, "metadata_json"),
                    index_version: cols.i64(row, "index_version"),
                    indexed_at: cols.i64(row, "indexed_at"),
                    error: cols.opt_text(row, "error"),
                };
                batch.put_typed(
                    Partition::ScreenshotCache,
                    crate::keys::tagged_entity_key(b'f', &rec.scan_root, &rec.path),
                    &rec,
                )?;
                return Ok(());
            }
            if lower == "screenshot_thumbnail_cache" {
                let rec = ScreenshotThumbnailRecord {
                    thumb_path: cols.text(row, "thumb_path"),
                    source_path: cols.text(row, "source_path"),
                    cache_key: cols.text(row, "cache_key"),
                    size_bytes: cols.i64(row, "size_bytes"),
                    modified_at: cols.i64(row, "modified_at"),
                    created_at: cols.i64(row, "created_at"),
                    last_used_at: cols.i64(row, "last_used_at"),
                };
                batch.put_typed(
                    Partition::ScreenshotCache,
                    crate::keys::tagged_entity_key(b't', "", &rec.thumb_path),
                    &rec,
                )?;
                return Ok(());
            }
            if lower == "vrcx0_favorite_group" {
                let kind =
                    FavoriteKind::parse(&cols.text(row, "kind")).unwrap_or(FavoriteKind::Friend);
                let owner_scope = owner_ctx
                    .owner_for_row_id(cols.i64(row, "owner_id"))
                    .to_owned();
                let rec = FavoriteGroupRecord {
                    id: cols.opt_i64(row, "id").unwrap_or(rowid),
                    kind,
                    owner_scope,
                    name: cols.text(row, "name"),
                    sort_order: cols.i64(row, "sort_order"),
                    created_at: cols.text(row, "created_at"),
                };
                fav_repo.upsert_group(&rec)?;
                return Ok(());
            }
            if lower == "vrcx0_favorite_item" {
                let rec = FavoriteItemRecord {
                    id: cols.opt_i64(row, "id").unwrap_or(rowid),
                    group_id: cols.i64(row, "group_id"),
                    entity_id: cols.text(row, "entity_id"),
                    sort_order: cols.opt_i64(row, "sort_order"),
                    created_at: cols.text(row, "created_at"),
                };
                fav_repo.upsert_local(&rec)?;
                return Ok(());
            }
            if lower == "favorite_group_collection" {
                let owner_scope = owner_ctx
                    .owner_for_row_id(cols.i64(row, "owner_id"))
                    .to_owned();
                let raw_ids = cols.text(row, "group_ids");
                let group_ids: Vec<String> = serde_json::from_str(&raw_ids).unwrap_or_default();
                let rec = SavedGroupCollectionRecord {
                    id: cols.text(row, "id"),
                    owner_scope,
                    name: cols.text(row, "name"),
                    group_ids,
                    created_at: cols.text(row, "created_at"),
                };
                fav_repo.upsert_saved_group_collection(&rec)?;
                return Ok(());
            }
            if lower == "browse_history" {
                let kind = BrowseHistoryKind::parse(&cols.text(row, "entity_kind"))
                    .unwrap_or(BrowseHistoryKind::World);
                let last_viewed_at = cols.text(row, "last_viewed_at");
                let rec = BrowseHistoryRecord {
                    owner_user_id: cols.text(row, "owner_user_id"),
                    entity_kind: kind,
                    entity_id: cols.text(row, "entity_id"),
                    title: cols.text(row, "title"),
                    image_url: cols.text(row, "image_url"),
                    first_viewed_at: cols.text(row, "first_viewed_at"),
                    last_viewed_at_ms: parse_iso_to_ms(&last_viewed_at),
                    last_viewed_at,
                    view_count: cols.i64(row, "view_count"),
                };
                let pk = crate::keys::composite_key(
                    crate::keys::tags::PRIMARY,
                    &rec.owner_user_id,
                    rec.entity_kind.as_str(),
                    &rec.entity_id,
                );
                batch.put_typed(Partition::BrowseHistory, pk, &rec)?;
                return Ok(());
            }

            // --- GameLog tables ---
            if let Some((kind, tag)) = match lower.as_str() {
                "gamelog_location" => Some((GameLogKind::Location, table_tag::GL_LOCATION)),
                "gamelog_join_leave" => Some((GameLogKind::JoinLeave, table_tag::GL_JOIN_LEAVE)),
                "gamelog_portal_spawn" => {
                    Some((GameLogKind::PortalSpawn, table_tag::GL_PORTAL_SPAWN))
                }
                "gamelog_video_play" => Some((GameLogKind::VideoPlay, table_tag::GL_VIDEO_PLAY)),
                "gamelog_resource_load" => {
                    Some((GameLogKind::ResourceLoad, table_tag::GL_RESOURCE_LOAD))
                }
                "gamelog_event" => Some((GameLogKind::Event, table_tag::GL_EVENT)),
                "gamelog_external" => Some((GameLogKind::External, table_tag::GL_EXTERNAL)),
                _ => None,
            } {
                let owner = owner_ctx.owner_for_row_id(cols.i64(row, "owner_id"));
                let created_at = cols.text(row, "created_at");
                let location = cols.text(row, "location");
                let mut world_id = cols.text(row, "world_id");
                if world_id.is_empty() && !location.is_empty() {
                    world_id = world_id_from_location(&location).to_owned();
                }
                let id_val = cols.opt_i64(row, "id").unwrap_or(rowid);
                let rec = GameLogRecord {
                    seq: migrated_seq(tag, id_val),
                    kind: Some(kind),
                    created_at_ms: parse_iso_to_ms(&created_at),
                    created_at,
                    location,
                    world_id,
                    world_name: cols.text(row, "world_name"),
                    group_name: cols.text(row, "group_name"),
                    event_type: cols.text(row, "type"),
                    display_name: cols.text(row, "display_name"),
                    user_id: cols.text(row, "user_id"),
                    time_ms: cols.i64(row, "time"),
                    instance_id: cols.text(row, "instance_id"),
                    video_url: cols.text(row, "video_url"),
                    video_name: cols.text(row, "video_name"),
                    video_id: cols.text(row, "video_id"),
                    resource_url: cols.text(row, "resource_url"),
                    resource_type: cols.text(row, "resource_type"),
                    data: cols.text(row, "data"),
                    message: cols.text(row, "message"),
                };
                gamelog_repo.write_to_batch(&mut batch, owner, &rec)?;
                return Ok(());
            }

            // --- Prefixed per-user tables ---
            if let Some(prefix) = split_prefixed(&lower, "_feed_gps") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let created_at = cols.text(row, "created_at");
                let id_val = cols.opt_i64(row, "id").unwrap_or(rowid);
                let rec = FeedRecord {
                    seq: migrated_seq(table_tag::FEED_GPS, id_val),
                    kind: Some(FeedKind::Gps),
                    created_at_ms: parse_iso_to_ms(&created_at),
                    created_at,
                    user_id: cols.text(row, "user_id"),
                    display_name: cols.text(row, "display_name"),
                    location: cols.text(row, "location"),
                    previous_location: cols.text(row, "previous_location"),
                    world_name: cols.text(row, "world_name"),
                    time_ms: cols.i64(row, "time"),
                    group_name: cols.text(row, "group_name"),
                    ..FeedRecord::default()
                };
                feed_repo.write_to_batch(&mut batch, &owner, &rec)?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_feed_status") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let created_at = cols.text(row, "created_at");
                let id_val = cols.opt_i64(row, "id").unwrap_or(rowid);
                let rec = FeedRecord {
                    seq: migrated_seq(table_tag::FEED_STATUS, id_val),
                    kind: Some(FeedKind::Status),
                    created_at_ms: parse_iso_to_ms(&created_at),
                    created_at,
                    user_id: cols.text(row, "user_id"),
                    display_name: cols.text(row, "display_name"),
                    status: cols.text(row, "status"),
                    status_description: cols.text(row, "status_description"),
                    previous_status: cols.text(row, "previous_status"),
                    previous_status_description: cols.text(row, "previous_status_description"),
                    ..FeedRecord::default()
                };
                feed_repo.write_to_batch(&mut batch, &owner, &rec)?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_feed_bio") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let created_at = cols.text(row, "created_at");
                let id_val = cols.opt_i64(row, "id").unwrap_or(rowid);
                let rec = FeedRecord {
                    seq: migrated_seq(table_tag::FEED_BIO, id_val),
                    kind: Some(FeedKind::Bio),
                    created_at_ms: parse_iso_to_ms(&created_at),
                    created_at,
                    user_id: cols.text(row, "user_id"),
                    display_name: cols.text(row, "display_name"),
                    bio: cols.text(row, "bio"),
                    previous_bio: cols.text(row, "previous_bio"),
                    ..FeedRecord::default()
                };
                feed_repo.write_to_batch(&mut batch, &owner, &rec)?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_feed_avatar") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let created_at = cols.text(row, "created_at");
                let id_val = cols.opt_i64(row, "id").unwrap_or(rowid);
                let rec = FeedRecord {
                    seq: migrated_seq(table_tag::FEED_AVATAR, id_val),
                    kind: Some(FeedKind::Avatar),
                    created_at_ms: parse_iso_to_ms(&created_at),
                    created_at,
                    user_id: cols.text(row, "user_id"),
                    display_name: cols.text(row, "display_name"),
                    owner_id: cols.text(row, "owner_id"),
                    avatar_name: cols.text(row, "avatar_name"),
                    avatar_image_url: cols.text(row, "current_avatar_image_url"),
                    avatar_thumbnail_url: cols.text(row, "current_avatar_thumbnail_image_url"),
                    previous_avatar_image_url: cols.text(row, "previous_current_avatar_image_url"),
                    previous_avatar_thumbnail_url: cols
                        .text(row, "previous_current_avatar_thumbnail_image_url"),
                    ..FeedRecord::default()
                };
                feed_repo.write_to_batch(&mut batch, &owner, &rec)?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_feed_online_offline") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let created_at = cols.text(row, "created_at");
                let id_val = cols.opt_i64(row, "id").unwrap_or(rowid);
                let rec = FeedRecord {
                    seq: migrated_seq(table_tag::FEED_ONLINE_OFFLINE, id_val),
                    kind: Some(FeedKind::OnlineOffline),
                    created_at_ms: parse_iso_to_ms(&created_at),
                    created_at,
                    user_id: cols.text(row, "user_id"),
                    display_name: cols.text(row, "display_name"),
                    event_type: cols.text(row, "type"),
                    location: cols.text(row, "location"),
                    world_name: cols.text(row, "world_name"),
                    time_ms: cols.i64(row, "time"),
                    group_name: cols.text(row, "group_name"),
                    ..FeedRecord::default()
                };
                feed_repo.write_to_batch(&mut batch, &owner, &rec)?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_self_profile_log") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let created_at = cols.text(row, "created_at");
                let id_val = cols.opt_i64(row, "id").unwrap_or(rowid);
                let rec = FeedRecord {
                    seq: migrated_seq(table_tag::SELF_PROFILE_LOG, id_val),
                    kind: Some(FeedKind::SelfProfile),
                    created_at_ms: parse_iso_to_ms(&created_at),
                    created_at,
                    user_id: owner.clone(),
                    event_type: cols.text(row, "field"),
                    bio: cols.text(row, "value"),
                    previous_bio: cols.text(row, "previous_value"),
                    ..FeedRecord::default()
                };
                feed_repo.write_to_batch(&mut batch, &owner, &rec)?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_friend_log_current") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let rec = FriendCurrentRecord {
                    user_id: cols.text(row, "user_id"),
                    display_name: cols.text(row, "display_name"),
                    trust_level: cols.text(row, "trust_level"),
                    friend_number: cols.i64(row, "friend_number"),
                };
                batch.put_typed(
                    Partition::Friends,
                    crate::keys::tagged_entity_key(b'c', &owner, &rec.user_id),
                    &rec,
                )?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_friend_log_history") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let created_at = cols.text(row, "created_at");
                let id_val = cols.opt_i64(row, "id").unwrap_or(rowid);
                let rec = FriendLogEventRecord {
                    seq: migrated_seq(table_tag::FRIEND_LOG_HISTORY, id_val),
                    created_at_ms: parse_iso_to_ms(&created_at),
                    created_at,
                    event_type: cols.text(row, "type"),
                    user_id: cols.text(row, "user_id"),
                    display_name: cols.text(row, "display_name"),
                    previous_display_name: cols.text(row, "previous_display_name"),
                    trust_level: cols.text(row, "trust_level"),
                    previous_trust_level: cols.text(row, "previous_trust_level"),
                    friend_number: cols.i64(row, "friend_number"),
                };
                friends_repo.write_history_to_batch(&mut batch, &owner, &rec)?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_notifications") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let created_at = cols.text(row, "created_at");
                let expired = cols.bool(row, "expired");
                let seen = if col_map.contains_key("seen") {
                    cols.bool(row, "seen")
                } else {
                    expired
                };
                let rec = NotificationRecord {
                    id: cols.text(row, "id"),
                    version: Some(NotificationVersion::V1),
                    seq: migrated_seq(table_tag::NOTIF_V1, rowid),
                    created_at_ms: parse_iso_to_ms(&created_at),
                    created_at,
                    notification_type: cols.text(row, "type"),
                    sender_user_id: cols.text(row, "sender_user_id"),
                    sender_username: cols.text(row, "sender_username"),
                    receiver_user_id: cols.text(row, "receiver_user_id"),
                    message: cols.text(row, "message"),
                    world_id: cols.text(row, "world_id"),
                    world_name: cols.text(row, "world_name"),
                    image_url: cols.text(row, "image_url"),
                    invite_message: cols.text(row, "invite_message"),
                    request_message: cols.text(row, "request_message"),
                    response_message: cols.text(row, "response_message"),
                    location: cols.text(row, "location"),
                    expired,
                    seen,
                    ..NotificationRecord::default()
                };
                notif_repo.write_to_batch(&mut batch, &owner, &rec)?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_notifications_v2") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let created_at = cols.text(row, "created_at");
                let rec = NotificationRecord {
                    id: cols.text(row, "id"),
                    version: Some(NotificationVersion::V2),
                    seq: migrated_seq(table_tag::NOTIF_V2, rowid),
                    created_at_ms: parse_iso_to_ms(&created_at),
                    created_at,
                    updated_at: cols.text(row, "updated_at"),
                    expires_at: cols.text(row, "expires_at"),
                    notification_type: cols.text(row, "type"),
                    link: cols.text(row, "link"),
                    link_text: cols.text(row, "link_text"),
                    message: cols.text(row, "message"),
                    title: cols.text(row, "title"),
                    image_url: cols.text(row, "image_url"),
                    seen: cols.bool(row, "seen"),
                    sender_user_id: cols.text(row, "sender_user_id"),
                    sender_username: cols.text(row, "sender_username"),
                    data_json: cols.text(row, "data"),
                    responses_json: cols.text(row, "responses"),
                    details_json: cols.text(row, "details"),
                    ..NotificationRecord::default()
                };
                notif_repo.write_to_batch(&mut batch, &owner, &rec)?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_app_notification_log") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let created_at = cols.text(row, "created_at");
                let rec = NotificationRecord {
                    id: cols.text(row, "id"),
                    version: Some(NotificationVersion::AppLog),
                    seq: migrated_seq(table_tag::APP_NOTIF_LOG, rowid),
                    created_at_ms: parse_iso_to_ms(&created_at),
                    created_at,
                    notification_type: cols.text(row, "type"),
                    subject_id: cols.text(row, "subject_id"),
                    subject_name: cols.text(row, "subject_name"),
                    image_url: cols.text(row, "image_url"),
                    message_key: cols.text(row, "message_key"),
                    message_params_json: cols.text(row, "message_params"),
                    seen: true,
                    ..NotificationRecord::default()
                };
                notif_repo.write_to_batch(&mut batch, &owner, &rec)?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_moderation") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let rec = LocalModerationRecord {
                    user_id: cols.text(row, "user_id"),
                    updated_at: cols.text(row, "updated_at"),
                    display_name: cols.text(row, "display_name"),
                    block: cols.bool(row, "block"),
                    mute: cols.bool(row, "mute"),
                };
                batch.put_typed(
                    Partition::LocalModeration,
                    crate::keys::entity_key(&owner, &rec.user_id),
                    &rec,
                )?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_notes") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let rec = UserNoteRecord {
                    user_id: cols.text(row, "user_id"),
                    display_name: cols.text(row, "display_name"),
                    note: cols.text(row, "note"),
                    created_at: cols.text(row, "created_at"),
                };
                batch.put_typed(
                    Partition::Memos,
                    crate::keys::tagged_entity_key(b'n', &owner, &rec.user_id),
                    &rec,
                )?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_profile_bio") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let bio_links_raw = cols.text(row, "bio_links");
                let bio_links: Vec<String> =
                    serde_json::from_str(&bio_links_raw).unwrap_or_default();
                let rec = ProfileBioRecord {
                    user_id: cols.text(row, "user_id"),
                    bio: cols.text(row, "bio"),
                    bio_links,
                    checked_at: cols.text(row, "checked_at"),
                };
                batch.put_typed(
                    Partition::ProfileBio,
                    crate::keys::entity_key(&owner, &rec.user_id),
                    &rec,
                )?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_avatar_history") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let rec = AvatarHistoryRecord {
                    avatar_id: cols.text(row, "avatar_id"),
                    created_at: cols.text(row, "created_at"),
                    time_ms: cols.i64(row, "time"),
                };
                batch.put_typed(
                    Partition::Avatars,
                    crate::keys::tagged_entity_key(b'h', &owner, &rec.avatar_id),
                    &rec,
                )?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_avatar_wear_log") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let started_at = cols.text(row, "started_at");
                let ended_at = cols.text(row, "ended_at");
                let id_val = cols.opt_i64(row, "id").unwrap_or(rowid);
                let rec = AvatarWearLogRecord {
                    seq: migrated_seq(table_tag::AVATAR_WEAR_LOG, id_val),
                    avatar_id: cols.text(row, "avatar_id"),
                    started_at_ms: parse_iso_to_ms(&started_at),
                    started_at,
                    ended_at_ms: parse_iso_to_ms(&ended_at),
                    ended_at,
                    time_ms: cols.i64(row, "time"),
                };
                let key =
                    crate::keys::tagged_ts_key(b'w', &owner, rec.ended_at_ms, rec.seq);
                batch.put_typed(Partition::Avatars, key, &rec)?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_mutual_graph_friends") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                MutualGraphRepo::new(store).add_friend(&owner, &cols.text(row, "friend_id"))?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_mutual_graph_links") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                batch.put_bytes(
                    Partition::MutualGraph,
                    crate::keys::composite_key(
                        b'l',
                        &owner,
                        &cols.text(row, "friend_id"),
                        &cols.text(row, "mutual_id"),
                    ),
                    &[],
                )?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_mutual_graph_meta") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let rec = MutualGraphMetaRecord {
                    friend_id: cols.text(row, "friend_id"),
                    last_fetched_at: cols.text(row, "last_fetched_at"),
                    opted_out: cols.bool(row, "opted_out"),
                    total_count: cols.opt_i64(row, "total_count"),
                };
                batch.put_typed(
                    Partition::MutualGraph,
                    crate::keys::tagged_entity_key(b'm', &owner, &rec.friend_id),
                    &rec,
                )?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_activity_sync_state_v2") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let rec = ActivitySyncStateRecord {
                    user_id: cols.text(row, "user_id"),
                    updated_at: cols.text(row, "updated_at"),
                    is_self: cols.bool(row, "is_self"),
                    source_last_created_at: cols.text(row, "source_last_created_at"),
                    pending_session_start_at: cols.opt_i64(row, "pending_session_start_at"),
                    cached_range_days: cols.i64(row, "cached_range_days"),
                };
                batch.put_typed(
                    Partition::Activity,
                    crate::keys::tagged_entity_key(b's', &owner, &rec.user_id),
                    &rec,
                )?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_activity_sessions_v2") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let sid = cols.opt_i64(row, "session_id").unwrap_or(rowid);
                let start_at = cols.i64(row, "start_at");
                let rec = ActivitySessionRecord {
                    session_id: migrated_seq(table_tag::ACTIVITY_SESSION, sid),
                    user_id: cols.text(row, "user_id"),
                    start_at,
                    end_at: cols.i64(row, "end_at"),
                    is_open_tail: cols.bool(row, "is_open_tail"),
                    source_revision: cols.text(row, "source_revision"),
                };
                let key = crate::keys::tagged_ts_key(
                    b'e',
                    &owner,
                    start_at.max(0) as u64,
                    rec.session_id,
                );
                batch.put_typed(Partition::Activity, key, &rec)?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_activity_bucket_cache_v2") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let rec = ActivityBucketCacheRecord {
                    user_id: cols.text(row, "user_id"),
                    target_user_id: cols.text(row, "target_user_id"),
                    range_days: cols.i64(row, "range_days"),
                    view_kind: cols.text(row, "view_kind"),
                    exclude_key: cols.text(row, "exclude_key"),
                    bucket_version: cols.i64(row, "bucket_version"),
                    raw_buckets_json: cols.text(row, "raw_buckets_json"),
                    normalized_buckets_json: cols.text(row, "normalized_buckets_json"),
                    built_from_cursor: cols.text(row, "built_from_cursor"),
                    summary_json: cols.text(row, "summary_json"),
                    built_at: cols.text(row, "built_at"),
                };
                let comp = format!(
                    "{}|{}|{}|{}|{}",
                    rec.user_id, rec.target_user_id, rec.range_days, rec.view_kind, rec.exclude_key
                );
                batch.put_typed(
                    Partition::Activity,
                    crate::keys::tagged_entity_key(b'b', &owner, &comp),
                    &rec,
                )?;
                return Ok(());
            }
            if let Some(prefix) = split_prefixed(&lower, "_activity_page_cache") {
                let owner = owner_ctx.owner_for_prefix(prefix);
                let rec = ActivityPageCacheRecord {
                    user_id: cols.text(row, "user_id"),
                    range_days: cols.i64(row, "range_days"),
                    payload_version: cols.i64(row, "payload_version"),
                    built_from_cursor: cols.text(row, "built_from_cursor"),
                    payload_json: cols.text(row, "payload_json"),
                    built_at: cols.text(row, "built_at"),
                };
                let key = crate::keys::composite_key(
                    b'p',
                    &owner,
                    &rec.user_id,
                    &rec.range_days.to_string(),
                );
                batch.put_typed(Partition::Activity, key, &rec)?;
                return Ok(());
            }

            // --- Fallback: preserve any unknown/auxiliary table losslessly in Meta ---
            let mut object = Map::new();
            for (index, name) in all_names.iter().enumerate() {
                if index == 0 {
                    continue;
                }
                let value = row
                    .get_ref(index)
                    .map_err(|e| StoreError::Sqlite(e.to_string()))?;
                object.insert(name.clone(), value_ref_to_json(value));
            }
            let key = format!("{table}/{rowid}");
            let partition = if lower == "owners" {
                Partition::Meta
            } else {
                Partition::for_legacy_table(table)
            };
            batch.put_json(partition, key.as_bytes(), &Value::Object(object))?;
            Ok(())
        })();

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

fn read_cache_entity(cols: &RowCols<'_>, row: &Row<'_>) -> CacheEntityRecord {
    CacheEntityRecord {
        id: cols.text(row, "id"),
        added_at: cols.text(row, "added_at"),
        author_id: cols.text(row, "author_id"),
        author_name: cols.text(row, "author_name"),
        created_at: cols.text(row, "created_at"),
        description: cols.text(row, "description"),
        image_url: cols.text(row, "image_url"),
        name: cols.text(row, "name"),
        release_status: cols.text(row, "release_status"),
        thumbnail_image_url: cols.text(row, "thumbnail_image_url"),
        updated_at: cols.text(row, "updated_at"),
        version: cols.i64(row, "version"),
    }
}

fn value_ref_to_json(value: ValueRef<'_>) -> Value {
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

/// Summary helper for reading per-table row counts from a [`BTreeMap`].
#[must_use]
pub fn stats_by_table(report: &ImportReport) -> BTreeMap<&str, usize> {
    report
        .table_stats
        .iter()
        .map(|s| (s.table.as_str(), s.rows))
        .collect()
}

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
        let backup =
            Backup::new(&source_snapshot, &mut destination).map_err(|e| StoreError::Sqlite(e.to_string()))?;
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

/// Writes `configs` key-value pairs into a SQLite database file (used only when
/// preserving telemetry identifiers across legacy VRCX SQLite import staging).
pub fn write_sqlite_configs(
    sqlite_path: &Path,
    entries: &[(String, String)],
    replace: bool,
) -> Result<()> {
    if entries.is_empty() {
        return Ok(());
    }
    let conn = Connection::open(sqlite_path).map_err(|e| StoreError::Sqlite(e.to_string()))?;
    let verb = if replace {
        "INSERT OR REPLACE"
    } else {
        "INSERT OR IGNORE"
    };
    let sql = format!("{verb} INTO configs (key, value) VALUES (?1, ?2)");
    for (key, value) in entries {
        conn.execute(&sql, [key, value])
            .map_err(|e| StoreError::Sqlite(e.to_string()))?;
    }
    Ok(())
}
