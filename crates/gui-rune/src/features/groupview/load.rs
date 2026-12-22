//! Loading a group, and what each tab needs the first time it is opened.

use rune::Tx;
use serde_json::{Value, json};

use super::api::group_call;
use super::model::{str_of, strings};
use super::{Slice, Tab, events, gallery, instances, instances_model, members, menu, posts, store_tab};
use crate::state::State;
use crate::store::Load;

pub fn open(s: &mut State, id: &str) {
    let old = std::mem::take(&mut s.features.groupview);
    s.features.groupview = Slice {
        id: id.to_owned(),
        generation: old.generation + 1,
        load: Load::Loading,
        tab: old.tab,
        instances: old.instances,
        ..Slice::default()
    };
    profile(s);
    menu::load_collections(s);
}

pub fn reload(s: &mut State, _tx: &mut Tx) {
    s.features.groupview.load = Load::Loading;
    profile(s);
}

/// Reads the profile again, keeping what is on screen until it arrives.
pub fn profile(s: &mut State) {
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    let input = json!({ "groupId": id, "includeRoles": true });
    group_call!(s, get, input, move |s: &mut State, result: Result<Value, String>, tx| {
        if !s.features.groupview.is(&id, generation) {
            return;
        }
        match result {
            Ok(group) => arrived(s, group, tx),
            Err(error) if s.features.groupview.load == Load::Ready => s.ui.toasts.error(error),
            Err(error) => s.features.groupview.load = Load::Failed(error),
        }
    });
}

pub fn arrived(s: &mut State, group: Value, tx: &mut Tx) {
    let name = str_of(&group, "name").to_owned();
    if let Some(active) = s.dialog.active.as_mut() {
        if !name.is_empty() {
            active.title = name;
        }
    }
    let first_time = s.features.groupview.load != Load::Ready;
    s.features.groupview.profile = group;
    s.features.groupview.load = Load::Ready;
    if !has_tab(s, s.features.groupview.tab) {
        s.features.groupview.tab = Tab::Info;
    }
    if first_time {
        owner(s);
        last_visited(s);
        // The overview shows the announcement and what is coming up.
        posts::ensure(s);
        events::ensure(s);
        show(s, s.features.groupview.tab, tx);
    } else if s.features.groupview.tab == Tab::Gallery {
        gallery::ensure(s);
    }
}

pub fn has_tab(s: &State, tab: Tab) -> bool {
    let gv = &s.features.groupview;
    match tab {
        Tab::Store => !str_of(&gv.profile, "storeId").is_empty(),
        Tab::Instances => !instances_model::of_group(s).is_empty(),
        _ => true,
    }
}

/// Switches to `tab` and loads what it lists.
pub fn show(s: &mut State, tab: Tab, tx: &mut Tx) {
    s.features.groupview.tab = tab;
    s.ui.open = None;
    match tab {
        Tab::Posts => posts::ensure(s),
        Tab::Events => events::ensure(s),
        Tab::Members => members::ensure(s),
        Tab::Gallery => gallery::ensure(s),
        Tab::Store => store_tab::ensure(s),
        Tab::Instances => instances::refresh(s, tx),
        Tab::Info | Tab::Json => {}
    }
}

/// The owner's name: ourselves, a friend, or asked for.
fn owner(s: &mut State) {
    let id = str_of(&s.features.groupview.profile, "ownerId").to_owned();
    if id.is_empty() {
        return;
    }
    let known = if id == s.store.me() {
        Some(crate::i18n::t("ui.groupview.you", "You"))
    } else {
        s.store.roster.friends.get(&id).map(|friend| friend.name.clone())
    };
    if let Some(name) = known {
        s.features.groupview.owner_name = name;
        return;
    }
    let generation = s.features.groupview.generation;
    let user = id.clone();
    s.backend.call(
        "group_owner_get",
        move |host| async move { super::api::unwrap(host.vrchat_remote().user_profile(user, false).await) },
        move |s, result: Result<Value, String>, _| {
            if s.features.groupview.generation == generation {
                if let Ok(user) = result {
                    s.features.groupview.owner_name = str_of(&user, "displayName").to_owned();
                }
            }
        },
    );
}

fn last_visited(s: &mut State) {
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    s.backend.blocking(
        "game_log_previous_instances_by_group_id",
        move |host| host.local_data().previous_instances_by_group_id(id),
        move |s, result, _| {
            if s.features.groupview.generation != generation {
                return;
            }
            let Ok(rows) = result else {
                return;
            };
            let rows = serde_json::to_value(rows).unwrap_or_default();
            let dates = rows.as_array().into_iter().flatten();
            let last = dates.flat_map(|row| strings(&json!([row["created_at"], row["createdAt"]]))).max();
            s.features.groupview.last_visited = last.unwrap_or_default();
        },
    );
}
