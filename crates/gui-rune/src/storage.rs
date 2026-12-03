//! Stored preferences, backed by the Fjall store instead of `localStorage`.
//!
//! The keys are the exact strings `src/lib/browserStorage.ts` writes, so an
//! imported database keeps the same vocabulary the web build used.

use serde_json::Value;
use vrcx_0_store_fjall::{FjallStore, Partition};

/// `STORAGE_KEYS`, in the order the web module declares them.
pub static STORAGE_KEYS: &[(&str, &str)] = &[
    ("activityJourneyDensity", "VRCX_0_ActivityJourneyDensity"),
    ("dataTablePrefix", "vrcx-0:table:"),
    ("devkitI18nFilePath", "devkit:i18n:filePath"),
    ("devkitI18nTargetLang", "devkit:i18n:targetLang"),
    ("devkitThemeFolderPath", "devkit:theme:folderPath"),
    ("favoritesAvatarDensity", "VRCX_0_FavoritesAvatarDensity"),
    ("favoritesAvatarSplitter", "VRCX_0_FavoritesAvatarSplitter"),
    ("favoritesFriendDensity", "VRCX_0_FavoritesFriendDensity"),
    ("favoritesFriendSplitter", "VRCX_0_FavoritesFriendSplitter"),
    ("favoritesWorldDensity", "VRCX_0_FavoritesWorldDensity"),
    ("favoritesWorldSplitter", "VRCX_0_FavoritesWorldSplitter"),
    ("feedColumnsDensity", "VRCX_0_FeedColumnsDensity"),
    ("friendLocationDensity", "VRCX_0_FriendLocationDensity"),
    ("galleryGridDensity", "VRCX_0_GalleryGridDensity"),
    ("instanceActivityBarWidth", "VRCX_0_InstanceActivityBarWidth"),
    ("inventoryGridDensity", "VRCX_0_InventoryGridDensity"),
    ("mutualGraphCommunitySeparation", "VRCX_0_MutualGraphCommunitySeparation"),
    ("mutualGraphEdgeCurvature", "VRCX_0_MutualGraphEdgeCurvature"),
    ("mutualGraphExcludedFriends", "VRCX_MutualGraphExcludedFriends"),
    ("mutualGraphLayoutIterations", "VRCX_0_MutualGraphLayoutIterations"),
    ("mutualGraphLayoutSpacing", "VRCX_0_MutualGraphLayoutSpacing"),
    ("myAvatarsGridDensity", "VRCX_0_MyAvatarsGridDensity"),
    ("navPanelWidth", "VRCX_0_NavPanelWidth"),
    ("normalWindowBounds", "VRCX_0_NormalWindowBounds"),
    ("profileBackupNotifiedOutcomeRevision", "vrcx-0.profile-backup.notified-outcome-revision"),
    ("recentActions", "VRCX_recentActions"),
    ("rgbEnabled", "vrcx-0-rgb-enabled"),
    ("rightSidebarRouteOpenState", "VRCX_0_RightSidebarRouteOpenState"),
    ("rightSidebarWidth", "VRCX_0_RightSidebarWidth"),
    ("screenshotDetailsVisible", "VRCX_0_ScreenshotDetailsVisible"),
    ("screenshotGalleryScrollPositions", "VRCX_0_ScreenshotGalleryScrollPositions"),
    ("screenshotGridDensity", "VRCX_0_ScreenshotGridDensity"),
    ("screenshotGridSort", "VRCX_0_ScreenshotGridSort"),
    ("searchPageSizes", "VRCX_0_SearchPageSizes"),
    ("sidebarWindowWidth", "VRCX_0_SidebarWindowWidth"),
    ("userDialogMutualView", "VRCX_0_UserDialogMutualView"),
    ("vrchatLogViewerPrefs", "VRCX_0_VrchatLogViewerPrefs"),
    ("windowAlwaysOnTop", "VRCX_0_WindowAlwaysOnTop"),
    ("windowDisplayMode", "VRCX_0_WindowDisplayMode"),
];

/// Looks a storage key up by its constant name.
#[must_use]
pub fn storage_key(name: &str) -> Option<&'static str> {
    STORAGE_KEYS
        .iter()
        .find(|(constant, _)| *constant == name)
        .map(|(_, value)| *value)
}

/// Everything that can go wrong reading or writing a preference.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("store error: {0}")]
    Store(#[from] vrcx_0_store_fjall::StoreError),
}

/// Result alias.
pub type Result<T> = std::result::Result<T, Error>;

/// The preference store: one Fjall partition of `<storage key> -> JSON value`.
pub struct Preferences<'a> {
    store: &'a FjallStore,
}

impl<'a> Preferences<'a> {
    /// Wraps a store.
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    /// Reads a raw JSON value.
    pub fn get(&self, storage_key: &str) -> Result<Option<Value>> {
        Ok(self.store.get(Partition::Config, storage_key)?)
    }

    /// Writes a raw JSON value.
    pub fn set(&self, storage_key: &str, value: &Value) -> Result<()> {
        self.store.put(Partition::Config, storage_key, value)?;
        Ok(())
    }

    /// Removes a value. Removing a missing key is not an error.
    pub fn remove(&self, storage_key: &str) -> Result<()> {
        self.store.delete(Partition::Config, storage_key)?;
        Ok(())
    }

    /// `readStoredText`: JSON strings read back as their text, anything else is
    /// `None`.
    pub fn get_text(&self, storage_key: &str) -> Result<Option<String>> {
        Ok(self
            .get(storage_key)?
            .and_then(|value| value.as_str().map(str::to_owned)))
    }

    /// `writeStoredText`: stores the value as a JSON string.
    pub fn set_text(&self, storage_key: &str, value: &str) -> Result<()> {
        self.set(storage_key, &Value::String(value.to_owned()))
    }

    /// `readStoredJson`: the parsed value, `None` when absent or unparseable.
    pub fn get_json(&self, storage_key: &str) -> Result<Option<Value>> {
        self.get(storage_key)
    }

    /// The whole preference set, for a settings export.
    pub fn all(&self) -> Result<Vec<(String, Value)>> {
        Ok(self.store.iter_prefix(Partition::Config, "")?)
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
    fn keys_are_unique_and_match_the_web_strings() {
        let mut seen = std::collections::BTreeSet::new();
        for (constant, value) in STORAGE_KEYS {
            assert!(seen.insert(*value), "duplicate {value}");
            assert!(!constant.is_empty());
        }
        assert_eq!(storage_key("searchPageSizes"), Some("VRCX_0_SearchPageSizes"));
        assert_eq!(storage_key("navPanelWidth"), Some("VRCX_0_NavPanelWidth"));
        assert_eq!(storage_key("dataTablePrefix"), Some("vrcx-0:table:"));
        assert_eq!(storage_key("nope"), None);
        assert_eq!(STORAGE_KEYS.len(), 39);
    }

    #[test]
    fn text_values_round_trip() {
        let (_dir, store) = store();
        let prefs = Preferences::new(&store);
        assert_eq!(prefs.get_text("VRCX_0_WindowDisplayMode").expect("get"), None);
        prefs
            .set_text("VRCX_0_WindowDisplayMode", "compact")
            .expect("set");
        assert_eq!(
            prefs.get_text("VRCX_0_WindowDisplayMode").expect("get"),
            Some("compact".to_owned())
        );
        prefs.remove("VRCX_0_WindowDisplayMode").expect("remove");
        assert_eq!(prefs.get_text("VRCX_0_WindowDisplayMode").expect("get"), None);
        // Removing twice is fine.
        prefs.remove("VRCX_0_WindowDisplayMode").expect("remove again");
    }

    #[test]
    fn json_values_round_trip_and_text_reads_ignore_them() {
        let (_dir, store) = store();
        let prefs = Preferences::new(&store);
        let sizes = json!({ "user": 20, "world": 10 });
        prefs.set("VRCX_0_SearchPageSizes", &sizes).expect("set");
        assert_eq!(prefs.get_json("VRCX_0_SearchPageSizes").expect("get"), Some(sizes));
        // A non-string JSON value is not text.
        assert_eq!(prefs.get_text("VRCX_0_SearchPageSizes").expect("get"), None);
    }

    #[test]
    fn values_live_in_the_config_partition_only() {
        let (_dir, store) = store();
        let prefs = Preferences::new(&store);
        prefs.set_text("VRCX_0_RgbEnabled", "on").expect("set");
        // The same key in another partition is untouched.
        assert!(store.get(Partition::Meta, "VRCX_0_RgbEnabled").expect("get").is_none());
        let all = prefs.all().expect("all");
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].0, "VRCX_0_RgbEnabled");
    }

    #[test]
    fn preferences_survive_a_reopen() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("db");
        {
            let store = FjallStore::open(&path).expect("open");
            Preferences::new(&store)
                .set_text("VRCX_0_NavPanelWidth", "232")
                .expect("set");
            store.flush(true).expect("flush");
        }
        let store = FjallStore::open(&path).expect("reopen");
        assert_eq!(
            Preferences::new(&store)
                .get_text("VRCX_0_NavPanelWidth")
                .expect("get"),
            Some("232".to_owned())
        );
    }

    #[test]
    fn an_empty_store_reads_as_none_everywhere() {
        let (_dir, store) = store();
        let prefs = Preferences::new(&store);
        for (_, key) in STORAGE_KEYS {
            assert_eq!(prefs.get(key).expect("get"), None, "{key}");
            assert_eq!(prefs.get_text(key).expect("get"), None, "{key}");
        }
        assert!(prefs.all().expect("all").is_empty());
    }
}
