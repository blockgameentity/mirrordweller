//! Loading what the Groups tab shows.

use std::rc::Rc;

use serde_json::{Value, json};

use super::open_instance::OpenInstance;
use crate::shell::slice;
use crate::state::State;
use crate::ui;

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

fn read(list: &Value) -> Vec<Rc<OpenInstance>> {
    let list = list.as_array().into_iter().flatten();
    list.filter_map(OpenInstance::read).map(Rc::new).collect()
}

/// The runtime looked again by itself: its list is newer than the one asked for.
pub fn pushed(s: &mut State, payload: &Value) {
    if payload["userId"].as_str() != Some(s.store.me()) || !payload["instances"].is_array() {
        return;
    }
    crate::shell::sync::settle_account(s);
    slice::edit(s, |sh| {
        sh.group_instances = read(&payload["instances"]);
        sh.groups_loaded = true;
        sh.groups_error.clear();
    });
}

fn land(sh: &mut slice::Shell, answer: &Value) {
    let body = &answer["instances"];
    let list = body.get("instances").unwrap_or(body);
    sh.group_instances = read(list);
    for group in answer.pointer("/overview/groups").and_then(Value::as_array).into_iter().flatten()
    {
        let text = |keys: &[&str]| {
            keys.iter().find_map(|key| group.get(*key).and_then(Value::as_str))
        };
        if let (Some(id), Some(name)) = (text(&["groupId", "id"]), text(&["name"])) {
            sh.group_names.insert(id.to_owned(), name.to_owned());
            if let Some(icon) = text(&["iconUrl"]) {
                sh.group_icons.insert(id.to_owned(), icon.to_owned());
            }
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
    s.backend.blocking_if(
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
                    return false;
                }
                slice::edit(s, |sh| sh.saved_groups = collections.clone());
                name_groups(s, collections.into_iter().flat_map(|it| it.group_ids).collect());
                true
            }
            Err(error) => {
                s.ui.toasts.error(error);
                true
            }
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
                    let icon = body["iconUrl"].as_str().unwrap_or_default().to_owned();
                    slice::edit(s, |sh| {
                        sh.group_icons.insert(id.clone(), icon);
                        sh.group_names.insert(id, name.to_owned());
                    });
                }
            },
        );
    }
}

/// The picture of `group`: from the user's own list, or as one of its instances has it.
#[must_use]
pub fn icon_of(sh: &slice::Shell, group: &str) -> String {
    let known = sh.group_icons.get(group).filter(|url| !url.is_empty());
    let told = || sh.group_instances.iter().find(|it| it.group == group && !it.icon.is_empty()).map(|it| &it.icon);
    known.or_else(told).cloned().unwrap_or_default()
}

/// `(group id, group name, world, icon)` of the first open instances, for the
/// sidebar's cards.
#[must_use]
pub fn cards(s: &State, sh: &slice::Shell, limit: usize) -> Vec<(String, String, String, String)> {
    super::groups::visible(sh)
        .take(limit)
        .map(|it| {
            let name = super::groups::name_of(sh, &it.group, Some(it));
            (it.group.clone(), name, world_name(s, it), icon_of(sh, &it.group))
        })
        .collect()
}

/// An open instance of one of the user's groups, with what other pages say about it.
#[derive(Debug, Clone)]
pub struct GroupRoom {
    pub open: Rc<OpenInstance>,
    pub group: String,
    pub icon: String,
    pub world: String,
}

/// All of them, group by group as the Groups tab lists them.
#[must_use]
pub fn group_rooms(s: &State) -> Vec<GroupRoom> {
    slice::read(s, |sh| {
        let groups = super::groups::by_group(sh);
        let rooms = groups.iter().flat_map(|(id, rooms)| {
            let (name, icon) = (super::groups::name_of(sh, id, rooms.first().copied()), icon_of(sh, id));
            rooms.iter().map(move |open| GroupRoom {
                open: Rc::clone(open),
                group: name.clone(),
                icon: icon.clone(),
                world: world_name(s, open),
            })
        });
        rooms.collect()
    })
}

/// What the instance's world is called.
#[must_use]
pub fn world_name(s: &State, it: &OpenInstance) -> String {
    if it.world_name.is_empty() {
        super::text::world_name(s, &it.location)
    } else {
        ui::one_line(&it.world_name)
    }
}

/// Groups with open instances, one of them with far too many to list.
pub(in crate::shell) fn demo(s: &mut State) {
    let row = |at: usize, group: &str, name: &str, world: &str, access: &str, users: usize, capacity: usize| {
        json!({
            "location": format!("wrld_{at}:{at}~group(grp_{group})~groupAccessType({access})~region(eu)"),
            "group": { "id": format!("grp_{group}"), "name": name },
            "world": { "name": world, "capacity": capacity }, "userCount": users,
        })
    };
    let mut list = vec![
        row(1, "a", "After Dark", "Just B Club 4.0", "public", 28, 80),
        row(2, "b", "Femboy Tech Support", "Coffee Corner", "public", 1, 32),
        row(3, "c", "Just Two", "寝間～For Two～", "members", 2, 2),
        row(4, "c", "Just Two", "A world whose name goes on     and on     [idle]", "members", 7, 50),
    ];
    let worlds = ["Cozy Opti-Box", "Furry Hideout", "Popcorn Palace", "Midnight Rooftop"];
    list.extend((0..64).map(|at| row(10 + at, "d", "RBN", worlds[at % 4], "plus", at, 63)));
    slice::edit(s, |sh| {
        sh.group_instances = read(&Value::Array(list));
        sh.groups_loaded = true;
    });
}
