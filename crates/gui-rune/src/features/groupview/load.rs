//! Loading a group, and what each tab needs the first time it is opened.

use std::time::Instant;

use rune::Tx;
use serde_json::{Value, json};

use super::api::group_call;
use super::model::str_of;
use super::{Slice, Tab, events, gallery, instances, instances_model, members, menu, posts, store_tab};
use crate::state::State;
use crate::store::{Load, Shelf, SETTLED};

pub fn open(s: &mut State, id: &str, tx: &mut Tx) {
    let mut old = std::mem::take(&mut s.features.groupview);
    let (generation, tab, instances) = (old.generation + 1, old.tab, std::mem::take(&mut old.instances));
    let mut kept = put_away(old);
    if let Some((slice, at, fresh)) = kept.take(id) {
        s.features.groupview = Slice { generation, tab, instances, kept, read: Some(at), ..slice };
        if !fresh {
            s.features.groupview.read = Some(Instant::now());
            profile(s);
        }
        menu::load_collections(s);
        let tab = if has_tab(s, tab) { tab } else { Tab::Info };
        posts::ensure(s);
        events::ensure(s);
        show(s, tab, tx);
        return;
    }
    s.features.groupview = Slice {
        id: id.to_owned(),
        generation,
        load: Load::Loading,
        tab,
        instances,
        kept,
        read: Some(Instant::now()),
        ..Slice::default()
    };
    profile(s);
    menu::load_collections(s);
}

/// Keeps what was read of the group for coming back to it.
fn put_away(mut old: Slice) -> Shelf<Slice> {
    let mut kept = std::mem::take(&mut old.kept);
    if old.load != Load::Ready {
        return kept;
    }
    let at = old.read.unwrap_or_else(Instant::now);
    let id = old.id.clone();
    let mut slice = Slice {
        id: old.id,
        load: old.load,
        profile: old.profile,
        owner_name: old.owner_name,
        names: old.names,
        visits: old.visits,
        expanded: old.expanded,
        ..Slice::default()
    };
    // A list still on its way is asked for again.
    if old.posts.load == Load::Ready {
        slice.posts = old.posts;
    }
    if old.events.load == Load::Ready {
        slice.events = old.events;
    }
    if old.members.load == Load::Ready && !old.members.loading_more {
        slice.members = old.members;
    }
    old.gallery.pictures.retain(|_, it| it.load == Load::Ready);
    slice.gallery = old.gallery;
    kept.put(&id, at, at.elapsed() > SETTLED, slice);
    kept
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
    let id = s.features.groupview.id.clone();
    crate::store::history::details(s, crate::entitydialog::Kind::Group, &id, str_of(&group, "name"), &group);
    let first_time = s.features.groupview.load != Load::Ready;
    s.features.groupview.profile = group;
    s.features.groupview.load = Load::Ready;
    if !has_tab(s, s.features.groupview.tab) {
        s.features.groupview.tab = Tab::Info;
    }
    if first_time {
        owner(s);
        super::visits::load(s);
        // The overview shows the announcement and what is coming up.
        posts::ensure(s);
        posts::name_people(s);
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
