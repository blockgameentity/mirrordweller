//! The built list, kept until something it shows changes.

use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use super::model::Segment;
use super::rows::{Across, Built, Item, build_all};
use crate::i18n;
use crate::state::State as App;

#[derive(PartialEq, Eq)]
struct CacheKey {
    sh_rev: u64,
    roster_rev: u64,
    roster_len: usize,
    favorites_fp: u64,
    live_fp: u64,
    arrivals_rev: u64,
    arrivals_len: usize,
    session_fp: u64,
    info_rev: u64,
    info_lens: (usize, usize),
    prefs_fp: u64,
    collapsed_fp: u64,
    segment: Segment,
    across: (usize, usize),
    lang: &'static str,
    search: String,
}

thread_local! {
    static PLACES_CACHE: RefCell<(u64, Option<(CacheKey, Built)>)> = const { RefCell::new((0, None)) };
}

fn fingerprint_key(s: &App, across: Across) -> CacheKey {
    let sh_rev = crate::shell::rev(s);
    let roster_rev = s.store.roster.revision;
    let roster_len = s.store.roster.friends.len();

    let fav = &s.store.favorites;
    let favorites_fp = {
        let mut h = DefaultHasher::new();
        fav.run_id.hash(&mut h);
        fav.revision.hash(&mut h);
        fav.friend_ids.len().hash(&mut h);
        fav.friend_groups.len().hash(&mut h);
        fav.friends_by_group.len().hash(&mut h);
        fav.local_friends.len().hash(&mut h);
        h.finish()
    };

    let now = &s.features.now;
    let live_fp = {
        let mut h = DefaultHasher::new();
        now.live.revision.hash(&mut h);
        now.live.game_running.hash(&mut h);
        now.live.location.hash(&mut h);
        now.live.destination.hash(&mut h);
        now.live.world_name.hash(&mut h);
        now.live.log_location.hash(&mut h);
        now.live.observed.len().hash(&mut h);
        now.live.times.len().hash(&mut h);
        h.finish()
    };

    let session_fp = {
        let mut h = DefaultHasher::new();
        if let Some(session) = &s.store.session {
            session.user_id.hash(&mut h);
            session.user.get("$locationTag").and_then(serde_json::Value::as_str).hash(&mut h);
            session.user.get("location").and_then(serde_json::Value::as_str).hash(&mut h);
            session.user.get("travelingToLocation").and_then(serde_json::Value::as_str).hash(&mut h);
        }
        h.finish()
    };

    let prefs_fp = {
        let mut h = DefaultHasher::new();
        now.prefs.worlds_view.hash(&mut h);
        now.prefs.same_instance_in_online.hash(&mut h);
        now.prefs.favorites_in_online.hash(&mut h);
        now.prefs.divide_by_group.hash(&mut h);
        now.prefs.sidebar_groups.hash(&mut h);
        now.prefs.group_order.hash(&mut h);
        now.prefs.sorts.hash(&mut h);
        h.finish()
    };

    let mut collapsed_fp = (now.places.collapsed.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    for key in &now.places.collapsed {
        let mut ch = DefaultHasher::new();
        key.hash(&mut ch);
        collapsed_fp ^= ch.finish();
    }

    CacheKey {
        sh_rev,
        roster_rev,
        roster_len,
        favorites_fp,
        live_fp,
        arrivals_rev: now.arrivals.revision,
        arrivals_len: now.arrivals.known.len(),
        session_fp,
        info_rev: now.info.revision,
        info_lens: (now.info.worlds.len(), now.info.last_seen.len()),
        prefs_fp,
        collapsed_fp,
        segment: now.places.segment,
        across: (across.places, across.people),
        lang: i18n::language(),
        search: now.places.search.text.clone(),
    }
}

fn cached(s: &App) -> Built {
    let across = Across::of(s);
    let key = fingerprint_key(s, across);
    PLACES_CACHE.with(|cell| {
        let mut guard = cell.borrow_mut();
        if let Some((prev_key, built)) = guard.1.as_ref() {
            if *prev_key == key {
                return built.clone();
            }
        }
        guard.0 = guard.0.wrapping_add(1);
        let version = guard.0;
        let built = build_all(s, across, version);
        guard.1 = Some((key, built.clone()));
        built
    })
}

/// Everything the list shows plus segment counts and cache version in a single lookup.
pub fn cached_view(s: &App) -> (Rc<Vec<Item>>, [usize; 6], u64) {
    let built = cached(s);
    (built.items, built.counts, built.version)
}

/// Everything the list shows, in order.
#[cfg(test)]
pub fn items(s: &App) -> Vec<Item> {
    (*cached(s).items).clone()
}
