use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use vrcx_0_core::screenshots::{
    ScreenshotFolderInfo, ScreenshotFolderTree, ScreenshotLibraryImage,
    ScreenshotLibraryScanStatus, ScreenshotMetadata, ScreenshotTimeWindow, ScreenshotWindowImages,
};
use vrcx_0_core::time::now_unix_seconds;
use vrcx_0_store_fjall::keys::{tagged_entity_key, tagged_entity_prefix};
use vrcx_0_store_fjall::{
    FjallStore, Partition, ScreenshotCacheRepo, ScreenshotFileRecord, ScreenshotMetaCacheRecord,
    ScreenshotThumbnailRecord,
};

use crate::database::fjall_path_for;
use crate::Result;

pub const SCREENSHOT_LIBRARY_INDEX_VERSION: i64 = 2;

const TAG_META_CACHE: u8 = b'c';
const TAG_FILE: u8 = b'f';
const TAG_THUMB: u8 = b't';

#[derive(Clone, Debug)]
pub struct ScreenshotLibraryEntry {
    pub scan_root: String,
    pub path: String,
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
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct ScreenshotLibraryCachedState {
    pub size_bytes: i64,
    pub modified_at: i64,
    pub index_version: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ScreenshotLibraryNeighbor {
    pub path: String,
    pub folder_path: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ScreenshotLibraryNavigation {
    pub previous: Option<ScreenshotLibraryNeighbor>,
    pub next: Option<ScreenshotLibraryNeighbor>,
}

pub struct ScreenshotThumbnailCacheEntry {
    pub thumb_path: String,
    pub source_path: String,
    pub cache_key: String,
    pub size_bytes: i64,
    pub modified_at: i64,
    pub last_used_at: i64,
}

#[derive(Clone)]
pub struct MetadataCacheDb {
    inner: Arc<MetadataCacheDbInner>,
}

struct MetadataCacheDbInner {
    store: Arc<FjallStore>,
    scan_status: Mutex<ScreenshotLibraryScanStatus>,
    scan_running: AtomicBool,
}

impl MetadataCacheDb {
    pub fn new(db_path: &Path) -> Result<Self> {
        let fjall_path = fjall_path_for(db_path);
        let store = Arc::new(FjallStore::open(&fjall_path)?);
        let thumbnail_dir = db_path
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .join("ScreenshotThumbs");
        normalize_thumbnail_cache_paths(&store, &thumbnail_dir)?;
        Ok(Self {
            inner: Arc::new(MetadataCacheDbInner {
                store,
                scan_status: Mutex::new(ScreenshotLibraryScanStatus::default()),
                scan_running: AtomicBool::new(false),
            }),
        })
    }

    pub fn is_cached(&self, file_path: &str) -> bool {
        ScreenshotCacheRepo::new(&self.inner.store)
            .get_meta(file_path)
            .ok()
            .flatten()
            .is_some()
    }

    pub fn get_metadata(&self, file_path: &str) -> Option<String> {
        ScreenshotCacheRepo::new(&self.inner.store)
            .get_meta(file_path)
            .ok()
            .flatten()
            .and_then(|record| record.metadata)
    }

    pub fn bulk_add(&self, entries: &[(String, Option<String>)]) -> Result<()> {
        if entries.is_empty() {
            return Ok(());
        }
        let repo = ScreenshotCacheRepo::new(&self.inner.store);
        let now = now_unix_seconds();
        let mut batch = self.inner.store.batch();
        let mut changed = false;
        for (path, meta) in entries {
            if repo.get_meta(path)?.is_some() {
                continue;
            }
            let record = ScreenshotMetaCacheRecord {
                file_path: path.clone(),
                metadata: meta.clone(),
                cached_at: now,
            };
            batch.put_typed(
                Partition::ScreenshotCache,
                tagged_entity_key(TAG_META_CACHE, "", path),
                &record,
            )?;
            changed = true;
        }
        if changed {
            batch.commit()?;
        }
        Ok(())
    }

    pub fn scan_status(&self) -> ScreenshotLibraryScanStatus {
        self.inner.scan_status.lock().unwrap().clone()
    }

    pub fn set_scan_status(&self, status: ScreenshotLibraryScanStatus) {
        *self.inner.scan_status.lock().unwrap() = status;
    }

    pub fn try_begin_scan(&self) -> bool {
        self.inner
            .scan_running
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }

    pub fn finish_scan(&self, status: ScreenshotLibraryScanStatus) {
        self.set_scan_status(status);
        self.inner.scan_running.store(false, Ordering::SeqCst);
    }

    pub fn library_file_states(&self, root: &str) -> HashMap<String, ScreenshotLibraryCachedState> {
        let Ok(files) = ScreenshotCacheRepo::new(&self.inner.store).list_files_for_root(root)
        else {
            return HashMap::new();
        };
        files
            .into_iter()
            .map(|rec| {
                (
                    rec.path,
                    ScreenshotLibraryCachedState {
                        size_bytes: rec.size_bytes,
                        modified_at: rec.modified_at,
                        index_version: rec.index_version,
                    },
                )
            })
            .collect()
    }

    pub fn replace_library_entries(
        &self,
        root: &str,
        seen: &HashSet<String>,
        entries: &[ScreenshotLibraryEntry],
        prune_missing: bool,
    ) -> Result<usize> {
        let now = now_unix_seconds();
        let mut batch = self.inner.store.batch();
        let mut changed = false;

        for entry in entries {
            let record = ScreenshotFileRecord {
                path: entry.path.clone(),
                scan_root: entry.scan_root.clone(),
                folder_path: entry.folder_path.clone(),
                file_name: entry.file_name.clone(),
                size_bytes: entry.size_bytes,
                modified_at: entry.modified_at,
                created_at: entry.created_at,
                width: entry.width,
                height: entry.height,
                world_id: entry.world_id.clone(),
                world_name: entry.world_name.clone(),
                captured_at: entry.captured_at.clone(),
                captured_at_ms: entry.captured_at_ms,
                metadata_json: entry.metadata_json.clone(),
                index_version: SCREENSHOT_LIBRARY_INDEX_VERSION,
                indexed_at: now,
                error: entry.error.clone(),
            };
            batch.put_typed(
                Partition::ScreenshotCache,
                tagged_entity_key(TAG_FILE, &record.scan_root, &record.path),
                &record,
            )?;
            changed = true;
        }

        let mut deleted = 0;
        if prune_missing {
            let existing = ScreenshotCacheRepo::new(&self.inner.store).list_files_for_root(root)?;
            for rec in existing {
                if !seen.contains(&rec.path) {
                    batch.delete(
                        Partition::ScreenshotCache,
                        tagged_entity_key(TAG_FILE, root, &rec.path),
                    )?;
                    deleted += 1;
                    changed = true;
                }
            }
        }

        if changed {
            batch.commit()?;
        }
        Ok(deleted)
    }

    #[doc(hidden)]
    pub fn mark_library_entry_stale_for_test(&self, path: &str) -> Result<()> {
        let rows = self.inner.store.scan_prefix_typed::<ScreenshotFileRecord>(
            Partition::ScreenshotCache,
            [TAG_FILE, 0u8],
        )?;
        let mut batch = self.inner.store.batch();
        let mut changed = false;
        for (key, mut rec) in rows {
            if rec.path == path {
                rec.index_version = 0;
                rec.metadata_json = None;
                batch.put_typed(Partition::ScreenshotCache, key, &rec)?;
                changed = true;
            }
        }
        if changed {
            batch.commit()?;
        }
        Ok(())
    }

    pub fn screenshot_folder_tree_for_root(&self, root_path: &str) -> Result<ScreenshotFolderTree> {
        let files = ScreenshotCacheRepo::new(&self.inner.store).list_files_for_root(root_path)?;
        let mut direct_counts: HashMap<String, usize> = HashMap::new();
        let mut latest_modified_by_folder: HashMap<String, i64> = HashMap::new();

        for file in files {
            *direct_counts.entry(file.folder_path.clone()).or_default() += 1;
            latest_modified_by_folder
                .entry(file.folder_path)
                .and_modify(|latest| *latest = (*latest).max(file.modified_at))
                .or_insert(file.modified_at);
        }

        if root_path.is_empty() {
            return Ok(ScreenshotFolderTree {
                root_path: root_path.to_string(),
                folders: Vec::new(),
            });
        }

        let root = PathBuf::from(root_path);
        let mut folder_paths = HashSet::new();
        folder_paths.insert(root_path.to_string());
        for folder in direct_counts.keys() {
            let mut current = PathBuf::from(folder);
            loop {
                folder_paths.insert(path_string(&current));
                if current == root {
                    break;
                }
                let Some(parent) = current.parent() else {
                    break;
                };
                current = parent.to_path_buf();
            }
        }

        let mut children_by_parent: HashMap<String, Vec<String>> = HashMap::new();
        for folder in &folder_paths {
            let path = PathBuf::from(folder);
            let parent_path = path.parent().map(path_string);
            if let Some(parent_path) = parent_path {
                if folder_paths.contains(&parent_path) {
                    children_by_parent
                        .entry(parent_path)
                        .or_default()
                        .push(folder.clone());
                }
            }
        }

        fn total_count(
            path: &str,
            direct_counts: &HashMap<String, usize>,
            children_by_parent: &HashMap<String, Vec<String>>,
        ) -> usize {
            let own = direct_counts.get(path).copied().unwrap_or(0);
            own + children_by_parent
                .get(path)
                .into_iter()
                .flatten()
                .map(|child| total_count(child, direct_counts, children_by_parent))
                .sum::<usize>()
        }

        let mut folders: Vec<ScreenshotFolderInfo> = folder_paths
            .into_iter()
            .map(|folder| {
                let path = PathBuf::from(&folder);
                let parent_path = path.parent().map(path_string).filter(|parent| {
                    parent == root_path || children_by_parent.contains_key(parent)
                });
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| folder.clone());
                ScreenshotFolderInfo {
                    latest_modified_at: latest_modified_by_folder.get(&folder).copied(),
                    image_count: u32::try_from(direct_counts.get(&folder).copied().unwrap_or(0))
                        .unwrap_or(u32::MAX),
                    total_image_count: u32::try_from(total_count(
                        &folder,
                        &direct_counts,
                        &children_by_parent,
                    ))
                    .unwrap_or(u32::MAX),
                    path: folder,
                    parent_path,
                    name,
                }
            })
            .collect();
        folders.sort_by(|left, right| {
            left.path
                .to_lowercase()
                .cmp(&right.path.to_lowercase())
                .then_with(|| left.path.cmp(&right.path))
        });

        Ok(ScreenshotFolderTree {
            root_path: root_path.to_string(),
            folders,
        })
    }

    pub fn list_screenshot_folder_images_for_root(
        &self,
        root_path: &str,
        folder_path: &str,
    ) -> Result<Vec<ScreenshotLibraryImage>> {
        let mut files: Vec<ScreenshotFileRecord> = ScreenshotCacheRepo::new(&self.inner.store)
            .list_files_for_root(root_path)?
            .into_iter()
            .filter(|rec| rec.folder_path == folder_path)
            .collect();
        files.sort_by(|a, b| {
            a.file_name
                .cmp(&b.file_name)
                .then_with(|| a.modified_at.cmp(&b.modified_at))
        });
        Ok(files.into_iter().map(record_to_image).collect())
    }

    pub fn random_screenshot_path_in_folder_tree_for_root(
        &self,
        root_path: &str,
        folder_path: &str,
    ) -> Result<Option<String>> {
        let mut descendant_prefix = folder_path.to_string();
        if !descendant_prefix.ends_with(std::path::MAIN_SEPARATOR) {
            descendant_prefix.push(std::path::MAIN_SEPARATOR);
        }
        let candidates: Vec<String> = ScreenshotCacheRepo::new(&self.inner.store)
            .list_files_for_root(root_path)?
            .into_iter()
            .filter(|rec| {
                rec.folder_path == folder_path || rec.folder_path.starts_with(&descendant_prefix)
            })
            .map(|rec| rec.path)
            .collect();
        if candidates.is_empty() {
            return Ok(None);
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let idx = (nanos as usize) % candidates.len();
        Ok(Some(candidates[idx].clone()))
    }

    pub fn screenshot_library_navigation_for_root(
        &self,
        root_path: &str,
        current_path: &str,
    ) -> Result<Option<ScreenshotLibraryNavigation>> {
        let mut files =
            ScreenshotCacheRepo::new(&self.inner.store).list_files_for_root(root_path)?;
        files.sort_by(|a, b| {
            a.folder_path
                .to_lowercase()
                .cmp(&b.folder_path.to_lowercase())
                .then_with(|| a.folder_path.cmp(&b.folder_path))
                .then_with(|| a.file_name.cmp(&b.file_name))
                .then_with(|| a.modified_at.cmp(&b.modified_at))
                .then_with(|| a.path.cmp(&b.path))
        });
        let Some(pos) = files.iter().position(|rec| rec.path == current_path) else {
            return Ok(None);
        };
        let previous = pos
            .checked_sub(1)
            .and_then(|idx| files.get(idx))
            .map(|rec| ScreenshotLibraryNeighbor {
                path: rec.path.clone(),
                folder_path: rec.folder_path.clone(),
            });
        let next = files.get(pos + 1).map(|rec| ScreenshotLibraryNeighbor {
            path: rec.path.clone(),
            folder_path: rec.folder_path.clone(),
        });
        Ok(Some(ScreenshotLibraryNavigation { previous, next }))
    }

    pub fn list_world_screenshots_for_root(
        &self,
        root_path: &str,
        world_id: &str,
    ) -> Result<Vec<ScreenshotLibraryImage>> {
        let mut files: Vec<ScreenshotFileRecord> = ScreenshotCacheRepo::new(&self.inner.store)
            .list_files_for_root(root_path)?
            .into_iter()
            .filter(|rec| rec.world_id.as_deref() == Some(world_id))
            .collect();
        files.sort_by(|a, b| {
            a.file_name
                .cmp(&b.file_name)
                .then_with(|| a.modified_at.cmp(&b.modified_at))
        });
        Ok(files.into_iter().map(record_to_image).collect())
    }

    pub fn list_screenshots_in_windows_for_root(
        &self,
        root_path: &str,
        windows: &[ScreenshotTimeWindow],
        limit_per_window: i64,
    ) -> Result<Vec<ScreenshotWindowImages>> {
        let mut files =
            ScreenshotCacheRepo::new(&self.inner.store).list_files_for_root(root_path)?;
        files.sort_by(|a, b| {
            a.captured_at_ms
                .cmp(&b.captured_at_ms)
                .then_with(|| a.path.cmp(&b.path))
        });
        let max_per_window = if limit_per_window < 0 {
            usize::MAX
        } else {
            limit_per_window as usize
        };
        Ok(windows
            .iter()
            .map(|window| {
                let mut total = 0i64;
                let mut images = Vec::new();
                for rec in &files {
                    if rec.captured_at_ms >= window.from_ms && rec.captured_at_ms <= window.to_ms {
                        total += 1;
                        if images.len() < max_per_window {
                            images.push(record_to_image(rec.clone()));
                        }
                    }
                }
                ScreenshotWindowImages { total, images }
            })
            .collect())
    }

    pub fn record_thumbnail_cache(
        &self,
        source_path: &str,
        thumb_path: &str,
        cache_key: &str,
        size_bytes: i64,
        modified_at: i64,
    ) {
        let now = now_unix_seconds();
        let repo = ScreenshotCacheRepo::new(&self.inner.store);
        let created_at = repo
            .list_thumbnails()
            .ok()
            .and_then(|list| list.into_iter().find(|t| t.thumb_path == thumb_path))
            .map(|t| t.created_at)
            .unwrap_or(now);
        let record = ScreenshotThumbnailRecord {
            thumb_path: thumb_path.to_owned(),
            source_path: source_path.to_owned(),
            cache_key: cache_key.to_owned(),
            size_bytes,
            modified_at,
            created_at,
            last_used_at: now,
        };
        if let Err(error) = repo.upsert_thumbnail(&record) {
            tracing::warn!(error = %error, thumb_path, "failed to record screenshot thumbnail cache entry");
        }
    }

    pub fn thumbnail_cache_entries(&self) -> Vec<ScreenshotThumbnailCacheEntry> {
        ScreenshotCacheRepo::new(&self.inner.store)
            .list_thumbnails()
            .unwrap_or_default()
            .into_iter()
            .map(|rec| ScreenshotThumbnailCacheEntry {
                thumb_path: rec.thumb_path,
                source_path: rec.source_path,
                cache_key: rec.cache_key,
                size_bytes: rec.size_bytes,
                modified_at: rec.modified_at,
                last_used_at: rec.last_used_at,
            })
            .collect()
    }

    pub fn thumbnail_cache_entries_for_source(
        &self,
        source_path: &str,
    ) -> Vec<ScreenshotThumbnailCacheEntry> {
        self.thumbnail_cache_entries()
            .into_iter()
            .filter(|entry| entry.source_path == source_path)
            .collect()
    }

    pub fn thumbnail_last_used_map(&self) -> HashMap<String, i64> {
        self.thumbnail_cache_entries()
            .into_iter()
            .map(|entry| (entry.thumb_path, entry.last_used_at))
            .collect()
    }

    pub fn delete_thumbnail_cache_record(&self, thumb_path: &str) {
        if let Err(error) = ScreenshotCacheRepo::new(&self.inner.store).delete_thumbnail(thumb_path)
        {
            tracing::warn!(error = %error, thumb_path, "failed to delete screenshot thumbnail cache entry");
        }
    }

    pub fn list_library_images_by_paths_for_root(
        &self,
        root_path: &str,
        paths: &[String],
    ) -> Result<Vec<ScreenshotLibraryImage>> {
        let repo = ScreenshotCacheRepo::new(&self.inner.store);
        let mut images = Vec::new();
        for path in paths {
            if let Some(rec) = repo.get_file(root_path, path)? {
                images.push(record_to_image(rec));
            }
        }
        Ok(images)
    }

    pub fn list_library_paths_with_size_for_root(
        &self,
        root_path: &str,
        size_bytes: i64,
    ) -> Result<Vec<String>> {
        Ok(ScreenshotCacheRepo::new(&self.inner.store)
            .list_files_for_root(root_path)?
            .into_iter()
            .filter(|rec| rec.size_bytes == size_bytes)
            .map(|rec| rec.path)
            .collect())
    }

    pub fn delete_screenshot_entry(&self, path: &str) -> Result<()> {
        let mut batch = self.inner.store.batch();
        let rows = self.inner.store.scan_prefix_typed::<ScreenshotFileRecord>(
            Partition::ScreenshotCache,
            [TAG_FILE, 0u8],
        )?;
        for (key, rec) in rows {
            if rec.path == path {
                batch.delete(Partition::ScreenshotCache, key)?;
            }
        }
        batch.delete(
            Partition::ScreenshotCache,
            tagged_entity_key(TAG_META_CACHE, "", path),
        )?;
        batch.commit()?;
        Ok(())
    }

    pub fn clear_all(&self) -> Result<()> {
        for tag in [TAG_META_CACHE, TAG_FILE, TAG_THUMB] {
            self.inner
                .store
                .delete_prefix(Partition::ScreenshotCache, [tag, 0u8])?;
        }
        Ok(())
    }

    pub(super) fn store(&self) -> &FjallStore {
        &self.inner.store
    }
}

pub(super) fn record_to_image(rec: ScreenshotFileRecord) -> ScreenshotLibraryImage {
    let metadata = rec
        .metadata_json
        .as_deref()
        .and_then(|value| serde_json::from_str::<ScreenshotMetadata>(value).ok());
    ScreenshotLibraryImage {
        path: rec.path,
        folder_path: rec.folder_path,
        file_name: rec.file_name,
        size_bytes: rec.size_bytes,
        modified_at: rec.modified_at,
        created_at: rec.created_at,
        width: rec.width,
        height: rec.height,
        world_id: rec.world_id,
        world_name: rec.world_name,
        captured_at: rec.captured_at,
        captured_at_ms: rec.captured_at_ms,
        error: rec.error,
        metadata,
    }
}

fn normalize_thumbnail_cache_paths(store: &FjallStore, thumbnail_dir: &Path) -> Result<()> {
    let rows = store.scan_prefix_typed::<ScreenshotThumbnailRecord>(
        Partition::ScreenshotCache,
        tagged_entity_prefix(TAG_THUMB, ""),
    )?;
    if rows.is_empty() {
        return Ok(());
    }

    let mut by_path: HashMap<String, ScreenshotThumbnailRecord> = rows
        .into_iter()
        .map(|(_, rec)| (rec.thumb_path.clone(), rec))
        .collect();
    let absolute_paths: Vec<String> = by_path
        .keys()
        .filter(|path| Path::new(path).is_absolute())
        .cloned()
        .collect();
    if absolute_paths.is_empty() {
        return Ok(());
    }

    let mut batch = store.batch();
    for absolute_path in absolute_paths {
        let Some(record) = by_path.remove(&absolute_path) else {
            continue;
        };
        batch.delete(
            Partition::ScreenshotCache,
            tagged_entity_key(TAG_THUMB, "", &absolute_path),
        )?;
        let path = Path::new(&absolute_path);
        let Some(relative_path) = path
            .strip_prefix(thumbnail_dir)
            .ok()
            .filter(|relative| !relative.as_os_str().is_empty())
        else {
            continue;
        };
        let relative_path = path_string(relative_path);
        if let Some(existing) = by_path.get_mut(&relative_path) {
            existing.last_used_at = existing.last_used_at.max(record.last_used_at);
            batch.put_typed(
                Partition::ScreenshotCache,
                tagged_entity_key(TAG_THUMB, "", &relative_path),
                existing,
            )?;
        } else {
            let mut moved = record;
            moved.thumb_path = relative_path.clone();
            batch.put_typed(
                Partition::ScreenshotCache,
                tagged_entity_key(TAG_THUMB, "", &relative_path),
                &moved,
            )?;
            by_path.insert(relative_path, moved);
        }
    }
    batch.commit()?;
    Ok(())
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

mod filter;

#[cfg(test)]
mod tests;
