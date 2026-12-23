//! What a room rule can pick from: friend groups, world groups and the groups
//! the user has joined.

use serde_json::Value;
use vrcx_0_application_core::FavoriteEntityKind;

use crate::state::State;
use crate::store::Load;

/// (value stored in the rule, shown)
pub(super) type Choices = Vec<(String, String)>;

#[derive(Debug, Clone, Default)]
pub(super) struct Options {
    pub local_friends: Choices,
    pub local_worlds: Choices,
    pub joined: Choices,
    pub joined_load: Load,
}

fn remote(groups: &[crate::store::FavoriteGroup]) -> Choices {
    groups
        .iter()
        .map(|group| {
            let shown = [&group.display_name, &group.name, &group.key]
                .into_iter()
                .find(|name| !name.is_empty())
                .cloned()
                .unwrap_or_default();
            (group.key.clone(), shown)
        })
        .collect()
}

pub(super) fn friend_groups(s: &State) -> Choices {
    let mut all = remote(&s.store.favorites.friend_groups);
    all.extend(s.features.tooldialogs.options.local_friends.iter().cloned());
    all
}

pub(super) fn world_groups(s: &State) -> Choices {
    let mut all = remote(&s.store.favorites.world_groups);
    all.extend(s.features.tooldialogs.options.local_worlds.iter().cloned());
    all
}

pub(super) fn load(s: &mut State) {
    s.features.tooldialogs.options = Options::default();
    s.backend.blocking(
        "app__favorite_local_snapshot",
        |host| {
            let data = host.local_data();
            let choices = |kind| -> Result<Choices, String> {
                let snapshot =
                    data.favorite_snapshot(kind).map_err(|error| error.to_string())?;
                Ok(snapshot
                    .groups
                    .into_iter()
                    .map(|group| (format!("local:{}", group.id), group.name))
                    .collect())
            };
            Ok::<_, String>((
                choices(FavoriteEntityKind::Friend)?,
                choices(FavoriteEntityKind::World)?,
            ))
        },
        |s, result, _tx| {
            // Without the local groups the remote ones are still offered.
            if let Ok((friends, worlds)) = result {
                s.features.tooldialogs.options.local_friends = friends;
                s.features.tooldialogs.options.local_worlds = worlds;
            }
        },
    );
}

/// The joined groups cost a request, so they wait for a rule that needs them.
pub(super) fn load_joined(s: &mut State) {
    let data = &mut s.features.tooldialogs.options;
    if !matches!(data.joined_load, Load::Idle) {
        return;
    }
    data.joined_load = Load::Loading;
    let me = s.store.me().to_owned();
    s.backend.call(
        "app__vrchat_group_user_groups_get",
        move |host| async move {
            let input = serde_json::from_value(serde_json::json!({ "userId": me }))
                .map_err(|error| error.to_string())?;
            let response =
                host.groups().user_groups(input).await.map_err(|error| error.to_string())?;
            if !(200..300).contains(&response.status) {
                return Err(format!("group list answered {}", response.status));
            }
            serde_json::from_str::<Vec<Value>>(&response.data).map_err(|error| error.to_string())
        },
        |s, result, _tx| {
            let data = &mut s.features.tooldialogs.options;
            match result {
                Ok(rows) => {
                    let text = |row: &Value, key: &str| {
                        row[key].as_str().filter(|v| !v.is_empty()).map(str::to_owned)
                    };
                    data.joined = rows
                        .iter()
                        .filter_map(|row| {
                            let id = text(row, "groupId").or_else(|| text(row, "id"))?;
                            let name = text(row, "name").unwrap_or_else(|| id.clone());
                            Some((id, name))
                        })
                        .collect();
                    data.joined_load = Load::Ready;
                }
                Err(error) => data.joined_load = Load::Failed(error),
            }
        },
    );
}
