//! What a panel is called and its picture: a page has the name it has in the navigation.

use rune::Icon;

use crate::dashboard::{Panel, page_panel};
use crate::i18n;
use crate::section::page_label;
use crate::state::Route;
use crate::ui::icons;

#[must_use]
pub fn name(panel: &Panel) -> String {
    match (panel.key, page_panel(Some(panel.key))) {
        ("widget:feed", _) => i18n::display("dashboard.registry.feed"),
        ("widget:game-log", _) => i18n::display("dashboard.registry.game_log"),
        ("widget:instance", _) => page_label(Route::PlayerList),
        // The tabs of these lean on their section: "Friends", "Favorites", "Mine".
        (
            _,
            None
            | Some(
                Route::Feed
                | Route::FavoriteFriends
                | Route::FavoriteGroups
                | Route::FavoriteWorlds
                | Route::FavoriteAvatars
                | Route::MyAvatars
                | Route::FriendList
                | Route::Tools,
            ),
        ) => i18n::display(panel.label_key),
        (_, Some(route)) => page_label(route),
    }
}

#[must_use]
pub fn glyph(panel: &Panel) -> &'static Icon {
    match panel.key {
        "widget:feed" => &icons::RSS,
        "widget:game-log" => &icons::HISTORY,
        "widget:instance" => &icons::USERS,
        "vrchat-log" => &icons::FILE_TEXT,
        key => crate::nav::definition(key)
            .map_or(&icons::LAYOUT_DASHBOARD, |found| crate::ui::icon_by_name(found.icon)),
    }
}

/// What it shows, in one sentence without its full stop.
#[must_use]
pub fn about(panel: &Panel) -> Option<String> {
    let words = i18n::display(panel.description_key?);
    Some(words.trim_end_matches(['.', '。']).to_owned())
}

/// The page a panel leads to.
#[must_use]
pub fn route(panel: &Panel) -> Option<Route> {
    match panel.key {
        "widget:feed" => Some(Route::Feed),
        "widget:game-log" => Some(Route::GameLog),
        "widget:instance" => Some(Route::PlayerList),
        key => page_panel(Some(key)),
    }
}
