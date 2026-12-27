//! What the table remembers: sort, hidden columns, order and widths, stored
//! under the web table's key and in its shape.

use rune::El;
use rune_kit::{IconButton, IconButtonVariant, Kit, Menu};

use crate::i18n::display;
use crate::state::State;
use crate::ui::icons;
use crate::ui::table_layout::Format;
use crate::ui::table_layout::kit::{self, Kept, Persisted};
use crate::ui::table_layout::menu as columns_menu;

pub const STORAGE: &str = "vrcx-0:table:playerList";
pub const ROLES: &str = "groupRoles";
pub const MUTUALS: &str = "mutualFriends";
pub const LINKS: &str = "bioLink";

pub const COLUMNS: [&str; 12] = [
    "avatar", "timer", "displayName", "mutualFriends", "rank", "groupRoles", "status", "icon",
    "platform", "language", "bioLink", "note",
];
pub const SORTABLE: [&str; 6] = ["mutualFriends", "groupRoles", "timer", "displayName", "rank", "platform"];

const FORMAT: Format = Format {
    columns: &COLUMNS,
    // The name stays, and the mutual column has its own button.
    hideable: &[
        "avatar", "timer", "rank", "groupRoles", "status", "icon", "platform", "language",
        "bioLink", "note",
    ],
    sortable: &SORTABLE,
    default_sort: Some(("timer", true)),
    default_hidden: &[ROLES],
    all_visibility: true,
    ..Format::DEFAULT
};

#[derive(Debug, Clone, Copy, Default)]
pub struct Players;

pub type Keep = Kept<Players>;

impl Persisted for Players {
    fn name(self) -> &'static str {
        "players"
    }

    fn storage(self) -> String {
        STORAGE.to_owned()
    }

    fn format(self) -> &'static Format {
        &FORMAT
    }

    fn label(self, id: &str) -> String {
        label(id)
    }

    fn kept(self, s: &State) -> &Keep {
        &s.features.now.players.layout
    }

    fn kept_mut(self, s: &mut State) -> &mut Keep {
        &mut s.features.now.players.layout
    }

    // Showing the group roles column asks for the roles.
    fn resorted(self, s: &mut State) {
        super::groups::members(s);
    }

    fn edited(self, s: &mut State) {
        super::groups::members(s);
    }
}

pub fn label(id: &str) -> String {
    display(&format!("table.playerList.{id}"))
}

#[cfg(test)]
pub fn encode(keep: &Keep) -> String {
    keep.layout().write(&FORMAT, None)
}

/// Takes the stored layout the first time it arrives.
pub fn apply(s: &mut State, raw: Option<&str>) {
    kit::apply(Players, s, raw);
}

/// Writes the layout if it changed. Nothing is written before it was read.
pub fn save(s: &mut State) {
    kit::save(Players, s);
}

/// The toolbar's "Columns" button.
pub fn columns_button(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let label = display("table.label.columns");
    let trigger = IconButton::new(&icons::SLIDERS_HORIZONTAL)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label)
        .on_press(|s: &mut State| s.ui.toggle("players-columns"))
        .build(k)
        .key("players-columns-button");
    let menu = Menu::new("players-columns")
        .trigger(trigger)
        .open(s.ui.is_open("players-columns"))
        .on_close(|s: &mut State| s.ui.open = None);
    columns_menu::options(columns_menu::Kit(Players), s, menu).build(k, layer)
}

/// The same choices and the column's own, on a header's right click.
pub fn header_menu(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    columns_menu::kit_header(Players, s).build(k, layer)
}
