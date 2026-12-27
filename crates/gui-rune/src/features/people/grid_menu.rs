//! The people tables' menus: the toolbar's "Columns" button, a header's right
//! click, and the menu shape the pages share.

use rune::{El, el};
use rune_kit::{IconButton, IconButtonVariant, Kit, Menu, MenuItem};

use crate::i18n;
use crate::state::State;
use crate::ui::icons;
use crate::ui::table_layout::kit::{self, Persisted};
use crate::ui::table_layout::menu as columns_menu;

pub fn menu(s: &State, key: String, trigger: El) -> Menu {
    let open = s.ui.is_open(&key);
    Menu::new(key).trigger(trigger).open(open).on_close(|s: &mut State| s.ui.open = None)
}

/// A right-click menu anchored where it was asked for.
pub fn anchor(key: String) -> El {
    el().key(key)
}

pub fn columns<T: Persisted>(of: T, s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let label = i18n::display("table.label.columns");
    let key = format!("{}-columns", of.name());
    let name = key.clone();
    let trigger = IconButton::new(&icons::SLIDERS_HORIZONTAL)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label)
        .on_press(move |s: &mut State| s.ui.toggle(&name))
        .build(k)
        .key(format!("{key}-button"));
    columns_menu::options(columns_menu::Kit(of), s, menu(s, key, trigger)).build(k, layer)
}

/// What a phone sorts its rows by; a table has the headers for that.
pub fn sorting<T: Persisted>(of: T, s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let label = i18n::display("dialog.previous_instances.label.sort_by");
    let key = format!("{}-sort", of.name());
    let name = key.clone();
    let trigger = IconButton::new(&icons::ARROW_UP_DOWN)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label.clone())
        .on_press(move |s: &mut State| s.ui.toggle(&name))
        .build(k)
        .key(format!("{key}-button"));
    let format = of.format();
    let sort = of.kept(s).layout().sort.or_else(|| format.default_sort.map(|(id, down)| (id.to_owned(), down)));
    let (column, down) = sort.unwrap_or_default();
    let mut menu = menu(s, key, trigger).group_label(label);
    for id in format.sortable.iter().copied() {
        menu = menu.item(MenuItem::new(of.sort_label(id)).key(id).checked(id == column).on_select(
            move |s: &mut State| {
                s.ui.open = None;
                kit::edit(of, s, |layout| layout.sort = Some((id.to_owned(), down)));
            },
        ));
    }
    menu = menu.separator();
    for (desc, words) in [(false, "table.action.sort_ascending"), (true, "table.action.sort_descending")] {
        let column = column.clone();
        menu = menu.item(MenuItem::new(i18n::display(words)).checked(down == desc).on_select(move |s: &mut State| {
            s.ui.open = None;
            kit::edit(of, s, |layout| layout.sort = Some((column.clone(), desc)));
        }));
    }
    menu.build(k, layer)
}
