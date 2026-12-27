//! Asking the host for the roster and what it knows of each player.

use std::collections::HashMap;

use serde_json::Value;
use vrcx_0_application::social::UserMutualFriendsListInput;
use vrcx_0_contracts::game_log_query::{GameLogQuery, GameLogQueryOutput};
use vrcx_0_core::OwnerId;

use super::model::{Context, Moderation, Source};
use super::{Colours, groups, layout, mutual};
use crate::entitydialog::Kind;
use crate::features::now::live;
use crate::i18n::display;
use crate::location::is_real_instance;
use crate::state::{Route, State};
use crate::store::Load;

/// The saved table layout and the colour settings.
pub fn storage(s: &mut State) {
    s.backend.blocking(
        "now_players_layout",
        |host| {
            let colours = Colours {
                random: host.config_bool("randomUserColours", false),
                style: host.config_string("randomUserColourStyle", "classic"),
                trust: serde_json::from_str(&host.config_string("trustColor", "")).ok(),
            };
            Ok::<_, String>((host.storage_get(layout::STORAGE), colours))
        },
        |s, result, _| match result {
            Ok((raw, colours)) => {
                s.features.now.players.colours = colours;
                layout::apply(s, raw.as_deref());
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Moderations and the roster; profiles follow the roster.
pub fn all(s: &mut State) {
    moderation(s);
    links(s);
    s.features.now.players.asked.clear();
    roster(s);
}

fn moderation(s: &mut State) {
    let me = s.store.me().to_owned();
    if me.is_empty() {
        return;
    }
    s.backend.blocking(
        "app__local_moderation_list",
        move |host| {
            host.local_data()
                .local_moderation_list(OwnerId::new(me.as_str()))
                .map_err(|error| error.to_string())
        },
        |s, result, _| match result {
            Ok(list) => {
                s.features.now.players.moderation = list
                    .into_iter()
                    .map(|row| (row.user_id, Moderation { block: row.block, mute: row.mute }))
                    .collect();
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn links(s: &mut State) {
    let me = s.store.me().to_owned();
    if me.is_empty() {
        return;
    }
    s.backend.blocking(
        "app__profile_bio_list",
        move |host| {
            host.local_data().profile_bio_list(OwnerId::new(me.as_str())).map_err(|error| error.to_string())
        },
        |s, result, _| {
            // Without them only the links are missing.
            if let Ok(list) = result {
                s.features.now.players.links = list
                    .into_iter()
                    .filter(|row| !row.bio_links.is_empty())
                    .map(|row| (row.user_id, row.bio_links))
                    .collect();
            }
        },
    );
}

/// The instance the table is about, when the game is in one.
pub fn live_location(s: &State) -> Option<String> {
    let location = live::roster_location(s);
    (s.features.now.live.game_running && is_real_instance(&location)).then_some(location)
}

pub fn roster(s: &mut State) {
    if !crate::features::route_on_screen(s, Route::PlayerList) {
        return;
    }
    let Some(location) = live_location(s) else {
        super::left_instance(s);
        return;
    };
    let players = &mut s.features.now.players;
    if players.location != location {
        super::left_instance(s);
        s.features.now.players.location.clone_from(&location);
        s.features.now.players.load = Load::Loading;
    }
    let asked = location.clone();
    s.backend.blocking(
        "app__player_list_current_snapshot",
        move |host| Ok::<_, String>(host.current_player_list_snapshot(&asked)),
        move |s, result, _| {
            if s.features.now.players.location != location {
                return;
            }
            match result {
                Ok(snapshot) => {
                    let players = &mut s.features.now.players;
                    let context = snapshot.context;
                    players.context = Context {
                        created_at: context.created_at,
                        world_id: context.world_id,
                        world_name: context.world_name,
                        group_name: context.group_name,
                        facts_known: context.player_facts_known.unwrap_or(false),
                        player_count: context.player_count.unwrap_or(0),
                    };
                    players.players = snapshot
                        .players
                        .into_iter()
                        .map(|p| Source { user_id: p.user_id, name: p.display_name, joined_ms: p.joined_at_ms })
                        .collect();
                    players.load = Load::Ready;
                    super::counting::start(s);
                    profiles(s);
                    header_data(s);
                    groups::members(s);
                    mutual::refresh_strangers(s);
                }
                Err(error) => s.features.now.players.load = Load::Failed(error),
            }
        },
    );
}

fn header_data(s: &mut State) {
    let location = s.features.now.players.location.clone();
    let parsed = crate::location::parse_location(&location);
    if !parsed.world_id.is_empty() {
        crate::features::now::info::load_world_full(s, parsed.world_id);
    }
    crate::features::now::info::want_instances(s, [location.as_str()]);
    crate::features::now::groups::want(s, [location.as_str()]);
}

/// The profile of everyone here but me, once each.
fn profiles(s: &mut State) {
    let me = s.store.me().to_owned();
    let wanted: Vec<String> = s
        .features
        .now
        .players
        .players
        .iter()
        .map(|player| player.user_id.clone())
        .filter(|id| id.starts_with("usr_") && *id != me && !s.features.now.players.asked.contains(id))
        .collect();
    for id in wanted {
        s.features.now.players.asked.insert(id.clone());
        let friend = s.store.roster.friends.contains_key(&id);
        let asked = id.clone();
        s.backend.call(
            "app__vrchat_user_get",
            move |host| async move {
                let response = host
                    .get_user_via_cache(asked, false, false, Some(friend))
                    .await
                    .map_err(|error| error.to_string())?;
                if !(200..300).contains(&response.status) {
                    return Err(format!("user lookup answered {}", response.status));
                }
                serde_json::from_str::<Value>(&response.data).map_err(|error| error.to_string())
            },
            // A profile that cannot be read leaves the row with what the log knows.
            move |s, result, _| {
                if let Ok(profile) = result {
                    s.features.now.players.profiles.insert(id, profile);
                }
            },
        );
    }
}

pub fn graph_status(s: &mut State, payload: &Value) {
    mutual::graph_status(s, payload);
}

/// A user's mutual friends as VRChat (or the local copy) lists them.
pub async fn mutual_friends(
    host: std::sync::Arc<crate::backend::Host>,
    user_id: String,
) -> Result<Vec<HashMap<String, Value>>, String> {
    let output = host
        .local_data()
        .user_mutual_friends_list(UserMutualFriendsListInput { user_id })
        .await
        .map_err(|error| error.to_string())?;
    let rows = serde_json::to_value(&output.rows).map_err(|error| error.to_string())?;
    serde_json::from_value(rows).map_err(|error| error.to_string())
}

/// `resolveUserByDisplayName`: me, a friend, the game log, then a VRChat search.
pub fn resolve(s: &mut State, name: &str) {
    let wanted = name.to_lowercase();
    let me = s.store.session.as_ref().filter(|session| session.display_name.to_lowercase() == wanted);
    let known = me.map(|session| session.user_id.clone()).or_else(|| {
        let friends = s.store.roster.friends.values();
        friends.into_iter().find(|f| f.name.to_lowercase() == wanted).map(|f| f.id.clone())
    });
    let name = name.to_owned();
    s.backend.call(
        "now_resolve_display_name",
        {
            let name = name.clone();
            move |host| async move {
                if let Some(id) = known {
                    return Ok(id);
                }
                let logged = host
                    .local_data()
                    .game_log_query(GameLogQuery::UserIdFromDisplayName { display_name: name.clone() })
                    .map_err(|error| error.to_string())?;
                if let GameLogQueryOutput::UserIdFromDisplayName(id) = logged {
                    if id.starts_with("usr_") {
                        return Ok(id);
                    }
                }
                let params = serde_json::from_value(serde_json::json!({ "search": name, "n": 5, "offset": 0 }))
                    .map_err(|error| error.to_string())?;
                let response =
                    host.vrchat_remote().search_users(params).await.map_err(|error| error.to_string())?;
                if !(200..300).contains(&response.status) {
                    return Err(display("view.player_list.toast.failed_to_look_up_this_player"));
                }
                let found: Vec<Value> =
                    serde_json::from_str(&response.data).map_err(|error| error.to_string())?;
                let field = |user: &Value, key: &str| {
                    user.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
                };
                Ok(found
                    .iter()
                    .find(|user| field(user, "displayName").to_lowercase() == name.to_lowercase())
                    .map(|user| field(user, "id"))
                    .unwrap_or_default())
            }
        },
        move |s, result: Result<String, String>, tx| match result {
            Ok(id) if !id.is_empty() => crate::features::now::parts::inspect(s, Kind::User, &id, &name, tx),
            Ok(_) => s.ui.toasts.info(display(
                "view.player_list.empty.no_user_id_was_found_for_this_player_row",
            )),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}
