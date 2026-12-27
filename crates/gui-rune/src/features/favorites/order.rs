//! Putting a local group in order by hand.

use rune::{col, text, El, ScrollSpec, Tx};
use rune_kit::shell::SidebarRow;
use rune_kit::Kit;

use super::items::Item;
use super::model::{entity_kind, Src};
use crate::favorites::{Kind, SortValue};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

/// Only a local group, and only while nothing is being searched for.
#[must_use]
pub fn allowed(s: &State, kind: Kind) -> bool {
    let page = &s.features.favorites.pages[kind as usize];
    page.search.text.is_empty()
        && super::groups::selected(s, kind).is_some_and(|group| group.src == Src::Local)
}

pub fn toggle(s: &mut State, kind: Kind, _tx: &mut Tx) {
    let page = &mut s.features.favorites.pages[kind as usize];
    let ordering = !page.ordering;
    page.clear_selection();
    page.ordering = ordering;
    if ordering && s.features.favorites.prefs.sort[kind as usize] != SortValue::Custom {
        super::prefs::set_sort(s, kind, SortValue::Custom);
    }
}

#[must_use]
pub fn can_move_selection(s: &State, kind: Kind) -> bool {
    allowed(s, kind) && s.features.favorites.prefs.sort[kind as usize] == SortValue::Custom
}

fn save(s: &mut State, kind: Kind, group_key: String, ids: Vec<String>) {
    let group_id: i64 = group_key.parse().unwrap_or_default();
    s.features.favorites.local[kind as usize].custom.insert(group_key, ids.clone());
    s.backend.blocking(
        "app__favorite_local_reorder",
        move |host| {
            host.favorite_local_reorder(entity_kind(kind), group_id, ids)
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

/// The shown ids of the chosen group, in the order they are drawn.
fn current(s: &State, kind: Kind) -> Option<(String, Vec<String>)> {
    if !allowed(s, kind) {
        return None;
    }
    let group = super::groups::selected(s, kind)?;
    let ids = super::page::visible(s, kind).into_iter().map(|item| item.id).collect();
    Some((group.key, ids))
}

/// Puts the entry at `from` where the one at `to` is; false when nothing moves.
pub fn moved<T>(list: &mut Vec<T>, from: usize, to: usize) -> bool {
    if from >= list.len() || to >= list.len() || from == to {
        return false;
    }
    let entry = list.remove(from);
    list.insert(to, entry);
    true
}

/// `ids` with the `chosen` ones at one end, both parts in their old order.
#[must_use]
pub fn to_end(ids: Vec<String>, chosen: &[String], top: bool) -> Vec<String> {
    let (picked, rest): (Vec<String>, Vec<String>) =
        ids.into_iter().partition(|id| chosen.contains(id));
    if top {
        [picked, rest].concat()
    } else {
        [rest, picked].concat()
    }
}

/// Moves one item to the place `to`.
pub fn place(s: &mut State, kind: Kind, id: &str, to: usize) {
    let Some((group, mut ids)) = current(s, kind) else { return };
    let Some(at) = ids.iter().position(|it| it == id) else { return };
    let last = ids.len() - 1;
    if !moved(&mut ids, at, to.min(last)) {
        return;
    }
    save(s, kind, group, ids);
}

/// Moves every ticked item to one end, keeping their order.
pub fn move_selection(s: &mut State, kind: Kind, top: bool) {
    let Some((group, ids)) = current(s, kind) else { return };
    let items = super::page::visible(s, kind);
    let chosen: Vec<String> =
        super::select::ticked(s, kind, &items).into_iter().map(|item| item.id).collect();
    if chosen.is_empty() {
        return;
    }
    let ids = to_end(ids, &chosen, top);
    save(s, kind, group, ids);
}

/// Puts the item at `from` where the one at `to` is.
pub fn drop_at(s: &mut State, kind: Kind, from: usize, to: usize) {
    let id = super::page::visible(s, kind).get(from).map(|item| item.id.clone());
    if let Some(id) = id {
        place(s, kind, &id, to);
    }
}

pub fn view(s: &State, k: &Kit, kind: Kind, items: &[Item]) -> El {
    let mut list = col().key("favorite-order").w_full().px(8.0).pb(16.0).child(
        text(i18n::display("view.favorite.order.hint"))
            .font(crate::ui::small_print(k))
            .color(k.c.text_muted)
            .wrap()
            .pb(6.0),
    );
    let count = items.len();
    for (at, item) in items.iter().enumerate() {
        let menu_key = item.key.clone();
        let line = SidebarRow::new(item.title.clone())
            .icon(&icons::GRIP_VERTICAL)
            .height(36.0)
            .trailing(super::cards::more(k, kind, &item.key))
            .reorder(
                &s.features.favorites.pages[kind as usize].item_drag,
                at,
                count,
                move |s: &mut State| &mut s.features.favorites.pages[kind as usize].item_drag,
                move |s: &mut State, from, to| drop_at(s, kind, from, to),
            )
            .build(k)
            .key(format!("favorite-order-{}", item.id))
            .on_secondary_press(move |s: &mut State, press, _| {
                s.features.favorites.pages[kind as usize].menu = Some((menu_key.clone(), press));
            });
        list = list.child(line);
    }
    col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(list)
}
