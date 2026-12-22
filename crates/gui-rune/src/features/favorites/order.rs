//! Putting a local group in order by hand.

use rune::{col, row, text, El, ScrollSpec, Tx};
use rune_kit::{IconButton, IconButtonVariant, Kit};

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

/// Moves one item to the place `to`.
pub fn place(s: &mut State, kind: Kind, id: &str, to: usize) {
    let Some((group, mut ids)) = current(s, kind) else { return };
    let Some(at) = ids.iter().position(|it| it == id) else { return };
    let to = to.min(ids.len() - 1);
    if at == to {
        return;
    }
    let moved = ids.remove(at);
    ids.insert(to, moved);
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
    let (moved, rest): (Vec<String>, Vec<String>) =
        ids.into_iter().partition(|id| chosen.contains(id));
    let ids = if top { [moved, rest].concat() } else { [rest, moved].concat() };
    save(s, kind, group, ids);
}

fn step(k: &Kit, key: String, up: bool, label: &str, run: impl Fn(&mut State) + 'static) -> El {
    let picture = if up { &icons::ARROW_UP } else { &icons::ARROW_DOWN };
    IconButton::new(picture)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.to_owned())
        .help(label.to_owned())
        .on_press(run)
        .build(k)
        .key(key)
}

pub fn view(k: &Kit, kind: Kind, items: &[Item]) -> El {
    let top = i18n::display("view.favorite.order.move_to_top");
    let up = i18n::t("ui.favorites.move_up", "Move up");
    let down = i18n::t("ui.favorites.move_down", "Move down");
    let bottom = i18n::display("view.favorite.order.move_to_bottom");
    let mut list = col().key("favorite-order").w_full().gap(2.0).px(8.0).pb(16.0).child(
        text(i18n::display("view.favorite.order.hint"))
            .font(k.ty.small)
            .color(k.c.text_muted)
            .wrap(),
    );
    let last = items.len().saturating_sub(1);
    for (at, item) in items.iter().enumerate() {
        let mut line = row().w_full().h(36.0).gap(4.0).items_center().child(
            text(item.title.clone())
                .font(k.ty.ui)
                .color(k.c.text_base)
                .truncate()
                .grow(1.0),
        );
        let steps: [(&str, bool, &str, usize); 4] = [
            ("top", true, &top, 0),
            ("up", true, &up, at.saturating_sub(1)),
            ("down", false, &down, at + 1),
            ("bottom", false, &bottom, last),
        ];
        for (name, upward, label, to) in steps {
            let id = item.id.clone();
            let key = format!("favorite-order-{name}-{}", item.id);
            line = line.child(step(k, key, upward, label, move |s| place(s, kind, &id, to)));
        }
        list = list.child(line);
    }
    col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(list)
}
