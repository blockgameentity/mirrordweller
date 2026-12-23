//! What an entry lets you do with its person, its place and itself.

use rune::Tx;
use vrcx_0_contracts::game_log::GameLogEntryDeleteKind;
use vrcx_0_contracts::game_log_query::{GameLogQuery, GameLogQueryOutput, GameLogRowOutput};

use super::model;
use crate::entitydialog::Kind;
use crate::features::invites;
use crate::location::{is_real_instance, parse_location};
use crate::state::State;
use crate::ui::Confirm;
use crate::{i18n, shell, vrchatweburls};

/// Opens a person; entries without an id are looked up by name, as the friend
/// list, then the game log, then VRChat knows them.
pub fn open_person(s: &mut State, user_id: &str, name: &str, tx: &mut Tx) {
    if !user_id.is_empty() {
        let title = if name.is_empty() { user_id } else { name };
        shell::inspect(s, Kind::User, user_id, title, tx);
        return;
    }
    let name = name.trim().to_owned();
    if name.is_empty() {
        return;
    }
    let lower = name.to_lowercase();
    let friend = s.store.roster.friends.values().find(|friend| friend.name.to_lowercase() == lower);
    if let Some(id) = friend.map(|friend| friend.id.clone()) {
        shell::inspect(s, Kind::User, &id, &name, tx);
        return;
    }
    let wanted = name.clone();
    s.backend.call(
        "game_log_resolve_display_name",
        move |host| async move {
            let logged = host
                .local_data()
                .game_log_query(GameLogQuery::UserIdFromDisplayName { display_name: wanted.clone() })
                .map_err(|error| error.to_string())?;
            if let GameLogQueryOutput::UserIdFromDisplayName(id) = logged {
                if !id.trim().is_empty() {
                    return Ok(id);
                }
            }
            if wanted.starts_with("ID:") {
                return Ok(String::new());
            }
            let params =
                serde_json::from_value(serde_json::json!({ "search": wanted, "n": 5, "offset": 0 }))
                    .map_err(|error| error.to_string())?;
            let response =
                host.vrchat_remote().search_users(params).await.map_err(|error| error.to_string())?;
            let found = invites::vrchat_json(Ok::<_, String>(response))?;
            let lower = wanted.to_lowercase();
            Ok::<_, String>(
                found
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|user| {
                        user["displayName"].as_str().is_some_and(|it| it.to_lowercase() == lower)
                    })
                    .and_then(|user| user["id"].as_str())
                    .unwrap_or_default()
                    .to_owned(),
            )
        },
        move |s, result: Result<String, String>, tx| match result {
            Ok(id) if !id.is_empty() => shell::inspect(s, Kind::User, &id, &name, tx),
            Ok(_) => s.ui.toasts.info(i18n::display_with(
                "view.game_log.dynamic.no_user_id_was_found_for_value",
                &[("value", &name)],
            )),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

pub fn open_world(s: &mut State, location: &str, name: &str, tx: &mut Tx) {
    let parsed = parse_location(location);
    if parsed.world_id.is_empty() {
        return;
    }
    let title = if name.is_empty() { parsed.world_id.clone() } else { name.to_owned() };
    shell::inspect(s, Kind::World, &parsed.world_id, &title, tx);
}

pub fn open_group(s: &mut State, location: &str, name: &str, tx: &mut Tx) {
    if let Some(id) = parse_location(location).group_id {
        let title = if name.is_empty() { id.clone() } else { name.to_owned() };
        shell::inspect(s, Kind::Group, &id, &title, tx);
    }
}

/// Whether the signed-in account can let itself into `location`.
pub fn can_self_invite(s: &State, location: &str) -> bool {
    let parsed = parse_location(location);
    if !is_real_instance(location) || parsed.instance_id.is_empty() {
        return false;
    }
    let me = s.store.me();
    match parsed.access_type.as_str() {
        "friends" | "invite" | "invite+" => {
            let owner = parsed.user_id.as_deref().unwrap_or_default();
            owner == me || s.store.roster.friends.contains_key(owner)
        }
        _ => true,
    }
}

pub fn self_invite(s: &mut State, location: &str, tx: &mut Tx) {
    let me = s.store.me().to_owned();
    invites::invite_to_instance(s, location, vec![me], tx);
}

pub fn copy_world_link(s: &mut State, location: &str, tx: &mut Tx) {
    tx.copy(vrchatweburls::world_url(&parse_location(location).world_id));
    s.ui.toasts.success(i18n::display("message.world.url_copied"));
}

/// The history of every visit to a world.
pub fn instance_history(s: &mut State, world_id: &str, name: &str, tx: &mut Tx) {
    let title = if name.is_empty() { world_id } else { name };
    invites::previous_instances(s, Kind::World, world_id, title, tx);
}

pub fn open_link(s: &mut State, url: &str, tx: &mut Tx) {
    if let Err(error) = tx.open_url(url) {
        s.ui.toasts.error(error.to_string());
    }
}

pub fn copy(s: &mut State, text: String, tx: &mut Tx) {
    if text.is_empty() {
        return;
    }
    tx.copy(text);
    s.ui.toasts.success(i18n::display("view.game_log.success.copied_game_log_detail"));
}

/// Asks, then removes one recorded entry.
pub fn ask_delete(s: &mut State, row: &GameLogRowOutput) {
    if !model::can_delete(row) || s.features.sessions.deleting.is_some() {
        return;
    }
    // Shift is the way of saying the answer to the question is already yes.
    if crate::shell::shift_held(s) {
        delete(s, row.clone());
        return;
    }
    let mut what = model::detail(row);
    if what.is_empty() {
        what = row.r#type.clone();
    }
    let row = row.clone();
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("view.game_log.modal.delete_game_log_row"),
            what,
            i18n::display("common.actions.delete"),
            move |s, _tx| delete(s, row.clone()),
        )
        .danger(),
    );
}

fn delete(s: &mut State, row: GameLogRowOutput) {
    let kind = match row.r#type.as_str() {
        "VideoPlay" => GameLogEntryDeleteKind::VideoPlay,
        "Event" => GameLogEntryDeleteKind::Event,
        "External" => GameLogEntryDeleteKind::External,
        "StringLoad" => GameLogEntryDeleteKind::StringLoad,
        "ImageLoad" => GameLogEntryDeleteKind::ImageLoad,
        _ => return,
    };
    let entry = match serde_json::to_value(&row) {
        Ok(entry) => entry,
        Err(error) => return s.ui.toasts.error(error.to_string()),
    };
    s.features.sessions.deleting = Some(row.row_id);
    let key = model::row_key(&row);
    s.backend.blocking(
        "app__game_log_entry_delete",
        move |host| {
            host.local_data()
                .game_log_entry_delete(kind, entry)
                .map_err(|error| error.to_string())
        },
        move |s, result, _tx| {
            let slice = &mut s.features.sessions;
            slice.deleting = None;
            match result {
                Ok(_) => {
                    slice.rows.retain(|row| model::row_key(row) != key);
                    slice.revision += 1;
                    s.ui.toasts.success(i18n::display(
                        "view.game_log.success.game_log_row_deleted",
                    ));
                }
                Err(error) => s.ui.toasts.error(format!(
                    "{}: {error}",
                    i18n::display("view.game_log.toast.failed_to_delete_game_log_row")
                )),
            }
        },
    );
}
