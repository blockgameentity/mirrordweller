//! The friends list: every friend under a heading, only the visible rows built.

use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use rune::{El, col};
use rune_kit::Kit;

use crate::ui::ScrollList as _;
use super::model::{Facts, Input, Row};
use crate::shell::slice::{self, Shell};
use crate::state::State;
use crate::store::Friend;

struct Listed {
    version: u64,
    rows: Vec<Row>,
    facts: Vec<Facts>,
    by_id: HashMap<String, usize>,
    me: Option<(Friend, Facts)>,
}

#[derive(PartialEq, Eq)]
struct CacheKey {
    sh_rev: u64,
    roster_rev: u64,
    roster_len: usize,
    favorites_rev: u64,
    favorites_len: (usize, usize, usize),
    session_fp: u64,
    query: String,
    only: Option<Vec<String>>,
    lang: &'static str,
}

type Cached = (u64, Option<(CacheKey, Rc<Listed>)>);

thread_local! {
    static CACHE: RefCell<Cached> = const { RefCell::new((0, None)) };
}

fn session_fingerprint(s: &State) -> u64 {
    let mut h = DefaultHasher::new();
    if let Some(session) = &s.store.session {
        session.user_id.hash(&mut h);
        session.display_name.hash(&mut h);
        session.user.get("status").and_then(serde_json::Value::as_str).hash(&mut h);
        session.user.get("statusDescription").and_then(serde_json::Value::as_str).hash(&mut h);
        session.user.get("$locationTag").and_then(serde_json::Value::as_str).hash(&mut h);
        session.user.get("location").and_then(serde_json::Value::as_str).hash(&mut h);
        session.user.get("travelingToLocation").and_then(serde_json::Value::as_str).hash(&mut h);
    }
    h.finish()
}

fn arrange(s: &State, sh: &Shell, only: Option<&[String]>, version: u64) -> Listed {
    let facts: Vec<Facts> =
        s.store.roster.friends.values().map(|friend| super::facts::of(friend, sh)).collect();
    let by_id = facts.iter().enumerate().map(|(i, f)| (f.id.clone(), i)).collect();
    let me = super::facts::myself(s, sh).map(|friend| {
        let mine = super::facts::of(&friend, sh);
        (friend, mine)
    });
    let favorites = super::facts::favorite_sets(s);
    let only: Option<HashSet<String>> = only.map(|keys| {
        favorites
            .iter()
            .filter(|set| keys.contains(&set.key))
            .flat_map(|set| set.ids.iter().cloned())
            .collect()
    });
    let query = s.side_panel_filter.text.trim().to_lowercase();
    let rows = super::model::build(&Input {
        people: &facts,
        me: me.as_ref().map(|(_, facts)| facts),
        prefs: &sh.prefs,
        open: &sh.sections,
        favorites: &favorites,
        my_location: &super::facts::game_location(s, sh),
        in_my_room: &super::facts::in_my_room(sh),
        query: &query,
        only: only.as_ref(),
    });
    Listed { version, rows, facts, by_id, me }
}

fn arrange_cached(s: &State, only: Option<&[String]>) -> Rc<Listed> {
    let sh_rev = slice::read(s, |sh| sh.rev);
    let roster_rev = s.store.roster.revision;
    let roster_len = s.store.roster.friends.len();
    let session_fp = session_fingerprint(s);
    let fav = &s.store.favorites;
    let favorites_rev = fav.revision;
    let favorites_len = (fav.friend_ids.len(), fav.local_friends.len(), fav.friends_by_group.len());
    let query_raw = s.side_panel_filter.text.trim();
    let lang = crate::i18n::language();

    CACHE.with_borrow_mut(|(next_ver, slot)| {
        if let Some((key, cached)) = slot {
            if key.sh_rev == sh_rev
                && key.roster_rev == roster_rev
                && key.roster_len == roster_len
                && key.favorites_rev == favorites_rev
                && key.favorites_len == favorites_len
                && key.session_fp == session_fp
                && key.lang == lang
                && key.query == query_raw
                && key.only.as_deref() == only
            {
                return Rc::clone(cached);
            }
        }
        *next_ver = next_ver.wrapping_add(1);
        let version = *next_ver;
        let listed = Rc::new(slice::read(s, |sh| arrange(s, sh, only, version)));
        *slot = Some((
            CacheKey {
                sh_rev,
                roster_rev,
                roster_len,
                favorites_rev,
                favorites_len,
                session_fp,
                query: query_raw.to_owned(),
                only: only.map(<[String]>::to_vec),
                lang,
            },
            Rc::clone(&listed),
        ));
        listed
    })
}

/// The list; `only` narrows it to those favourite groups (a collection tab).
pub fn list(s: &State, k: &Kit, only: Option<&[String]>) -> El {
    let listed = arrange_cached(s, only);
    let (keys, built, kit) = (Rc::clone(&listed), Rc::clone(&listed), k.clone());
    let count = listed.rows.len();
    let now = &s.features.now;
    let version = (
        listed.version,
        now.info.revision,
        s.store.closed.revision,
        s.ui.images.revision(),
        s.dark,
        s.zoom.to_bits(),
        now.prefs.reduce_effects,
        now.decorations.templates.len(),
        now.decorations.local.len(),
        now.decorations.recent.len(),
        crate::shell::sync::now_ms() / 60_000,
    );
    col()
        .key("friends-list")
        .w_full()
        .h_full()
        .scroll_list("friends-list")
        .child(
            col()
                .key("friends-rows")
                .w_full()
                .px(4.0)
                .pb(8.0)
                .growth(rune::GrowthSpec::default())
                .focus_group()
                .virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL)
                .virtual_rows(
                    count,
                    44.0,
                    move |_: &State, i| keys.rows.get(i).map_or_else(String::new, Row::key).into(),
                    move |s: &State, i| {
                        let Some(item) = built.rows.get(i) else { return rune::el() };
                        let who = match item {
                            Row::Friend { me: true, .. } => {
                                built.me.as_ref().map(|(friend, facts)| (friend, facts))
                            }
                            Row::Friend { id, .. } => {
                                let friend = s.store.roster.friends.get(id);
                                let facts = built.by_id.get(id).and_then(|&idx| built.facts.get(idx));
                                friend.zip(facts)
                            }
                            _ => None,
                        };
                        super::rows::build(s, &kit, item, who)
                    },
                )
                .virtual_rows_version((version, crate::i18n::moment::style())),
        )
}

/// Holds the card of the friend called `name` open, for the offline scenes.
pub(super) fn demo_hover(s: &mut State, name: &str) {
    let found = slice::read(s, |sh| {
        let listed = arrange(s, sh, None, 0);
        listed.rows.iter().find_map(|row| match row {
            Row::Friend { id, .. } if s.store.roster.friends.get(id)?.name == name => {
                Some((id.clone(), row.key()))
            }
            _ => None,
        })
    });
    let Some((id, key)) = found else { return };
    slice::edit_ui(s, |sh| sh.hover = Some(slice::Hover { id, key, next: None, seq: 0, open: true }));
}
