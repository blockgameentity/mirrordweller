//! The navigation model: eight places, each holding the pages about one thing.
//!
//! [`Route`] stays the identity of a page, so stored layouts, shortcuts and
//! deep links keep working; a section only decides where the page is found.

use rune::Icon;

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
    pub label: &'static str,
}

const fn tab(route: Route, label: &'static str) -> Tab {
    Tab { route, label }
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
    pub fn label(self) -> &'static str {
        match self {
            Self::Now => "Now",
            Self::Timeline => "Timeline",
            Self::People => "People",
            Self::Worlds => "Worlds",
            Self::Groups => "Groups",
            Self::Avatars => "Avatars",
            Self::Media => "Media",
            Self::Tools => "Tools",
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
            tab(Route::FriendLocations, "Friends by place"),
            tab(Route::PlayerList, "My instance"),
            tab(Route::Dashboard, "Dashboards"),
        ];
        const TIMELINE: &[Tab] = &[
            tab(Route::Feed, "Friends"),
            tab(Route::GameLog, "My sessions"),
            tab(Route::Activity, "Activity patterns"),
            tab(Route::BrowseHistory, "Recently viewed"),
        ];
        const PEOPLE: &[Tab] = &[
            tab(Route::FriendList, "All friends"),
            tab(Route::FavoriteFriends, "Favorites"),
            tab(Route::FriendLog, "Friendship history"),
            tab(Route::ChartsMutual, "Mutual graph"),
            tab(Route::Moderation, "Moderation"),
        ];
        const WORLDS: &[Tab] = &[
            tab(Route::FavoriteWorlds, "Favorites"),
            tab(Route::InstanceHistory, "Visited"),
            tab(Route::Search, "Discover"),
        ];
        const GROUPS: &[Tab] = &[
            tab(Route::MyGroups, "My groups"),
            tab(Route::FavoriteGroups, "Favorites"),
            tab(Route::GroupModeration, "Moderate"),
        ];
        const AVATARS: &[Tab] = &[
            tab(Route::MyAvatars, "Mine"),
            tab(Route::FavoriteAvatars, "Favorites"),
        ];
        const MEDIA: &[Tab] = &[
            tab(Route::ScreenshotMetadata, "Screenshots"),
            tab(Route::Gallery, "Gallery"),
            tab(Route::Inventory, "Inventory"),
        ];
        const TOOLS: &[Tab] = &[
            tab(Route::Tools, "All tools"),
            tab(Route::Chatbox, "Chatbox"),
            tab(Route::VrchatLog, "VRChat log"),
            tab(Route::FavoriteImport, "Import favorites"),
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
