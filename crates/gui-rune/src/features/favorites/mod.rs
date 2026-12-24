//! The favorites feature: the friends, worlds and avatars pages, the groups
//! saved for later, and the dialog that changes where something is kept.

mod bar;
mod cache;
mod cards;
mod data;
mod details;
mod edit;
mod edit_view;
mod events;
mod export;
mod friend;
mod groups;
mod history;
mod host;
mod hydrate;
mod import;
mod items;
mod list;
mod menus;
pub mod model;
mod naming;
mod ops;
mod order;
mod page;
mod pagestate;
mod prefs;
mod rail;
mod refresh;
mod saved;
mod saved_view;
mod select;
mod share;
mod transfer;
#[cfg(test)]
mod tests;

use rune::Tx;

use super::Feature;
use crate::favorites::Kind;
use crate::state::{Route, State};
use crate::store::Load;

#[derive(Debug, Clone, Default)]
pub struct Slice {
    /// The account everything here was read for.
    owner: String,
    local: [model::Local; 3],
    meta: model::Meta,
    prefs: prefs::Prefs,
    pages: [pagestate::PageState; 3],
    details: details::Details,
    history: history::History,
    edit: Option<edit::Edit>,
    export: Option<export::Export>,
    share: Option<share::Share>,
    saved: saved::Saved,
    import: Option<import::Import>,
    /// A baseline request is on its way.
    refreshing: bool,
}

mod demo;
pub use demo::demo;

/// The small pictures of every favorite world read so far.
pub fn pictures(s: &State) -> Vec<&str> {
    let worlds = s.features.favorites.details.by_id.values();
    worlds.filter_map(|world| world["thumbnailImageUrl"].as_str()).collect()
}

pub static FEATURE: Feature = Feature {
    page: |s, k, layer, route| match route {
        Route::FavoriteGroups => Some(saved_view::view(s, k, layer)),
        _ => kind_of(route).map(|kind| page::view(s, k, layer, kind)),
    },
    actions: |s, k, _, route| {
        kind_of(route).map(|kind| actions(s, k, kind)).unwrap_or_default()
    },
    overlays: |s, k, layer| {
        edit_view::overlay(s, k, layer);
        naming::overlay(s, k, layer);
        export::overlay(s, k, layer);
        share::overlay(s, k, layer);
        saved_view::overlay(s, k, layer);
        import::overlay(s, k, layer);
    },
    opened: |s, route, tx| {
        s.features.favorites.owner = s.store.me().to_owned();
        if route == Route::FavoriteGroups {
            saved::load(s);
            return;
        }
        let Some(kind) = kind_of(route) else { return };
        prefs::load(s);
        data::load_local(s, kind);
        if kind == Kind::Avatar {
            history::load(s);
        }
        synced(s, tx);
    },
    on_event: events::on_event,
    ..Feature::named("favorites")
};

fn kind_of(route: Route) -> Option<Kind> {
    match route {
        Route::FavoriteFriends => Some(Kind::Friend),
        Route::FavoriteWorlds => Some(Kind::World),
        Route::FavoriteAvatars => Some(Kind::Avatar),
        _ => None,
    }
}

/// Buttons beside the page title.
fn actions(s: &State, k: &rune_kit::Kit, kind: Kind) -> Vec<rune::El> {
    use rune_kit::{Button, ButtonVariant};

    use crate::i18n::display;
    use crate::ui::icons;

    let mut actions = vec![
        Button::new(display("view.favorite.import"))
            .variant(ButtonVariant::Neutral)
            .icon(&icons::DOWNLOAD)
            .on_press_tx(move |s: &mut State, tx| crate::features::tools::import_favorites(s, kind, tx))
            .build(k)
            .key("favorites-import"),
        Button::new(display("view.favorite.export"))
            .variant(ButtonVariant::Neutral)
            .icon(&icons::UPLOAD)
            .on_press_tx(move |s: &mut State, tx| export::open(s, kind, tx))
            .build(k)
            .key("favorites-export"),
    ];
    if kind == Kind::World {
        actions.push(
            Button::new(display("view.favorite.share_collection.action.open_manage"))
                .variant(ButtonVariant::Neutral)
                .icon(&icons::SHARE2)
                .on_press(share::manage)
                .build(k)
                .key("favorites-manage-shares"),
        );
    }
    let _ = s;
    actions
}

/// Opens the dialog that adds something to VRChat and local favorite groups,
/// moves it between them or removes it.
pub fn edit(s: &mut State, kind: Kind, id: &str, name: &str, _tx: &mut Tx) {
    s.features.favorites.owner = s.store.me().to_owned();
    edit::open(s, kind, id, name);
}

/// Previews a shared world collection and asks before importing it, for the
/// deep link that carries its code.
pub fn import_shared_collection(s: &mut State, code: &str, _tx: &mut Tx) {
    import::open(s, code);
}

/// Local favorites of `kind` were read.
fn loaded(s: &mut State, _kind: Kind, tx: &mut Tx) {
    synced(s, tx);
}

/// The favorites, or what is shown of them, changed: ask for missing details.
fn synced(s: &mut State, _tx: &mut Tx) {
    let routes = [Route::FavoriteFriends, Route::FavoriteWorlds, Route::FavoriteAvatars];
    for route in routes {
        if !crate::features::route_on_screen(s, route) {
            continue;
        }
        let Some(kind) = kind_of(route) else { continue };
        let everything = s.features.favorites.pages[kind as usize].query().is_some()
            || s.features.favorites.export.is_some();
        details::want(s, kind, everything);
        if s.features.favorites.local[kind as usize].load == Load::Idle {
            data::load_local(s, kind);
        }
    }
}

/// Reads the names and pictures of the favorite worlds before their page opens.
pub fn ahead(s: &mut State) {
    if s.store.favorites.load == Load::Ready && s.features.favorites.owner == s.store.me() {
        details::want(s, Kind::World, true);
    }
}

/// Opens the CSV export of one kind, as React's `?export=1` link did.
pub fn export(s: &mut State, kind: Kind, tx: &mut Tx) {
    s.features.favorites.owner = s.store.me().to_owned();
    export::open(s, kind, tx);
}
