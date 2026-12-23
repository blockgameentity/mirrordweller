//! The people tables' menus: the toolbar's "Columns" button, a header's right
//! click, and the menu shape the pages share.

use rune::{El, el};
use rune_kit::{IconButton, IconButtonVariant, Kit, Menu};

use crate::i18n;
use crate::state::State;
use crate::ui::icons;
use crate::ui::table_layout::kit::Persisted;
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
