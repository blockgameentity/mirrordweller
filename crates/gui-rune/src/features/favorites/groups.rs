//! The groups of a page: which one is shown, and what can be done to it.

use rune::{TextEdit, Tx};
use vrcx_0_application::favorites::{
    FavoriteRemoteGroupClearInput, FavoriteRemoteGroupSaveInput,
};
use vrcx_0_application_core::FavoriteGroupVisibility;

use super::host::answer;
use super::model::{self, entity_kind, GroupView, Src, HISTORY_KEY};
use super::pagestate::Naming;
use crate::favorites::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

#[must_use]
pub fn history_group(s: &State) -> GroupView {
    GroupView {
        src: Src::History,
        key: HISTORY_KEY.to_owned(),
        label: i18n::display("view.favorite.avatars.local_history"),
        count: s.features.favorites.history.rows.len() as u64,
        capacity: super::history::CAPACITY as u64,
        ..GroupView::default()
    }
}

#[must_use]
pub fn all_group(s: &State, kind: Kind) -> GroupView {
    let mut all = GroupView {
        src: Src::All,
        key: "all".to_owned(),
        label: i18n::display("dialog.wrist_feed_notifications.scopes.allFavorites"),
        ..GroupView::default()
    };
    all.count = super::items::ids_of(s, kind, &all).len() as u64;
    all
}

/// VRChat's groups, the local ones, and for avatars the history.
#[must_use]
pub fn all(s: &State, kind: Kind) -> Vec<GroupView> {
    let mut groups = Vec::new();
    if kind == Kind::Friend {
        groups.push(all_group(s, kind));
    }
    groups.extend(model::remote_groups(s, kind));
    groups.extend(model::local_groups(s, kind));
    if kind == Kind::Avatar {
        groups.push(history_group(s));
    }
    groups
}

/// Stable: groups with something in them come before the empty ones.
pub fn filled_first(groups: &mut [GroupView]) {
    groups.sort_by_key(|group| group.count == 0);
}

/// The group the page shows: the one it was left on, else the first with
/// something in it.
#[must_use]
pub fn selected(s: &State, kind: Kind) -> Option<GroupView> {
    let groups = all(s, kind);
    let stored = s.features.favorites.prefs.selected[kind as usize].as_ref();
    stored
        .and_then(|it| groups.iter().find(|group| group.is(it.src, &it.key)))
        .or_else(|| groups.iter().find(|group| group.count > 0))
        .or_else(|| groups.first())
        .cloned()
}

pub fn select(s: &mut State, kind: Kind, src: Src, key: &str, tx: &mut Tx) {
    let page = &mut s.features.favorites.pages[kind as usize];
    page.clear_selection();
    page.search = TextEdit::default();
    page.ordering = false;
    super::prefs::set_selected(s, kind, src, key);
    super::synced(s, tx);
}

fn find(s: &State, kind: Kind, src: Src, key: &str) -> Option<GroupView> {
    all(s, kind).into_iter().find(|group| group.is(src, key))
}

pub fn start_naming(s: &mut State, kind: Kind, src: Src, group: Option<String>) {
    let label = group
        .as_deref()
        .and_then(|key| find(s, kind, src, key))
        .map(|group| group.label)
        .unwrap_or_default();
    s.ui.open = None;
    s.features.favorites.pages[kind as usize].naming =
        Some(Naming { src, group, text: TextEdit::new(label) });
}

pub fn submit_naming(s: &mut State, kind: Kind, tx: &mut Tx) {
    let Some(naming) = s.features.favorites.pages[kind as usize].naming.clone() else {
        return;
    };
    let name = naming.text.text.trim().to_owned();
    if name.is_empty() {
        s.ui.toasts.error(i18n::display("view.favorites.modal.enter_the_new_local_group_name"));
        return;
    }
    let old = naming.group.as_deref().and_then(|key| find(s, kind, naming.src, key));
    let unchanged = old.as_ref().is_some_and(|group| group.label == name);
    if naming.src == Src::Local && !unchanged {
        if let Some(message) = super::ops::name_taken(s, kind, &name) {
            s.ui.toasts.error(message);
            return;
        }
    }
    s.features.favorites.pages[kind as usize].naming = None;
    match (naming.src, old) {
        _ if unchanged => {}
        (Src::Local, None) => create_local(s, kind, name),
        (Src::Local, Some(group)) => rename_local(s, kind, &group, name),
        (Src::Remote, Some(group)) => {
            let said = "view.favorite.label.favorite_group_renamed";
            save_remote(s, kind, &group, Some(name), None, said);
        }
        _ => {}
    }
    super::synced(s, tx);
}

fn after_local(s: &mut State, kind: Kind, result: Result<(), String>, said: &str) {
    match result {
        Ok(()) => s.ui.toasts.success(i18n::display(said)),
        Err(error) => s.ui.toasts.error(error),
    }
    super::data::load_local(s, kind);
}

fn create_local(s: &mut State, kind: Kind, name: String) {
    s.backend.blocking(
        "app__favorite_local_group_create",
        move |host| {
            host.favorite_local_group_create(entity_kind(kind), name)
                .map(|group| group.id)
                .map_err(|error| error.to_string())
        },
        move |s, result: Result<i64, String>, _| match result {
            Ok(id) => {
                super::prefs::set_selected(s, kind, Src::Local, &id.to_string());
                super::data::load_local(s, kind);
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn rename_local(s: &mut State, kind: Kind, group: &GroupView, name: String) {
    let id: i64 = group.key.parse().unwrap_or_default();
    s.backend.blocking(
        "app__favorite_local_group_rename",
        move |host| {
            host.favorite_local_group_rename(entity_kind(kind), id, name)
                .map(|_| ())
                .map_err(|error| error.to_string())
        },
        move |s, result: Result<(), String>, _| {
            after_local(s, kind, result, "view.favorite.label.local_favorite_group_renamed");
        },
    );
}

pub fn ask_delete_local(s: &mut State, kind: Kind, key: &str) {
    let Some(group) = find(s, kind, Src::Local, key) else { return };
    let id: i64 = group.key.parse().unwrap_or_default();
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("view.favorites.modal.delete_local_favorite_group"),
            i18n::display_with("view.favorites.modal.delete_value", &[("value", &group.label)]),
            i18n::display("common.actions.delete"),
            move |s: &mut State, _| {
                s.backend.blocking(
                    "app__favorite_local_group_delete",
                    move |host| {
                        host.favorite_local_group_delete(entity_kind(kind), id)
                            .map(|_| ())
                            .map_err(|error| error.to_string())
                    },
                    move |s, result: Result<(), String>, _| {
                        let said = "view.favorite.success.local_favorite_group_deleted";
                        after_local(s, kind, result, said);
                    },
                );
            },
        )
        .danger(),
    );
}


/// Moves a local group one place up or down the rail.
pub fn shift_local(s: &mut State, kind: Kind, key: &str, down: bool) {
    let groups = &s.features.favorites.local[kind as usize].groups;
    let Some(at) = groups.iter().position(|group| group.id.to_string() == key) else {
        return;
    };
    let to = if down { at + 1 } else { at.wrapping_sub(1) };
    move_local(s, kind, at, to);
}

/// Puts the local group at `from` where the one at `to` is.
pub fn move_local(s: &mut State, kind: Kind, from: usize, to: usize) {
    let groups = &mut s.features.favorites.local[kind as usize].groups;
    if !super::order::moved(groups, from, to) {
        return;
    }
    let order: Vec<i64> = groups.iter().map(|group| group.id).collect();
    s.backend.blocking(
        "app__favorite_local_group_reorder",
        move |host| {
            host.favorite_local_group_reorder(entity_kind(kind), order)
                .map(|_| ())
                .map_err(|error| error.to_string())
        },
        move |s, result: Result<(), String>, _| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
                super::data::load_local(s, kind);
            }
        },
    );
}

fn save_remote(
    s: &mut State,
    kind: Kind,
    group: &GroupView,
    display_name: Option<String>,
    visibility: Option<FavoriteGroupVisibility>,
    said: &'static str,
) {
    let input = FavoriteRemoteGroupSaveInput {
        kind: group.favorite_type(kind),
        group: group.api_name.clone(),
        display_name,
        visibility,
    };
    s.backend.call(
        "app__favorite_group_save_remote",
        move |host| async move {
            answer(host.favorite_group_save_remote(input).await).map(|_| ())
        },
        move |s, result: Result<(), String>, _| {
            match result {
                Ok(()) => s.ui.toasts.success(i18n::display(said)),
                Err(error) => s.ui.toasts.error(error),
            }
            super::refresh::baseline(s);
        },
    );
}

pub fn set_visibility(s: &mut State, kind: Kind, key: &str, visibility: &str) {
    let Some(group) = find(s, kind, Src::Remote, key) else { return };
    let visibility = match visibility {
        "public" => FavoriteGroupVisibility::Public,
        "friends" => FavoriteGroupVisibility::Friends,
        _ => FavoriteGroupVisibility::Private,
    };
    let said = "view.favorite.label.group_visibility_changed";
    save_remote(s, kind, &group, None, Some(visibility), said);
}

pub fn ask_clear_remote(s: &mut State, kind: Kind, key: &str) {
    let Some(group) = find(s, kind, Src::Remote, key) else { return };
    let (favorite_type, api_name) = (group.favorite_type(kind), group.api_name.clone());
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("view.favorites.modal.clear_favorite_group"),
            format!(
                "{}: {}",
                group.label,
                i18n::display("view.favorites.modal.remove_all_favorites_from_this_group")
            ),
            i18n::display("common.actions.clear"),
            move |s: &mut State, _| {
                let input = FavoriteRemoteGroupClearInput {
                    kind: favorite_type,
                    group: api_name.clone(),
                };
                s.backend.call(
                    "app__favorite_group_clear_remote",
                    move |host| async move {
                        answer(host.favorite_group_clear_remote(input).await).map(|_| ())
                    },
                    |s, result: Result<(), String>, _| {
                        match result {
                            Ok(()) => {
                                let said = "view.favorite.success.favorite_group_cleared";
                                s.ui.toasts.success(i18n::display(said));
                            }
                            Err(error) => s.ui.toasts.error(error),
                        }
                        super::refresh::baseline(s);
                    },
                );
            },
        )
        .danger(),
    );
}

/// Reads everything a page shows again.
pub fn refresh(s: &mut State, kind: Kind) {
    super::refresh::baseline_announced(s);
    s.features.favorites.details = super::details::Details::default();
    match kind {
        Kind::World => refresh_worlds(s),
        Kind::Avatar => super::history::load(s),
        Kind::Friend => {}
    }
    super::data::load_local(s, kind);
}

fn refresh_worlds(s: &mut State) {
    s.backend.call(
        "app__favorite_local_world_details_refresh",
        |host| async move {
            host.refresh_local_world_favorite_details()
                .await
                .map(|_| ())
                .map_err(|error| error.to_string())
        },
        |s, result: Result<(), String>, tx| {
            match result {
                Ok(()) => super::synced(s, tx),
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}
