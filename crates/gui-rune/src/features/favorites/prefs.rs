//! How each page is sorted and sized, and the group it was left on. Kept under
//! the keys React used.

use serde_json::{json, Value};
use vrcx_0_contracts::ConfigWriteEntry;

use super::model::{Src, KINDS};
use crate::favorites::{self, Density, Kind, SortValue};
use crate::state::State;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selected {
    pub src: Src,
    pub key: String,
}

#[derive(Debug, Clone)]
pub struct Prefs {
    pub loaded: bool,
    pub sort: [SortValue; 3],
    pub density: [Density; 3],
    pub selected: [Option<Selected>; 3],
    /// The note about sharing collections was dismissed, or is not loaded yet.
    pub coachmark_seen: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            loaded: false,
            sort: [SortValue::DEFAULT; 3],
            density: KINDS.map(favorites::default_density),
            selected: [None, None, None],
            coachmark_seen: true,
        }
    }
}

const COACHMARK_KEY: &str = "worldCollectionShareCoachmarkSeen";

fn sort_key(kind: Kind) -> &'static str {
    ["FavoritesFriendSort", "FavoritesWorldSort", "FavoritesAvatarSort"][kind as usize]
}

fn selected_key(kind: Kind) -> &'static str {
    [
        "FavoritesFriendSelectedGroup",
        "FavoritesWorldSelectedGroup",
        "FavoritesAvatarSelectedGroup",
    ][kind as usize]
}

fn density_key(kind: Kind) -> &'static str {
    [
        "VRCX_0_FavoritesFriendDensity",
        "VRCX_0_FavoritesWorldDensity",
        "VRCX_0_FavoritesAvatarDensity",
    ][kind as usize]
}

fn parse_selected(stored: &str) -> Option<Selected> {
    let value: Value = serde_json::from_str(stored).ok()?;
    let src = Src::parse(value["source"].as_str()?)?;
    let key = value["key"].as_str()?.trim().to_owned();
    (!key.is_empty()).then_some(Selected { src, key })
}

pub fn load(s: &mut State) {
    if s.features.favorites.prefs.loaded {
        return;
    }
    s.backend.blocking(
        "favorites_preferences",
        |host| {
            let sort = KINDS.map(|kind| {
                let stored = host.config_string(sort_key(kind), "date");
                favorites::normalize_sort_value(kind, Some(&stored))
            });
            let density = KINDS.map(|kind| {
                let stored = host.storage_get(density_key(kind));
                favorites::sanitize_density(kind, stored.as_deref())
            });
            let selected =
                KINDS.map(|kind| parse_selected(&host.config_string(selected_key(kind), "")));
            let coachmark_seen = host.config_bool(COACHMARK_KEY, false);
            Ok::<_, String>(Prefs { loaded: true, sort, density, selected, coachmark_seen })
        },
        |s, result, tx| match result {
            Ok(prefs) => {
                s.features.favorites.prefs = prefs;
                super::synced(s, tx);
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn save(s: &State, key: &'static str, value: String) {
    s.backend.blocking(
        "favorites_set_preference",
        move |host| host.config_set_values(vec![ConfigWriteEntry { key: key.into(), value }]),
        |s, result, _| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

pub fn set_sort(s: &mut State, kind: Kind, sort: SortValue) {
    s.features.favorites.prefs.sort[kind as usize] = sort;
    save(s, sort_key(kind), sort.key().to_owned());
}

pub fn set_selected(s: &mut State, kind: Kind, src: Src, key: &str) {
    s.features.favorites.prefs.selected[kind as usize] =
        Some(Selected { src, key: key.to_owned() });
    let stored = json!({ "key": key, "source": src.key() }).to_string();
    save(s, selected_key(kind), stored);
}

pub fn set_density(s: &mut State, kind: Kind, density: Density) {
    s.features.favorites.prefs.density[kind as usize] = density;
    s.backend.blocking(
        "favorites_set_density",
        move |host| {
            host.storage_set(density_key(kind).to_owned(), density.key().to_owned());
            Ok::<_, String>(())
        },
        |s, result, _| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

pub fn dismiss_coachmark(s: &mut State) {
    s.features.favorites.prefs.coachmark_seen = true;
    save(s, COACHMARK_KEY, "true".to_owned());
}
