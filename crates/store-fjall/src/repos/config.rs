//! Configuration KV repository with prefix listing and write generation counter.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::partition::Partition;
use crate::store::{FjallStore, Result};

const GENERATION_META_KEY: &[u8] = b"config_write_generation";

/// Key-value entry returned by list/prefix queries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigEntry {
    pub key: String,
    pub value: String,
}

/// Typed repository backed by [`Partition::Config`].
pub struct ConfigRepo<'a> {
    store: &'a FjallStore,
    generation: AtomicU64,
}

impl<'a> ConfigRepo<'a> {
    /// Creates a repository handle over `store`, loading the persisted generation counter.
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        let initial = store
            .get_bytes(Partition::Meta, GENERATION_META_KEY)
            .ok()
            .flatten()
            .and_then(|b| b.as_slice().try_into().ok())
            .map(u64::from_be_bytes)
            .unwrap_or(0);
        Self {
            store,
            generation: AtomicU64::new(initial),
        }
    }

    /// Current monotonic write generation counter.
    #[must_use]
    pub fn write_generation(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }

    fn bump_generation(&self, batch: &mut crate::store::WriteBatch<'_>) -> Result<u64> {
        let next = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        batch.put_bytes(Partition::Meta, GENERATION_META_KEY, next.to_be_bytes())?;
        Ok(next)
    }

    /// Reads the raw string value for `key`.
    pub fn get_raw(&self, key: &str) -> Result<Option<String>> {
        self.store.get_typed(Partition::Config, key.as_bytes())
    }

    /// Reads a string value for `key`, falling back to `default_value`.
    pub fn get_string(&self, key: &str, default_value: &str) -> Result<String> {
        Ok(self
            .get_raw(key)?
            .unwrap_or_else(|| default_value.to_owned()))
    }

    /// Reads a boolean value for `key` (`"true"` / `"1"`), falling back to `default_value`.
    pub fn get_bool(&self, key: &str, default_value: bool) -> Result<bool> {
        let Some(raw) = self.get_raw(key)? else {
            return Ok(default_value);
        };
        match raw.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" => Ok(true),
            "false" | "0" | "no" => Ok(false),
            _ => Ok(default_value),
        }
    }

    /// Reads an `i64` value for `key`, falling back to `default_value`.
    pub fn get_i64(&self, key: &str, default_value: i64) -> Result<i64> {
        let Some(raw) = self.get_raw(key)? else {
            return Ok(default_value);
        };
        Ok(raw.trim().parse().unwrap_or(default_value))
    }

    /// Parses a JSON value for `key`, falling back to `default_value`.
    pub fn get_json(&self, key: &str, default_value: Value) -> Result<Value> {
        let Some(raw) = self.get_raw(key)? else {
            return Ok(default_value);
        };
        Ok(serde_json::from_str(&raw).unwrap_or(default_value))
    }

    /// Stores a raw string value at `key` and advances the write generation counter atomically.
    pub fn set_raw(&self, key: &str, value: &str) -> Result<u64> {
        let mut batch = self.store.batch();
        batch.put_typed(Partition::Config, key.as_bytes(), &value.to_owned())?;
        let gen = self.bump_generation(&mut batch)?;
        batch.commit()?;
        Ok(gen)
    }

    /// Stores a string value at `key`.
    pub fn set_string(&self, key: &str, value: &str) -> Result<u64> {
        self.set_raw(key, value)
    }

    /// Stores a boolean value at `key`.
    pub fn set_bool(&self, key: &str, value: bool) -> Result<u64> {
        self.set_raw(key, if value { "true" } else { "false" })
    }

    /// Stores an `i64` value at `key`.
    pub fn set_i64(&self, key: &str, value: i64) -> Result<u64> {
        self.set_raw(key, &value.to_string())
    }

    /// Stores a JSON value serialized as text at `key`.
    pub fn set_json(&self, key: &str, value: &Value) -> Result<u64> {
        let raw = serde_json::to_string(value)?;
        self.set_raw(key, &raw)
    }

    /// Writes many entries atomically and bumps the generation counter once.
    pub fn set_many(&self, entries: &[ConfigEntry]) -> Result<u64> {
        if entries.is_empty() {
            return Ok(self.write_generation());
        }
        let mut batch = self.store.batch();
        for entry in entries {
            batch.put_typed(Partition::Config, entry.key.as_bytes(), &entry.value)?;
        }
        let gen = self.bump_generation(&mut batch)?;
        batch.commit()?;
        Ok(gen)
    }

    /// Removes `key` and bumps the write generation counter atomically.
    pub fn delete(&self, key: &str) -> Result<u64> {
        let mut batch = self.store.batch();
        batch.delete(Partition::Config, key.as_bytes())?;
        let gen = self.bump_generation(&mut batch)?;
        batch.commit()?;
        Ok(gen)
    }

    /// Lists all entries whose key starts with `prefix` in lexicographic order.
    pub fn prefix(&self, prefix: &str) -> Result<Vec<ConfigEntry>> {
        let rows = self
            .store
            .scan_prefix_typed::<String>(Partition::Config, prefix.as_bytes())?;
        rows.into_iter()
            .map(|(k, value)| {
                let key = String::from_utf8(k).map_err(|_| crate::store::StoreError::NotUtf8 {
                    key: prefix.to_owned(),
                })?;
                Ok(ConfigEntry { key, value })
            })
            .collect()
    }

    /// Lists every config entry in lexicographic key order.
    pub fn list(&self) -> Result<Vec<ConfigEntry>> {
        self.prefix("")
    }
}
