//! The page renderers: one function per route, drawing the data [`crate::State`]
//! carries through the ported models.
//!
//! Every page builds real rows from state — friends with their presence dots,
//! feed entries through the feed row model, game log through the session
//! duration aggregation, favorites through the sort chain, and so on — so the
//! shell renders data rather than placeholders.

use rune::El;

use crate::components::{Cell, TableData, table};
use crate::page_scaffold;
use crate::feedview::feed;
use crate::state::{EntryRow, Route, State};
use crate::theme::Palette;

/// Builds the content for `route`.
#[must_use]
pub fn page(s: &State, p: &Palette, route: Route) -> Vec<El> {
    match route {
        Route::Feed => feed(s, p),
        Route::FriendLocations | Route::FriendList => friends(s, p),
        Route::GameLog => game_log(s, p),
        Route::InstanceHistory => instance_history(s, p),
        Route::PlayerList => player_list(s, p),
        Route::Search => search(s, p),
        Route::BrowseHistory => browse_history(s, p),
        Route::FavoriteFriends => favorites(s, p, crate::favorites::Kind::Friend),
        Route::FavoriteWorlds => favorites(s, p, crate::favorites::Kind::World),
        Route::FavoriteAvatars => favorites(s, p, crate::favorites::Kind::Avatar),
        Route::FavoriteGroups | Route::MyGroups | Route::GroupModeration => groups(s, p, route),
        Route::Notification => notifications(s, p),
        Route::MyAvatars => my_avatars(s, p),
        Route::Activity => activity(s, p),
        Route::ChartsMutual => mutual(s, p),
        Route::Moderation | Route::FriendLog => moderation(s, p, route),
        Route::Gallery => gallery(s, p),
        Route::Inventory => inventory(s, p),
        Route::ScreenshotMetadata => screenshot_metadata(s, p),
        Route::VrchatLog => vrchat_log(s, p),
        Route::Chatbox => chatbox(s, p),
        Route::Themes => themes(s, p),
        Route::Tools => tools(s, p),
        Route::Dashboard => dashboard(s, p),
        Route::Login => crate::login::page(s, p),
        Route::FavoriteImport => crate::favoriteimport::page(s, p),
        Route::Settings => Vec::new(),
    }
}

/// The page's "nothing here yet" block, drawn from the dictionary's title and
/// description keys. A page with nothing to list shows the same `EmptyState`
/// the web build does, not a card of its own.
pub(crate) fn empty(p: &Palette, key: &str, title_key: &str, description_key: &str) -> Vec<El> {
    vec![page_scaffold::empty_state(
        key,
        p,
        page_scaffold::EmptyVariant::Page,
        title_key,
        description_key,
        None,
    )]
}

/// A table from simple rows, with the columns the page declares.
pub(crate) fn table_of(
    p: &Palette,
    key: &str,
    columns: &[(&str, &str)],
    rows: &[EntryRow],
    empty_hint: &str,
) -> El {
    let data = TableData {
        columns: columns
            .iter()
            .map(|(_, label)| crate::i18n::display(label))
            .collect(),
        rows: rows
            .iter()
            .map(|entry| {
                vec![
                    Cell {
                        column: columns.first().map_or("", |(id, _)| *id).to_owned(),
                        text: entry.primary.clone(),
                        numeric: false,
                    },
                    Cell {
                        column: columns.get(1).map_or("", |(id, _)| *id).to_owned(),
                        text: entry.secondary.clone(),
                        numeric: false,
                    },
                    Cell {
                        column: columns.get(2).map_or("", |(id, _)| *id).to_owned(),
                        text: entry.meta.clone(),
                        numeric: true,
                    },
                ]
            })
            .collect(),
        selected: None,
        sortable: Vec::new(),
        sorted_by: None,
            on_row_press: None,
        on_sort: None,
    };
    table(p, key, &data, &[], empty_hint)
}
pub use crate::pagesdata::*;
pub use crate::pagesdatatools::*;
pub use crate::pagesdatatoolsview::*;

mod tests {
    use super::*;
    use crate::state::{FavoriteRow, FriendRow, SessionRow};
    use crate::theme;

    fn palette() -> Palette {
        theme::palette(true)
    }

    #[test]
    fn every_route_renders_something_with_no_data() {
        // Settings is the one page the shell draws itself.
        let state = State::default();
        let p = palette();
        for route in Route::ALL {
            let rows = page(&state, &p, route);
            match route {
                Route::Settings => assert!(rows.is_empty(), "{route:?}"),
                _ => assert!(!rows.is_empty(), "{route:?} rendered nothing"),
            }
        }
    }

    #[test]
    fn every_route_renders_with_data() {
        // A smoke test with a populated state: nothing panics on real rows.
        let mut state = State::default();
        state.feed_rows = vec![EntryRow {
            kind: String::new(),
            primary: "Ada".into(),
            secondary: "joined".into(),
            meta: "now".into(),
        }];
        state.friends = vec![FriendRow {
            id: "usr_1".into(),
            display_name: "Ada".into(),
            status: "joinme".into(),
            location: "wrld_1:2".into(),
            platform: "PC".into(),
        }];
        state.game_log_rows = vec![SessionRow {
            primary: "Ada".into(),
            secondary: "wrld_1".into(),
            meta: "m".into(),
            minutes: 30,
        }];
        state.favorite_rows = vec![
            FavoriteRow {
                id: "f1".into(),
                title: "Friend".into(),
                kind: crate::favorites::Kind::Friend,
                ..FavoriteRow::default()
            },
            FavoriteRow {
                id: "w1".into(),
                title: "World".into(),
                kind: crate::favorites::Kind::World,
                ..FavoriteRow::default()
            },
        ];
        let p = palette();
        for route in Route::ALL {
            let _ = page(&state, &p, route);
        }
    }

    #[test]
    fn a_page_with_rows_renders_more_than_its_hint() {
        let p = palette();
        // A fresh feed is the toolbar, the first-run tip and the empty state;
        // once there are rows the tip is gone and the table takes its place.
        assert_eq!(page(&State::default(), &p, Route::Feed).len(), 3);
        let mut state = State::default();
        state.feed_rows = vec![EntryRow {
            kind: String::new(),
            primary: "Ada".into(),
            secondary: "joined".into(),
            meta: "now".into(),
        }];
        assert_eq!(page(&state, &p, Route::Feed).len(), 2);

        let mut state = State::default();
        state.friends = vec![FriendRow {
            id: "usr_1".into(),
            display_name: "Ada".into(),
            status: "active".into(),
            location: "wrld_1:2".into(),
            platform: "PC".into(),
        }];
        // A toolbar and the rows.
        assert_eq!(page(&state, &p, Route::FriendLocations).len(), 2);
        // The friend list shares the renderer.
        assert_eq!(page(&state, &p, Route::FriendList).len(), 2);

        let mut state = State::default();
        state.game_log_rows = vec![SessionRow {
            primary: "Ada".into(),
            secondary: "w".into(),
            meta: "m".into(),
            minutes: 30,
        }];
        // The duration summary plus the table.
        assert_eq!(page(&state, &p, Route::GameLog).len(), 2);
    }

    #[test]
    fn favourites_only_offer_their_own_kind() {
        let p = palette();
        let mut state = State::default();
        state.favorite_rows = vec![FavoriteRow {
            id: "w1".into(),
            title: "World".into(),
            kind: crate::favorites::Kind::World,
            ..FavoriteRow::default()
        }];
        // A world favourite shows on the world page, not the friend page.
        // Each page draws its toolbar, its group rail and then its cards.
        assert_eq!(page(&state, &p, Route::FavoriteWorlds).len(), 3);
        let friends = page(&state, &p, Route::FavoriteFriends);
        assert_eq!(friends.len(), 3, "toolbar, rail and the empty state");
    }
}
