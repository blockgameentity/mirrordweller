//! The column menus: the toolbar's "Columns" button and a header's right click.

use rune::{El, Tx};
use rune_kit::{IconButton, IconButtonVariant, Kit, Menu, MenuItem, SortDir, context_menu};

use super::grid::{Layout, anchor, reset, save};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

pub fn menu(s: &State, key: String, trigger: El) -> Menu {
    let open = s.ui.is_open(&key);
    Menu::new(key).trigger(trigger).open(open).on_close(|s: &mut State| s.ui.open = None)
}

fn item<L: Layout>(label: String, act: impl Fn(&mut State, &mut Tx) + 'static) -> MenuItem {
    MenuItem::new(label).on_select_tx(move |s: &mut State, tx| {
        s.ui.open = None;
        L::keep_mut(s).header_menu = None;
        act(s, tx);
    })
}

fn toggle_column<L: Layout>(s: &mut State, id: &str) {
    let table = &mut L::keep_mut(s).table;
    let hidden = table.is_column_hidden(id);
    table.set_column_hidden(id, !hidden);
    save::<L>(s);
}

fn lock_item<L: Layout>(s: &State) -> MenuItem {
    let key = if L::keep(s).locked {
        "table.label.unlock_column_order"
    } else {
        "table.label.lock_column_order"
    };
    item::<L>(i18n::display(key), |s, _| {
        let keep = L::keep_mut(s);
        keep.locked = !keep.locked;
        save::<L>(s);
    })
}

fn reset_item<L: Layout>() -> MenuItem {
    item::<L>(i18n::display("table.action.reset_columns"), |s, _| reset::<L>(s))
}

fn column_items<L: Layout>(s: &State, mut menu: Menu) -> Menu {
    let table = &L::keep(s).table;
    for id in L::HIDEABLE {
        let shown = !table.is_column_hidden(id);
        menu = menu.item(
            MenuItem::new(L::label(id))
                .checked(shown)
                .on_select(move |s: &mut State| toggle_column::<L>(s, id)),
        );
    }
    menu
}

pub fn columns<L: Layout>(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let label = i18n::display("table.label.columns");
    let key = format!("{}-columns", L::NAME);
    let name = key.clone();
    let trigger = IconButton::new(&icons::SLIDERS_HORIZONTAL)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label.clone())
        .on_press(move |s: &mut State| s.ui.toggle(&name))
        .build(k)
        .key(format!("{key}-button"));
    let menu = menu(s, key, trigger)
        .item(reset_item::<L>())
        .item(lock_item::<L>(s))
        .separator()
        .group_label(label);
    column_items::<L>(s, menu).build(k, layer)
}

/// The column ids in the order they are drawn now.
fn order<L: Layout>(s: &State) -> Vec<String> {
    let mut order = L::keep(s).table.column_order().to_vec();
    for id in L::COLUMNS {
        if !order.iter().any(|known| known == id) {
            order.push((*id).to_owned());
        }
    }
    order
}

/// The nearest column that can trade places with `id` on that side.
fn neighbour<L: Layout>(s: &State, order: &[String], id: &str, step: isize) -> Option<usize> {
    let table = &L::keep(s).table;
    let mut at = order.iter().position(|known| known == id)? as isize;
    loop {
        at += step;
        let other = order.get(usize::try_from(at).ok()?)?;
        if other != "bulkSelect" && !table.is_column_hidden(other) {
            return Some(at as usize);
        }
    }
}

pub fn move_column<L: Layout>(s: &mut State, id: &str, step: isize) {
    let mut order = order::<L>(s);
    let Some(from) = order.iter().position(|known| known == id) else { return };
    let Some(to) = neighbour::<L>(s, &order, id, step) else { return };
    order.swap(from, to);
    L::keep_mut(s).table.set_column_order(order);
    save::<L>(s);
}

fn sort_by<L: Layout>(s: &mut State, id: &str, dir: Option<SortDir>) {
    let table = &mut L::keep_mut(s).table;
    match dir {
        Some(dir) => table.set_sort(id, dir),
        None => table.clear_sort(),
    }
    L::resorted(s);
    save::<L>(s);
}

pub fn header<L: Layout>(s: &State, k: &Kit, layer: &mut Vec<El>, sortable: &[&str]) -> El {
    let keep = L::keep(s);
    let press = keep.header_menu.as_ref().map(|(_, press)| *press);
    let id = keep.header_menu.as_ref().map(|(id, _)| id.clone()).unwrap_or_default();
    let mut menu = context_menu(
        format!("{}-header", L::NAME),
        anchor(format!("{}-header-anchor", L::NAME)),
        press,
    )
    .on_close(|s: &mut State| L::keep_mut(s).header_menu = None);
    if press.is_none() {
        return menu.build(k, layer);
    }
    if sortable.contains(&id.as_str()) {
        let sorted = keep.table.sort().filter(|(column, _)| *column == id).map(|(_, dir)| dir);
        for (key, dir) in [
            ("table.action.sort_ascending", SortDir::Ascending),
            ("table.action.sort_descending", SortDir::Descending),
        ] {
            let column = id.clone();
            menu = menu.item(
                item::<L>(i18n::display(key), move |s, _| sort_by::<L>(s, &column, Some(dir)))
                    .checked(sorted == Some(dir)),
            );
        }
        if sorted.is_some() {
            let column = id.clone();
            menu = menu.item(item::<L>(i18n::display("table.action.clear_sort"), move |s, _| {
                sort_by::<L>(s, &column, None);
            }));
        }
        menu = menu.separator();
    }
    if !keep.locked && id != "bulkSelect" {
        let order = order::<L>(s);
        for (key, step) in [("table.action.move_column_left", -1), ("table.action.move_column_right", 1)] {
            if neighbour::<L>(s, &order, &id, step).is_some() {
                let column = id.clone();
                menu = menu.item(item::<L>(i18n::display(key), move |s, _| {
                    move_column::<L>(s, &column, step);
                }));
            }
        }
    }
    if let Some(hideable) = L::HIDEABLE.iter().copied().find(|known| *known == id) {
        menu = menu.item(item::<L>(i18n::display("table.action.hide_column"), move |s, _| {
            toggle_column::<L>(s, hideable);
        }));
    }
    menu = menu.separator();
    column_items::<L>(s, menu)
        .separator()
        .item(lock_item::<L>(s))
        .item(reset_item::<L>())
        .build(k, layer)
}
