//! The navigation model, ported 1:1 from `src/components/layout/navMenuModel.ts`
//! and `src/shared/constants/ui.ts`.
//!
//! The web app lets the user customise the sidebar: entries can be reordered,
//! grouped into folders, hidden, or given a different icon, and the result is
//! stored as JSON. This module reproduces that layout language — soc
//! sanitising, folder handling, the dashboard entries, the notification-centre
//! pruning and the `1–9` position mapping — exactly.

use serde_json::{Value, json};

use crate::state::Route;

/// The config key the web build stores the layout under.
pub const NAV_CONFIG_KEY: &str = "VRCX_customNavMenuLayoutList";
/// `NAV_SHORTCUT_POSITION_LIMIT`: only the first nine visible entries get a digit.
pub const POSITION_LIMIT: usize = 9;
/// `NAV_MENU_COLLAPSE_DELAY_MS`.
pub const COLLAPSE_DELAY_MS: u64 = 200;

/// A sidebar definition, as `navDefinitions` in `src/shared/constants/ui.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Definition {
    /// The stable key (`feed`, `friends-locations`, `tool-gallery`, ...).
    pub key: &'static str,
    /// The Lucide icon key, e.g. `lucide:Rss`.
    pub icon: &'static str,
    /// The translation key used as tooltip and label.
    pub label_key: &'static str,
    /// The route it opens, when it opens one.
    pub route: Option<Route>,
}

const fn nav(
    key: &'static str,
    icon: &'static str,
    label_key: &'static str,
    route: Route,
) -> Definition {
    Definition {
        key,
        icon,
        label_key,
        route: Some(route),
    }
}

/// Every nav definition, in the order `navDefinitions` lists them, followed by
/// the tool entries (`tool-*`, hidden by default).
pub static DEFINITIONS: &[Definition] = &[
    nav("feed", "lucide:Rss", "nav_tooltip.feed", Route::Feed),
    nav("friends-locations", "lucide:MapPin", "nav_tooltip.friends_locations", Route::FriendLocations),
    nav("game-log", "lucide:History", "nav_tooltip.game_log", Route::GameLog),
    nav("instance-history", "lucide:TextSearch", "nav_tooltip.instance_history", Route::InstanceHistory),
    nav("player-list", "lucide:Gamepad2", "nav_tooltip.player_list", Route::PlayerList),
    nav("search", "lucide:Search", "nav_tooltip.search", Route::Search),
    nav("browse-history", "lucide:Footprints", "browse_history.title", Route::BrowseHistory),
    nav("favorite-friends", "lucide:UserStar", "nav_tooltip.favorite_friends", Route::FavoriteFriends),
    nav("favorite-groups", "lucide:UsersRound", "saved_group_favorites.title", Route::FavoriteGroups),
    nav("favorite-worlds", "lucide:MapPinned", "nav_tooltip.favorite_worlds", Route::FavoriteWorlds),
    nav("favorite-avatars", "lucide:PersonStanding", "nav_tooltip.favorite_avatars", Route::FavoriteAvatars),
    nav("friend-log", "lucide:Logs", "nav_tooltip.friend_log", Route::FriendLog),
    nav("friend-list", "lucide:UserRoundCheck", "nav_tooltip.friend_list", Route::FriendList),
    nav("moderation", "lucide:ShieldUser", "nav_tooltip.moderation", Route::Moderation),
    nav("notification", "lucide:Bell", "nav_tooltip.notification", Route::Notification),
    nav("my-avatars", "lucide:PersonStanding", "nav_tooltip.my_avatars", Route::MyAvatars),
    nav("activity", "lucide:Activity", "view.activity.title", Route::Activity),
    nav("charts-mutual", "lucide:Waypoints", "view.charts.mutual_friend.tab_label", Route::ChartsMutual),
    nav("tools", "lucide:Wrench", "nav_tooltip.tools", Route::Tools),
    nav("tool-screenshot-metadata", "lucide:Camera", "view.tools.pictures.screenshot", Route::ScreenshotMetadata),
    nav("tool-gallery", "lucide:Images", "view.tools.pictures.gallery", Route::Gallery),
    nav("tool-inventory", "lucide:Package", "view.tools.pictures.inventory", Route::Inventory),
    nav("tool-vrchat-log", "lucide:FileText", "view.tools.vrchat_log.title", Route::VrchatLog),
    nav("tool-chatbox", "lucide:MessageSquareText", "view.tools.chatbox.title", Route::Chatbox),
    nav("tool-my-groups", "lucide:Users", "view.tools.my_groups.title", Route::MyGroups),
    nav("tool-group-moderation", "lucide:ShieldAlert", "view.tools.group_moderation.title", Route::GroupModeration),
];

/// The default icon and folder icon, as `navIcons.ts` declares them.
pub const DEFAULT_NAV_ICON: &str = "lucide:Circle";
pub const DEFAULT_FOLDER_ICON: &str = "lucide:Folder";

/// Looks a definition up by key.
#[must_use]
pub fn definition(key: &str) -> Option<&'static Definition> {
    DEFINITIONS.iter().find(|d| d.key == key)
}

/// `isToolNavKey`: tool entries are the ones the layout may not hide.
#[must_use]
pub fn is_tool_nav_key(key: &str) -> bool {
    key.starts_with("tool-")
}

/// One row of the sidebar after sanitising.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub key: String,
    /// The icon in effect; `None` means the definition's own icon.
    pub icon: Option<String>,
}

/// A folder of rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub name_key: Option<String>,
    pub icon: String,
    pub items: Vec<Item>,
}

/// A sidebar row: either a single entry or a folder of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Item(Item),
    Folder(Folder),
}

impl Entry {
    /// The keys this entry holds, in order.
    #[must_use]
    pub fn keys(&self) -> Vec<&str> {
        match self {
            Self::Item(item) => vec![item.key.as_str()],
            Self::Folder(folder) => folder.items.iter().map(|i| i.key.as_str()).collect(),
        }
    }
}

/// A resolved sidebar item, as `NavMenuItem` in the web model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    pub key: String,
    pub icon: String,
    pub title_key: String,
    pub route: Option<Route>,
    pub children: Vec<MenuItem>,
}

impl MenuItem {
    /// Whether this is a folder.
    #[must_use]
    pub fn is_folder(&self) -> bool {
        !self.children.is_empty()
    }
}

/// The `createBaseDefaultNavLayout` folder ids.
pub const FOLDER_FAVORITES: &str = "default-folder-favorites";
pub const FOLDER_SOCIAL: &str = "default-folder-social";

/// The default layout, exactly as `createBaseDefaultNavLayout` builds it.
#[must_use]
pub fn default_layout() -> Vec<Entry> {
    let item = |key: &str| Entry::Item(Item { key: key.to_owned(), icon: None });
    vec![
        item("feed"),
        item("friends-locations"),
        item("game-log"),
        item("instance-history"),
        item("player-list"),
        item("search"),
        item("browse-history"),
        Entry::Folder(Folder {
            id: FOLDER_FAVORITES.to_owned(),
            name: "nav_tooltip.favorites".to_owned(),
            name_key: Some("nav_tooltip.favorites".to_owned()),
            icon: "lucide:Star".to_owned(),
            items: ["favorite-friends", "favorite-groups", "favorite-worlds", "favorite-avatars"]
                .iter()
                .map(|key| Item { key: (*key).to_owned(), icon: None })
                .collect(),
        }),
        Entry::Folder(Folder {
            id: FOLDER_SOCIAL.to_owned(),
            name: "nav_tooltip.social".to_owned(),
            name_key: Some("nav_tooltip.social".to_owned()),
            icon: "lucide:ContactRound".to_owned(),
            items: ["friend-log", "friend-list", "moderation"]
                .iter()
                .map(|key| Item { key: (*key).to_owned(), icon: None })
                .collect(),
        }),
        item("notification"),
        item("my-avatars"),
        item("activity"),
        item("charts-mutual"),
        item("tools"),
    ]
}

/// Keys held by a layout, as `collectLayoutKeys` does.
#[must_use]
pub fn collect_keys(layout: &[Entry]) -> std::collections::BTreeSet<String> {
    let mut keys = std::collections::BTreeSet::new();
    for entry in layout {
        for key in entry.keys() {
            keys.insert(key.to_owned());
        }
    }
    keys
}

/// `sanitizeNavLayout`: drops unknown, hidden and duplicated keys, renames the
/// default charts folder away, and appends every definition that is not yet in
/// the layout.
#[must_use]
pub fn sanitize(
    layout: &[Entry],
    hidden: &[String],
    append: &[&'static Definition],
) -> Vec<Entry> {
    let hidden: std::collections::BTreeSet<&str> = hidden.iter().map(String::as_str).collect();
    let mut used: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut out: Vec<Entry> = Vec::new();

    for entry in layout {
        match entry {
            Entry::Item(item) => {
                push_item(&mut out, &mut used, &hidden, &item.key, item.icon.as_deref());
            }
            Entry::Folder(folder) => {
                // `isDefaultChartsFolder` folders are flattened into items.
                if folder.id == "default-folder-charts" || folder.name_key.as_deref() == Some("nav_tooltip.charts") {
                    for item in &folder.items {
                        push_item(&mut out, &mut used, &hidden, &item.key, item.icon.as_deref());
                    }
                    continue;
                }
                let mut items = Vec::new();
                for item in &folder.items {
                    if !can_place(&item.key, &used, &hidden) {
                        continue;
                    }
                    let default_icon = definition(&item.key).map_or(DEFAULT_NAV_ICON, |d| d.icon);
                    let icon = normalize_icon(item.icon.as_deref(), default_icon);
                    used.insert(item.key.clone());
                    items.push(Item {
                        key: item.key.clone(),
                        icon: (icon != default_icon).then_some(icon),
                    });
                }
                if !items.is_empty() {
                    let name = folder
                        .name_key
                        .as_deref()
                        .map_or_else(|| folder.name.clone(), str::to_owned);
                    out.push(Entry::Folder(Folder {
                        id: if folder.id.is_empty() {
                            "nav-folder".to_owned()
                        } else {
                            folder.id.clone()
                        },
                        name,
                        name_key: folder.name_key.clone(),
                        icon: normalize_icon(Some(&folder.icon), DEFAULT_FOLDER_ICON),
                        items,
                    }));
                }
            }
        }
    }

    for definition in append {
        push_item(&mut out, &mut used, &hidden, definition.key, None);
    }
    out
}

#[path = "nav_split.rs"]
mod split;
pub use split::*;
