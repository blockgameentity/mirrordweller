//! The column names, and the menus: the toolbar's "Columns" button and a
//! header's right click.

use rune::El;
use rune_kit::{IconButton, IconButtonVariant, Kit, Menu};

use super::Tab;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;
use crate::ui::table_layout::menu as columns_menu;

#[must_use]
pub fn label(tab: Tab, id: &str) -> String {
    i18n::display(match (tab, id) {
        (Tab::Logs, "created") => "dialog.group_member_moderation.created_at",
        (Tab::Logs, "type") => "dialog.group_member_moderation.type",
        (Tab::Logs, "actor") => "dialog.group_member_moderation.display_name",
        (_, "description") => "dialog.group_member_moderation.description",
        (_, "data") => "dialog.group_member_moderation.data",
        (_, "select") => "common.actions.select",
        (_, "user") => "dialog.group.label.user",
        (_, "status") => "dialog.group.label.status",
        (_, "date") => "dialog.group.label.date",
        (_, "actions") => "dialog.group.label.actions",
        _ => "dialog.group_member_moderation.roles",
    })
}

/// The toolbar's button.
pub fn button(s: &State, k: &Kit, layer: &mut Vec<El>, tab: Tab) -> El {
    let name = i18n::display("table.label.columns");
    let key = "moderation-columns";
    let trigger = IconButton::new(&icons::SLIDERS_HORIZONTAL)
        .variant(IconButtonVariant::GhostMuted)
        .label(name.clone())
        .help(name)
        .on_press(move |s: &mut State| s.ui.toggle(key))
        .build(k)
        .key("moderation-columns-button");
    let menu = Menu::new(key)
        .trigger(trigger)
        .open(s.ui.is_open(key))
        .on_close(|s: &mut State| s.ui.open = None);
    columns_menu::options(columns_menu::Kit(tab), s, menu).build(k, layer)
}

/// The menu of the header that was right-clicked, if one was.
pub fn header(s: &State, k: &Kit, layer: &mut Vec<El>, tab: Tab) -> El {
    columns_menu::kit_header(tab, s).build(k, layer)
}
