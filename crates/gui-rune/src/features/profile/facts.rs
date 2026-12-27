//! The things around a profile: notes, history, what has been done about the
//! person, and how many of each thing they have.

use rune::Tx;
use serde_json::{Value, json};

use super::host::{body, input, json as to_json, load, read, say};
use super::load::{is_me, location};
use super::model::{Mods, array, flag, number, text};
use crate::location::parse_location;
use crate::state::State;
use crate::store::Load;

pub(super) fn fetch(s: &mut State, force: bool) {
    let (id, me, mine) = (s.features.profile.id.clone(), is_me(s), s.store.me().to_owned());
    s.features.profile.represented_load = Load::Loading;
    let target = id.clone();
    load(
        s,
        "app__vrchat_user_represented_group_get",
        move |host| async move { body(host.vrchat_remote().user_represented_group(target).await) },
        |s, result, _tx| {
            let p = &mut s.features.profile;
            match result {
                Ok(group) => {
                    p.represented = group;
                    p.represented_load = Load::Ready;
                }
                Err(error) => p.represented_load = Load::Failed(error),
            }
        },
    );
    let target = id.clone();
    read(
        s,
        "app__memo_get_user",
        move |host| to_json(host.local_data().memo_get_user(target)),
        |s, result, _tx| match result {
            Ok(memo) => s.features.profile.memo = text(&memo, "memo").to_owned(),
            Err(error) => s.ui.toasts.error(error),
        },
    );
    if !me && !mine.is_empty() {
        moderation(s, &id, &mine);
    }
    if force {
        tab_counts(s, true);
    }
}

fn moderation(s: &mut State, id: &str, mine: &str) {
    let (target, owner) = (id.to_owned(), mine.to_owned());
    read(
        s,
        "app__local_moderation_get",
        move |host| {
            host.local_data().ensure_user_tables(owner.clone()).map_err(say)?;
            to_json(host.local_data().local_moderation_get(input(json!(owner))?, target))
        },
        |s, result, _tx| {
            if let Ok(entry) = result {
                let mods = &mut s.features.profile.mods;
                (mods.block, mods.mute) = (flag(&entry, "block"), flag(&entry, "mute"));
            }
        },
    );
    let (target, owner) = (id.to_owned(), mine.to_owned());
    let endpoint = s.store.session.as_ref().map(|me| me.endpoint.clone()).unwrap_or_default();
    load(
        s,
        "app__moderation_sync_refresh",
        move |host| async move {
            let query = input(json!({ "userId": owner, "endpoint": endpoint }))?;
            let rows = to_json(host.social().moderation_refresh(query).await)?;
            let has = |kind: &str| {
                array(&rows, "rows")
                    .iter()
                    .any(|row| text(row, "targetUserId") == target && text(row, "type") == kind)
            };
            Ok((has("interactOff"), has("muteChat")))
        },
        |s, result, _tx| {
            if let Ok((interact_off, mute_chat)) = result {
                let mods = &mut s.features.profile.mods;
                (mods.interact_off, mods.mute_chat) = (interact_off, mute_chat);
            }
        },
    );
    let (target, owner) = (id.to_owned(), mine.to_owned());
    read(
        s,
        "app__get_vrchat_user_moderation",
        move |_host| {
            vrcx_0_host_desktop::local_player_moderations::get_vrchat_user_moderation(&owner, &target)
                .map_err(say)
        },
        |s, result, _tx| {
            if let Ok(value) = result {
                let mods = &mut s.features.profile.mods;
                (mods.hide_avatar, mods.show_avatar) = (value == 4, value == 5);
            }
        },
    );
}

pub(super) fn clear_avatar_override(mods: &mut Mods, value: i32) {
    (mods.hide_avatar, mods.show_avatar) = (value == 4, value == 5);
}

pub(super) fn tab_counts(s: &mut State, force: bool) {
    let (id, me) = (s.features.profile.id.clone(), is_me(s));
    let opted_out = s
        .store
        .session
        .as_ref()
        .is_some_and(|session| flag(&session.user, "hasSharedConnectionsOptOut"));
    load(
        s,
        "app__user_dialog_tab_counts_get",
        move |host| async move {
            let query = input(json!({
                "userId": id,
                "avatarReleaseStatus": "all",
                "includeMutualFriends": !me && !opted_out,
                "force": force,
            }))?;
            to_json(host.user_dialog_tab_counts(query).await)
        },
        |s, result, _tx| {
            if let Ok(counts) = result {
                s.features.profile.lists.remote_counts(&counts);
            }
        },
    );
}

/// Time together, joins, old names and the history of the friendship.
pub(super) fn stats(s: &mut State) {
    let (id, me, mine) = (s.features.profile.id.clone(), is_me(s), s.store.me().to_owned());
    let name = text(&s.features.profile.user, "displayName").to_owned();
    let here = location(s);
    let in_current_world = s
        .store
        .session
        .as_ref()
        .is_some_and(|session| !here.is_empty() && text(&session.user, "$locationTag") == here);
    let target = id.clone();
    read(
        s,
        "app__game_log_query",
        move |host| {
            let query = input(json!({ "kind": "userStats", "params": {
                "userId": target, "displayName": name, "inCurrentWorld": in_current_world,
            }}))?;
            to_json(host.local_data().game_log_query(query))
        },
        |s, result, _tx| {
            let Ok(answer) = result else { return };
            let stats = &mut s.features.profile.stats;
            let value = answer.get("value").unwrap_or(&answer);
            stats.time_spent_ms = number(value, "timeSpent");
            stats.join_count = number(value, "joinCount");
            stats.last_seen = text(value, "lastSeen").to_owned();
            stats.game_names = array(value, "previousDisplayNames")
                .iter()
                .map(|row| {
                    let at = super::model::first(row, &["created_at", "createdAt"]);
                    (text(row, "displayName").to_owned(), at.to_owned())
                })
                .collect();
        },
    );
    if me || mine.is_empty() {
        return;
    }
    read(
        s,
        "app__friend_log_history_query",
        move |host| {
            let query = input(json!({
                "userId": mine, "targetUserId": id,
                "types": ["Friend", "Unfriend", "DisplayName"], "excludedTypes": [],
                "dateFrom": "", "dateTo": "", "cursor": null, "limit": null,
            }))?;
            to_json(host.local_data().friend_log_history_query(query))
        },
        |s, result, _tx| {
            let Ok(rows) = result else { return };
            let rows = rows.as_array().cloned().unwrap_or_default();
            let field = |row: &Value, a: &str, b: &str| super::model::first(row, &[a, b]).to_owned();
            let mut relationship: Vec<(String, String)> = rows
                .iter()
                .filter(|row| ["Friend", "Unfriend"].contains(&text(row, "type")))
                .map(|row| (text(row, "type").to_owned(), field(row, "created_at", "createdAt")))
                .collect();
            relationship.sort_by(|a, b| b.1.cmp(&a.1));
            let stats = &mut s.features.profile.stats;
            stats.friended_at = relationship
                .first()
                .filter(|(kind, _)| kind == "Friend")
                .map(|(_, at)| at.clone())
                .unwrap_or_default();
            stats.relationship = relationship;
            stats.friend_names = rows
                .iter()
                .filter(|row| text(row, "type") == "DisplayName")
                .map(|row| {
                    (
                        field(row, "previousDisplayName", "previous_display_name"),
                        field(row, "created_at", "createdAt"),
                    )
                })
                .collect();
        },
    );
}

/// The equipped frame, effect and nameplate, when the person shows them.
pub(super) fn decorations(s: &mut State) {
    let p = &s.features.profile;
    let wanted: Vec<String> = [
        ("iconFrame", p.prefs.frame),
        ("profileEffect", p.prefs.effect),
        ("nameplateEffect", p.prefs.nameplate),
    ]
    .iter()
    .filter(|(_, shown)| *shown)
    .map(|(slot, _)| text(&p.user, slot).to_owned())
    .filter(|id| !id.is_empty() && !p.decorations.contains_key(id))
    .collect();
    for id in wanted {
        s.features.profile.decorations.insert(id.clone(), Value::Null);
        let template = id.clone();
        load(
            s,
            "app__vrchat_media_inventory_template_get",
            move |host| async move { body(host.vrchat_remote().inventory_template(template).await) },
            move |s, result, _tx| {
                // A missing decoration only means it is not drawn.
                if let Ok(item) = result {
                    s.features.profile.decorations.insert(id, item);
                }
            },
        );
    }
}

/// The instance they are in: how full it is and who else is there.
pub(super) fn instance(s: &mut State, force: bool) {
    let here = location(s);
    let parsed = parse_location(&here);
    if parsed.world_id.is_empty() || parsed.instance_id.is_empty() {
        return;
    }
    if !force && s.features.profile.instance_location == here {
        return;
    }
    s.features.profile.instance_location = here;
    let (world, instance) = (parsed.world_id, parsed.instance_id);
    load(
        s,
        "app__vrchat_instance_get",
        move |host| async move { body(host.vrchat_remote().instance_get(world, instance).await) },
        |s, result, _tx| match result {
            Ok(instance) => {
                s.store.closed.learn(&instance);
                s.features.profile.instance = instance;
            }
            Err(error) => {
                s.features.profile.instance = Value::Null;
                tracing::warn!(%error, "instance of the shown profile");
            }
        },
    );
}

/// The name of their home world, which the user object only has an id for.
pub(super) fn home(s: &mut State) {
    let world = parse_location(text(&s.features.profile.user, "homeLocation")).world_id;
    if world.is_empty() || s.features.profile.home_world == world {
        return;
    }
    s.features.profile.home_world.clone_from(&world);
    s.features.profile.home_name.clear();
    load(
        s,
        "app__world_get",
        move |host| async move {
            let query = input(json!({ "worldId": world }))?;
            body(host.local_data().world_get(query).await)
        },
        |s, result, _tx| match result {
            Ok(world) => s.features.profile.home_name = text(&world, "name").to_owned(),
            Err(error) => tracing::warn!(%error, "home world of the shown profile"),
        },
    );
}

/// The name of the avatar you wear, which your own record only has an id for.
pub(super) fn worn(s: &mut State) {
    let avatar = text(&s.features.profile.user, "currentAvatar").to_owned();
    if !is_me(s) || avatar.is_empty() || s.features.profile.worn_avatar == avatar {
        return;
    }
    s.features.profile.worn_avatar.clone_from(&avatar);
    s.features.profile.worn_name.clear();
    let asked = avatar.clone();
    load(
        s,
        "app__avatar_get",
        move |host| async move {
            let query = input(json!({ "avatarId": asked }))?;
            to_json(host.local_data().avatar_get(query).await)
        },
        move |s, result, _tx| match result {
            Ok(found) if s.features.profile.worn_avatar == avatar => {
                s.features.profile.worn_name = text(&found, "name").to_owned();
            }
            Ok(_) => {}
            Err(error) => tracing::warn!(%error, "avatar you wear"),
        },
    );
}

/// Also used by the location refresh button.
pub(super) fn reload_instance(s: &mut State, _tx: &mut Tx) {
    instance(s, true);
}

/// Which avatar the profile picture is of, when it is one. VRChat shows that
/// only through the picture's file record.
pub(super) fn avatar_info(s: &mut State) {
    let url = text(&s.features.profile.user, "iconUrl").to_owned();
    if is_me(s) || url.is_empty() {
        return;
    }
    load(
        s,
        "app__file_metadata_get",
        move |host| async move { to_json(Ok::<_, String>(host.local_data().file_metadata_get(url).await)) },
        |s, result, _tx| {
            if let Ok(found) = result {
                s.features.profile.avatar_info = found;
            }
        },
    );
}
