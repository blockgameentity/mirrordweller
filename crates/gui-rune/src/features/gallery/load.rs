//! Reading the lists, the profile and the print favorites.

use std::sync::Arc;

use rune::Tx;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use vrcx_0_contracts::vrchat_api::VrchatResponse;

use super::model;
use super::state::{Favorites, Item, Place, Slice};
use crate::backend::Host;
use crate::gallery::Tab;
use crate::i18n;
use crate::inventory::{Source, sanitize_density};
use crate::state::State;
use crate::store::Load;

pub const DENSITY_KEY: &str = "VRCX_0_GalleryGridDensity";
pub const STOCK_DENSITY_KEY: &str = "VRCX_0_InventoryGridDensity";

/// A command's input, built from the JSON the React client sends.
pub fn input<T: DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|error| error.to_string())
}

/// VRChat's answer, or what it said went wrong.
pub fn body<E: std::fmt::Display>(response: Result<VrchatResponse, E>) -> Result<Value, String> {
    let response = response.map_err(|error| error.to_string())?;
    let json: Value = serde_json::from_str(&response.data).unwrap_or(Value::Null);
    if response.status >= 400 {
        let message = json
            .pointer("/error/message")
            .or_else(|| json.get("message"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        return Err(message.unwrap_or_else(|| format!("VRChat answered {}", response.status)));
    }
    Ok(json)
}

/// Starts over when another account has signed in, and reads the densities.
fn adopt_account(s: &mut State) {
    let me = s.store.me().to_owned();
    let slice = &mut s.features.gallery;
    if slice.owner != me {
        let (tab, category, width) = (slice.tab, slice.category, slice.width);
        let bundles = std::mem::take(&mut slice.bundles);
        *slice = Slice { owner: me, tab, category, width, bundles, ..Slice::default() };
    }
    if let Some(host) = s.backend.host() {
        slice.density = sanitize_density(host.storage_get(DENSITY_KEY).as_deref());
        slice.stock_density = sanitize_density(host.storage_get(STOCK_DENSITY_KEY).as_deref());
    }
}

/// The gallery page: all three tabs, for their counts. Every visit reads again,
/// since pictures arrive while the page is away.
pub fn open_gallery(s: &mut State) {
    adopt_account(s);
    for tab in Tab::ORDER {
        list(s, Place::Files(tab));
    }
    profile(s);
    favorites(s);
}

pub fn open_inventory(s: &mut State, place: Place) {
    adopt_account(s);
    list(s, place);
    profile(s);
}

/// Loads `place` unless it is already there or on its way.
pub fn ensure(s: &mut State, place: Place) {
    let wanted = s
        .features
        .gallery
        .shelf(place)
        .is_none_or(|shelf| matches!(shelf.load, Load::Idle | Load::Failed(_)));
    if wanted {
        list(s, place);
    }
}

/// Reads `place` again, keeping what is shown until the answer arrives.
pub fn list(s: &mut State, place: Place) {
    if !s.backend.is_online() {
        return;
    }
    let key = place.key();
    let shelf = s.features.gallery.shelves.entry(key.clone()).or_default();
    shelf.ticket += 1;
    let ticket = shelf.ticket;
    if shelf.items.is_empty() && shelf.load != Load::Ready {
        shelf.load = Load::Loading;
    }
    let me = s.store.me().to_owned();
    s.backend.call(
        "app__vrchat_media_files_get",
        move |host| async move { fetch(host, place, me).await },
        move |s, result: Result<Vec<Item>, String>, _tx| {
            let Some(shelf) = s.features.gallery.shelves.get_mut(&key) else { return };
            if shelf.ticket != ticket {
                return;
            }
            match result {
                Ok(items) => {
                    shelf.items = Arc::new(items);
                    shelf.load = Load::Ready;
                }
                Err(error) => {
                    let name = match place {
                        Place::Files(tab) => tab.key().to_owned(),
                        Place::Stock(category, _) => category.to_owned(),
                    };
                    let title = i18n::display_with("view.tools.toast.failed_to_load_value", &[("value", &name)]);
                    s.ui.toasts.error(format!("{title}: {error}"));
                    shelf.load = Load::Failed(error);
                }
            }
            shelf.version += 1;
        },
    );
}

async fn files(host: &Host, tag: &str) -> Result<Value, String> {
    let params = input(json!({"n": 100, "tag": tag}))?;
    body(host.vrchat_remote().media_files(params).await)
}

async fn fetch(host: Arc<Host>, place: Place, me: String) -> Result<Vec<Item>, String> {
    match place {
        Place::Files(Tab::Prints) => {
            let list = body(host.vrchat_remote().prints(me, 100).await)?;
            Ok(model::print_items(&list))
        }
        Place::Files(tab) => Ok(model::file_items(vec![files(&host, model::file_tag(tab)).await?])),
        Place::Stock(..) => {
            let Some(tab) = place.stock_tab() else { return Ok(Vec::new()) };
            match tab.source {
                Source::Empty => Ok(Vec::new()),
                Source::File => {
                    let mut lists = Vec::new();
                    for tag in tab.file_tags {
                        lists.push(files(&host, tag).await?);
                    }
                    Ok(model::file_items(lists))
                }
                Source::Inventory => {
                    let params = input(tab.params())?;
                    let output = host
                        .media()
                        .collect_inventory_items(params)
                        .await
                        .map_err(|error| error.to_string())?;
                    let output = serde_json::to_value(output).map_err(|error| error.to_string())?;
                    let items = output.get("items").and_then(Value::as_array);
                    Ok(items.into_iter().flatten().map(model::stock_item).collect())
                }
            }
        }
    }
}

/// The signed-in user's profile, for the current icon, banner and equipment.
pub fn profile(s: &mut State) {
    let me = s.store.me().to_owned();
    if me.is_empty() {
        return;
    }
    s.backend.call(
        "app__vrchat_user_profile_get",
        move |host| async move { body(host.vrchat_remote().user_profile(me, true).await) },
        |s, result: Result<Value, String>, _tx| match result {
            Ok(profile) => {
                s.features.gallery.profile = profile;
                let slice = &mut s.features.gallery;
                for shelf in slice.shelves.values_mut() {
                    shelf.version += 1;
                }
            }
            Err(error) => tracing::warn!(%error, "could not read the profile"),
        },
    );
}

/// The sentence for a favorites warning or clean-up result, if there is one.
pub fn notice(state: &Value) -> String {
    let warning = &state["warning"];
    let cleanup = &state["lastCleanup"];
    let n = |value: &Value| value.as_u64().unwrap_or(0).to_string();
    let say = |warning: &Value| {
        if warning["kind"] == "too_many_favorites" {
            i18n::display_with(
                "view.tools.prints_favorites.warning.too_many_favorites",
                &[("favorites", &n(&warning["favorites"])), ("max", &n(&warning["max"])), ("over", &n(&warning["over"]))],
            )
        } else {
            String::new()
        }
    };
    if !warning.is_null() {
        return say(warning);
    }
    if !cleanup["warning"].is_null() {
        return i18n::display_with(
            "view.tools.prints_favorites.warning.too_many_favorites_event",
            &[("remaining", &n(&cleanup["remaining"]))],
        );
    }
    if cleanup["deleted"].as_u64().unwrap_or(0) > 0 {
        return i18n::display_with(
            "view.tools.prints_favorites.cleanup_deleted",
            &[("count", &n(&cleanup["deleted"])), ("remaining", &n(&cleanup["remaining"]))],
        );
    }
    String::new()
}

/// Takes the favorites state as the runtime reports it.
pub fn take_favorites(s: &mut State, state: &Value) {
    let favorites = &mut s.features.gallery.favorites;
    let ids = state["favoriteIds"].as_array();
    favorites.ids = ids
        .into_iter()
        .flatten()
        .filter_map(|id| id.as_str().map(str::to_owned))
        .collect();
    favorites.max = state["maxFavorites"].as_u64().unwrap_or(0) as u32;
    let text = notice(state);
    if !text.is_empty() {
        favorites.notice = text;
    }
    s.features.gallery.touch(Tab::Prints.key());
}

pub fn favorites(s: &mut State) {
    s.backend.blocking(
        "app__print_favorites_get",
        |host| {
            let state = host.media().print_favorites().map_err(|error| error.to_string())?;
            serde_json::to_value(state).map_err(|error| error.to_string())
        },
        |s, result: Result<Value, String>, _tx| match result {
            Ok(state) => take_favorites(s, &state),
            Err(error) => tracing::warn!(%error, "could not read the print favorites"),
        },
    );
}

/// The runtime removed old prints.
pub fn auto_cleanup(s: &mut State, payload: &Value, _tx: &mut Tx) {
    let text = notice(&json!({"lastCleanup": payload}));
    if !text.is_empty() && s.features.gallery.favorites.notice != text {
        if payload["warning"].is_null() {
            s.ui.toasts.success(text.clone());
        } else {
            s.ui.toasts.info(text.clone());
        }
        s.features.gallery.favorites = Favorites { notice: text, ..s.features.gallery.favorites.clone() };
    }
    favorites(s);
    if !s.features.gallery.owner.is_empty() {
        list(s, Place::Files(Tab::Prints));
    }
}
