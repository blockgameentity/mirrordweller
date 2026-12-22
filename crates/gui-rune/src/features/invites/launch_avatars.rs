//! The avatar to switch to before launching.

use serde_json::Value;
use vrcx_0_application::favorites::{FavoriteDetailsHydrateInput, FavoriteDetailsHydrateKind};

use crate::state::State;

use super::common;
use super::launch::current;

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Avatar {
    pub id: String,
    pub name: String,
    pub thumbnail: String,
    /// The label of the group it is listed under.
    pub group: &'static str,
}

pub(super) fn current_avatar(s: &State) -> String {
    s.store
        .session
        .as_ref()
        .map(|session| common::field(&session.user, "currentAvatar"))
        .unwrap_or_default()
}

/// Opens or closes the avatar section; the list loads the first time.
pub(super) fn toggle_avatars(s: &mut State) {
    let current_id = current_avatar(s);
    let worn = s.store.session.as_ref().map(|session| Avatar {
        id: current_id.clone(),
        name: common::field(&session.user, "currentAvatarName"),
        thumbnail: common::field(&session.user, "currentAvatarThumbnailImageUrl"),
        group: "dialog.launch.avatar_switch.group.current",
    });
    let favorite_ids = s.store.favorites.avatar_ids.clone();
    let tags: Vec<String> = s
        .store
        .favorites
        .avatar_groups
        .iter()
        .map(|group| group.name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect();
    let Some(launch) = s.features.invites.launch.as_mut() else { return };
    launch.switching = !launch.switching;
    if !launch.switching || !launch.avatars.is_empty() || launch.avatars_loading {
        return;
    }
    launch.avatars_loading = true;
    let generation = launch.generation;
    s.backend.call(
        "app__my_avatars_get",
        move |host| async move {
            let own = host
                .avatars()
                .my_avatars(Default::default())
                .await
                .map_err(|error| error.to_string())?;
            let mut favorites = Vec::new();
            if !favorite_ids.is_empty() {
                let output = host
                    .hydrate_favorite_details(FavoriteDetailsHydrateInput {
                        kind: FavoriteDetailsHydrateKind::Avatar,
                        favorite_ids: favorite_ids.clone(),
                        requested_ids: favorite_ids.clone(),
                        avatar_tags: tags,
                        group_tags: Vec::new(),
                    })
                    .await
                    .map_err(|error| error.to_string())?;
                let json = serde_json::to_value(output).map_err(|error| error.to_string())?;
                favorites = favorite_ids
                    .iter()
                    .filter_map(|id| json.get("detailsById")?.get(id).cloned())
                    .collect();
            }
            Ok::<_, String>((own, favorites))
        },
        move |s, result, _tx| {
            let Some(launch) = current(s, generation) else { return };
            launch.avatars_loading = false;
            match result {
                Ok((own, favorites)) => {
                    launch.avatars = avatar_options(worn, &own, &favorites);
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

/// The worn avatar, then one's own, then favourites, each once.
pub(super) fn avatar_options(
    worn: Option<Avatar>,
    own: &[Value],
    favorites: &[Value],
) -> Vec<Avatar> {
    let option = |value: &Value, group: &'static str| {
        let id = common::field(value, "id");
        let name = common::field(value, "name");
        (!id.is_empty()).then(|| Avatar {
            name: if name.is_empty() { id.clone() } else { name },
            thumbnail: common::field(value, "thumbnailImageUrl"),
            id,
            group,
        })
    };
    let own = own.iter().filter_map(|v| option(v, "dialog.launch.avatar_switch.group.own"));
    let favorites =
        favorites.iter().filter_map(|v| option(v, "dialog.launch.avatar_switch.group.favorite"));
    let mut list: Vec<Avatar> = worn.into_iter().filter(|a| !a.id.is_empty()).collect();
    for avatar in own.chain(favorites) {
        if !list.iter().any(|known| known.id == avatar.id) {
            list.push(avatar);
        }
    }
    list
}

