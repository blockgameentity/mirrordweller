//! Loading what the Groups tab shows.

use serde_json::{Value, json};

use crate::shell::slice;
use crate::state::State;

/// A collection of saved groups.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SavedCollection {
    pub id: String,
    pub name: String,
    pub group_ids: Vec<String>,
}

#[must_use]
pub fn location_of(instance: &Value) -> String {
    for pointer in ["/location", "/instance/location", "/tag"] {
        if let Some(tag) = instance.pointer(pointer).and_then(Value::as_str) {
            if !tag.is_empty() {
                return tag.to_owned();
            }
        }
    }
    let id = |key: &str| instance.get(key).and_then(Value::as_str).unwrap_or_default();
    let world = instance.pointer("/world/id").and_then(Value::as_str).unwrap_or(id("worldId"));
    let room = id("instanceId");
    if world.is_empty() || room.is_empty() {
        String::new()
    } else if room.contains(':') {
        room.to_owned()
    } else {
        format!("{world}:{room}")
    }
}

/// Fetches the open instances of the user's groups, their names and order.
pub fn refresh(s: &mut State) {
    let account = s.store.me().to_owned();
    if account.is_empty() || slice::read(s, |sh| sh.groups_loading) {
        return;
    }
    let endpoint = s.store.session.as_ref().map(|it| it.endpoint.clone()).unwrap_or_default();
    slice::edit(s, |sh| sh.groups_loading = true);
    let user = account.clone();
    s.backend.call(
        "app__vrchat_group_user_instances_get",
        move |host| async move {
            let fail = |error: String| error;
            let input = serde_json::from_value(json!({ "userId": user }))
                .map_err(|e| fail(e.to_string()))?;
            let response =
                host.groups().user_instances(input).await.map_err(|e| fail(e.to_string()))?;
            let body: Value = serde_json::from_str(&response.data).unwrap_or_default();
            if response.status >= 400 {
                return Err(body
                    .pointer("/error/message")
                    .and_then(Value::as_str)
                    .map_or_else(|| format!("VRChat answered {}", response.status), str::to_owned));
            }
            let input = serde_json::from_value(json!({
                "currentUserId": user, "endpoint": endpoint,
            }))
            .map_err(|e| fail(e.to_string()))?;
            // Names are a nicety: the instances still show without them.
            let overview = match host.groups().user_groups_overview(input).await {
                Ok(overview) => serde_json::to_value(overview).unwrap_or_default(),
                Err(error) => {
                    tracing::warn!(%error, "could not read the group names");
                    Value::Null
                }
            };
            let order = vrcx_0_host_desktop::vrchat_registry::get_group_order(&user)
                .unwrap_or_default();
            Ok(json!({ "instances": body, "overview": overview, "order": order }))
        },
        move |s, result, _tx| {
            if s.store.me() != account {
                slice::edit(s, |sh| sh.groups_loading = false);
                return;
            }
            slice::edit(s, |sh| {
                sh.groups_loading = false;
                match result {
                    Ok(answer) => land(sh, &answer),
                    Err(error) => sh.groups_error = error,
                }
            });
        },
    );
}

fn land(sh: &mut slice::Shell, answer: &Value) {
    let body = &answer["instances"];
    let list = body.get("instances").unwrap_or(body);
    sh.group_instances = list.as_array().cloned().unwrap_or_default();
    for group in answer.pointer("/overview/groups").and_then(Value::as_array).into_iter().flatten()
    {
        let text = |keys: &[&str]| {
            keys.iter().find_map(|key| group.get(*key).and_then(Value::as_str))
        };
        if let (Some(id), Some(name)) = (text(&["groupId", "id"]), text(&["name"])) {
            sh.group_names.insert(id.to_owned(), name.to_owned());
        }
    }
    sh.group_order = answer["order"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|id| id.as_str().map(str::to_owned))
        .collect();
    sh.groups_loaded = true;
    sh.groups_error.clear();
}

/// The saved group collections and the names of the groups in them.
pub fn load_saved(s: &mut State) {
    s.backend.blocking(
        "app__saved_group_favorites_get",
        |host| {
            let saved = host.local_data().saved_group_favorites_snapshot().map_err(|e| e.to_string())?;
            serde_json::to_value(saved).map_err(|e| e.to_string())
        },
        |s, result, _tx| match result {
            Ok(saved) => {
                let collections: Vec<SavedCollection> = saved["collections"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|it| SavedCollection {
                        id: it["id"].as_str().unwrap_or_default().to_owned(),
                        name: it["name"].as_str().unwrap_or_default().to_owned(),
                        group_ids: it["groupIds"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|id| id.as_str().map(str::to_owned))
                            .collect(),
                    })
                    .collect();
                // Read often; only a change is worth asking VRChat about.
                if slice::read(s, |sh| sh.saved_groups == collections) {
                    return;
                }
                slice::edit(s, |sh| sh.saved_groups = collections.clone());
                name_groups(s, collections.into_iter().flat_map(|it| it.group_ids).collect());
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Saved groups the user has not joined are named from their profiles.
pub fn name_groups(s: &mut State, ids: Vec<String>) {
    let missing: Vec<String> = slice::read(s, |sh| {
        ids.into_iter().filter(|id| !sh.group_names.contains_key(id)).collect()
    });
    for id in missing {
        let requested = id.clone();
        s.backend.call(
            "app__vrchat_group_get",
            move |host| async move {
                let input = serde_json::from_value(json!({
                    "groupId": requested, "includeRoles": false,
                }))
                .map_err(|e| e.to_string())?;
                host.groups().get(input).await.map_err(|e| e.to_string())
            },
            move |s, result, _tx| {
                let Ok(response) = result else { return };
                let body: Value = serde_json::from_str(&response.data).unwrap_or_default();
                if let Some(name) = body["name"].as_str() {
                    slice::edit(s, |sh| sh.group_names.insert(id, name.to_owned()));
                }
            },
        );
    }
}

/// `(group id, group name, world, icon)` of the first open instances, for the
/// sidebar's cards.
#[must_use]
pub fn cards(s: &State, sh: &slice::Shell, limit: usize) -> Vec<(String, String, String, String)> {
    let shown = super::groups::visible(
        &sh.group_instances,
        sh.prefs.show_age_gated,
        sh.prefs.hide_empty_instances,
    );
    shown
        .into_iter()
        .take(limit)
        .filter_map(|instance| {
            let id = super::groups::group_id(instance)?.to_owned();
            let name = sh
                .group_names
                .get(&id)
                .map(String::as_str)
                .or_else(|| super::groups::group_name(instance))
                .unwrap_or(&id)
                .to_owned();
            let world = super::text::world_name(s, &location_of(instance));
            Some((id, name, world, super::groups::icon_url(instance).to_owned()))
        })
        .collect()
}
