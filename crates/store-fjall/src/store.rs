//! The Fjall-backed store: one database, one keyspace per [`Partition`], JSON values.

use std::path::Path;

use fjall::{Database, Keyspace, KeyspaceCreateOptions, PersistMode};
use serde_json::Value;

use crate::partition::Partition;

/// Everything that can go wrong in the store.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("fjall error: {0}")]
    Fjall(#[from] fjall::Error),
    #[error("value is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("stored value for key {key:?} is not valid UTF-8")]
    NotUtf8 { key: String },
}

/// Result alias used throughout the crate.
pub type Result<T> = std::result::Result<T, StoreError>;

/// A keyspace handle plus its partition tag.
#[derive(Clone)]
struct Handle {
    partition: Partition,
    keyspace: Keyspace,
}

/// The whole database: one fjall instance, one keyspace per partition.
pub struct FjallStore {
    db: Database,
    handles: Vec<Handle>,
}

impl std::fmt::Debug for FjallStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FjallStore")
            .field("keyspaces", &self.handles.len())
            .finish_non_exhaustive()
    }
}

impl FjallStore {
    /// Opens (creating if needed) the database at `path` and ensures every
    /// partition keyspace exists.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(fjall::Error::Io)?;
            }
        }
        let db = Database::builder(path).open()?;
        let mut handles = Vec::with_capacity(crate::PARTITIONS.len());
        for partition in crate::PARTITIONS {
            let keyspace = db.keyspace(partition.as_str(), KeyspaceCreateOptions::default)?;
            handles.push(Handle { partition, keyspace });
        }
        Ok(Self { db, handles })
    }

    fn keyspace(&self, partition: Partition) -> Result<&Keyspace> {
        self.handles
            .iter()
            .find(|h| h.partition == partition)
            .map(|h| &h.keyspace)
            // Every partition is opened in `open`, so this is unreachable
            // unless the constant list and the enum drift apart.
            .ok_or_else(|| StoreError::Fjall(fjall::Error::Io(std::io::Error::other(
                format!("partition {} is not open", partition.as_str()),
            ))))
    }

    /// Writes `value` at `key`.
    pub fn put(&self, partition: Partition, key: &str, value: &Value) -> Result<()> {
        let encoded = serde_json::to_vec(value)?;
        self.keyspace(partition)?.insert(key, encoded)?;
        Ok(())
    }

    /// Reads the value at `key`, if any.
    pub fn get(&self, partition: Partition, key: &str) -> Result<Option<Value>> {
        let Some(bytes) = self.keyspace(partition)?.get(key)? else {
            return Ok(None);
        };
        Ok(Some(serde_json::from_slice(&bytes)?))
    }

    /// Removes `key`. Removing a missing key is not an error.
    pub fn delete(&self, partition: Partition, key: &str) -> Result<()> {
        self.keyspace(partition)?.remove(key)?;
        Ok(())
    }

    /// Whether `key` exists.
    pub fn contains(&self, partition: Partition, key: &str) -> Result<bool> {
        Ok(self.keyspace(partition)?.contains_key(key)?)
    }

    /// Every entry whose key starts with `prefix`, in key order.
    pub fn iter_prefix(&self, partition: Partition, prefix: &str) -> Result<Vec<(String, Value)>> {
        let mut out = Vec::new();
        for guard in self.keyspace(partition)?.prefix(prefix) {
            let (key, value) = guard.into_inner()?;
            let key = String::from_utf8(key.to_vec()).map_err(|_| StoreError::NotUtf8 {
                key: prefix.to_owned(),
            })?;
            let value = serde_json::from_slice(&value)?;
            out.push((key, value));
        }
        Ok(out)
    }

    /// Writes several entries to one partition atomically.
    pub fn batch_put(&self, partition: Partition, entries: &[(String, Value)]) -> Result<()> {
        let mut batch = self.db.batch();
        let keyspace = self.keyspace(partition)?;
        for (key, value) in entries {
            batch.insert(keyspace, key.as_str(), serde_json::to_vec(value)?);
        }
        batch.commit()?;
        Ok(())
    }

    /// Number of entries in a partition.
    pub fn len(&self, partition: Partition) -> Result<usize> {
        Ok(self.keyspace(partition)?.len()?)
    }

    /// Whether a partition holds nothing.
    pub fn is_empty(&self, partition: Partition) -> Result<bool> {
        Ok(self.keyspace(partition)?.is_empty()?)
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
}

#[cfg(test)]
mod tests {
    use super::*;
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
        // Deleting twice is fine.
        store.delete(Partition::Friends, "usr_1").expect("delete again");
    }

    #[test]
    fn partitions_are_isolated() {
        let (_dir, store) = store();
        store.put(Partition::Friends, "k", &json!(1)).expect("put");
        store.put(Partition::Worlds, "k", &json!(2)).expect("put");
        assert_eq!(store.get(Partition::Friends, "k").expect("get"), Some(json!(1)));
        assert_eq!(store.get(Partition::Worlds, "k").expect("get"), Some(json!(2)));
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

        assert!(store.iter_prefix(Partition::Feed, "zzz").expect("iter").is_empty());
    }

    #[test]
    fn batch_put_writes_every_entry() {
        let (_dir, store) = store();
        store
            .batch_put(
                Partition::Config,
                &[("theme".into(), json!("dark")), ("lang".into(), json!("ja"))],
            )
            .expect("batch");
        assert_eq!(store.len(Partition::Config).expect("len"), 2);
        assert_eq!(
            store.get(Partition::Config, "theme").expect("get"),
            Some(json!("dark"))
        );
        store.flush(true).expect("flush");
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
        assert_eq!(store.get(Partition::Memos, "a").expect("get"), Some(json!("hi")));
    }
}
