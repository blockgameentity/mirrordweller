//! The column menu: a header's right click, and the list of columns with the
//! lock and the reset. The caller owns the menu's trigger and closing.

use rune::{Tx, el};
use rune_kit::{Menu, MenuItem, context_menu};

use super::kit::{self, Persisted};
use super::{Format, Layout};
use crate::i18n;
use crate::state::State;

/// The table a menu works on.
pub trait Columns: Copy + 'static {
    fn format(self) -> &'static Format;
    fn label(self, id: &str) -> String;
    /// What is on screen now.
    fn layout(self, s: &State) -> Layout;
    /// Changes the layout and keeps it.
    fn edit(self, s: &mut State, change: impl FnOnce(&mut Layout));
    /// Closes the header menu.
    fn close(self, s: &mut State);
    /// Whether this column sorts at the moment.
    fn sorts(self, _: &State, id: &str) -> bool {
        self.format().sortable.contains(&id)
    }
}

/// A [`Persisted`] table as the menu sees it.
#[derive(Debug, Clone, Copy)]
pub struct Kit<T>(pub T);

impl<T: Persisted> Columns for Kit<T> {
    fn format(self) -> &'static Format {
        self.0.format()
    }

    fn label(self, id: &str) -> String {
        self.0.label(id)
    }

    fn layout(self, s: &State) -> Layout {
        self.0.kept(s).layout()
    }

    fn edit(self, s: &mut State, change: impl FnOnce(&mut Layout)) {
        kit::edit(self.0, s, change);
    }

    fn close(self, s: &mut State) {
        self.0.kept_mut(s).header_menu = None;
    }

    fn sorts(self, s: &State, id: &str) -> bool {
        self.0.sorts(s, id)
    }
}

/// An entry that closes the menu and changes the layout.
fn entry<C: Columns>(of: C, label: &str, change: impl Fn(&mut Layout) + 'static) -> MenuItem {
    MenuItem::new(i18n::display(label)).on_select_tx(move |s: &mut State, _: &mut Tx| {
        of.close(s);
        s.ui.open = None;
        of.edit(s, |layout| change(layout));
    })
}

/// A check for every column that can be hidden, as they are ordered.
pub fn checklist<C: Columns>(of: C, s: &State, mut menu: Menu) -> Menu {
    let (format, layout) = (of.format(), of.layout(s));
    let shown = layout.visible(format).len();
    for id in layout.whole_order(format) {
        let Some(id) = format.hideable.iter().copied().find(|known| *known == id) else {
            continue;
        };
        let on = !layout.is_hidden(id);
        menu = menu.item(
            MenuItem::new(of.label(id))
                .key(id)
                .checked(on)
                .disabled(on && shown == 1)
                .on_select_tx(move |s: &mut State, _| {
                    of.close(s);
                    of.edit(s, |layout| layout.toggle(format, id));
                }),
        );
    }
    menu
}

pub fn lock<C: Columns>(of: C, s: &State, menu: Menu) -> Menu {
    if !of.format().lockable {
        return menu;
    }
    let locked = of.layout(s).locked;
    let label = if locked {
        "table.label.unlock_column_order"
    } else {
        "table.label.lock_column_order"
    };
    menu.item(entry(of, label, |layout| layout.locked = !layout.locked).checked(locked))
}

pub fn reset<C: Columns>(of: C, menu: Menu) -> Menu {
    let format = of.format();
    menu.item(entry(of, "table.action.reset_columns", move |layout| layout.reset(format)))
}

/// The column list under its label, then the lock and the reset.
pub fn options<C: Columns>(of: C, s: &State, menu: Menu) -> Menu {
    let menu = menu.group_label(i18n::display("table.label.columns"));
    let menu = checklist(of, s, menu).separator();
    reset(of, lock(of, s, menu))
}

/// What a header's right click offers for the column `id`.
pub fn header<C: Columns>(of: C, s: &State, mut menu: Menu, id: &str) -> Menu {
    let (format, layout) = (of.format(), of.layout(s));
    let Some(column) = format.columns.iter().copied().find(|known| *known == id) else {
        return options(of, s, menu);
    };
    if of.sorts(s, column) {
        for (label, desc) in [("table.action.sort_ascending", false), ("table.action.sort_descending", true)] {
            let on = layout.sort.as_ref().is_some_and(|(it, down)| it == column && *down == desc);
            menu = menu.item(
                entry(of, label, move |layout| layout.sort = Some((column.to_owned(), desc)))
                    .checked(on),
            );
        }
        // Cleared is the order the table starts in.
        let start = Layout::fresh(format).sort;
        let cleared = layout.sort == start;
        menu = menu
            .item(
                entry(of, "table.action.clear_sort", move |layout| layout.sort.clone_from(&start))
                    .disabled(cleared),
            )
            .separator();
    }
    for (label, step) in [("table.action.move_column_left", -1), ("table.action.move_column_right", 1)] {
        let stuck = layout.locked || layout.neighbour(format, column, step).is_none();
        menu = menu.item(
            entry(of, label, move |layout| layout.shift(format, column, step)).disabled(stuck),
        );
    }
    if format.hideable.contains(&column) {
        let last = layout.visible(format).len() == 1;
        menu = menu.item(
            entry(of, "table.action.hide_column", move |layout| layout.toggle(format, column))
                .disabled(last),
        );
    }
    options(of, s, menu.separator())
}

/// The header menu of a `rune-kit` table, open where it was asked for.
pub fn kit_header<T: Persisted>(of: T, s: &State) -> Menu {
    let kept = of.kept(s);
    let press = kept.header_menu.as_ref().map(|(_, press)| *press);
    let anchor = el().key(format!("{}-header-anchor", of.name()));
    let menu = context_menu(format!("{}-header", of.name()), anchor, press)
        .on_close(move |s: &mut State| Kit(of).close(s));
    match &kept.header_menu {
        Some((id, _)) => header(Kit(of), s, menu, id),
        None => menu,
    }
}
