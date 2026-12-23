//! What can be done with the room of a visit: join it, name it, tie it to a
//! group event. Also the look-up of a player logged by name only.

use std::collections::HashMap;

use rune::{El, PointerPress, Tx, el};
use rune_kit::{Kit, MenuItem, context_menu};
use serde_json::{Value, json};
use vrcx_0_application::game::{InstanceLaunchInput, InstanceLaunchMode, InstanceLaunchOutcome};

use super::{Place, dialogs};
use crate::entitydialog::Kind;
use crate::features::invites::{field, vrchat_json};
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;

/// What this module remembers, kept in the feature's slice.
#[derive(Debug, Clone, Default)]
pub(crate) struct Room {
    /// Counts the visits opened, so a late answer finds its own.
    pub seq: u64,
    /// The user's permissions in a group; `None` while asked.
    pub groups: HashMap<String, Option<Vec<String>>>,
    pub dialog: Option<dialogs::Dialog>,
    /// The row menu: whose room, and where it was asked for.
    pub menu: Option<(String, PointerPress)>,
}

/// The permissions of `myMember`, direct or through a role.
pub(crate) fn permissions(group: &Value) -> Vec<String> {
    let strings = |value: &Value| -> Vec<String> {
        value.as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect()
    };
    let mine = strings(&group["myMember"]["roleIds"]);
    let mut all = strings(&group["myMember"]["permissions"]);
    for role in group["roles"].as_array().into_iter().flatten() {
        if role["id"].as_str().is_some_and(|id| mine.iter().any(|it| it == id)) {
            all.extend(strings(&role["permissions"]));
        }
    }
    all
}

/// Asks once what the user may do in the group that owns `location`.
pub(crate) fn ensure(s: &mut State, location: &str) {
    let Some(group) = parse_location(location).group_id.filter(|id| !id.is_empty()) else {
        return;
    };
    if s.features.worlds.room.groups.contains_key(&group) {
        return;
    }
    s.features.worlds.room.groups.insert(group.clone(), None);
    let asked = group.clone();
    s.backend.call(
        "app__vrchat_group_profile_get",
        move |host| async move {
            let input = serde_json::from_value(json!({ "groupId": asked, "includeRoles": true }))
                .map_err(|error| error.to_string())?;
            vrchat_json(host.groups().get(input).await)
        },
        move |s, result: Result<Value, String>, _| {
            let groups = &mut s.features.worlds.room.groups;
            match result {
                Ok(found) => {
                    groups.insert(group, Some(permissions(&found)));
                }
                // Asked again the next time.
                Err(_) => {
                    groups.remove(&group);
                }
            }
        },
    );
}

fn allowed(s: &State, group: &str, permission: &str) -> bool {
    s.features
        .worlds
        .room
        .groups
        .get(group)
        .and_then(Option::as_ref)
        .is_some_and(|list| list.iter().any(|it| it == "*" || it == permission))
}

/// Naming a room: its opener with VRC+, or a manager of its group.
pub(crate) fn may_rename(s: &State, location: &str) -> bool {
    let parsed = parse_location(location);
    match parsed.group_id.filter(|id| !id.is_empty()) {
        Some(group) => allowed(s, &group, "group-instance-manage"),
        None => {
            parsed.user_id.as_deref() == Some(s.store.me())
                && crate::features::invites::supporter(s)
        }
    }
}

pub(crate) fn may_link_event(s: &State, location: &str) -> bool {
    parse_location(location).group_id.filter(|id| !id.is_empty()).is_some_and(|group| {
        allowed(s, &group, "group-instance-manage")
            && allowed(s, &group, "group-instance-calendar-link")
    })
}

fn join(s: &mut State, location: &str, mode: InstanceLaunchMode) {
    let parsed = parse_location(location);
    let input = InstanceLaunchInput {
        location: format!("{}:{}", parsed.world_id, parsed.instance_id),
        short_name: parsed.short_name,
        mode,
    };
    s.backend.call(
        "app__vrchat_instance_join",
        move |host| async move { host.instance_launch().join(input).await },
        |s, result, _| match result {
            Ok(InstanceLaunchOutcome::Opened) => s.ui.toasts.success(i18n::display(
                "dialog.instance.success.vrchat_launch_request_sent",
            )),
            Ok(InstanceLaunchOutcome::SelfInvited) => {
                s.ui.toasts.success(i18n::display("message.invite.self_sent"));
            }
            Ok(InstanceLaunchOutcome::Failed { reason }) => s.ui.toasts.error(reason),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// The menu entries for the room at `location`. Call [`ensure`] when the menu
/// opens, so the entries that need a permission appear.
pub(crate) fn items(s: &State, location: &str) -> Vec<MenuItem> {
    let parsed = parse_location(location);
    let mut items = Vec::new();
    if !parsed.is_real_instance || parsed.instance_id.is_empty() {
        return items;
    }
    let entry = |key: &str, run: fn(&mut State, &str, &mut Tx)| {
        let location = location.to_owned();
        MenuItem::new(i18n::display(key)).on_select_tx(move |s: &mut State, tx| {
            s.ui.open = None;
            s.features.worlds.room.menu = None;
            run(s, &location, tx);
        })
    };
    if s.store.connection.game_running {
        items.push(entry("dialog.launch.open_ingame", |s, l, _| {
            join(s, l, InstanceLaunchMode::OpenOnly);
        }));
    }
    items.push(entry("dialog.launch.self_invite", |s, l, _| {
        join(s, l, InstanceLaunchMode::SelfInviteOnly);
    }));
    if may_rename(s, location) {
        items.push(entry("component.instance_action_bar.rename.header", |s, l, _| {
            dialogs::rename(s, l);
        }));
    }
    if may_link_event(s, location) {
        items.push(entry("component.instance_action_bar.calendar_link.header", |s, l, _| {
            dialogs::calendar(s, l);
        }));
    }
    items
}

/// Finds someone by their exact display name and shows the profile.
pub(super) fn find_user(s: &mut State, place: Place, name: String) {
    let asked = name.clone();
    s.backend.call(
        "app__vrchat_search_users",
        move |host| async move {
            let params = serde_json::from_value(json!({ "search": asked, "n": 10, "offset": 0 }))
                .map_err(|error| error.to_string())?;
            vrchat_json(host.vrchat_remote().search_users(params).await)
        },
        move |s, result: Result<Value, String>, tx| match result {
            Ok(found) => {
                let id = found
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|user| field(user, "displayName") == name)
                    .map(|user| field(user, "id"));
                match id {
                    Some(id) => super::panel::open(s, tx, place, Kind::User, &id, &name),
                    None => s.ui.toasts.success(i18n::display_with(
                        "view.game_log.dynamic.no_user_id_was_found_for_value",
                        &[("value", &name)],
                    )),
                }
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Offers the room's menu where the pointer is.
pub(crate) fn open_menu(s: &mut State, tx: &mut Tx, location: &str) {
    let at = tx.press_point().map_or(PointerPress { x: 240.0, y: 160.0 }, |point| PointerPress {
        x: point.window_x,
        y: point.window_y,
    });
    ensure(s, location);
    s.features.worlds.room.menu = Some((location.to_owned(), at));
}

/// The open row menu's anchor, to place in the page.
pub(crate) fn menu(s: &State, k: &Kit, layer: &mut Vec<El>) -> Option<El> {
    let (location, at) = s.features.worlds.room.menu.as_ref()?;
    let mut menu = context_menu("visit-row-menu", el().key("visit-row-anchor").size(0.0, 0.0), Some(*at))
        .on_close(|s: &mut State| s.features.worlds.room.menu = None);
    for item in items(s, location) {
        menu = menu.item(item);
    }
    Some(menu.build(k, layer))
}
