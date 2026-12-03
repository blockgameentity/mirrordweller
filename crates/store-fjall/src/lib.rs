//! Fjall-backed persistence foundation for VRCX-0.
//!
//! This crate owns the KV database that replaces SQLite: a single [`fjall`]
//! database split into fixed keyspaces ("partitions"), a typed JSON accessor
//! layer on top of it, and an importer that copies an existing VRCX-0 (or
//! VRCX) SQLite database into it without modifying the source file.

#![forbid(unsafe_code)]

pub mod legacy;
pub mod partition;
pub mod store;

pub use legacy::{ImportReport, SqliteImporter};
pub use partition::Partition;
pub use store::{FjallStore, StoreError};

/// Partition names in a stable order, useful for diagnostics and tests.
pub const PARTITIONS: [Partition; 12] = [
    Partition::Config,
    Partition::Friends,
    Partition::Worlds,
    Partition::Avatars,
    Partition::Feed,
    Partition::Notifications,
    Partition::GameLog,
    Partition::Activity,
    Partition::Favorites,
    Partition::Memos,
    Partition::Moderation,
    Partition::Meta,
];
