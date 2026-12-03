use super::*;

/// Every route the app has, in the same set the React router declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Route {
    Login,
    Feed,
    FriendLocations,
    GameLog,
    InstanceHistory,
    PlayerList,
    Search,
    BrowseHistory,
    Dashboard,
    FavoriteImport,
    FavoriteFriends,
    FavoriteGroups,
    FavoriteWorlds,
    FavoriteAvatars,
    FriendLog,
    Moderation,
    MyAvatars,
    Notification,
    FriendList,
    Activity,
    ChartsMutual,
    GroupModeration,
    MyGroups,
    Tools,
    Gallery,
    Inventory,
    ScreenshotMetadata,
    VrchatLog,
    Chatbox,
    Themes,
    Settings,
}

/// The URL-shaped identity of a route, also used to build element keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slug {
    prefix: &'static str,
    name: &'static str,
}

impl Slug {
    /// Key of the sidebar row for this route.
    #[must_use]
    pub fn as_key(self) -> &'static str {
        self.name
    }

    /// The route's path, as the React router spells it.
    #[must_use]
    pub fn as_path(self) -> &'static str {
        self.prefix
    }
}

impl Route {
    /// Every route, in declaration order.
    pub const ALL: [Route; 31] = [
        Route::Login,
        Route::Feed,
        Route::FriendLocations,
        Route::GameLog,
        Route::InstanceHistory,
        Route::PlayerList,
        Route::Search,
        Route::BrowseHistory,
        Route::Dashboard,
        Route::FavoriteImport,
        Route::FavoriteFriends,
        Route::FavoriteGroups,
        Route::FavoriteWorlds,
        Route::FavoriteAvatars,
        Route::FriendLog,
        Route::Moderation,
        Route::MyAvatars,
        Route::Notification,
        Route::FriendList,
        Route::Activity,
        Route::ChartsMutual,
        Route::GroupModeration,
        Route::MyGroups,
        Route::Tools,
        Route::Gallery,
        Route::Inventory,
        Route::ScreenshotMetadata,
        Route::VrchatLog,
        Route::Chatbox,
        Route::Themes,
        Route::Settings,
    ];

    /// Label shown in the title bar and the sidebar row, from the same
    /// translation keys the navigation model uses.
    #[must_use]
    pub fn label(self) -> String {
        crate::nav::definition(self.slug().as_key())
            .map_or_else(|| self.slug().as_key().to_owned(), |d| d.label_key.to_owned())
    }

    /// The route's path and element key.
    #[must_use]
    pub fn slug(self) -> Slug {
        let (prefix, name) = match self {
            Self::Login => ("/login", "login"),
            Self::Feed => ("/feed", "feed"),
            Self::FriendLocations => ("/friends-locations", "friends-locations"),
            Self::GameLog => ("/game-log", "game-log"),
            Self::InstanceHistory => ("/instance-history", "instance-history"),
            Self::PlayerList => ("/player-list", "player-list"),
            Self::Search => ("/search", "search"),
            Self::BrowseHistory => ("/browse-history", "browse-history"),
            Self::Dashboard => ("/dashboard/:id", "dashboard"),
            Self::FavoriteImport => ("/favorites/import/:kind", "favorite-import"),
            Self::FavoriteFriends => ("/favorites/friends", "favorite-friends"),
            Self::FavoriteGroups => ("/favorites/groups", "favorite-groups"),
            Self::FavoriteWorlds => ("/favorites/worlds", "favorite-worlds"),
            Self::FavoriteAvatars => ("/favorites/avatars", "favorite-avatars"),
            Self::FriendLog => ("/social/friend-log", "friend-log"),
            Self::Moderation => ("/social/moderation", "moderation"),
            Self::MyAvatars => ("/my-avatars", "my-avatars"),
            Self::Notification => ("/notification", "notification"),
            Self::FriendList => ("/social/friend-list", "friend-list"),
            Self::Activity => ("/activity", "activity"),
            Self::ChartsMutual => ("/charts/mutual", "charts-mutual"),
            Self::GroupModeration => ("/tools/group-moderation/:groupId?", "group-moderation"),
            Self::MyGroups => ("/tools/my-groups", "my-groups"),
            Self::Tools => ("/tools", "tools"),
            Self::Gallery => ("/tools/gallery", "gallery"),
            Self::Inventory => ("/tools/inventory", "inventory"),
            Self::ScreenshotMetadata => ("/tools/screenshot-metadata", "screenshot-metadata"),
            Self::VrchatLog => ("/tools/vrchat-log", "vrchat-log"),
            Self::Chatbox => ("/tools/chatbox", "chatbox"),
            Self::Themes => ("/themes", "themes"),
            Self::Settings => ("/settings", "settings"),
        };
        Slug { prefix, name }
    }
}
