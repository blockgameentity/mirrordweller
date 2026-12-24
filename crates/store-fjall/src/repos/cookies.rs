//! Session cookie repository backed by [`Partition::Cookies`].

use serde::{Deserialize, Serialize};

use crate::partition::Partition;
use crate::store::{FjallStore, Result};

/// Default cookie key matching VRCX-0's `cookies` table convention.
pub const DEFAULT_COOKIE_KEY: &str = "default";

/// Stored cookie entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CookieRecord {
    pub key: String,
    pub value: String,
}

/// Typed repository backed by [`Partition::Cookies`].
pub struct CookiesRepo<'a> {
    store: &'a FjallStore,
}

impl<'a> CookiesRepo<'a> {
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    pub fn get(&self, key: &str) -> Result<Option<String>> {
        self.store.get_typed(Partition::Cookies, key.as_bytes())
    }

    pub fn set(&self, key: &str, value: &str) -> Result<()> {
        self.store
            .put_typed(Partition::Cookies, key.as_bytes(), &value.to_owned())
    }

    pub fn delete(&self, key: &str) -> Result<()> {
        self.store.delete_bytes(Partition::Cookies, key.as_bytes())
    }

    pub fn get_default(&self) -> Result<Option<String>> {
        self.get(DEFAULT_COOKIE_KEY)
    }

    pub fn set_default(&self, value: &str) -> Result<()> {
        self.set(DEFAULT_COOKIE_KEY, value)
    }

    pub fn delete_default(&self) -> Result<()> {
        self.delete(DEFAULT_COOKIE_KEY)
    }

    pub fn list(&self) -> Result<Vec<CookieRecord>> {
        let rows = self
            .store
            .scan_prefix_typed::<String>(Partition::Cookies, b"")?;
        rows.into_iter()
            .map(|(k, value)| {
                let key = String::from_utf8(k).map_err(|_| crate::store::StoreError::NotUtf8 {
                    key: "cookies".into(),
                })?;
                Ok(CookieRecord { key, value })
            })
            .collect()
    }
}
