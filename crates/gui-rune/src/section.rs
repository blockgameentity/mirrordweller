//! The navigation model: eight places, each holding the pages about one thing.
//!
//! [`Route`] stays the identity of a page, so stored layouts, shortcuts and
//! deep links keep working; a section only decides where the page is found.

use rune::Icon;

use crate::i18n::{display, t};
use crate::state::Route;
use crate::ui::icons;

/// A top-level place in the left navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Now,
    Timeline,
    People,
    Worlds,
    Groups,
    Avatars,
    Media,
    Tools,
}

/// One page of a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tab {
    pub route: Route,
}

const fn tab(route: Route) -> Tab {
    Tab { route }
}

impl Tab {
    #[must_use]
    pub fn label(self) -> String {
        page_label(self.route)
    }
}

/// What a page is called in the navigation and at the top of it.
#[must_use]
pub fn page_label(route: Route) -> String {
    match route {
        Route::FriendLocations => t("ui.nav.friends_by_place", "Friends by place"),
        Route::PlayerList => t("ui.now.my_instance", "My instance"),
        Route::Dashboard => t("ui.nav.dashboards", "Dashboards"),
        Route::Feed => display("app.routes.friends"),
        Route::GameLog => t("ui.nav.my_sessions", "My sessions"),
        Route::Activity => t("ui.nav.activity_patterns", "Activity patterns"),
        Route::BrowseHistory => t("ui.nav.recently_viewed", "Recently viewed"),
        Route::FriendList => display("view.feed.columns.all_friends"),
        Route::FavoriteFriends | Route::FavoriteWorlds | Route::FavoriteGroups | Route::FavoriteAvatars => {
            display("nav_tooltip.favorites")
        }
        Route::FriendLog => display("dialog.user.info.relationship_history"),
        Route::ChartsMutual => t("ui.nav.mutual_graph", "Mutual graph"),
        Route::Moderation => t("ui.nav.moderation", "Moderation"),
        Route::InstanceHistory => t("ui.nav.visited", "Visited"),
        Route::Search => display("view.search.hot.discover"),
        Route::MyGroups => display("view.my_groups.title"),
        Route::GroupModeration => t("ui.nav.moderate", "Moderate"),
        Route::MyAvatars => t("ui.nav.mine", "Mine"),
        Route::ScreenshotMetadata => t("ui.media.screenshots", "Screenshots"),
        Route::Gallery => t("ui.nav.gallery", "Gallery"),
        Route::Inventory => display("app.routes.inventory"),
        Route::Tools => t("ui.nav.all_tools", "All tools"),
        Route::Chatbox => display("app.routes.chatbox"),
        Route::VrchatLog => t("ui.nav.vrchat_log", "VRChat log"),
        Route::FavoriteImport => display("nav_tooltip.favorite_import"),
        Route::Settings => display("common.settings"),
        Route::Themes => display("app.routes.themes"),
        Route::Notification => t("ui.command.inbox", "Inbox"),
        Route::Login => String::new(),
    }
}

impl Section {
    /// Every section, in navigation order.
    pub const ALL: [Self; 8] = [
        Self::Now,
        Self::Timeline,
        Self::People,
        Self::Worlds,
        Self::Groups,
        Self::Avatars,
        Self::Media,
        Self::Tools,
    ];

    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::Now => t("ui.nav.now", "Now"),
            Self::Timeline => t("ui.nav.timeline", "Timeline"),
            Self::People => t("ui.nav.people", "People"),
            Self::Worlds => display("browse_history.filter.world"),
            Self::Groups => display("browse_history.filter.group"),
            Self::Avatars => display("browse_history.filter.avatar"),
            Self::Media => t("ui.nav.media", "Media"),
            Self::Tools => display("nav_tooltip.tools"),
        }
    }

    /// The element key of the section's row.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Now => "section-now",
            Self::Timeline => "section-timeline",
            Self::People => "section-people",
            Self::Worlds => "section-worlds",
            Self::Groups => "section-groups",
            Self::Avatars => "section-avatars",
            Self::Media => "section-media",
            Self::Tools => "section-tools",
        }
    }

    #[must_use]
    pub fn icon(self) -> &'static Icon {
        match self {
            Self::Now => &icons::MAP_PIN,
            Self::Timeline => &icons::HISTORY,
            Self::People => &icons::USERS,
            Self::Worlds => &icons::GLOBE,
            Self::Groups => &icons::BOXES,
            Self::Avatars => &icons::PERSON_STANDING,
            Self::Media => &icons::IMAGE,
            Self::Tools => &icons::WRENCH,
        }
    }

    /// The pages of the section; the first is where its row leads.
    #[must_use]
    pub fn tabs(self) -> &'static [Tab] {
        const NOW: &[Tab] = &[
            tab(Route::FriendLocations),
            tab(Route::PlayerList),
            tab(Route::Dashboard),
        ];
        const TIMELINE: &[Tab] = &[
            tab(Route::Feed),
            tab(Route::GameLog),
            tab(Route::Activity),
            tab(Route::BrowseHistory),
        ];
        const PEOPLE: &[Tab] = &[
            tab(Route::FriendList),
            tab(Route::FavoriteFriends),
            tab(Route::FriendLog),
            tab(Route::ChartsMutual),
            tab(Route::Moderation),
        ];
        const WORLDS: &[Tab] = &[
            tab(Route::FavoriteWorlds),
            tab(Route::InstanceHistory),
            tab(Route::Search),
        ];
        const GROUPS: &[Tab] = &[
            tab(Route::MyGroups),
            tab(Route::FavoriteGroups),
            tab(Route::GroupModeration),
        ];
        const AVATARS: &[Tab] = &[
            tab(Route::MyAvatars),
            tab(Route::FavoriteAvatars),
        ];
        const MEDIA: &[Tab] = &[
            tab(Route::ScreenshotMetadata),
            tab(Route::Gallery),
            tab(Route::Inventory),
        ];
        const TOOLS: &[Tab] = &[
            tab(Route::Tools),
            tab(Route::Chatbox),
            tab(Route::VrchatLog),
            tab(Route::FavoriteImport),
        ];
        match self {
            Self::Now => NOW,
            Self::Timeline => TIMELINE,
            Self::People => PEOPLE,
            Self::Worlds => WORLDS,
            Self::Groups => GROUPS,
            Self::Avatars => AVATARS,
            Self::Media => MEDIA,
            Self::Tools => TOOLS,
        }
    }

    /// The section a page belongs to. Settings, themes, the inbox and sign-in
    /// have their own way in, so they belong to none.
    #[must_use]
    pub fn of(route: Route) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|section| section.tabs().iter().any(|tab| tab.route == route))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_is_reachable_exactly_once() {
        let outside = [Route::Login, Route::Notification, Route::Themes, Route::Settings];
        for route in Route::ALL {
            let homes = Section::ALL
                .iter()
                .flat_map(|section| section.tabs())
                .filter(|tab| tab.route == route)
                .count();
            assert_eq!(homes, usize::from(!outside.contains(&route)), "{route:?}");
        }
    }
}
