//! The fixed set of keyspaces the store owns.

/// A logical table family. Each variant is one physical fjall keyspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Partition {
    Config,
    Cookies,
    Secrets,
    Friends,
    Worlds,
    Avatars,
    BrowseHistory,
    MutualGraph,
    Memos,
    Favorites,
    LocalModeration,
    ProfileBio,
    PlayerList,
    ScreenshotCache,
    ScreenshotFavorites,
    Feed,
    Notifications,
    GameLog,
    Activity,
    Rollups,
    Meta,
}

impl Partition {
    /// The keyspace name used on disk. Changing one of these is a database
    /// format change, not a refactor.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Config => "config",
            Self::Cookies => "cookies",
            Self::Secrets => "secrets",
            Self::Friends => "friends",
            Self::Worlds => "worlds",
            Self::Avatars => "avatars",
            Self::BrowseHistory => "browse_history",
            Self::MutualGraph => "mutual_graph",
            Self::Memos => "memos",
            Self::Favorites => "favorites",
            Self::LocalModeration => "local_moderation",
            Self::ProfileBio => "profile_bio",
            Self::PlayerList => "player_list",
            Self::ScreenshotCache => "screenshot_cache",
            Self::ScreenshotFavorites => "screenshot_favorites",
            Self::Feed => "feed",
            Self::Notifications => "notifications",
            Self::GameLog => "game_log",
            Self::Activity => "activity",
            Self::Rollups => "rollups",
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
        if t == "cookies" || t.ends_with("_cookies") {
            Self::Cookies
        } else if t.contains("secret") {
            Self::Secrets
        } else if t.contains("config") || t.contains("setting") || t.contains("preference") {
            Self::Config
        } else if t.contains("mutual_graph") {
            Self::MutualGraph
        } else if t.contains("browse_history") {
            Self::BrowseHistory
        } else if t.contains("profile_bio") {
            Self::ProfileBio
        } else if t.contains("favorite_screenshot") || t.contains("screenshot_favorite") {
            Self::ScreenshotFavorites
        } else if t.contains("screenshot") {
            Self::ScreenshotCache
        } else if t.contains("favorite") {
            Self::Favorites
        } else if t.contains("notification") {
            Self::Notifications
        } else if t.contains("_feed_")
            || t.starts_with("feed_")
            || t == "feed"
            || t.contains("self_profile_log")
        {
            Self::Feed
        } else if t.contains("friend_log") || t.contains("friend") {
            Self::Friends
        } else if t.contains("world_memo") || t.contains("cache_world") || t.contains("world") {
            Self::Worlds
        } else if t.contains("avatar") {
            Self::Avatars
        } else if t.contains("gamelog") || t.contains("game_log") || t.contains("instance") {
            Self::GameLog
        } else if t.contains("player_list") {
            Self::PlayerList
        } else if t.contains("activity") || t.contains("presence") || t.contains("journey") {
            Self::Activity
        } else if t.contains("memo") || t.ends_with("_notes") || t == "notes" {
            Self::Memos
        } else if t.contains("moderation") || t.contains("block") || t.contains("mute") {
            Self::LocalModeration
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
            assert!(
                name.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
                "{name}"
            );
            assert!(seen.insert(name), "duplicate partition name {name}");
        }
    }

    #[test]
    fn legacy_tables_land_in_a_sensible_partition() {
        assert_eq!(Partition::for_legacy_table("configs"), Partition::Config);
        assert_eq!(Partition::for_legacy_table("cookies"), Partition::Cookies);
        assert_eq!(Partition::for_legacy_table("memos"), Partition::Memos);
        assert_eq!(
            Partition::for_legacy_table("usrabc_notes"),
            Partition::Memos
        );
        assert_eq!(
            Partition::for_legacy_table("world_memos"),
            Partition::Worlds
        );
        assert_eq!(
            Partition::for_legacy_table("avatar_tags"),
            Partition::Avatars
        );
        assert_eq!(
            Partition::for_legacy_table("browse_history"),
            Partition::BrowseHistory
        );
        assert_eq!(
            Partition::for_legacy_table("usrabc_mutual_graph_links"),
            Partition::MutualGraph
        );
        assert_eq!(
            Partition::for_legacy_table("usrabc_profile_bio"),
            Partition::ProfileBio
        );
        assert_eq!(
            Partition::for_legacy_table("vrcx0_favorite_group"),
            Partition::Favorites
        );
        assert_eq!(
            Partition::for_legacy_table("favorite_screenshot"),
            Partition::ScreenshotFavorites
        );
        assert_eq!(
            Partition::for_legacy_table("screenshot_files"),
            Partition::ScreenshotCache
        );
        assert_eq!(
            Partition::for_legacy_table("usrabc_feed_gps"),
            Partition::Feed
        );
        assert_eq!(
            Partition::for_legacy_table("usrabc_notifications_v2"),
            Partition::Notifications
        );
        assert_eq!(
            Partition::for_legacy_table("gamelog_location"),
            Partition::GameLog
        );
        assert_eq!(
            Partition::for_legacy_table("usrabc_moderation"),
            Partition::LocalModeration
        );
        assert_eq!(
            Partition::for_legacy_table("usrabc_activity_sessions_v2"),
            Partition::Activity
        );
        // Unknown data still survives the import.
        assert_eq!(
            Partition::for_legacy_table("totally_unknown"),
            Partition::Meta
        );
        assert_eq!(Partition::for_legacy_table(""), Partition::Meta);
    }
}
