//! `TableColumnVisibilityMenu`, ported from
//! `src/components/data-table/TableColumnVisibilityMenu.tsx`.
//!
//! The toolbar's view menu opens a panel of table-layout actions — reset the
//! layout, lock the column order — and a checkbox per toggleable column.

use rune::tok::{radius, space, type_};
use rune::{El, col, el, row, spacer, text};

use crate::state::State;
use crate::theme::Palette;

/// The columns the feed table can hide, with the `table.feed.*` key each row
/// shows: every column but the expander, as `enableHiding` decides it.
#[must_use]
pub fn feed_toggleable() -> Vec<(&'static str, &'static str)> {
    crate::feedcolumnsdefs::toggleable(false)
}

/// Whether `column` is still shown, given the set of hidden ids.
#[must_use]
pub fn is_visible(hidden: &[String], column: &str) -> bool {
    !hidden.iter().any(|name| name == column)
}

/// `column.toggleVisibility(checked)`: a hidden column joins the hidden set, a
/// shown one leaves it. The expander can never be hidden.
#[must_use]
pub fn toggle(hidden: &[String], column: &str, visible: bool) -> Vec<String> {
    let mut next: Vec<String> = hidden.iter().filter(|name| *name != column).cloned().collect();
    if !visible && column != "expander" {
        next.push(column.to_owned());
    }
    next
}

/// The panel the view menu shows.
#[must_use]
pub fn panel(s: &State, p: &Palette) -> El {
    let hidden = &s.table_hidden_columns;
    let mut list = col()
        .key("table-columns-menu")
        .w(208.0)
        .padding(space::S1)
        .gap(1.0)
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(
            text(crate::i18n::display("table.label.table_layout"))
                .key("table-columns-layout-label")
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary)
                .padding(2.0),
        )
        .child(
            row()
                .key("table-columns-reset")
                .role("menuitem")
                .label(crate::i18n::display("table.action.reset_columns"))
                .focusable(true)
                .w_full()
                .h(28.0)
                .px(space::S2)
                .items_center()
                .radius(radius::SM)
                .on_press(|s: &mut State| s.table_hidden_columns.clear())
                .child(
                    text(crate::i18n::display("table.action.reset_columns"))
                        .font(type_::LABEL)
                        .color(p.theme.text),
                ),
        )
        .child(
            row()
                .key("table-columns-lock")
                .role("menuitem")
                .label(crate::i18n::display("table.label.lock_column_order"))
                .checked(s.table_column_order_locked)
                .focusable(true)
                .w_full()
                .h(28.0)
                .px(space::S2)
                .items_center()
                .radius(radius::SM)
                .on_press(|s: &mut State| s.table_column_order_locked = !s.table_column_order_locked)
                .child(
                    text(if s.table_column_order_locked {
                        "table.label.unlock_column_order"
                    } else {
                        "table.label.lock_column_order"
                    }
                    .to_owned())
                    .font(type_::LABEL)
                    .color(p.theme.text),
                ),
        )
        .child(
            el()
                .key("table-columns-separator")
                .w_full()
                .h(1.0)
                .fill(p.theme.separator),
        )
        .child(
            text(crate::i18n::display("table.label.columns"))
                .key("table-columns-label")
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary)
                .padding(2.0),
        );
    for (column, label) in feed_toggleable() {
        let shown = is_visible(hidden, column);
        list = list.child(
            row()
                .key(format!("table-column-{column}"))
                .role("menuitemcheckbox")
                .label(label.to_owned())
                .checked(shown)
                .focusable(true)
                .w_full()
                .h(28.0)
                .px(space::S2)
                .items_center()
                .gap(space::S2)
                .radius(radius::SM)
                .on_press(move |s: &mut State| {
                    let shown = is_visible(&s.table_hidden_columns, column);
                    s.table_hidden_columns = toggle(&s.table_hidden_columns, column, !shown);
                })
                .child(
                    el()
                        .key(format!("table-column-{column}-check"))
                        .size(12.0, 12.0)
                        .radius(2.0)
                        .fill(if shown { p.accent } else { p.theme.control_off }),
                )
                .child(
                    text(label.to_owned())
                        .font(type_::LABEL)
                        .color(p.theme.text),
                )
                .child(spacer()),
        );
    }
    list
}

/// The panel as a root overlay, so it can leave the toolbar's bounds.
#[must_use]
pub fn overlay(s: &State) -> Option<El> {
    if !s.table_columns_open {
        return None;
    }
    let p = crate::theme::palette_for(s.dark, &s.theme_color);
    Some(
        el()
            .key("table-columns-layer")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .child(panel(s, &p)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;

    #[test]
    fn the_expander_column_can_never_be_hidden() {
        let hidden = toggle(&[], "expander", false);
        assert!(hidden.is_empty());
        assert!(is_visible(&hidden, "expander"));
        // Every other column hides normally.
        let hidden = toggle(&[], "displayName", false);
        assert_eq!(hidden, vec!["displayName".to_owned()]);
        assert!(!is_visible(&hidden, "displayName"));
    }

    #[test]
    fn toggling_a_column_updates_the_hidden_set_once() {
        let hidden = toggle(&[], "meta", false);
        assert_eq!(hidden, vec!["meta".to_owned()]);
        // Hiding it again leaves a single entry, not a duplicate.
        let hidden = toggle(&hidden, "meta", false);
        assert_eq!(hidden, vec!["meta".to_owned()]);
        // Showing it removes it again.
        let hidden = toggle(&hidden, "meta", true);
        assert!(hidden.is_empty());
        assert!(is_visible(&hidden, "meta"));
    }

    #[test]
    fn the_panel_and_overlay_build() {
        let p = theme::palette(true);
        let mut state = crate::State::default();
        assert!(overlay(&state).is_none());
        let _ = panel(&state, &p);
        state.table_columns_open = true;
        state.table_column_order_locked = true;
        state.table_hidden_columns = vec!["secondary".to_owned()];
        assert!(overlay(&state).is_some());
        let _ = panel(&state, &p);
        for (column, _) in feed_toggleable() {
            let _ = is_visible(&state.table_hidden_columns, column);
        }
    }
}
