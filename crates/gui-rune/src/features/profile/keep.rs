//! People shown before, and the one the pointer rests on, ready to be opened.

use std::time::Instant;

use serde_json::Value;

use super::host::body;
use super::model::{Slice, banner, merge, picture};
use crate::state::State;
use crate::store::{Load, SETTLED, Shelf};

/// Keeps what was read of a person. Open dialogs and menus go, and so does what
/// was still on its way: its answer will not be taken.
pub(super) fn put_away(mut old: Slice) -> Shelf<Slice> {
    let mut kept = std::mem::take(&mut old.kept);
    if old.load != Load::Ready || old.id.is_empty() {
        return kept;
    }
    let at = old.read.unwrap_or_else(Instant::now);
    let id = old.id.clone();
    old.lists.settle();
    if old.history.load != Load::Ready {
        old.history = Default::default();
    }
    if old.feed.load != Load::Ready {
        old.feed = Default::default();
    }
    if old.activity.load != Load::Ready || old.activity.overlap_load == Load::Loading {
        old.activity = Default::default();
    }
    old.modal = None;
    old.submenu = None;
    old.busy = false;
    old.json_search = Default::default();
    old.json_page = 0;
    kept.put(&id, at, at.elapsed() > SETTLED, old);
    kept
}

/// Reads the head of `id`'s profile and its pictures before it is opened.
pub(super) fn ahead(s: &mut State, id: &str) {
    let p = &s.features.profile;
    if p.id == id || p.kept.has(id) || !id.starts_with("usr_") {
        return;
    }
    let (id, target) = (id.to_owned(), id.to_owned());
    let (me, friend) = (id == s.store.me(), s.store.roster.friends.contains_key(&id));
    s.backend.call(
        "app__vrchat_user_get",
        move |host| async move {
            let remote = host.vrchat_remote();
            let (user, looks) = tokio::join!(
                host.get_user_via_cache(target.clone(), false, true, Some(friend)),
                remote.user_profile(target.clone(), me),
            );
            Ok::<_, String>((body(user)?, body(looks).unwrap_or_default()))
        },
        move |s, result: Result<(Value, Value), String>, _tx| {
            let Ok((user, appearance)) = result else { return };
            if s.features.profile.id == id {
                return;
            }
            let mut slice = Slice { id: id.clone(), load: Load::Ready, appearance, ..Slice::default() };
            if let Some(known) = s.store.roster.friends.get(&id) {
                slice.user = Value::Object((*known.extra).clone());
            }
            merge(&mut slice.user, &user);
            super::load::overlay_appearance(&mut slice);
            for url in [banner(&slice.user), picture(&slice.user)] {
                s.ui.images.fetch_ahead(&s.backend, url);
            }
            s.features.profile.kept.put(&id, Instant::now(), false, slice);
        },
    );
}
