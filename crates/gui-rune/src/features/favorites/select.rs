//! Ticking items, and what can be done to all the ticked ones.

use std::collections::BTreeSet;

use rune::Tx;
use vrcx_0_application::favorites::{
    FavoriteBulkRemoveInput, FavoriteBulkRemoveItem, FavoriteBulkRemoveItemState,
    FavoriteBulkRemoveSource,
};

use super::items::Item;
use super::model::{entity_kind, Src};
use crate::favorites::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

/// Ticks or unticks `key`; with shift, everything between it and the last one.
pub fn toggle(s: &mut State, kind: Kind, key: &str, tx: &mut Tx) {
    let range = tx.mods().shift;
    let order: Vec<String> = if range {
        super::page::visible(s, kind).into_iter().map(|item| item.key).collect()
    } else {
        Vec::new()
    };
    let page = &mut s.features.favorites.pages[kind as usize];
    let at = |wanted: &str| order.iter().position(|it| it == wanted);
    match (page.anchor.as_deref().and_then(at), at(key)) {
        (Some(from), Some(to)) => {
            let on = !page.selected.contains(key);
            for it in &order[from.min(to)..=from.max(to)] {
                if on {
                    page.selected.insert(it.clone());
                } else {
                    page.selected.remove(it);
                }
            }
        }
        _ => {
            if !page.selected.remove(key) {
                page.selected.insert(key.to_owned());
            }
        }
    }
    page.anchor = Some(key.to_owned());
}

/// The ticked items that are on the page.
#[must_use]
pub fn ticked(s: &State, kind: Kind, items: &[Item]) -> Vec<Item> {
    let selected = &s.features.favorites.pages[kind as usize].selected;
    items.iter().filter(|item| selected.contains(&item.key)).cloned().collect()
}

pub fn select_all(s: &mut State, kind: Kind) {
    let items = super::page::visible(s, kind);
    let page = &mut s.features.favorites.pages[kind as usize];
    let all = !items.is_empty() && items.iter().all(|item| page.selected.contains(&item.key));
    page.selected = if all {
        BTreeSet::new()
    } else {
        items.into_iter().map(|item| item.key).collect()
    };
}

pub fn clear(s: &mut State, kind: Kind) {
    s.features.favorites.pages[kind as usize].clear_selection();
}

pub fn copy_ids(s: &mut State, kind: Kind, tx: &mut Tx) {
    let items = super::page::visible(s, kind);
    let ids: Vec<String> = ticked(s, kind, &items).into_iter().map(|item| item.id).collect();
    if ids.is_empty() {
        return;
    }
    tx.copy(ids.join("\n"));
    let said = "view.favorite.success.copied_selected_favorite_ids";
    s.ui.toasts.success(i18n::display(said));
}

pub fn ask_remove(s: &mut State, kind: Kind) {
    let items = super::page::visible(s, kind);
    let chosen = ticked(s, kind, &items);
    if chosen.is_empty() {
        return;
    }
    let count = chosen.len().to_string();
    let owner = s.store.me().to_owned();
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display_with(
                "view.favorites.modal.delete_value_favorites",
                &[("value", &count)],
            ),
            i18n::display("view.favorites.modal.this_action_cannot_be_undone"),
            i18n::display("common.actions.delete"),
            move |s: &mut State, _| {
                if s.store.me() == owner {
                    remove(s, kind, &chosen);
                }
            },
        )
        .danger(),
    );
}

struct Removed {
    keys: Vec<String>,
    succeeded: u32,
    failed: u32,
}

fn remove(s: &mut State, kind: Kind, chosen: &[Item]) {
    let items = chosen
        .iter()
        .filter(|item| item.src != Src::History)
        .map(|item| {
            let local = item.src == Src::Local;
            FavoriteBulkRemoveItem {
                key: item.key.clone(),
                source: if local {
                    FavoriteBulkRemoveSource::Local
                } else {
                    FavoriteBulkRemoveSource::Remote
                },
                entity_id: item.id.clone(),
                group_id: local.then(|| item.group_key.parse().unwrap_or_default()),
            }
        })
        .collect();
    let input = FavoriteBulkRemoveInput { kind: entity_kind(kind), items };
    s.backend.call(
        "app__favorites_remove_selection",
        move |host| async move {
            let result = host
                .remove_favorite_selection(input)
                .await
                .map_err(|error| error.to_string())?;
            let keys = result
                .items
                .iter()
                .filter(|item| matches!(item.state, FavoriteBulkRemoveItemState::Removed))
                .map(|item| item.key.clone())
                .collect();
            Ok::<_, String>(Removed {
                keys,
                succeeded: result.succeeded as u32,
                failed: result.failed as u32,
            })
        },
        move |s, result: Result<Removed, String>, _| {
            match result {
                Ok(removed) => {
                    let page = &mut s.features.favorites.pages[kind as usize];
                    for key in &removed.keys {
                        page.selected.remove(key);
                    }
                    if removed.failed == 0 {
                        let said = "view.favorite.success.selected_favorites_removed";
                        s.ui.toasts.success(i18n::display(said));
                    } else {
                        s.ui.toasts.error(i18n::display_with(
                            "view.favorites.dynamic.removed_value_value_failed",
                            &[
                                ("value", &removed.succeeded.to_string()),
                                ("value2", &removed.failed.to_string()),
                            ],
                        ));
                    }
                }
                Err(error) => s.ui.toasts.error(error),
            }
            super::data::load_local(s, kind);
        },
    );
}
