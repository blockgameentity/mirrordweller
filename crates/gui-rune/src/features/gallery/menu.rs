//! The menu on one picture or item.

use rune::{El, PointerPress, el};
use rune_kit::{Kit, MenuItem, context_menu};

use super::state::{Menu, Place};
use super::{actions, stock, viewer};
use crate::gallery::Tab;
use crate::i18n::{self, display};
use crate::inventory::Source;
use crate::state::State;
use crate::ui::icons;

/// `at` is the right click; without it the menu sits by the "more" button.
pub fn open(s: &mut State, id: &str, at: Option<PointerPress>) {
    let at = at.unwrap_or_else(|| {
        let [x, y] = s.features.gallery.pointer;
        PointerPress { x, y }
    });
    s.features.gallery.menu = Some(Menu { id: id.to_owned(), at });
}

fn item(label: String, act: impl Fn(&mut State) + 'static) -> MenuItem {
    MenuItem::new(label).on_select(move |s: &mut State| {
        s.features.gallery.menu = None;
        s.ui.open = None;
        act(s);
    })
}

pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(open) = &s.features.gallery.menu else { return };
    let Some(place) = super::state::place(s, s.route) else { return };
    let Some(target) = s.features.gallery.item(place, &open.id) else { return };
    let id = open.id.clone();
    let shown = target.clone();
    let mut menu = context_menu("gallery-menu", el().size(0.0, 0.0), Some(open.at))
        .on_close(|s: &mut State| s.features.gallery.menu = None)
        .item(item(display("common.actions.open"), move |s| viewer::open(s, place, &shown)).icon(&icons::MAXIMIZE2));
    let delete = {
        let id = id.clone();
        item(i18n::t("common.actions.delete", "Delete"), move |s| {
            actions::confirm_delete(s, place, id.clone());
        }).icon(&icons::TRASH2)
    };
    match place {
        Place::Files(Tab::Prints) => {
            let favorite = s.features.gallery.favorites.ids.contains(&id);
            let target = id.clone();
            menu = menu.item(item(
                display(if favorite {
                    "view.tools.prints_favorites.unfavorite"
                } else {
                    "view.tools.prints_favorites.favorite"
                }),
                move |s| actions::set_favorite(s, vec![target.clone()], !favorite),
            ).icon(if favorite { &icons::STAR_OFF } else { &icons::STAR }));
            let blocked = actions::delete_block(s, Tab::Prints, &id);
            menu = menu.separator().item(delete.disabled(blocked.is_some()));
        }
        Place::Files(tab) => {
            let used = actions::is_current(s, tab, &id);
            let target = id.clone();
            let label = if tab == Tab::Icons {
                i18n::t("ui.gallery.use_icon", "Use as profile icon")
            } else {
                i18n::t("ui.gallery.use_banner", "Use as profile banner")
            };
            let use_it = item(label, move |s| actions::use_picture(s, tab, &target))
                .icon(if tab == Tab::Icons { &icons::CIRCLE_USER } else { &icons::IMAGE })
                .disabled(used || actions::is_locked(s, tab, &id));
            let delete = if used {
                MenuItem::new(display("view.tools.gallery_selection.delete_locked_in_use"))
                    .icon(&icons::TRASH2)
                    .disabled(true)
            } else {
                delete
            };
            menu = menu.item(use_it).separator().item(delete);
        }
        Place::Stock(..) => match place.stock_tab().map(|tab| tab.source) {
            Some(Source::File) => menu = menu.separator().item(delete),
            Some(Source::Inventory) => {
                let archived = stock::is_archived(&target.raw);
                let target = id.clone();
                menu = menu.item(item(
                    if archived {
                        i18n::display("dialog.inventory.unarchive")
                    } else {
                        i18n::display("dialog.inventory.archive")
                    },
                    move |s| stock::set_archived(s, place, target.clone(), !archived),
                ).icon(&icons::ARCHIVE));
            }
            _ => {}
        },
    }
    menu.build(k, layer);
}
