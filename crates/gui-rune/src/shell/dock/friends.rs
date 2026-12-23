//! The friends list: every friend under a heading, only the visible rows built.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use rune::{El, ScrollSpec, col};
use rune_kit::Kit;

use super::model::{Facts, Input, Row};
use crate::shell::slice::{self, Shell};
use crate::state::State;
use crate::store::Friend;

struct Listed {
    rows: Vec<Row>,
    facts: Vec<Facts>,
    by_id: HashMap<String, usize>,
    me: Option<(Friend, Facts)>,
}

fn arrange(s: &State, sh: &Shell, only: Option<&[String]>) -> Listed {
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
    Listed { rows, facts, by_id, me }
}

/// The list; `only` narrows it to those favourite groups (a collection tab).
pub fn list(s: &State, k: &Kit, only: Option<&[String]>) -> El {
    let listed = Rc::new(slice::read(s, |sh| arrange(s, sh, only)));
    let (keys, built, kit) = (Rc::clone(&listed), Rc::clone(&listed), k.clone());
    let count = listed.rows.len();
    col()
        .key("friends-list")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(col().key("friends-rows").w_full().px(4.0).pb(8.0).growth(rune::GrowthSpec::default()).focus_group().virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL).virtual_rows(
            count,
            44.0,
            move |_: &State, i| keys.rows.get(i).map_or_else(String::new, Row::key).into(),
            move |s: &State, i| {
                let Some(item) = built.rows.get(i) else { return rune::el() };
                let mine = matches!(item, Row::Friend { me: true, .. });
                super::rows::build(s, &kit, item, |id| {
                    if mine {
                        return built.me.clone();
                    }
                    let friend = s.store.roster.friends.get(id)?.clone();
                    let facts = built.facts.get(*built.by_id.get(id)?)?.clone();
                    Some((friend, facts))
                })
            },
        ))
}

/// Holds the card of the friend called `name` open, for the offline scenes.
pub(super) fn demo_hover(s: &mut State, name: &str) {
    let found = slice::read(s, |sh| {
        let listed = arrange(s, sh, None);
        listed.rows.iter().find_map(|row| match row {
            Row::Friend { id, .. } if s.store.roster.friends.get(id)?.name == name => {
                Some((id.clone(), row.key()))
            }
            _ => None,
        })
    });
    let Some((id, key)) = found else { return };
    slice::edit(s, |sh| sh.hover = Some(slice::Hover { id, key, seq: 0, open: true }));
}
