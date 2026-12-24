//! Typed domain repositories covering all non-MCP VRCX-0 persistence domains.

pub mod activity;
pub mod cache_entities;
pub mod config;
pub mod cookies;
pub mod favorites;
pub mod feed;
pub mod game_log;
pub mod local_moderation;
pub mod memos;
pub mod notifications;
pub mod player_list;
pub mod screenshot_cache;
pub mod screenshot_favorites;
pub mod secrets;

pub use activity::{
    ActivityBucketCacheRecord, ActivityPageCacheRecord, ActivityRepo, ActivitySessionRecord,
    ActivitySyncStateRecord, CopresenceAudience, CopresenceGroupBy, CopresenceOrderBy,
    CopresenceSummaryOutput, CopresenceSummaryQuery, CopresenceSummaryRow, FadingFriendRow,
    FadingFriendsQuery, TimelineEntry, WorldFriendVisitRow, WorldFriendVisitsOutput,
    WorldRecentFriendCountRow,
};
pub use cache_entities::{
    AvatarHistoryRecord, AvatarTagRecord, AvatarWearLogRecord, AvatarsRepo, BrowseHistoryKind,
    BrowseHistoryRecord, BrowseHistoryRepo, CacheEntityRecord, FriendCurrentRecord,
    FriendLogEventRecord, FriendsRepo, MutualGraphMetaRecord, MutualGraphRepo,
    MutualGraphSnapshot, ProfileBioRecord, ProfileBioRepo, WorldsRepo,
};
pub use config::{ConfigEntry, ConfigRepo};
pub use cookies::{CookieRecord, CookiesRepo, DEFAULT_COOKIE_KEY};
pub use favorites::{
    FavoriteGroupRecord, FavoriteItemRecord, FavoriteKind, FavoritesRepo,
    SavedGroupCollectionRecord,
};
pub use feed::{FeedKind, FeedPage, FeedQuery, FeedRecord, FeedRepo, WorldVisitIndexEntry};
pub use game_log::{
    CopresenceLeaveEntry, GameLogKind, GameLogQuery, GameLogRecord, GameLogRepo,
    PreviousInstanceEvent,
};
pub use local_moderation::{LocalModerationRecord, LocalModerationRepo};
pub use memos::{MemoRecord, MemosRepo, UserNoteRecord};
pub use notifications::{
    NotificationQuery, NotificationRecord, NotificationVersion, NotificationsRepo,
};
pub use player_list::{InstanceActivityRow, PlayerListRepo};
pub use screenshot_cache::{
    ScreenshotCacheRepo, ScreenshotFileRecord, ScreenshotFilter, ScreenshotMetaCacheRecord,
    ScreenshotPeopleMatch, ScreenshotThumbnailRecord,
};
pub use screenshot_favorites::{ScreenshotFavoriteRecord, ScreenshotFavoritesRepo};
pub use secrets::{SecretRecord, SecretsRepo};
