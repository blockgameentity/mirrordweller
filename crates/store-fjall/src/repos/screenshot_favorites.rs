//! Screenshot favorites repository backed by [`Partition::ScreenshotFavorites`].

use serde::{Deserialize, Serialize};

use crate::partition::Partition;
use crate::store::{FjallStore, Result};

/// Favorite screenshot entry matching VRCX-0's `favorite_screenshot` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenshotFavoriteRecord {
    pub path: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub created_at: String,
}

/// Typed repository backed by [`Partition::ScreenshotFavorites`].
pub struct ScreenshotFavoritesRepo<'a> {
    store: &'a FjallStore,
}

impl<'a> ScreenshotFavoritesRepo<'a> {
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    pub fn get(&self, path: &str) -> Result<Option<ScreenshotFavoriteRecord>> {
        self.store
            .get_typed(Partition::ScreenshotFavorites, path.as_bytes())
    }

    pub fn upsert(&self, record: &ScreenshotFavoriteRecord) -> Result<()> {
        self.store.put_typed(
            Partition::ScreenshotFavorites,
            record.path.as_bytes(),
            record,
        )
    }

    pub fn remove(&self, path: &str) -> Result<()> {
        self.store
            .delete_bytes(Partition::ScreenshotFavorites, path.as_bytes())
    }

    pub fn list(&self) -> Result<Vec<ScreenshotFavoriteRecord>> {
        let rows = self
            .store
            .scan_prefix_typed::<ScreenshotFavoriteRecord>(Partition::ScreenshotFavorites, b"")?;
        let mut out: Vec<_> = rows.into_iter().map(|(_, v)| v).collect();
        out.sort_by(|a, b| {
            b.created_at
                .cmp(&a.created_at)
                .then_with(|| a.path.cmp(&b.path))
        });
        Ok(out)
    }
}
