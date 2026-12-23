//! Everything the overview asks the host for.

use std::sync::Arc;

use vrcx_0_contracts::activity_page::{ActivityCompanionOrder, ActivityPageBuildInput};
use vrcx_0_contracts::activity_view::ActivityViewBuildInput;
use vrcx_0_contracts::ConfigWriteEntry;
use vrcx_0_core::OwnerId;
use vrcx_0_application::social::UserMutualFriendsListInput;
use vrcx_0_runtime_host_desktop::local_data::{AvatarGetInput, WorldGetInput};

use super::model::{now_ms, utc_offset_minutes, Density, Mode, Prefs};
use super::{journey_load, Mutual, World};
use crate::activity::{range_days, CompanionOrder};
use crate::backend::Host;
use crate::state::State;

const DENSITY_KEY: &str = "VRCX_0_ActivityJourneyDensity";
const AVATAR_LIMIT: i64 = 10;

fn read_prefs(host: &Host) -> Prefs {
    let text = |key: &str, fallback: &str| host.config_string(key, fallback);
    Prefs {
        loaded: true,
        mode: Mode::parse(&text("activityPageMode", "")),
        range: crate::activity::normalize_range(Some(&text("activityPageRange", ""))),
        order: crate::activity::normalize_companion_order(Some(&text(
            "activityPageCompanionOrder",
            "",
        ))),
        show_home: host.config_bool("activityPageShowHomeWorld", false),
        density: Density::parse(host.storage_get(DENSITY_KEY).as_deref().unwrap_or("")),
        week_start: text("weekStartsOn", "1").trim().parse().unwrap_or(1) % 7,
        iso_dates: host.config_bool("dtIsoFormat", false),
        hour12: host.config_bool("dtHour12", false),
        frames: host.config_bool("showActivityJourneyAvatarFrame", true),
        nameplates: host.config_bool("showActivityJourneyNameplate", true),
    }
}

/// The page opened: settings first, since they say what to load.
pub fn enter(s: &mut State) {
    s.backend.blocking(
        "config_list_values",
        |host| Ok::<_, String>(read_prefs(host)),
        |s, result, _tx| match result {
            Ok(prefs) => {
                s.features.activity.prefs = prefs;
                reload(s, false);
            }
            Err(error) => s.features.activity.error = error,
        },
    );
}

pub fn write(s: &State, key: &'static str, value: String) {
    s.backend.blocking(
        "config_set_values",
        move |host| host.config_set_values(vec![ConfigWriteEntry { key: key.to_owned(), value }]),
        |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

pub fn save_density(s: &State) {
    let value = s.features.activity.prefs.density.key().to_owned();
    s.backend.blocking(
        "storage_set",
        move |host| {
            host.storage_set(DENSITY_KEY.to_owned(), value);
            host.storage_flush()
        },
        |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

/// Loads what the current mode shows.
pub fn reload(s: &mut State, force: bool) {
    let owner = s.store.me().to_owned();
    if owner.is_empty() {
        return;
    }
    s.features.activity.owner = owner.clone();
    match s.features.activity.prefs.mode {
        Mode::Overview => {
            if force {
                s.features.activity.asked.clear();
            }
            overview(s, owner, force);
        }
        Mode::Journey => journey_load::reload(s),
    }
}

fn overview(s: &mut State, owner: String, force: bool) {
    let slice = &mut s.features.activity;
    slice.generation += 1;
    slice.loading = true;
    slice.error.clear();
    let generation = slice.generation;
    let input = ActivityPageBuildInput {
        owner_user_id: OwnerId::new(owner.clone()),
        range_days: slice.window.map_or_else(|| range_days(slice.prefs.range), |w| w.range_days),
        utc_offset_minutes: utc_offset_minutes(),
        now_ms: now_ms(),
        window_to_ms: slice.window.map(|w| w.window_to_ms),
        companion_order: match slice.prefs.order {
            CompanionOrder::Minutes => ActivityCompanionOrder::Minutes,
            CompanionOrder::Days => ActivityCompanionOrder::Days,
        },
        force_refresh: force,
    };
    let custom = slice.window.is_some();
    let range = slice.prefs.range;
    if custom {
        slice.heatmap.clear();
    }
    if custom || range != "all" {
        slice.avatars.clear();
    }
    s.backend.blocking(
        "activity_page_view",
        move |host| host.local_data().activity_page_view(input),
        move |s, result, _tx| {
            if s.features.activity.generation != generation {
                return;
            }
            s.features.activity.loading = false;
            match result {
                Ok(view) => {
                    s.features.activity.view = Some(Arc::new(view));
                    resolve(s);
                }
                Err(error) => s.features.activity.error = error,
            }
        },
    );
    if !custom {
        heatmap(s, owner.clone(), range_days(range), generation);
    }
    if !custom && range == "all" {
        avatars(s, owner, generation);
    }
}

fn heatmap(s: &State, owner: String, days: i64, generation: u64) {
    let input = ActivityViewBuildInput {
        owner_user_id: OwnerId::new(owner.clone()),
        target_user_id: owner,
        is_self: true,
        range_days: days,
        utc_offset_minutes: utc_offset_minutes(),
        now_ms: now_ms(),
        force_refresh: false,
    };
    s.backend.blocking(
        "activity_view",
        move |host| host.local_data().activity_view(input),
        move |s, result, _tx| {
            if s.features.activity.generation != generation {
                return;
            }
            match result {
                Ok(view) => s.features.activity.heatmap = view.raw_buckets,
                Err(error) => {
                    s.features.activity.heatmap.clear();
                    s.ui.toasts.error(error);
                }
            }
        },
    );
}

fn avatars(s: &State, owner: String, generation: u64) {
    s.backend.blocking(
        "avatar_usage_ranking",
        move |host| host.local_data().avatar_usage_ranking(owner, AVATAR_LIMIT),
        move |s, result, _tx| {
            if s.features.activity.generation != generation {
                return;
            }
            match result {
                Ok(rows) => {
                    let unnamed: Vec<String> = rows
                        .iter()
                        .filter(|row| row.name.is_empty())
                        .map(|row| row.avatar_id.clone())
                        .collect();
                    s.features.activity.avatars = rows;
                    for id in unnamed {
                        avatar(s, id);
                    }
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

fn avatar(s: &State, id: String) {
    let input = AvatarGetInput { avatar_id: id.clone(), full: false, fresh: false };
    s.backend.call(
        "avatar_get",
        move |host| async move { host.local_data().avatar_get(input).await },
        move |s, result, _tx| {
            // A private or deleted avatar stays "unknown".
            let Ok(Some(raw)) = result else {
                return;
            };
            let Ok(value) = serde_json::to_value(&raw) else {
                return;
            };
            let text = |key: &str| value[key].as_str().unwrap_or_default().to_owned();
            if let Some(row) = s.features.activity.avatars.iter_mut().find(|row| row.avatar_id == id)
            {
                row.name = text("name");
                if !text("thumbnailImageUrl").is_empty() {
                    row.thumbnail_image_url = text("thumbnailImageUrl");
                }
            }
        },
    );
}

/// Asks for the names and pictures the page view does not carry.
fn resolve(s: &mut State) {
    let Some(view) = s.features.activity.view.clone() else {
        return;
    };
    worlds(s, view.worlds.top.iter().map(|row| row.world_id.clone()).collect());
    let people = view.people.companions.iter().chain(&view.people.strangers);
    pictures(s, people.map(|row| row.user_id.clone()).collect());
    for row in &view.people.strangers {
        mutuals(s, row.user_id.clone());
    }
}

/// World names and pictures: the local cache first, then VRChat.
pub fn worlds(s: &mut State, ids: Vec<String>) {
    let asked = &mut s.features.activity.asked;
    let ids: Vec<String> =
        ids.into_iter().filter(|id| !id.is_empty() && asked.insert(id.clone())).collect();
    if ids.is_empty() {
        return;
    }
    let wanted = ids.clone();
    s.backend.blocking(
        "world_summaries_get",
        move |host| host.local_data().world_summaries_get(ids),
        move |s, result, _tx| {
            let local = result.unwrap_or_default();
            for id in wanted {
                match local.get(&id).filter(|row| !row.name.is_empty()) {
                    Some(row) => {
                        let image = if row.thumbnail_image_url.is_empty() {
                            row.image_url.clone()
                        } else {
                            row.thumbnail_image_url.clone()
                        };
                        let world = World {
                            name: row.name.clone(),
                            image_url: image,
                            author: row.author_name.clone(),
                        };
                        s.features.activity.worlds.insert(id, world);
                    }
                    None => world(s, id),
                }
            }
        },
    );
}

fn world(s: &State, id: String) {
    let input = WorldGetInput { world_id: id.clone(), force: false, full: false };
    s.backend.call(
        "world_get",
        move |host| async move { host.local_data().world_get(input).await },
        move |s, result, _tx| {
            let Ok(response) = result else {
                return;
            };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&response.data) else {
                return;
            };
            let text = |key: &str| value[key].as_str().unwrap_or_default().to_owned();
            if text("name").is_empty() {
                return;
            }
            let thumbnail = text("thumbnailImageUrl");
            let image_url = if thumbnail.is_empty() { text("imageUrl") } else { thumbnail };
            let world = World { name: text("name"), image_url, author: text("authorName") };
            s.features.activity.worlds.insert(id, world);
        },
    );
}

/// Pictures of the people the roster does not have.
pub fn pictures(s: &mut State, ids: Vec<String>) {
    for id in ids {
        let friend = s.store.roster.friends.get(&id).is_some_and(|friend| !friend.icon_url.is_empty());
        if id.is_empty() || friend || !s.features.activity.asked.insert(id.clone()) {
            continue;
        }
        let user = id.clone();
        s.backend.call(
            "get_user_via_cache",
            move |host| async move { host.get_user_via_cache(user, false, false, None).await },
            move |s, result, _tx| {
                let Ok(response) = result else {
                    return;
                };
                let Ok(value) = serde_json::from_str::<serde_json::Value>(&response.data) else {
                    return;
                };
                let url = ["iconUrl", "userIcon", "profilePicOverrideThumbnail",
                    "currentAvatarThumbnailImageUrl"]
                    .iter()
                    .filter_map(|key| value[*key].as_str())
                    .find(|url| !url.is_empty());
                if let Some(url) = url {
                    s.features.activity.pictures.insert(id, url.to_owned());
                }
            },
        );
    }
}

fn mutuals(s: &mut State, id: String) {
    if id.is_empty() || !s.features.activity.asked.insert(format!("mutuals:{id}")) {
        return;
    }
    let input = UserMutualFriendsListInput { user_id: id.clone() };
    s.backend.call(
        "user_mutual_friends_list",
        move |host| async move { host.local_data().user_mutual_friends_list(input).await },
        move |s, result, _tx| {
            let Ok(output) = result else {
                return;
            };
            let list = output
                .rows
                .iter()
                .filter_map(|row| serde_json::to_value(row).ok())
                .filter_map(|row| {
                    let id = row["id"].as_str()?;
                    if id == crate::mutual::EMPTY_USER_ID {
                        return None;
                    }
                    let name = row["displayName"].as_str().filter(|name| !name.is_empty());
                    let picture = ["iconUrl", "userIcon", "profilePicOverrideThumbnail",
                        "currentAvatarThumbnailImageUrl"]
                        .iter()
                        .filter_map(|key| row[*key].as_str())
                        .find(|url| !url.is_empty());
                    Some(Mutual {
                        name: name.unwrap_or(id).to_owned(),
                        image_url: picture.unwrap_or_default().to_owned(),
                    })
                })
                .collect();
            s.features.activity.mutuals.insert(id, list);
        },
    );
}
