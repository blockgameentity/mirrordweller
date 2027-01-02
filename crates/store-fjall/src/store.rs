//! The Fjall-backed store: one database, one keyspace per [`Partition`],
//! compact binary (`postcard`) typed accessors, JSON compatibility helpers,
//! atomic multi-partition write batches, range/prefix scans, and verified
//! `.tar.zst` archive backup & restore.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::ops::RangeBounds;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fjall::{
    CompressionType, Database, Keyspace, KeyspaceCreateOptions, OwnedWriteBatch, PersistMode,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::codec::{decode_bin, decode_json_value, encode_bin, encode_json};
use crate::keys::live_seq;
use crate::partition::Partition;

/// Meta key persisting the highest allocated live sequence counter.
const NEXT_LIVE_SEQ_META_KEY: &str = "next_live_seq";
/// Manifest filename inside a `.tar.zst` backup archive.
pub const ARCHIVE_MANIFEST_NAME: &str = "manifest.json";
/// What Fjall calls the file that keeps a second process out.
const LOCK_FILE: &str = "lock";
/// Format version for backup archives.
pub const ARCHIVE_MANIFEST_VERSION: u32 = 1;

/// Everything that can go wrong in the store.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("fjall error: {0}")]
    Fjall(#[from] fjall::Error),
    #[error("value is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("value is not valid binary encoding: {0}")]
    Binary(#[from] postcard::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("stored value or key for {key:?} is not valid UTF-8")]
    NotUtf8 { key: String },
    #[error("invalid key: {0}")]
    InvalidKey(String),
    #[error("invalid data: {0}")]
    InvalidData(String),
    #[error("archive error: {0}")]
    Archive(String),
    #[error("sqlite error: {0}")]
    Sqlite(String),
}

/// Result alias used throughout the crate.
pub type Result<T> = std::result::Result<T, StoreError>;

/// Tuning parameters for opening a [`FjallStore`].
///
/// Defaults favor low idle RAM and fast startup on desktop machines.
#[derive(Debug, Clone)]
pub struct StoreConfig {
    /// Shared block cache capacity in bytes (default: 16 MiB).
    pub cache_size_bytes: u64,
    /// Maximum WAL/journal size before flushing in bytes (default: 64 MiB, Fjall minimum).
    pub max_journaling_bytes: u64,
    /// Background flush/compaction worker count (default: 2).
    pub worker_threads: usize,
    /// Maximum cached SST file descriptors (default: 128).
    pub max_cached_files: Option<usize>,
    /// Enable LZ4 journal compression (default: true).
    pub journal_compression: bool,
}

impl Default for StoreConfig {
    fn default() -> Self {
        Self {
            cache_size_bytes: 16 * 1024 * 1024,
            max_journaling_bytes: 64 * 1024 * 1024,
            worker_threads: 2,
            max_cached_files: Some(128),
            journal_compression: true,
        }
    }
}

/// A file entry inside a [`ArchiveManifest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveEntry {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
}

/// Metadata written alongside a `.tar.zst` database backup archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveManifest {
    pub version: u32,
    pub created_at: String,
    pub partitions: Vec<String>,
    pub contents: Vec<ArchiveEntry>,
}

/// A keyspace handle plus its partition tag.
#[derive(Clone)]
struct Handle {
    partition: Partition,
    keyspace: Keyspace,
}

/// Atomic multi-partition write batch backed by Fjall's [`OwnedWriteBatch`].
pub struct WriteBatch<'a> {
    store: &'a FjallStore,
    inner: OwnedWriteBatch,
    ops: usize,
    durability: Option<PersistMode>,
}

impl<'a> WriteBatch<'a> {
    fn new(store: &'a FjallStore) -> Self {
        Self {
            store,
            inner: store.db.batch(),
            ops: 0,
            durability: None,
        }
    }

    /// Sets optional commit durability mode (`None` uses Fjall's default).
    #[must_use]
    pub fn durability(mut self, mode: Option<PersistMode>) -> Self {
        self.durability = mode;
        self
    }

    /// Inserts raw bytes into `partition` at raw byte `key`.
    pub fn put_bytes(
        &mut self,
        partition: Partition,
        key: impl AsRef<[u8]>,
        value: impl AsRef<[u8]>,
    ) -> Result<()> {
        let ks = self.store.keyspace(partition)?;
        self.inner.insert(ks, key.as_ref(), value.as_ref());
        self.ops += 1;
        Ok(())
    }

    /// Encodes `value` with `postcard` and inserts it into `partition` at `key`.
    pub fn put_typed<T: Serialize>(
        &mut self,
        partition: Partition,
        key: impl AsRef<[u8]>,
        value: &T,
    ) -> Result<()> {
        let encoded = encode_bin(value)?;
        let ks = self.store.keyspace(partition)?;
        self.inner.insert(ks, key.as_ref(), encoded);
        self.ops += 1;
        Ok(())
    }

    /// Encodes `value` as JSON and inserts it into `partition` at `key`.
    pub fn put_json<T: Serialize>(
        &mut self,
        partition: Partition,
        key: impl AsRef<[u8]>,
        value: &T,
    ) -> Result<()> {
        let encoded = encode_json(value)?;
        let ks = self.store.keyspace(partition)?;
        self.inner.insert(ks, key.as_ref(), encoded);
        self.ops += 1;
        Ok(())
    }

    /// Deletes raw byte `key` from `partition`.
    pub fn delete(&mut self, partition: Partition, key: impl AsRef<[u8]>) -> Result<()> {
        let ks = self.store.keyspace(partition)?;
        self.inner.remove(ks, key.as_ref());
        self.ops += 1;
        Ok(())
    }

    /// Number of queued mutations.
    #[must_use]
    pub fn len(&self) -> usize {
        self.ops
    }

    /// Whether no mutations are queued.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ops == 0
    }

    /// Commits all queued mutations atomically across all touched partitions.
    pub fn commit(self) -> Result<()> {
        if self.ops == 0 {
            return Ok(());
        }
        let batch = match self.durability {
            Some(mode) => self.inner.durability(Some(mode)),
            None => self.inner,
        };
        batch.commit()?;
        Ok(())
    }
}

/// The whole database: one fjall instance, one keyspace per [`Partition`].
pub struct FjallStore {
    path: PathBuf,
    db: Database,
    handles: Vec<Handle>,
    next_seq: AtomicU64,
}

impl std::fmt::Debug for FjallStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FjallStore")
            .field("path", &self.path)
            .field("keyspaces", &self.handles.len())
            .finish_non_exhaustive()
    }
}

impl FjallStore {
    /// Opens (creating if needed) the database at `path` with default low-RAM settings.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::open_with_config(path, StoreConfig::default())
    }

    /// Opens (creating if needed) the database at `path` with custom [`StoreConfig`].
    pub fn open_with_config(path: impl AsRef<Path>, config: StoreConfig) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let compression = if config.journal_compression {
            CompressionType::Lz4
        } else {
            CompressionType::None
        };
        let db = Database::builder(&path)
            .cache_size(config.cache_size_bytes)
            .max_journaling_size(config.max_journaling_bytes.max(64 * 1024 * 1024))
            .worker_threads(config.worker_threads.max(1))
            .max_cached_files(config.max_cached_files)
            .journal_compression(compression)
            .open()?;

        tracing::debug!(
            path = %path.display(),
            cache_bytes = config.cache_size_bytes,
            workers = config.worker_threads.max(1),
            "opened fjall store"
        );

        let mut handles = Vec::with_capacity(crate::PARTITIONS.len());
        for partition in crate::PARTITIONS {
            let keyspace = db.keyspace(partition.as_str(), KeyspaceCreateOptions::default)?;
            handles.push(Handle {
                partition,
                keyspace,
            });
        }

        let store = Self {
            path,
            db,
            handles,
            next_seq: AtomicU64::new(1),
        };
        if let Some(saved) = store.get_bytes(Partition::Meta, NEXT_LIVE_SEQ_META_KEY.as_bytes())? {
            if let Ok(bytes) = saved.as_slice().try_into() {
                let counter = u64::from_be_bytes(bytes);
                store.next_seq.store(counter.max(1), Ordering::Relaxed);
            }
        }
        Ok(store)
    }

    /// Returns the on-disk directory path of this database.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Starts an atomic multi-partition [`WriteBatch`].
    #[must_use]
    pub fn batch(&self) -> WriteBatch<'_> {
        WriteBatch::new(self)
    }

    /// Allocates the next monotonic live sequence number (disjoint from migrated rows).
    pub fn next_live_seq(&self) -> Result<u64> {
        let counter = self.next_seq.fetch_add(1, Ordering::Relaxed);
        // Periodically checkpoint next_seq to Meta; also safe on reopen because
        // we jump ahead on load if needed. Checkpoint on every call would be tiny
        // and guarantees uniqueness across crashes.
        self.keyspace(Partition::Meta)?.insert(
            NEXT_LIVE_SEQ_META_KEY.as_bytes(),
            (counter + 1).to_be_bytes(),
        )?;
        Ok(live_seq(counter))
    }

    /// Allocates `count` consecutive live sequence numbers with a single Meta write.
    pub fn alloc_live_seqs(&self, count: usize) -> Result<u64> {
        if count == 0 {
            return Ok(live_seq(self.next_seq.load(Ordering::Relaxed)));
        }
        let start = self.next_seq.fetch_add(count as u64, Ordering::Relaxed);
        self.keyspace(Partition::Meta)?.insert(
            NEXT_LIVE_SEQ_META_KEY.as_bytes(),
            (start + count as u64).to_be_bytes(),
        )?;
        Ok(start)
    }

    pub(crate) fn keyspace(&self, partition: Partition) -> Result<&Keyspace> {
        self.handles
            .iter()
            .find(|h| h.partition == partition)
            .map(|h| &h.keyspace)
            .ok_or_else(|| {
                StoreError::Fjall(fjall::Error::Io(std::io::Error::other(format!(
                    "partition {} is not open",
                    partition.as_str()
                ))))
            })
    }

    // -----------------------------------------------------------------------
    // Raw byte APIs
    // -----------------------------------------------------------------------

    /// Inserts raw `value` bytes at raw `key` bytes.
    pub fn put_bytes(&self, partition: Partition, key: &[u8], value: &[u8]) -> Result<()> {
        self.keyspace(partition)?.insert(key, value)?;
        Ok(())
    }

    /// Reads raw value bytes at raw `key` bytes, if present.
    pub fn get_bytes(&self, partition: Partition, key: &[u8]) -> Result<Option<Vec<u8>>> {
        let Some(bytes) = self.keyspace(partition)?.get(key)? else {
            return Ok(None);
        };
        Ok(Some(bytes.to_vec()))
    }

    /// Deletes raw `key` bytes. Deleting a missing key is not an error.
    pub fn delete_bytes(&self, partition: Partition, key: &[u8]) -> Result<()> {
        self.keyspace(partition)?.remove(key)?;
        Ok(())
    }

    /// Checks whether raw `key` bytes exist in `partition`.
    pub fn contains_bytes(&self, partition: Partition, key: &[u8]) -> Result<bool> {
        Ok(self.keyspace(partition)?.contains_key(key)?)
    }

    // -----------------------------------------------------------------------
    // Compact binary (`postcard`) typed APIs
    // -----------------------------------------------------------------------

    /// Encodes `value` with `postcard` and writes it at `key`.
    pub fn put_typed<T: Serialize>(
        &self,
        partition: Partition,
        key: impl AsRef<[u8]>,
        value: &T,
    ) -> Result<()> {
        let encoded = encode_bin(value)?;
        self.keyspace(partition)?.insert(key.as_ref(), encoded)?;
        Ok(())
    }

    /// Reads and decodes a `postcard`-encoded value at `key`.
    pub fn get_typed<T: DeserializeOwned>(
        &self,
        partition: Partition,
        key: impl AsRef<[u8]>,
    ) -> Result<Option<T>> {
        let Some(bytes) = self.keyspace(partition)?.get(key.as_ref())? else {
            return Ok(None);
        };
        Ok(Some(decode_bin(&bytes)?))
    }

    /// Atomically writes several `postcard`-encoded entries into one partition.
    pub fn batch_put_typed<K: AsRef<[u8]>, T: Serialize>(
        &self,
        partition: Partition,
        entries: &[(K, T)],
    ) -> Result<()> {
        if entries.is_empty() {
            return Ok(());
        }
        let mut batch = self.db.batch();
        let ks = self.keyspace(partition)?;
        for (key, value) in entries {
            batch.insert(ks, key.as_ref(), encode_bin(value)?);
        }
        batch.commit()?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Backwards-compatible `&str` + JSON helpers
    // -----------------------------------------------------------------------

    /// Writes JSON `value` at UTF-8 `key`.
    pub fn put(&self, partition: Partition, key: &str, value: &Value) -> Result<()> {
        let encoded = encode_json(value)?;
        self.keyspace(partition)?.insert(key, encoded)?;
        Ok(())
    }

    /// Reads JSON value at UTF-8 `key`, if any.
    pub fn get(&self, partition: Partition, key: &str) -> Result<Option<Value>> {
        let Some(bytes) = self.keyspace(partition)?.get(key)? else {
            return Ok(None);
        };
        Ok(Some(decode_json_value(&bytes)?))
    }

    /// Removes UTF-8 `key`. Removing a missing key is not an error.
    pub fn delete(&self, partition: Partition, key: &str) -> Result<()> {
        self.keyspace(partition)?.remove(key)?;
        Ok(())
    }

    /// Whether UTF-8 `key` exists.
    pub fn contains(&self, partition: Partition, key: &str) -> Result<bool> {
        Ok(self.keyspace(partition)?.contains_key(key)?)
    }

    /// Every JSON entry whose UTF-8 key starts with `prefix`, in key order.
    pub fn iter_prefix(&self, partition: Partition, prefix: &str) -> Result<Vec<(String, Value)>> {
        let mut out = Vec::new();
        for guard in self.keyspace(partition)?.prefix(prefix) {
            let (key, value) = guard.into_inner()?;
            let key = String::from_utf8(key.to_vec()).map_err(|_| StoreError::NotUtf8 {
                key: prefix.to_owned(),
            })?;
            let value = decode_json_value(&value)?;
            out.push((key, value));
        }
        Ok(out)
    }

    /// Writes several JSON entries to one partition atomically.
    pub fn batch_put(&self, partition: Partition, entries: &[(String, Value)]) -> Result<()> {
        if entries.is_empty() {
            return Ok(());
        }
        let mut batch = self.db.batch();
        let keyspace = self.keyspace(partition)?;
        for (key, value) in entries {
            batch.insert(keyspace, key.as_str(), encode_json(value)?);
        }
        batch.commit()?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Prefix & range scan APIs
    // -----------------------------------------------------------------------

    /// Scans all raw `(key, value)` pairs with the given byte `prefix`.
    pub fn scan_prefix_raw(
        &self,
        partition: Partition,
        prefix: impl AsRef<[u8]>,
    ) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        self.scan_prefix_limit_raw(partition, prefix, None)
    }

    /// Scans up to `limit` raw `(key, value)` pairs with the given byte `prefix`.
    pub fn scan_prefix_limit_raw(
        &self,
        partition: Partition,
        prefix: impl AsRef<[u8]>,
        limit: Option<usize>,
    ) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        let mut out = Vec::new();
        let max = limit.unwrap_or(usize::MAX);
        if max == 0 {
            return Ok(out);
        }
        for guard in self.keyspace(partition)?.prefix(prefix.as_ref()) {
            let (key, value) = guard.into_inner()?;
            out.push((key.to_vec(), value.to_vec()));
            if out.len() >= max {
                break;
            }
        }
        Ok(out)
    }

    /// Scans raw `(key, value)` pairs within `range`, optionally capped at `limit`.
    pub fn scan_range_raw<K: AsRef<[u8]>, R: RangeBounds<K>>(
        &self,
        partition: Partition,
        range: R,
        limit: Option<usize>,
    ) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        let mut out = Vec::new();
        let max = limit.unwrap_or(usize::MAX);
        if max == 0 {
            return Ok(out);
        }
        for guard in self.keyspace(partition)?.range(range) {
            let (key, value) = guard.into_inner()?;
            out.push((key.to_vec(), value.to_vec()));
            if out.len() >= max {
                break;
            }
        }
        Ok(out)
    }

    /// Scans all `postcard`-decoded values matching `prefix`.
    pub fn scan_prefix_typed<T: DeserializeOwned>(
        &self,
        partition: Partition,
        prefix: impl AsRef<[u8]>,
    ) -> Result<Vec<(Vec<u8>, T)>> {
        self.scan_prefix_limit(partition, prefix, usize::MAX)
    }

    /// Scans up to `limit` `postcard`-decoded values matching `prefix`.
    pub fn scan_prefix_limit<T: DeserializeOwned>(
        &self,
        partition: Partition,
        prefix: impl AsRef<[u8]>,
        limit: usize,
    ) -> Result<Vec<(Vec<u8>, T)>> {
        let mut out = Vec::new();
        if limit == 0 {
            return Ok(out);
        }
        for guard in self.keyspace(partition)?.prefix(prefix.as_ref()) {
            let (key, value) = guard.into_inner()?;
            let decoded: T = decode_bin(&value)?;
            out.push((key.to_vec(), decoded));
            if out.len() >= limit {
                break;
            }
        }
        Ok(out)
    }

    /// Scans `postcard`-decoded values within `range`, optionally capped at `limit`.
    pub fn scan_range_typed<T: DeserializeOwned, K: AsRef<[u8]>, R: RangeBounds<K>>(
        &self,
        partition: Partition,
        range: R,
        limit: Option<usize>,
    ) -> Result<Vec<(Vec<u8>, T)>> {
        let mut out = Vec::new();
        let max = limit.unwrap_or(usize::MAX);
        if max == 0 {
            return Ok(out);
        }
        for guard in self.keyspace(partition)?.range(range) {
            let (key, value) = guard.into_inner()?;
            let decoded: T = decode_bin(&value)?;
            out.push((key.to_vec(), decoded));
            if out.len() >= max {
                break;
            }
        }
        Ok(out)
    }

    /// Counts entries matching `prefix` without decoding values.
    pub fn count_prefix(&self, partition: Partition, prefix: impl AsRef<[u8]>) -> Result<usize> {
        let mut count = 0usize;
        for guard in self.keyspace(partition)?.prefix(prefix.as_ref()) {
            let _ = guard.key()?;
            count += 1;
        }
        Ok(count)
    }

    /// Deletes every entry matching `prefix` in a single atomic batch.
    pub fn delete_prefix(&self, partition: Partition, prefix: impl AsRef<[u8]>) -> Result<usize> {
        let ks = self.keyspace(partition)?;
        let keys: Vec<Vec<u8>> = ks
            .prefix(prefix.as_ref())
            .map(|guard| guard.key().map(|k| k.to_vec()))
            .collect::<std::result::Result<_, _>>()?;
        let count = keys.len();
        if count == 0 {
            return Ok(0);
        }
        let mut batch = self.db.batch();
        for key in keys {
            batch.remove(ks, key);
        }
        batch.commit()?;
        Ok(count)
    }

    // -----------------------------------------------------------------------
    // Diagnostics & lifecycle
    // -----------------------------------------------------------------------

    /// Number of entries in a partition.
    pub fn len(&self, partition: Partition) -> Result<usize> {
        Ok(self.keyspace(partition)?.len()?)
    }

    /// Whether a partition holds nothing.
    pub fn is_empty(&self, partition: Partition) -> Result<bool> {
        Ok(self.keyspace(partition)?.is_empty()?)
    }

    /// Approximate disk usage across all keyspaces in bytes.
    #[must_use]
    pub fn disk_space(&self) -> u64 {
        self.handles.iter().map(|h| h.keyspace.disk_space()).sum()
    }

    /// Current shared block cache usage in bytes.
    #[must_use]
    pub fn cache_size(&self) -> u64 {
        self.db.cache_size()
    }

    /// Flushes to disk. `sync` also asks the OS to fsync.
    pub fn flush(&self, sync: bool) -> Result<()> {
        let mode = if sync {
            PersistMode::SyncAll
        } else {
            PersistMode::Buffer
        };
        self.db.persist(mode)?;
        Ok(())
    }

    /// Rotates active memtables and flushes all partitions to disk for backup consistency.
    pub fn checkpoint(&self) -> Result<()> {
        for handle in &self.handles {
            handle.keyspace.rotate_memtable_and_wait()?;
        }
        self.flush(true)
    }

    // -----------------------------------------------------------------------
    // Backup archive export & restore (tar.zst + SHA-256 manifest)
    // -----------------------------------------------------------------------

    /// Exports a consistent, zstd-compressed tar archive of the Fjall database
    /// directory including a SHA-256 verified [`ArchiveManifest`].
    pub fn export_archive(&self, archive_path: impl AsRef<Path>) -> Result<ArchiveManifest> {
        self.checkpoint()?;
        let archive_path = archive_path.as_ref();
        if let Some(parent) = archive_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }

        let tmp_path = archive_path.with_extension("tar.zst.tmp");
        let file = std::fs::File::create(&tmp_path)?;
        let encoder = zstd::stream::write::Encoder::new(file, 3)?;
        let mut tar = tar::Builder::new(encoder);

        let mut contents = Vec::new();
        for entry in walkdir::WalkDir::new(&self.path)
            .sort_by_file_name()
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let abs = entry.path();
            let rel = abs
                .strip_prefix(&self.path)
                .map_err(|e| StoreError::Archive(e.to_string()))?;
            let rel_str = path_to_forward_slashes(rel)?;
            // The open database holds its lock file, which Windows then lets nobody read. It is
            // empty, but a database without one does not open.
            let buf = if rel_str == LOCK_FILE {
                Vec::new()
            } else {
                std::fs::read(abs)?
            };
            let mut hasher = Sha256::new();
            hasher.update(&buf);
            let sha256 = hex_lower(&hasher.finalize());
            let bytes = buf.len() as u64;

            let mut header = tar::Header::new_gnu();
            header.set_size(bytes);
            header.set_mode(0o644);
            header.set_cksum();
            tar.append_data(&mut header, &rel_str, buf.as_slice())?;
            contents.push(ArchiveEntry {
                path: rel_str,
                sha256,
                bytes,
            });
        }

        let manifest = ArchiveManifest {
            version: ARCHIVE_MANIFEST_VERSION,
            created_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            partitions: crate::PARTITIONS
                .iter()
                .map(|p| p.as_str().to_string())
                .collect(),
            contents,
        };
        let manifest_bytes = serde_json::to_vec_pretty(&manifest)?;
        let mut header = tar::Header::new_gnu();
        header.set_size(manifest_bytes.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        tar.append_data(
            &mut header,
            ARCHIVE_MANIFEST_NAME,
            manifest_bytes.as_slice(),
        )?;

        let encoder = tar.into_inner()?;
        let mut file = encoder.finish()?;
        file.flush()?;
        file.sync_all()?;
        drop(file);

        std::fs::rename(&tmp_path, archive_path)?;
        Ok(manifest)
    }

    /// Restores a backup archive created by [`FjallStore::export_archive`] into
    /// `target_dir`, verifying every file's SHA-256 hash and byte count before
    /// replacing any existing database directory.
    pub fn restore_archive(
        archive_path: impl AsRef<Path>,
        target_dir: impl AsRef<Path>,
    ) -> Result<ArchiveManifest> {
        let archive_path = archive_path.as_ref();
        let target_dir = target_dir.as_ref();
        let parent = target_dir
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(parent)?;

        let nonce = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0);
        let staging = parent.join(format!(".fjall-restore-{}-{nonce}", std::process::id()));
        if staging.exists() {
            std::fs::remove_dir_all(&staging)?;
        }
        std::fs::create_dir_all(&staging)?;

        let extract_result = extract_and_verify(archive_path, &staging);
        let manifest = match extract_result {
            Ok(manifest) => manifest,
            Err(err) => {
                let _ = std::fs::remove_dir_all(&staging);
                return Err(err);
            }
        };

        let rollback = parent.join(format!(".fjall-rollback-{}-{nonce}", std::process::id()));
        let had_existing = target_dir.exists();
        if had_existing {
            std::fs::rename(target_dir, &rollback)?;
        }
        if let Err(err) = std::fs::rename(&staging, target_dir) {
            if had_existing {
                let _ = std::fs::rename(&rollback, target_dir);
            }
            let _ = std::fs::remove_dir_all(&staging);
            return Err(err.into());
        }
        if had_existing {
            let _ = std::fs::remove_dir_all(&rollback);
        }
        Ok(manifest)
    }
}

fn extract_and_verify(archive_path: &Path, staging: &Path) -> Result<ArchiveManifest> {
    let file = std::fs::File::open(archive_path)?;
    let decoder = zstd::stream::read::Decoder::new(file)?;
    let mut archive = tar::Archive::new(decoder);

    let mut manifest: Option<ArchiveManifest> = None;
    let mut actual_files: BTreeMap<String, (String, u64)> = BTreeMap::new();

    for entry in archive.entries()? {
        let mut entry = entry?;
        let entry_type = entry.header().entry_type();
        if !entry_type.is_file() {
            return Err(StoreError::Archive(
                "backup archive contains non-regular file entry".into(),
            ));
        }
        let rel = entry.path()?.into_owned();
        let rel_str = validate_relative_path(&rel)?;

        let mut buf = Vec::new();
        entry.read_to_end(&mut buf)?;

        if rel_str == ARCHIVE_MANIFEST_NAME {
            let parsed: ArchiveManifest = serde_json::from_slice(&buf)?;
            if parsed.version != ARCHIVE_MANIFEST_VERSION {
                return Err(StoreError::Archive(format!(
                    "unsupported archive manifest version {}",
                    parsed.version
                )));
            }
            manifest = Some(parsed);
            continue;
        }

        let mut hasher = Sha256::new();
        hasher.update(&buf);
        actual_files.insert(
            rel_str.clone(),
            (hex_lower(&hasher.finalize()), buf.len() as u64),
        );

        let dest = staging.join(&rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&dest, &buf)?;
    }

    let manifest = manifest
        .ok_or_else(|| StoreError::Archive("backup archive is missing manifest.json".into()))?;

    if manifest.contents.len() != actual_files.len() {
        return Err(StoreError::Archive(format!(
            "manifest lists {} files but archive contains {}",
            manifest.contents.len(),
            actual_files.len()
        )));
    }
    for expected in &manifest.contents {
        let Some((sha256, bytes)) = actual_files.get(&expected.path) else {
            return Err(StoreError::Archive(format!(
                "missing file listed in manifest: {}",
                expected.path
            )));
        };
        if *sha256 != expected.sha256 || *bytes != expected.bytes {
            return Err(StoreError::Archive(format!(
                "checksum or size mismatch for {}",
                expected.path
            )));
        }
    }

    Ok(manifest)
}

fn validate_relative_path(path: &Path) -> Result<String> {
    if path.is_absolute() {
        return Err(StoreError::Archive(format!(
            "absolute path in archive: {}",
            path.display()
        )));
    }
    for comp in path.components() {
        match comp {
            Component::Normal(_) => {}
            _ => {
                return Err(StoreError::Archive(format!(
                    "unsafe path component in archive: {}",
                    path.display()
                )));
            }
        }
    }
    path_to_forward_slashes(path)
}

fn path_to_forward_slashes(path: &Path) -> Result<String> {
    let mut parts = Vec::new();
    for comp in path.components() {
        if let Component::Normal(os) = comp {
            let s = os
                .to_str()
                .ok_or_else(|| StoreError::Archive("non-UTF-8 path in archive".into()))?;
            parts.push(s);
        }
    }
    Ok(parts.join("/"))
}

fn hex_lower(bytes: &[u8]) -> String {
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
    use crate::keys::{tagged_ts_key, tagged_ts_range, tags};
    use serde_json::json;

    fn store() -> (tempfile::TempDir, FjallStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = FjallStore::open(dir.path().join("db")).expect("open");
        (dir, store)
    }

    #[test]
    fn round_trips_a_value() {
        let (_dir, store) = store();
        store
            .put(Partition::Friends, "usr_1", &json!({"name": "Ada"}))
            .expect("put");
        let got = store.get(Partition::Friends, "usr_1").expect("get");
        assert_eq!(got, Some(json!({"name": "Ada"})));
        assert_eq!(store.get(Partition::Friends, "missing").expect("get"), None);

        store.delete(Partition::Friends, "usr_1").expect("delete");
        assert_eq!(store.get(Partition::Friends, "usr_1").expect("get"), None);
        store
            .delete(Partition::Friends, "usr_1")
            .expect("delete again");
    }

    #[test]
    fn typed_binary_round_trip_and_batch() {
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
        struct Item {
            id: String,
            ts: u64,
        }
        let (_dir, store) = store();
        let mut batch = store.batch();
        for ts in [100u64, 300, 200] {
            let key = tagged_ts_key(tags::PRIMARY, "usr_1", ts, ts);
            batch
                .put_typed(
                    Partition::Feed,
                    key,
                    &Item {
                        id: format!("ev_{ts}"),
                        ts,
                    },
                )
                .expect("batch put");
        }
        batch.commit().expect("commit");

        let range = tagged_ts_range(tags::PRIMARY, "usr_1", Some(150), Some(300));
        let rows: Vec<(Vec<u8>, Item)> = store
            .scan_range_typed(Partition::Feed, range, Some(10))
            .expect("range scan");
        let ts_list: Vec<u64> = rows.into_iter().map(|(_, item)| item.ts).collect();
        assert_eq!(ts_list, vec![300, 200]);

        assert_eq!(
            store
                .count_prefix(Partition::Feed, b"r\0usr_1\0")
                .expect("count"),
            3
        );
        let deleted = store
            .delete_prefix(Partition::Feed, b"r\0usr_1\0")
            .expect("delete prefix");
        assert_eq!(deleted, 3);
        assert!(store.is_empty(Partition::Feed).expect("empty"));
    }

    #[test]
    fn partitions_are_isolated() {
        let (_dir, store) = store();
        store.put(Partition::Friends, "k", &json!(1)).expect("put");
        store.put(Partition::Worlds, "k", &json!(2)).expect("put");
        assert_eq!(
            store.get(Partition::Friends, "k").expect("get"),
            Some(json!(1))
        );
        assert_eq!(
            store.get(Partition::Worlds, "k").expect("get"),
            Some(json!(2))
        );
    }

    #[test]
    fn iterates_a_prefix_in_key_order() {
        let (_dir, store) = store();
        store.put(Partition::Feed, "b", &json!(2)).expect("put");
        store.put(Partition::Feed, "a", &json!(1)).expect("put");
        store.put(Partition::Feed, "other", &json!(3)).expect("put");
        let rows = store.iter_prefix(Partition::Feed, "").expect("iter");
        let keys: Vec<&str> = rows.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, vec!["a", "b", "other"]);

        let only_b = store.iter_prefix(Partition::Feed, "b").expect("iter");
        assert_eq!(only_b.len(), 1);
        assert_eq!(only_b[0].1, json!(2));

        assert!(store
            .iter_prefix(Partition::Feed, "zzz")
            .expect("iter")
            .is_empty());
    }

    #[test]
    fn a_reopened_store_sees_persisted_data() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("db");
        {
            let store = FjallStore::open(&path).expect("open");
            store.put(Partition::Memos, "a", &json!("hi")).expect("put");
            store.flush(true).expect("flush");
        }
        let store = FjallStore::open(&path).expect("reopen");
        assert_eq!(
            store.get(Partition::Memos, "a").expect("get"),
            Some(json!("hi"))
        );
    }

    #[test]
    fn export_and_restore_archive_round_trips() {
        let dir = tempfile::tempdir().expect("tempdir");
        let src_path = dir.path().join("src_db");
        let archive_path = dir.path().join("backup.tar.zst");
        let restored_path = dir.path().join("restored_db");

        {
            let store = FjallStore::open(&src_path).expect("open src");
            store
                .put_typed(Partition::Config, b"theme", &"dark".to_string())
                .expect("put");
            store
                .put(Partition::Memos, "usr_1", &json!({"memo": "hello"}))
                .expect("put memo");
            let manifest = store.export_archive(&archive_path).expect("export");
            assert_eq!(manifest.version, ARCHIVE_MANIFEST_VERSION);
            assert!(!manifest.contents.is_empty());
            let lock = manifest
                .contents
                .iter()
                .find(|entry| entry.path == LOCK_FILE);
            assert_eq!(lock.map(|entry| entry.bytes), Some(0));
        }

        let restored_manifest =
            FjallStore::restore_archive(&archive_path, &restored_path).expect("restore");
        assert!(!restored_manifest.contents.is_empty());

        let restored = FjallStore::open(&restored_path).expect("open restored");
        assert_eq!(
            restored
                .get_typed::<String>(Partition::Config, b"theme")
                .expect("get theme"),
            Some("dark".to_string())
        );
        assert_eq!(
            restored.get(Partition::Memos, "usr_1").expect("get memo"),
            Some(json!({"memo": "hello"}))
        );
    }
}
