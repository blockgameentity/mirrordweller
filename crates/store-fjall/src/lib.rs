//! Fjall-backed persistence engine for VRCX-0.
//!
//! Provides compact binary (`postcard`) serialization, lexicographic
//! reverse-chronological time-series keys, atomic multi-partition write
//! batches, typed repositories for every non-MCP VRCX-0 domain, verified
//! `.tar.zst` archive backup/restore, and an optional read-only SQLite -> Fjall
//! migrator (`sqlite-migrator` feature).

#![forbid(unsafe_code)]

pub mod codec;
pub mod keys;
#[cfg(feature = "sqlite-migrator")]
pub mod legacy;
pub mod partition;
pub mod repos;
pub mod store;

#[cfg(feature = "sqlite-migrator")]
pub use legacy::{
    backup_sqlite_to_path, has_sqlite_table, is_sqlite_file, quick_check_sqlite,
    read_sqlite_config_value, write_sqlite_configs, ImportReport, MigrationStatus, SqliteImporter,
    TableImportStats,
};
pub use partition::Partition;
pub use repos::*;
pub use store::{ArchiveEntry, ArchiveManifest, FjallStore, Result, StoreConfig, StoreError, WriteBatch};

/// Partition names in a stable order, useful for diagnostics and tests.
pub const PARTITIONS: [Partition; 21] = [
    Partition::Config,
    Partition::Cookies,
    Partition::Secrets,
    Partition::Friends,
    Partition::Worlds,
    Partition::Avatars,
    Partition::BrowseHistory,
    Partition::MutualGraph,
    Partition::Memos,
    Partition::Favorites,
    Partition::LocalModeration,
    Partition::ProfileBio,
    Partition::PlayerList,
    Partition::ScreenshotCache,
    Partition::ScreenshotFavorites,
    Partition::Feed,
    Partition::Notifications,
    Partition::GameLog,
    Partition::Activity,
    Partition::Rollups,
    Partition::Meta,
];
