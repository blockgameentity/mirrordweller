//! Reading the list, the saved view options and live changes.

use serde_json::Value;
use vrcx_0_contracts::notifications::NotificationListQueryInput;

use crate::features::invites::{self, config};
use crate::features::now::info;
use crate::state::State;
use crate::store::Load;

use super::model::{Note, thumbnail};
use super::emojis::emojis;
use super::{Quick, store};

const PICTURE_LOOKUPS: usize = 20;

pub(super) fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// The unread number the title bar shows, and which rows are new since start.
pub(super) fn recount(s: &mut State) {
    let now = now();
    let inbox = &mut s.features.inbox;
    let unseen: Vec<String> =
        inbox.rows.iter().map(Note).filter(|n| n.unseen(now)).map(Note::id).collect();
    let prev_unseen = s.notification_unseen;
    let prev_notified = s.notified_keys.len();
    s.notification_unseen = unseen.len();
    inbox.new_here.extend(unseen);
    if s.notification_unseen == 0 {
        s.notified_keys.retain(|key| key != "notification");
    }
    if s.notification_unseen != prev_unseen || s.notified_keys.len() != prev_notified {
        crate::features::desktop::app::poke();
    }
}

pub(super) fn preferences(s: &mut State) {
    s.backend.blocking(
        "config_list_values",
        config::read,
        |s, result, _tx| {
            let Ok(rows) = result else { return };
            let inbox = &mut s.features.inbox;
            inbox.types = serde_json::from_str::<Vec<String>>(config::get(
                &rows,
                "VRCX_notificationTableFilters",
            ))
            .unwrap_or_default()
            .into_iter()
            .filter(|kind| super::model::known(kind))
            .collect();
            let quick = config::get(&rows, "VRCX_notificationQuickFilter");
            inbox.quick = Quick::ALL.into_iter().find(|q| q.key() == quick).unwrap_or_default();
            inbox.table = config::get(&rows, "VRCX_notificationView") == "table";
            inbox.translation = config::get(&rows, "translationAPI") == "true";
        },
    );
}

/// Asks VRChat for what is new, then reads the list.
pub(super) fn refresh(s: &mut State) {
    if s.features.inbox.user.is_empty() {
        return;
    }
    s.features.inbox.load = Load::Loading;
    s.backend.call(
        "app__notification_sync",
        |host| async move { host.sync_notifications().await.map(|_| ()) },
        |s, result, _tx| {
            load(s);
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

pub(super) fn load(s: &mut State) {
    let user_id = s.features.inbox.user.clone();
    if user_id.is_empty() {
        return;
    }
    let generation = s.features.inbox.generation;
    if s.features.inbox.rows.is_empty() {
        s.features.inbox.load = Load::Loading;
    }
    s.backend.blocking(
        "app__notification_list_query",
        move |host| {
            let limit = config::get(&config::read(host)?, "maxTableSize_v2")
                .parse::<i64>()
                .ok()
                .filter(|n| *n > 0)
                .unwrap_or(500);
            let query = NotificationListQueryInput {
                user_id,
                search: String::new(),
                filters: Vec::new(),
                per_table_limit: limit.saturating_mul(2),
                limit,
                include_unseen: true,
            };
            let rows = host
                .local_data()
                .notification_list_query(query)
                .map_err(|error| error.to_string())?;
            serde_json::to_value(rows).map_err(|error| error.to_string())
        },
        move |s, result, _tx| {
            if generation != s.features.inbox.generation {
                return;
            }
            match result {
                Ok(Value::Array(rows)) => {
                    let inbox = &mut s.features.inbox;
                    inbox.rows = store::merge_loaded(rows, &[]);
                    inbox.load = Load::Ready;
                    recount(s);
                    pictures(s);
                    emojis(s);
                }
                Ok(_) => s.features.inbox.load = Load::Ready,
                Err(error) => s.features.inbox.load = Load::Failed(error),
            }
        },
    );
}

pub(super) fn projection(s: &mut State, payload: &Value) {
    let ids = |key: &str| -> Vec<String> {
        payload[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|id| id.as_str().map(str::to_owned))
            .collect()
    };
    let rows = &mut s.features.inbox.rows;
    store::expire(rows, &ids("expiredIds"));
    store::mark_seen(rows, &ids("seenIds"));
    let scrolled = s.features.inbox.scroll.0.get() > super::view::SCROLLED;
    let mut notify = false;
    for upsert in payload["upserts"].as_array().into_iter().flatten() {
        let notification = &upsert["notification"];
        let id = Note(notification).id();
        let new = !rows.iter().any(|row| Note(row).id() == id);
        if new && scrolled {
            s.features.inbox.held.insert(id.clone());
        }
        let defaults = Some(upsert["insertDefaults"].clone());
        store::upsert(rows, notification.clone(), defaults);
        if upsert["notifyMenu"] == true {
            // A new-style notification already read elsewhere does not ask for attention.
            let row = rows.iter().map(Note).find(|row| row.id() == id);
            notify |= row.is_some_and(|row| row.version() != 2 || row.0["seen"] == false);
        }
    }
    if notify && !s.notified_keys.iter().any(|key| key == "notification") {
        s.notified_keys.push("notification".into());
        crate::features::desktop::app::poke();
    }
    recount(s);
    pictures(s);
    emojis(s);
}

/// Asks for the worlds that rows name by id only, a few at a time.
fn worlds(s: &mut State) {
    let mut wanted: Vec<String> = Vec::new();
    for note in s.features.inbox.rows.iter().map(Note) {
        if wanted.len() >= PICTURE_LOOKUPS {
            break;
        }
        let Some((location, name)) = note.place() else { continue };
        let id = crate::location::parse_location(&location).world_id;
        if name.is_empty()
            && id.starts_with("wrld_")
            && !s.features.now.info.worlds.contains_key(&id)
            && !wanted.contains(&id)
        {
            wanted.push(id);
        }
    }
    for id in wanted {
        info::load_world(s, id);
    }
}

/// Looks up pictures the rows did not carry, a few at a time.
fn pictures(s: &mut State) {
    worlds(s);
    let mut wanted: Vec<(bool, String)> = Vec::new();
    for note in s.features.inbox.rows.iter().map(Note) {
        if wanted.len() >= PICTURE_LOOKUPS {
            break;
        }
        let group = note.is_from_group();
        let id = if group { note.group_id() } else { note.sender_id() };
        let known = id.is_empty()
            || !note.picture().is_empty()
            || s.features.inbox.pictures.contains_key(&id)
            || s.store.roster.friends.contains_key(&id)
            || !(id.starts_with("usr_") || id.starts_with("grp_"));
        if !known && !wanted.iter().any(|(_, it)| *it == id) {
            wanted.push((group, id));
        }
    }
    for (group, id) in wanted {
        // Held empty while asked, so it is asked once.
        s.features.inbox.pictures.insert(id.clone(), String::new());
        let asked = id.clone();
        s.backend.call(
            if group { "app__vrchat_group_get" } else { "app__vrchat_user_profile_get" },
            move |host| async move {
                let (response, keys): (_, &[&str]) = if group {
                    let input = serde_json::from_value(serde_json::json!({ "groupId": asked }))
                        .map_err(|error| error.to_string())?;
                    let response = host.groups().get(input).await.map_err(|e| e.to_string());
                    (response, &["iconUrl"])
                } else {
                    let response = host.vrchat_remote().user_profile(asked, false).await;
                    (
                        response.map_err(|error| error.to_string()),
                        &["userIcon", "profilePicOverrideThumbnail", "currentAvatarThumbnailImageUrl"],
                    )
                };
                invites::vrchat_json(response).map(|json| {
                    keys.iter()
                        .map(|key| invites::field(&json, key))
                        .find(|url| !url.is_empty())
                        .unwrap_or_default()
                })
            },
            move |s, result, _tx| {
                // Without a picture the initial stays.
                if let Ok(url) = result {
                    s.features.inbox.pictures.insert(id, thumbnail(&url));
                }
            },
        );
    }
}
