//! What can be done with a visit in the list, from its "…" button or a right-click.

use rune::{El, PointerPress, Tx, el};
use rune_kit::{Kit, MenuItem, context_menu};

use super::super::visit::actions;
use super::{ask_delete, list, model::Visit};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;

/// Opens the menu under the pointer that pressed the button.
pub fn open_here(s: &mut State, tx: &mut Tx, visit: Visit) {
    let at = tx.press_point().map_or(PointerPress { x: 240.0, y: 160.0 }, |point| point.window());
    open_at(s, visit, at);
}

pub fn open_at(s: &mut State, visit: Visit, at: PointerPress) {
    actions::ensure(s, &visit.location);
    s.features.worlds.visited.menu = Some((visit, at));
}

/// The open menu's anchor, to place in the page.
pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> Option<El> {
    let page = &s.features.worlds.visited;
    let (visit, at) = page.menu.as_ref()?;
    let close = |s: &mut State| s.features.worlds.visited.menu = None;
    let mut menu =
        context_menu("visit-row-menu", el().key("visit-row-anchor").size(0.0, 0.0), Some(*at)).on_close(close);
    let world = parse_location(&visit.location).world_id;
    if world.starts_with("wrld_") {
        let name = list::world_name(s, visit);
        let view = MenuItem::new(i18n::t("ui.dock.view_world", "View world")).icon(&icons::GLOBE);
        menu = menu.item(view.on_select_tx(move |s: &mut State, tx| {
            close(s);
            crate::shell::inspect(s, Kind::World, &world, &name, tx);
        }));
    }
    let room = actions::items(s, &visit.location);
    if !room.is_empty() {
        menu = menu.separator();
        for item in room {
            menu = menu.item(item);
        }
    }
    let gone = visit.clone();
    let delete = MenuItem::new(i18n::display("common.actions.delete"))
        .key("visit-delete")
        .icon(&icons::TRASH2)
        .danger(true)
        .disabled(visit.location.is_empty() || page.load == Load::Loading)
        .on_select(move |s: &mut State| {
            close(s);
            ask_delete(s, gone.clone());
        });
    Some(menu.separator().item(delete).build(k, layer))
}
