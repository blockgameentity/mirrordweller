//! Turning the store's friends, the dwell registry and the signed-in user into
//! the facts the list sorts and draws.

use std::collections::{BTreeMap, HashSet};

use serde_json::{Map, Value};

use super::model::{Facts, FavoriteSet, Kind};
use crate::shell::slice::Shell;
use crate::state::State;
use crate::store::{Friend, Place, Presence};

fn text<'a>(map: &'a Map<String, Value>, key: &str) -> &'a str {
    map.get(key).and_then(Value::as_str).unwrap_or_default()
}

#[must_use]
pub fn of(friend: &Friend, sh: &Shell) -> Facts {
    let kind = match friend.presence {
        Presence::InGame(_) => Kind::Online,
        Presence::Website => Kind::Website,
        Presence::Offline => Kind::Offline,
    };
    let mut location = match &friend.presence {
        // Somebody leaving is not listed with the others where they were.
        _ if friend.leaving => String::new(),
        Presence::InGame(Place::Instance(tag)) => tag.clone(),
        Presence::InGame(Place::Private) => "private".to_owned(),
        Presence::InGame(Place::Traveling) => "traveling".to_owned(),
        _ => String::new(),
    };
    let dwell = sh.dwell.get(&friend.id);
    let mut kind = kind;
    // The local game log knows better than the API where someone is.
    if let Some((seen, _, true)) = dwell {
        if crate::location::is_real_instance(seen) {
            location.clone_from(seen);
            kind = Kind::Online;
        }
    }
    let since_ms = match dwell {
        Some((_, since, _)) if location == "traveling" => *since,
        _ => crate::shell::arrivals::since(sh, &friend.id, &location),
    };
    Facts {
        id: friend.id.clone(),
        lower: friend.name.to_lowercase(),
        username: text(&friend.extra, "username").to_lowercase(),
        status: friend.status.clone(),
        kind,
        location,
        destination: text(&friend.extra, "travelingToLocation").to_owned(),
        since_ms,
        last_login: text(&friend.extra, "last_login").to_owned(),
        last_activity: text(&friend.extra, "last_activity").to_owned(),
        last_seen: sh.last_seen.get(&friend.id).cloned().unwrap_or_default(),
    }
}

/// The location the game says the user is in.
#[must_use]
pub fn game_location(s: &State, sh: &Shell) -> String {
    if !s.store.connection.game_running {
        return String::new();
    }
    sh.live
        .players
        .pointer("/context/location")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// Who the game saw in the user's instance.
#[must_use]
pub fn in_my_room(sh: &Shell) -> HashSet<String> {
    sh.live
        .players
        .get("players")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|player| player.get("userId").and_then(Value::as_str))
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether the answer to a status change still says more than the session: it
/// does until the session user moves on from what it was then.
fn still_newer(sh: &Shell, session_user_rev: u64) -> bool {
    sh.self_extra.is_object() && sh.self_base_rev == session_user_rev
}

fn newest<'a>(sh: &'a Shell, session: &'a crate::store::Session) -> (&'a Value, bool) {
    if still_newer(sh, session.user_rev) {
        (&sh.self_extra, true)
    } else {
        (&session.user, false)
    }
}

/// Forgets the answer once a newer session update has arrived.
pub fn expire_self_copy(sh: &mut Shell, session_user_rev: u64) -> bool {
    if sh.self_extra.is_object() && !still_newer(sh, session_user_rev) {
        sh.self_extra = Value::Null;
        sh.self_extra_rev = sh.self_extra_rev.wrapping_add(1);
        return true;
    }
    false
}

/// The signed-in user drawn like a friend.
#[must_use]
pub fn myself(s: &State, sh: &Shell) -> Option<Friend> {
    use std::cell::RefCell;

    struct CachedMyself {
        user_id: String,
        display_name: String,
        game_running: bool,
        mine: String,
        used_extra: bool,
        user_rev: u64,
        self_extra_rev: u64,
        /// Only populated when `user_rev == 0` (synthetic test/demo sessions).
        fallback_user: Option<Value>,
        friend: Friend,
    }

    thread_local! {
        static CACHE: RefCell<Option<CachedMyself>> = const { RefCell::new(None) };
    }

    let session = s.store.session.as_ref()?;
    let (user, used_extra) = newest(sh, session);
    let mine = game_location(s, sh);
    let game_running = s.store.connection.game_running;
    let fast_rev = session.user_rev != 0;
    CACHE.with(|cell| {
        let mut slot = cell.borrow_mut();
        if let Some(entry) = slot.as_ref() {
            let user_same = if used_extra {
                entry.used_extra && entry.self_extra_rev == sh.self_extra_rev
            } else if fast_rev {
                !entry.used_extra && entry.user_rev == session.user_rev
            } else {
                !entry.used_extra
                    && entry.user_rev == 0
                    && entry.fallback_user.as_ref() == Some(user)
            };
            if user_same
                && entry.user_id == session.user_id
                && entry.display_name == session.display_name
                && entry.game_running == game_running
                && entry.mine == mine
            {
                return Some(entry.friend.clone());
            }
        }
        let mut friend = Friend::from_values(&session.user_id, user, None);
        if friend.name == session.user_id {
            friend.name.clone_from(&session.display_name);
        }
        let api = user.get("location").and_then(Value::as_str).unwrap_or_default();
        let tag = if mine.is_empty() { api } else { &mine };
        friend.presence = if crate::location::is_real_instance(tag) {
            Presence::InGame(Place::Instance(tag.to_owned()))
        } else {
            match tag {
                "private" => Presence::InGame(Place::Private),
                "traveling" => Presence::InGame(Place::Traveling),
                _ if game_running => Presence::InGame(Place::Unknown),
                _ => Presence::Website,
            }
        };
        *slot = Some(CachedMyself {
            user_id: session.user_id.clone(),
            display_name: session.display_name.clone(),
            game_running,
            mine,
            used_extra,
            user_rev: session.user_rev,
            self_extra_rev: sh.self_extra_rev,
            fallback_user: (!used_extra && !fast_rev).then(|| user.clone()),
            friend: friend.clone(),
        });
        Some(friend)
    })
}

/// VRChat's favourite groups, then the local ones.
#[must_use]
pub fn favorite_sets(s: &State) -> Vec<FavoriteSet> {
    let favorites = &s.store.favorites;
    let by_group: &BTreeMap<String, Vec<String>> = &favorites.friends_by_group;
    let mut sets: Vec<FavoriteSet> = favorites
        .friend_groups
        .iter()
        .filter(|group| !group.key.is_empty())
        .map(|group| FavoriteSet {
            key: group.key.clone(),
            label: [&group.display_name, &group.name, &group.key]
                .into_iter()
                .find(|label| !label.is_empty())
                .cloned()
                .unwrap_or_default(),
            ids: by_group.get(&group.key).cloned().unwrap_or_default(),
        })
        .collect();
    sets.sort_by_key(|set| set.label.to_lowercase());
    sets.extend(favorites.local_friends.iter().map(|(name, ids)| FavoriteSet {
        key: format!("local:{name}"),
        label: name.clone(),
        ids: ids.clone(),
    }));
    // Before the groups arrive every favourite still counts.
    if sets.is_empty() && !favorites.friend_ids.is_empty() {
        sets.push(FavoriteSet {
            key: "all".to_owned(),
            label: crate::i18n::display("side_panel.favorite"),
            ids: favorites.friend_ids.clone(),
        });
    }
    sets
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_newer_session_update_replaces_the_status_answer() {
        let before_session = crate::store::Session {
            user: json!({ "status": "active" }),
            user_rev: 10,
            ..Default::default()
        };
        let answer = json!({ "status": "busy" });
        let mut sh = Shell {
            self_extra: answer.clone(),
            self_base_rev: 10,
            self_extra_rev: 1,
            ..Shell::default()
        };
        assert_eq!(newest(&sh, &before_session).0, &answer);

        let later_session = crate::store::Session {
            user: json!({ "status": "join me" }),
            user_rev: 11,
            ..Default::default()
        };
        assert_eq!(newest(&sh, &later_session).0, &later_session.user);

        assert!(expire_self_copy(&mut sh, later_session.user_rev));
        assert!(sh.self_extra.is_null());
    }
}
