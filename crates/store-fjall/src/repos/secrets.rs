//! Sealed/raw secret storage repository backed by [`Partition::Secrets`].

use serde::{Deserialize, Serialize};

use crate::partition::Partition;
use crate::store::{FjallStore, Result};

/// Stored secret envelope preserving whether the payload is sealed at rest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretRecord {
    pub key: String,
    pub payload: String,
    pub encrypted: bool,
    pub updated_at: String,
}

/// Typed repository backed by [`Partition::Secrets`].
pub struct SecretsRepo<'a> {
    store: &'a FjallStore,
}

impl<'a> SecretsRepo<'a> {
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    pub fn get(&self, key: &str) -> Result<Option<SecretRecord>> {
        self.store.get_typed(Partition::Secrets, key.as_bytes())
    }

    pub fn put(&self, record: &SecretRecord) -> Result<()> {
        self.store
            .put_typed(Partition::Secrets, record.key.as_bytes(), record)
    }

    pub fn delete(&self, key: &str) -> Result<()> {
        self.store.delete_bytes(Partition::Secrets, key.as_bytes())
    }

    pub fn list(&self) -> Result<Vec<SecretRecord>> {
        let rows = self
            .store
            .scan_prefix_typed::<SecretRecord>(Partition::Secrets, b"")?;
        Ok(rows.into_iter().map(|(_, v)| v).collect())
    }
}
