//! The changes one favorite can go through, shared by the dialog and the pages.

use rune::Tx;
use vrcx_0_application::favorites::{FavoriteRemoteAddInput, FavoriteRemoteDeleteInput};

use super::host::answer;
use super::model::{entity_kind, GroupView};
use crate::backend::Host;
use crate::favorites::Kind;
use crate::i18n;
use crate::state::State;

async fn add(host: &Host, kind: Kind, id: &str, group: &GroupView) -> Result<(), String> {
    let input = FavoriteRemoteAddInput {
        kind: group.favorite_type(kind),
        entity_id: id.to_owned(),
        tags: group.api_name.clone(),
    };
    answer(host.favorite_add_remote(input).await).map(|_| ())
}

async fn delete(host: &Host, id: &str) -> Result<(), String> {
    let input = FavoriteRemoteDeleteInput { object_id: id.to_owned() };
    answer(host.favorite_delete_remote(input).await).map(|_| ())
}

/// Takes `id` out of `from` and puts it in `to`. A refused move puts it back.
async fn change(
    host: &Host,
    kind: Kind,
    id: &str,
    from: Option<GroupView>,
    to: Option<GroupView>,
) -> Result<(), String> {
    if from.is_some() {
        delete(host, id).await?;
    }
    let Some(to) = to else { return Ok(()) };
    let Err(error) = add(host, kind, id, &to).await else {
        return Ok(());
    };
    let Some(from) = from else { return Err(error) };
    let key = match add(host, kind, id, &from).await {
        Ok(()) => "component.favorite_action_menu.toast.move_failed_restored",
        Err(_) => "component.favorite_action_menu.toast.move_failed_not_restored",
    };
    Err(format!("{}: {error}", i18n::display(key)))
}

/// Adds, moves (`from` and `to`) or removes (`from` alone) a VRChat favorite.
/// `done` runs after either outcome.
pub fn change_remote(
    s: &mut State,
    kind: Kind,
    id: String,
    from: Option<GroupView>,
    to: Option<GroupView>,
    done: impl FnOnce(&mut State, &mut Tx) + Send + 'static,
) {
    if to.is_some() {
        super::cache::keep(s, kind, &id);
    }
    let added = to.is_some();
    let name = if added { "app__favorite_add_remote" } else { "app__favorite_delete_remote" };
    s.backend.call(
        name,
        move |host| async move { change(&host, kind, &id, from, to).await },
        move |s, result: Result<(), String>, tx| {
            match result {
                Ok(()) if added => {
                    s.ui.toasts.success(i18n::display("view.favorite.label.favorite_added"));
                }
                Ok(()) => {
                    s.ui.toasts.success(i18n::display("view.favorite.success.favorite_removed"));
                }
                Err(error) => s.ui.toasts.error(error),
            }
            done(s, tx);
        },
    );
}

fn said(s: &mut State, kind: Kind, result: Result<(), String>, key: &str) {
    match result {
        Ok(()) => s.ui.toasts.success(i18n::display(key)),
        Err(error) => s.ui.toasts.error(error),
    }
    super::data::load_local(s, kind);
}

/// Puts `id` in a local group, or takes it out.
pub fn set_local(s: &mut State, kind: Kind, id: String, group_id: i64, on: bool) {
    if on {
        super::cache::keep(s, kind, &id);
    }
    let name = if on { "app__favorite_add_local" } else { "app__favorite_remove_local" };
    let key = if on {
        "view.favorite.label.local_favorite_added"
    } else {
        "view.favorite.success.local_favorite_removed"
    };
    s.backend.blocking(
        name,
        move |host| {
            let data = host.local_data();
            let result = if on {
                data.favorite_add_local(entity_kind(kind), id, group_id)
            } else {
                data.favorite_remove_local(entity_kind(kind), id, group_id)
            };
            result.map(|_| ()).map_err(|error| error.to_string())
        },
        move |s, result: Result<(), String>, _| said(s, kind, result, key),
    );
}

/// Creates a local group and puts `id` in it.
pub fn add_to_new_group(s: &mut State, kind: Kind, id: String, group: String) {
    super::cache::keep(s, kind, &id);
    s.backend.blocking(
        "app__favorite_local_group_create",
        move |host| {
            let group = host
                .favorite_local_group_create(entity_kind(kind), group)
                .map_err(|error| error.to_string())?;
            host.local_data()
                .favorite_add_local(entity_kind(kind), id, group.id)
                .map(|_| ())
                .map_err(|error| error.to_string())
        },
        move |s, result: Result<(), String>, _| {
            said(s, kind, result, "view.favorite.label.local_favorite_added");
        },
    );
}

/// The message for a group name that is already taken, if it is.
#[must_use]
pub fn name_taken(s: &State, kind: Kind, name: &str) -> Option<String> {
    let taken = s.features.favorites.local[kind as usize]
        .groups
        .iter()
        .any(|group| group.name == name);
    taken.then(|| {
        i18n::display_with(
            "view.favorites.dynamic.local_group_value_already_exists",
            &[("value", name)],
        )
    })
}
