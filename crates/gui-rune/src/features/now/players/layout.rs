//! What the table remembers: sort, hidden columns, order and widths, stored
//! under the web table's key and in its shape.

use std::fmt;

use rune::{El, PointerPress};
use rune_kit::{IconButton, IconButtonVariant, Kit, Menu, MenuItem, SortDir, TableState, context_menu};
use serde_json::{Map, Value, json};

use crate::i18n::display;
use crate::state::State;
use crate::ui::icons;

pub const STORAGE: &str = "vrcx-0:table:playerList";
pub const ROLES: &str = "groupRoles";
pub const MUTUALS: &str = "mutualFriends";

pub const COLUMNS: [&str; 12] = [
    "avatar", "timer", "displayName", "mutualFriends", "rank", "groupRoles", "status", "icon",
    "platform", "language", "bioLink", "note",
];
pub const SORTABLE: [&str; 6] = ["mutualFriends", "groupRoles", "timer", "displayName", "rank", "platform"];

/// The name stays, and the mutual column has its own button.
fn hideable(id: &str) -> bool {
    id != "displayName" && id != MUTUALS
}

pub struct Keep {
    pub table: TableState,
    pub locked: bool,
    /// What was last read or written; empty until the layout was read.
    saved: String,
}

impl Default for Keep {
    fn default() -> Self {
        let mut table = TableState::new().key("players-table");
        table.set_sort("timer", SortDir::Descending);
        table.set_column_hidden(ROLES, true);
        Self { table, locked: false, saved: String::new() }
    }
}

// `rune-kit`'s table state can be neither cloned nor printed.
impl Clone for Keep {
    fn clone(&self) -> Self {
        let mut copy = Self::default();
        match self.table.sort() {
            Some((column, dir)) => copy.table.set_sort(column, dir),
            None => copy.table.clear_sort(),
        }
        copy.table.set_column_order(self.table.column_order().to_vec());
        for column in COLUMNS {
            copy.table.set_column_hidden(column, self.table.is_column_hidden(column));
            if let Some(width) = self.table.column_width(column) {
                copy.table.set_column_width(column, width);
            }
        }
        copy.locked = self.locked;
        copy.saved.clone_from(&self.saved);
        copy
    }
}

impl fmt::Debug for Keep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Keep")
    }
}

pub fn label(id: &str) -> String {
    display(&format!("table.playerList.{id}"))
}

pub fn encode(keep: &Keep) -> String {
    let table = &keep.table;
    let sorting: Vec<Value> = table
        .sort()
        .map(|(id, dir)| json!({ "id": id, "desc": dir == SortDir::Descending }))
        .into_iter()
        .collect();
    let visibility: Map<String, Value> = COLUMNS
        .iter()
        .filter(|id| hideable(id))
        .map(|id| ((*id).to_owned(), Value::Bool(!table.is_column_hidden(id))))
        .collect();
    let sizing: Map<String, Value> = COLUMNS
        .iter()
        .filter_map(|id| table.column_width(id).map(|w| ((*id).to_owned(), json!(w.round()))))
        .collect();
    json!({
        "sorting": sorting,
        "columnVisibility": visibility,
        "columnOrder": table.column_order(),
        "columnSizing": sizing,
        "columnOrderLocked": keep.locked,
    })
    .to_string()
}

/// Takes the stored layout the first time it arrives.
pub fn apply(s: &mut State, raw: Option<&str>) {
    let keep = &mut s.features.now.players.layout;
    if !keep.saved.is_empty() {
        return;
    }
    let stored: Value = raw.and_then(|raw| serde_json::from_str(raw).ok()).unwrap_or_default();
    let table = &mut keep.table;
    if let Some(sort) = stored.pointer("/sorting/0") {
        let id = sort.get("id").and_then(Value::as_str).unwrap_or_default();
        if SORTABLE.contains(&id) {
            let desc = sort.get("desc").and_then(Value::as_bool) == Some(true);
            table.set_sort(id, if desc { SortDir::Descending } else { SortDir::Ascending });
        }
    }
    for id in COLUMNS.iter().filter(|id| hideable(id)) {
        if let Some(shown) = stored.pointer(&format!("/columnVisibility/{id}")).and_then(Value::as_bool) {
            table.set_column_hidden(*id, !shown);
        }
    }
    if let Some(order) = stored.get("columnOrder").and_then(Value::as_array) {
        table.set_column_order(
            order.iter().filter_map(Value::as_str).filter(|id| COLUMNS.contains(id)).map(str::to_owned),
        );
    }
    for id in COLUMNS {
        if let Some(width) = stored.pointer(&format!("/columnSizing/{id}")).and_then(Value::as_f64) {
            table.set_column_width(id, width as f32);
        }
    }
    keep.locked = stored.get("columnOrderLocked").and_then(Value::as_bool) == Some(true);
    keep.saved = encode(keep);
    super::groups::members(s);
}

/// Writes the layout if it changed. Nothing is written before it was read.
pub fn save(s: &mut State) {
    let keep = &mut s.features.now.players.layout;
    if keep.saved.is_empty() {
        return;
    }
    let now = encode(keep);
    if now == keep.saved {
        return;
    }
    keep.saved.clone_from(&now);
    s.backend.blocking(
        "now_players_layout_save",
        move |host| {
            host.storage_set(STORAGE.to_owned(), now);
            Ok::<_, String>(())
        },
        |s, result, _| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

fn reset(s: &mut State) {
    let table = &mut s.features.now.players.layout.table;
    table.reset_column_order();
    for id in COLUMNS {
        table.set_column_hidden(id, id == ROLES);
        table.reset_column_width(id);
    }
    save(s);
}

fn item(label: String, act: impl Fn(&mut State) + 'static) -> MenuItem {
    MenuItem::new(label).on_select(move |s: &mut State| {
        s.ui.open = None;
        s.features.now.players.menu = None;
        act(s);
    })
}

fn fill(s: &State, menu: Menu) -> Menu {
    let keep = &s.features.now.players.layout;
    let lock = if keep.locked { "table.label.unlock_column_order" } else { "table.label.lock_column_order" };
    let mut menu = menu
        .item(item(display("table.action.reset_columns"), reset))
        .item(item(display(lock), |s| {
            s.features.now.players.layout.locked = !s.features.now.players.layout.locked;
            save(s);
        }))
        .separator()
        .group_label(display("table.label.columns"));
    for id in COLUMNS.into_iter().filter(|id| hideable(id)) {
        let shown = !keep.table.is_column_hidden(id);
        menu = menu.item(MenuItem::new(label(id)).checked(shown).on_select(move |s: &mut State| {
            let table = &mut s.features.now.players.layout.table;
            let hidden = table.is_column_hidden(id);
            table.set_column_hidden(id, !hidden);
            save(s);
            super::groups::members(s);
        }));
    }
    menu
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
    fill(s, menu).build(k, layer)
}

/// The same choices on a header's right click.
pub fn header_menu(s: &State, k: &Kit, layer: &mut Vec<El>) -> Option<El> {
    let press: PointerPress = s.features.now.players.menu.as_ref()?.1;
    let anchor = rune::el().key("players-header-anchor");
    let menu = context_menu("players-header-menu", anchor, Some(press))
        .on_close(|s: &mut State| s.features.now.players.menu = None);
    Some(fill(s, menu).build(k, layer))
}
