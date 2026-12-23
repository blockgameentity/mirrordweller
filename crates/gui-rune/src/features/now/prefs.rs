//! The settings the page reads and writes, under the keys React used.

use serde_json::Value;
use vrcx_0_contracts::ConfigWriteEntry;

use crate::state::State;

pub const DENSITY_KEY: &str = "VRCX_0_FriendLocationDensity";
const VIEW_KEY: &str = "FriendLocationViewMode";
const SAME_KEY: &str = "FriendLocationShowSameInstance";
const FAVORITES_KEY: &str = "FriendLocationShowFavoritesInOnline";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Density {
    Standard,
    #[default]
    Compact,
    Dense,
}

impl Density {
    pub const ALL: [Self; 3] = [Self::Standard, Self::Compact, Self::Dense];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Compact => "compact",
            Self::Dense => "dense",
        }
    }

    pub fn parse(value: &str) -> Self {
        Self::ALL.into_iter().find(|it| it.key() == value).unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    pub worlds_view: bool,
    pub same_instance_in_online: bool,
    pub favorites_in_online: bool,
    pub density: Density,
    pub divide_by_group: bool,
    pub sidebar_groups: Vec<String>,
    pub group_order: Vec<String>,
    pub sorts: [String; 3],
    pub launch_arguments: String,
    pub launch_path: String,
    /// Frame and nameplate shown, in the friends view and in the worlds view.
    pub people_cosmetics: [bool; 2],
    pub worlds_cosmetics: [bool; 2],
    pub reduce_effects: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            worlds_view: false,
            same_instance_in_online: true,
            favorites_in_online: true,
            density: Density::Compact,
            divide_by_group: false,
            sidebar_groups: Vec::new(),
            group_order: Vec::new(),
            sorts: ["Sort by Status".into(), "Sort Alphabetically".into(), String::new()],
            launch_arguments: String::new(),
            launch_path: String::new(),
            people_cosmetics: [true, false],
            worlds_cosmetics: [true, true],
            reduce_effects: false,
        }
    }
}

/// A JSON array of strings; anything else is an empty list.
pub fn string_list(value: &str) -> Vec<String> {
    match serde_json::from_str::<Value>(value) {
        Ok(Value::Array(list)) => {
            list.iter().filter_map(Value::as_str).map(str::to_owned).collect()
        }
        _ => Vec::new(),
    }
}

pub fn load(s: &mut State) {
    s.backend.blocking(
        "now_preferences",
        |host| {
            let defaults = Prefs::default();
            let string = |key: &str, fallback: &str| host.config_string(key, fallback);
            Ok::<_, String>(Prefs {
                worlds_view: string(VIEW_KEY, "people") == "worlds",
                same_instance_in_online: host.config_bool(SAME_KEY, true),
                favorites_in_online: host.config_bool(FAVORITES_KEY, true),
                density: host
                    .storage_get(DENSITY_KEY)
                    .map_or(defaults.density, |value| Density::parse(&value)),
                divide_by_group: host.config_bool("isSidebarDivideByFriendGroup", false),
                sidebar_groups: string_list(&string("sidebarFavoriteGroups", "[]")),
                group_order: string_list(&string("sidebarFavoriteGroupOrder", "[]")),
                sorts: [
                    string("sidebarSortMethod1", &defaults.sorts[0]),
                    string("sidebarSortMethod2", &defaults.sorts[1]),
                    string("sidebarSortMethod3", &defaults.sorts[2]),
                ],
                launch_arguments: string("launchArguments", ""),
                launch_path: string("vrcLaunchPathOverride", ""),
                people_cosmetics: [
                    host.config_bool("showFriendsLocationsPeopleAvatarFrame", true),
                    host.config_bool("showFriendsLocationsPeopleNameplate", false),
                ],
                worlds_cosmetics: [
                    host.config_bool("showFriendsLocationsWorldsAvatarFrame", true),
                    host.config_bool("showFriendsLocationsWorldsNameplate", true),
                ],
                reduce_effects: host.config_bool("reducedMotionAndBlur", false),
            })
        },
        |s, result, tx| match result {
            Ok(prefs) => {
                let needs_stats = prefs.sorts.iter().any(|sort| sort == "Sort by Last Seen");
                s.features.now.prefs = prefs;
                super::decorations::want(s);
                if needs_stats {
                    super::info::load_last_seen(s);
                }
                super::refresh(s, tx);
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn save_config(s: &State, key: &'static str, value: String) {
    s.backend.blocking(
        "now_set_preference",
        move |host| host.config_set_values(vec![ConfigWriteEntry { key: key.into(), value }]),
        |s, result, _| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

pub fn set_worlds_view(s: &mut State, worlds: bool) {
    s.features.now.prefs.worlds_view = worlds;
    save_config(s, VIEW_KEY, if worlds { "worlds" } else { "people" }.to_owned());
}

pub fn set_same_instance(s: &mut State, on: bool) {
    s.features.now.prefs.same_instance_in_online = on;
    save_config(s, SAME_KEY, on.to_string());
}

pub fn set_favorites_in_online(s: &mut State, on: bool) {
    s.features.now.prefs.favorites_in_online = on;
    save_config(s, FAVORITES_KEY, on.to_string());
}

pub fn set_density(s: &mut State, density: Density) {
    s.features.now.prefs.density = density;
    s.backend.blocking(
        "now_set_density",
        move |host| {
            host.storage_set(DENSITY_KEY.to_owned(), density.key().to_owned());
            Ok::<_, String>(())
        },
        |s, result, _| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}
