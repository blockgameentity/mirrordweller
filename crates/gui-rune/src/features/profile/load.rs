//! Opening a person: what is asked for, and where each answer goes.

use rune::Tx;
use serde_json::Value;

use super::host::{body, load, say};
use super::model::{Slice, merge};
use super::{facts, keep, lists, prefs};
use crate::state::State;
use crate::store::{Load, Place, Presence};

/// Fields the profile endpoint owns; its answer wins over the user endpoint.
const APPEARANCE: [&str; 21] = [
    "backgroundTextureId", "backgroundType", "badges", "bannerColor", "bannerCustomUrl",
    "bannerType", "bannerUrl", "bio", "bioLinks", "hasVrcPlus", "iconFrame", "iconType",
    "iconUrl", "isEconomyCreator", "nameplateEffect", "profileEffect", "pronouns", "themeId",
    "themes", "userIcon", "backgroundGradientTop",
];

pub(super) fn is_me(s: &State) -> bool {
    !s.features.profile.id.is_empty() && s.features.profile.id == s.store.me()
}

pub(super) fn is_friend(s: &State) -> bool {
    let p = &s.features.profile;
    !is_me(s) && (s.store.roster.friends.contains_key(&p.id) || super::model::flag(&p.user, "isFriend"))
}

/// Starts over with `id`, or does nothing when it is already loaded.
pub(super) fn open(s: &mut State, id: &str, tx: &mut Tx) {
    if s.features.profile.id == id && s.features.profile.load != Load::Idle {
        return;
    }
    let old = std::mem::take(&mut s.features.profile);
    let (generation, tab) = (old.generation + 1, old.tab);
    let mut kept = keep::put_away(old);
    if let Some((slice, at, fresh)) = kept.take(id) {
        s.features.profile = Slice { generation, tab, kept, read: Some(at), ..slice };
        if fresh {
            facts::instance(s, false);
            lists::open_tab(s, tx);
        } else {
            fetch(s, false, tx);
        }
        return;
    }
    let user = s
        .store
        .roster
        .friends
        .get(id)
        .map(|friend| Value::Object((*friend.extra).clone()))
        .or_else(|| {
            let me = s.store.session.as_ref().filter(|me| me.user_id == id)?;
            Some(me.user.clone())
        })
        .unwrap_or_default();
    s.features.profile = Slice {
        id: id.to_owned(),
        generation,
        user,
        // The tab stays as it was, as people compare the same thing across people.
        tab,
        kept,
        ..Slice::default()
    };
    fetch(s, false, tx);
}

/// Asks the host again for everything, keeping what is on screen meanwhile.
pub(super) fn refresh(s: &mut State, tx: &mut Tx) {
    s.features.profile.generation += 1;
    s.features.profile.lists.forget();
    s.features.profile.history = Default::default();
    s.features.profile.activity = Default::default();
    s.features.profile.instance_location.clear();
    s.features.profile.busy = false;
    fetch(s, true, tx);
}

fn fetch(s: &mut State, force: bool, tx: &mut Tx) {
    s.features.profile.read = Some(std::time::Instant::now());
    if force || s.features.profile.load != Load::Ready {
        s.features.profile.load = Load::Loading;
    }
    let (id, me) = (s.features.profile.id.clone(), is_me(s));
    let friend = s.store.roster.friends.contains_key(&id);

    let target = id.clone();
    load(
        s,
        "app__vrchat_user_get",
        move |host| async move {
            body(host.get_user_via_cache(target, force || me, true, Some(friend)).await)
        },
        |s, result, tx| {
            let p = &mut s.features.profile;
            match result {
                Ok(user) => {
                    merge(&mut p.user, &user);
                    if !p.friend_status.is_null() {
                        let status = p.friend_status.clone();
                        super::actions::apply_friend_status(&mut p.user, &status);
                    }
                    overlay_appearance(p);
                    p.load = Load::Ready;
                    remember(s);
                    after_profile(s, tx);
                }
                // What was shown last time stays.
                Err(error) if p.load == Load::Ready => s.ui.toasts.error(error),
                Err(error) => p.load = Load::Failed(error),
            }
        },
    );
    let target = id.clone();
    load(
        s,
        "app__vrchat_user_profile_get",
        move |host| async move { body(host.vrchat_remote().user_profile(target, me).await) },
        |s, result, _tx| {
            if let Ok(appearance) = result {
                let p = &mut s.features.profile;
                p.appearance = appearance;
                overlay_appearance(p);
                // The icon can come with this answer, after the name.
                remember(s);
                facts::decorations(s);
            }
        },
    );
    if !me {
        let target = id.clone();
        load(
            s,
            "app__vrchat_friend_status_get",
            move |host| async move { body(host.vrchat_remote().friend_status(target).await) },
            |s, result, _tx| match result {
                Ok(status) => {
                    let p = &mut s.features.profile;
                    super::actions::apply_friend_status(&mut p.user, &status);
                    p.friend_status = status;
                }
                Err(error) => s.ui.toasts.error(error),
            },
        );
    }
    facts::fetch(s, force);
    if me {
        super::host::read(
            s,
            "app__vrchat_registry_group_order_get",
            move |_host| vrcx_0_host_desktop::vrchat_registry::get_group_order(&id).map_err(say),
            // No game on this machine only means there is no in-game order.
            |s, result, _tx| s.features.profile.group_order = result.unwrap_or_default(),
        );
    }
    load_prefs(s, tx);
}

/// Gives their "Recently viewed" entry the name and icon that arrived.
fn remember(s: &mut State) {
    let p = &s.features.profile;
    let name = super::model::first(&p.user, &["displayName", "username"]).to_owned();
    let (id, user) = (p.id.clone(), p.user.clone());
    crate::store::history::details(s, crate::entitydialog::Kind::User, &id, &name, &user);
}

pub(super) fn overlay_appearance(p: &mut Slice) {
    let fields: serde_json::Map<String, Value> = APPEARANCE
        .iter()
        .chain(&["backgroundGradientBottom"])
        .filter_map(|key| Some(((*key).to_owned(), p.appearance.get(key)?.clone())))
        .collect();
    merge(&mut p.user, &Value::Object(fields));
}

fn load_prefs(s: &mut State, _tx: &mut Tx) {
    super::host::read(
        s,
        "config_list_values",
        |host| prefs::all(host).map_err(say),
        |s, result, tx| match result {
            Ok(rows) => {
                s.features.profile.prefs = prefs::Prefs::from_rows(&rows);
                facts::decorations(s);
                lists::open_tab(s, tx);
            }
            Err(error) => {
                s.ui.toasts.error(error);
                lists::open_tab(s, tx);
            }
        },
    );
    facts::tab_counts(s, false);
    if is_me(s) {
        credits(s);
    }
}

/// VRChat changed something about you; your own profile follows.
pub(super) fn own_user_changed(s: &mut State, patch: &Value) {
    if !is_me(s) {
        return;
    }
    merge(&mut s.features.profile.user, patch);
    facts::instance(s, false);
    facts::home(s);
    facts::worn(s);
}

/// What can only be asked once the name and the avatar are known.
fn after_profile(s: &mut State, _tx: &mut Tx) {
    facts::stats(s);
    facts::decorations(s);
    facts::instance(s, false);
    facts::avatar_info(s);
    facts::home(s);
    facts::worn(s);
}

/// Where they are, as a location tag: the friend list is newer than the profile.
pub(super) fn location(s: &State) -> String {
    let p = &s.features.profile;
    if let Some(friend) = s.store.roster.friends.get(&p.id) {
        return match &friend.presence {
            Presence::InGame(Place::Instance(tag)) => tag.clone(),
            Presence::InGame(Place::Private) => "private".to_owned(),
            Presence::InGame(Place::Traveling) => "traveling".to_owned(),
            _ => String::new(),
        };
    }
    if is_me(s) {
        let me = s.store.session.as_ref().map(|session| &session.user);
        let tag = me.map_or("", |user| super::model::first(user, &["$locationTag", "location"]));
        if !tag.is_empty() {
            return tag.to_owned();
        }
    }
    super::model::text(&p.user, "location").to_owned()
}

pub(super) fn credits(s: &mut State) {
    let id = s.features.profile.id.clone();
    super::host::load(
        s,
        "app__vrchat_economy_balance_get",
        move |host| async move {
            super::host::body(host.vrchat_remote().economy_balance(id).await)
        },
        |s, result, _tx| {
            let Ok(answer) = result else { return };
            s.features.profile.credits = answer.get("balance").and_then(serde_json::Value::as_i64);
        },
    );
}

/// The friend list moved on: they may be somewhere else, with something new in
/// their feed.
pub(super) fn roster_changed(s: &mut State) {
    let p = &s.features.profile;
    let Some(rev) = s.store.roster.friends.get(&p.id).map(|friend| friend.rev) else { return };
    if rev == p.seen_rev {
        return;
    }
    s.features.profile.seen_rev = rev;
    facts::instance(s, false);
    if s.features.profile.feed.load == crate::store::Load::Ready {
        super::tab_history::fetch_feed(s);
    }
}

/// A new history row may name them; ask again when one does.
pub(super) fn history_moved(s: &mut State, payload: &serde_json::Value) {
    let p = &s.features.profile;
    if p.feed.load == crate::store::Load::Ready && payload.to_string().contains(&p.id) {
        super::tab_history::fetch_feed(s);
    }
}
