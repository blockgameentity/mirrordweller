//! Screenshot metadata cache, indexed library files, filter queries, and
//! thumbnail cache backed by [`Partition::ScreenshotCache`].

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::keys::{contains_ci, tagged_entity_key, tagged_entity_prefix};
use crate::partition::Partition;
use crate::store::{FjallStore, Result};

const TAG_META_CACHE: u8 = b'c';
const TAG_FILE: u8 = b'f';
const TAG_THUMB: u8 = b't';

/// Cached metadata payload for a screenshot file path (`cache` table).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenshotMetaCacheRecord {
    pub file_path: String,
    pub metadata: Option<String>,
    pub cached_at: i64,
}

/// Indexed screenshot library file (`screenshot_files` table).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenshotFileRecord {
    pub path: String,
    pub scan_root: String,
    pub folder_path: String,
    pub file_name: String,
    pub size_bytes: i64,
    pub modified_at: i64,
    pub created_at: Option<i64>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub world_id: Option<String>,
    pub world_name: Option<String>,
    pub captured_at: Option<String>,
    pub captured_at_ms: i64,
    pub metadata_json: Option<String>,
    pub index_version: i64,
    pub indexed_at: i64,
    pub error: Option<String>,
}

/// Thumbnail cache entry (`screenshot_thumbnail_cache` table).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenshotThumbnailRecord {
    pub thumb_path: String,
    pub source_path: String,
    pub cache_key: String,
    pub size_bytes: i64,
    pub modified_at: i64,
    pub created_at: i64,
    pub last_used_at: i64,
}

/// Matching mode for `people` filter criteria.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ScreenshotPeopleMatch {
    #[default]
    Any,
    All,
}

/// Filter parameters for querying screenshots under a scan root.
#[derive(Debug, Clone, Default)]
pub struct ScreenshotFilter {
    pub from_ms: Option<i64>,
    pub to_ms: Option<i64>,
    pub world_ids: Vec<String>,
    pub people: Vec<String>,
    pub people_match: ScreenshotPeopleMatch,
    pub text: String,
}

/// Typed repository backed by [`Partition::ScreenshotCache`].
pub struct ScreenshotCacheRepo<'a> {
    store: &'a FjallStore,
}

impl<'a> ScreenshotCacheRepo<'a> {
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    // --- Raw metadata cache ---

    pub fn put_meta(&self, record: &ScreenshotMetaCacheRecord) -> Result<()> {
        self.store.put_typed(
            Partition::ScreenshotCache,
            tagged_entity_key(TAG_META_CACHE, "", &record.file_path),
            record,
        )
    }

    pub fn get_meta(&self, file_path: &str) -> Result<Option<ScreenshotMetaCacheRecord>> {
        self.store.get_typed(
            Partition::ScreenshotCache,
            tagged_entity_key(TAG_META_CACHE, "", file_path),
        )
    }

    // --- Indexed library files ---

    pub fn upsert_file(&self, record: &ScreenshotFileRecord) -> Result<()> {
        self.store.put_typed(
            Partition::ScreenshotCache,
            tagged_entity_key(TAG_FILE, &record.scan_root, &record.path),
            record,
        )
    }

    pub fn upsert_files(&self, records: &[ScreenshotFileRecord]) -> Result<()> {
        let mut batch = self.store.batch();
        for record in records {
            batch.put_typed(
                Partition::ScreenshotCache,
                tagged_entity_key(TAG_FILE, &record.scan_root, &record.path),
                record,
            )?;
        }
        batch.commit()
    }

    pub fn get_file(&self, scan_root: &str, path: &str) -> Result<Option<ScreenshotFileRecord>> {
        self.store.get_typed(
            Partition::ScreenshotCache,
            tagged_entity_key(TAG_FILE, scan_root, path),
        )
    }

    pub fn delete_file(&self, scan_root: &str, path: &str) -> Result<()> {
        self.store.delete_bytes(
            Partition::ScreenshotCache,
            &tagged_entity_key(TAG_FILE, scan_root, path),
        )
    }

    pub fn list_files_for_root(&self, scan_root: &str) -> Result<Vec<ScreenshotFileRecord>> {
        let rows = self.store.scan_prefix_typed::<ScreenshotFileRecord>(
            Partition::ScreenshotCache,
            tagged_entity_prefix(TAG_FILE, scan_root),
        )?;
        let mut out: Vec<_> = rows.into_iter().map(|(_, v)| v).collect();
        out.sort_by(|a, b| {
            b.captured_at_ms
                .cmp(&a.captured_at_ms)
                .then_with(|| a.path.cmp(&b.path))
        });
        Ok(out)
    }

    /// Queries screenshots under `scan_root` using time, world, people, and text filters.
    pub fn query_filtered(
        &self,
        scan_root: &str,
        filter: &ScreenshotFilter,
        limit: Option<usize>,
    ) -> Result<Vec<ScreenshotFileRecord>> {
        let files = self.list_files_for_root(scan_root)?;
        let worlds: BTreeSet<&str> = filter
            .world_ids
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        let people: BTreeSet<&str> = filter
            .people
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        let text_exact = filter.text.trim();
        let text_lower = text_exact.to_lowercase();
        let max = limit.unwrap_or(usize::MAX);

        let mut out = Vec::new();
        for file in files {
            if let Some(from_ms) = filter.from_ms {
                if file.captured_at_ms < from_ms {
                    continue;
                }
            }
            if let Some(to_ms) = filter.to_ms {
                if file.captured_at_ms >= to_ms {
                    continue;
                }
            }
            if !worlds.is_empty() {
                let wid = file.world_id.as_deref().unwrap_or("");
                if !worlds.contains(wid) {
                    continue;
                }
            }
            if !people.is_empty() || !text_lower.is_empty() {
                let players = extract_players(file.metadata_json.as_deref());
                if !people.is_empty() {
                    let matched = players
                        .iter()
                        .filter(|(id, _)| people.contains(id.as_str()))
                        .map(|(id, _)| id.as_str())
                        .collect::<BTreeSet<_>>()
                        .len();
                    let ok = match filter.people_match {
                        ScreenshotPeopleMatch::Any => matched > 0,
                        ScreenshotPeopleMatch::All => matched == people.len(),
                    };
                    if !ok {
                        continue;
                    }
                }
                if !text_lower.is_empty() {
                    let hit = contains_ci(file.world_name.as_deref().unwrap_or(""), &text_lower)
                        || contains_ci(&file.file_name, &text_lower)
                        || file.world_id.as_deref() == Some(text_exact)
                        || players
                            .iter()
                            .any(|(id, name)| id == text_exact || contains_ci(name, &text_lower));
                    if !hit {
                        continue;
                    }
                }
            }
            out.push(file);
            if out.len() >= max {
                break;
            }
        }
        Ok(out)
    }

    // --- Thumbnail cache ---

    pub fn upsert_thumbnail(&self, record: &ScreenshotThumbnailRecord) -> Result<()> {
        self.store.put_typed(
            Partition::ScreenshotCache,
            tagged_entity_key(TAG_THUMB, "", &record.thumb_path),
            record,
        )
    }

    pub fn delete_thumbnail(&self, thumb_path: &str) -> Result<()> {
        self.store.delete_bytes(
            Partition::ScreenshotCache,
            &tagged_entity_key(TAG_THUMB, "", thumb_path),
        )
    }

    pub fn list_thumbnails(&self) -> Result<Vec<ScreenshotThumbnailRecord>> {
        let rows = self.store.scan_prefix_typed::<ScreenshotThumbnailRecord>(
            Partition::ScreenshotCache,
            tagged_entity_prefix(TAG_THUMB, ""),
        )?;
        Ok(rows.into_iter().map(|(_, v)| v).collect())
    }
}

fn extract_players(metadata_json: Option<&str>) -> Vec<(String, String)> {
    let Some(raw) = metadata_json else {
        return Vec::new();
    };
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let Some(Value::Array(players)) = map.get("players") else {
        return Vec::new();
    };
    players
        .iter()
        .filter_map(|p| {
            let obj = p.as_object()?;
            let id = obj
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let name = obj
                .get("displayName")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            Some((id, name))
        })
        .collect()
}
