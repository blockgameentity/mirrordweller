//! The fixed set of keyspaces the store owns.

/// A logical table family. Each variant is one physical fjall keyspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Partition {
    Config,
    Friends,
    Worlds,
    Avatars,
    Feed,
    Notifications,
    GameLog,
    Activity,
    Favorites,
    Memos,
    Moderation,
    Meta,
}

impl Partition {
    /// The keyspace name used on disk. Changing one of these is a database
    /// format change, not a refactor.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Config => "config",
            Self::Friends => "friends",
            Self::Worlds => "worlds",
            Self::Avatars => "avatars",
            Self::Feed => "feed",
            Self::Notifications => "notifications",
            Self::GameLog => "game_log",
            Self::Activity => "activity",
            Self::Favorites => "favorites",
            Self::Memos => "memos",
            Self::Moderation => "moderation",
            Self::Meta => "meta",
        }
    }

    /// Maps a legacy SQLite table name onto the partition that holds it.
    ///
    /// Unknown tables fall back to [`Partition::Meta`] so an import never
    /// drops data, it only puts it somewhere less specific.
    #[must_use]
    pub fn for_legacy_table(table: &str) -> Self {
        let t = table.to_ascii_lowercase();
        if t.contains("config") || t.contains("setting") || t.contains("preference") {
            Self::Config
        } else if t.contains("friend") {
            Self::Friends
        } else if t.contains("world") {
            Self::Worlds
        } else if t.contains("avatar") {
            Self::Avatars
        } else if t.contains("notification") {
            Self::Notifications
        } else if t.contains("feed") {
            Self::Feed
        } else if t.contains("game_log") || t.contains("instance") || t.contains("player_list") {
            Self::GameLog
        } else if t.contains("activity") || t.contains("presence") || t.contains("journey") {
            Self::Activity
        } else if t.contains("favorite") {
            Self::Favorites
        } else if t.contains("memo") {
            Self::Memos
        } else if t.contains("moderation") || t.contains("block") || t.contains("mute") {
            Self::Moderation
        } else {
            Self::Meta
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_lowercase() {
        let mut seen = std::collections::BTreeSet::new();
        for p in crate::PARTITIONS {
            let name = p.as_str();
            assert!(name.chars().all(|c| c.is_ascii_lowercase() || c == '_'), "{name}");
            assert!(seen.insert(name), "duplicate partition name {name}");
        }
    }

    #[test]
    fn legacy_tables_land_in_a_sensible_partition() {
        assert_eq!(Partition::for_legacy_table("memos"), Partition::Memos);
        assert_eq!(Partition::for_legacy_table("world_memos"), Partition::Worlds);
        assert_eq!(
            Partition::for_legacy_table("vrcx0_favorite_group"),
            Partition::Favorites
        );
        assert_eq!(Partition::for_legacy_table("game_log_location"), Partition::GameLog);
        // Unknown data still survives the import.
        assert_eq!(Partition::for_legacy_table("totally_unknown"), Partition::Meta);
        assert_eq!(Partition::for_legacy_table(""), Partition::Meta);
    }
}
