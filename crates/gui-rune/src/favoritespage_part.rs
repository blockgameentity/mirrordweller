use super::*;

/// A toolbar action: the `ghost sm` button the web build's toolbars use.
pub(super) fn action(p: &Palette, key: &str, label: &str) -> El {
    crate::widgets::button(
        p,
        key,
        label,
        crate::widgets::ButtonVariant::Ghost,
        crate::widgets::ButtonSize::Sm,
    )
    .focusable(true)
}

/// The group rail: `All` plus each group the rows belong to.
pub(super) fn rail(s: &State, p: &Palette, rows: &[FavoriteRow]) -> El {
    let mut list = row().key("favorites-groups").w_full().gap(space::S1).items_center();
    let mut entries = vec!["*".to_owned()];
    entries.extend(group_rail(rows));
    for group in entries {
        let active = s.favorite_group == group;
        let label = if group == "*" {
            crate::i18n::display("common.filter.all")
        } else {
            group.clone()
        };
        let value = group.clone();
        list = list.child(
            crate::widgets::button(
                p,
                &format!("favorite-group-{group}"),
                &label,
                if active {
                    crate::widgets::ButtonVariant::Secondary
                } else {
                    crate::widgets::ButtonVariant::Ghost
                },
                crate::widgets::ButtonSize::Sm,
            )
            .checked(active)
            .focusable(true)
            .on_press(move |s: &mut State| {
                s.favorite_group = value.clone();
                s.favorite_selected.clear();
            }),
        );
    }
    list
}

/// `FavoritesSelectionBar`: the floating selection pill — how many are
/// selected, then select-all, the bulk actions and the round clear button, as
/// `SelectionActionBar` lays them out. The rail's "select all" sets every id in
/// the current view; the rest act on the selection.
pub(super) fn selection_bar(s: &State, p: &Palette, visible: &[FavoriteRow]) -> Option<El> {
    if s.favorite_selected.is_empty() {
        return None;
    }
    let all_selected = !visible.is_empty()
        && visible
            .iter()
            .all(|row| s.favorite_selected.iter().any(|id| id == &row.id));
    let select_all_label = if all_selected {
        "view.favorite.deselect_all"
    } else {
        "view.favorite.select_all"
    };
    let ids: Vec<String> = visible.iter().map(|row| row.id.clone()).collect();
    let mut actions = vec![
        crate::widgets::button(
            p,
            "favorites-selection-copy-ids",
            "view.favorite.action.copy_ids",
            crate::widgets::ButtonVariant::Ghost,
            crate::widgets::ButtonSize::Sm,
        ),
        crate::widgets::button(
            p,
            "favorites-selection-move",
            "view.favorite.action.move",
            crate::widgets::ButtonVariant::Ghost,
            crate::widgets::ButtonSize::Sm,
        ),
        crate::widgets::button(
            p,
            "favorites-selection-unfavorite",
            "view.favorite.bulk_unfavorite",
            crate::widgets::ButtonVariant::Destructive,
            crate::widgets::ButtonSize::Sm,
        )
        .on_press(|s: &mut State| {
            let selected = std::mem::take(&mut s.favorite_selected);
            s.favorite_rows
                .retain(|row| !selected.iter().any(|id| id == &row.id));
        }),
    ];
    actions.truncate(3);
    // The pill's select-all toggle and the round clear button are two distinct
    // hits, exactly as `SelectionActionBar` lays them out.
    let select_all = crate::widgets::button(
        p,
        "favorites-selection-select-all",
        select_all_label,
        crate::widgets::ButtonVariant::Ghost,
        crate::widgets::ButtonSize::Sm,
    )
    .on_press(move |s: &mut State| {
        if all_selected {
            s.favorite_selected.clear();
        } else {
            let mut next = s.favorite_selected.clone();
            for id in &ids {
                if !next.iter().any(|existing| existing == id) {
                    next.push(id.clone());
                }
            }
            s.favorite_selected = next;
        }
    });
    let bar = crate::widgets::selection_action_bar(
        p,
        "favorites-selection",
        &crate::i18n::plural("view.favorite.selection.count", s.favorite_selected.len()),
        select_all,
        actions,
    );
    Some(
        col()
            .key("favorites-selection-bar")
            .w_full()
            .items_center()
            .child(bar)
            .child(
                crate::widgets::button(
                    p,
                    "favorites-selection-clear",
                    "common.actions.clear",
                    crate::widgets::ButtonVariant::Ghost,
                    crate::widgets::ButtonSize::Xs,
                )
                .on_press(|s: &mut State| s.favorite_selected.clear()),
            ),
    )
}

/// The page body for `kind`.
#[must_use]
pub fn page(s: &State, p: &Palette, kind: Kind) -> Vec<El> {
    let rows = visible_rows(s, kind);
    let mut out = vec![toolbar(s, p, kind), rail(s, p, &s.favorite_rows)];
    if let Some(bar) = selection_bar(s, p, &rows) {
        out.push(bar);
    }
    if rows.is_empty() {
        // The web build names the missing kind in the empty state's title and
        // description, from `empty_state.favorite_*`.
        let key = kind.key();
        out.push(crate::page_scaffold::empty_state(
            "favorites-empty",
            p,
            crate::page_scaffold::EmptyVariant::Page,
            &format!("empty_state.favorite_{key}_title"),
            &format!("empty_state.favorite_{key}_description"),
            None,
        ));
        return out;
    }
    let config = favorites::density_config(kind, Some(&s.favorite_density));
    let column_width = if config.layout() == "cover" {
        config.grid_min_width().max(220.0)
    } else {
        f32::INFINITY
    };
    let mut list = if config.layout() == "cover" {
        row().key("favorite-rows").w_full().gap(config.grid_gap()).items_center()
    } else {
        col().key("favorite-rows").w_full().gap(1.0)
    };
    for row_entry in &rows {
        list = list.child(card(s, p, row_entry, config, column_width));
    }
    out.push(list);
    out
}

#[cfg(test)]
#[path = "favoritespage_tests.rs"]
mod tests;
