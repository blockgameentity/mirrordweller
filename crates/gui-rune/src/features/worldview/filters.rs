//! The row above the rooms: a switch, a menu of filters, a refresh and a pin.

use std::collections::BTreeMap;

use rune::{El, row, spacer};
use rune_kit::{Kit, Menu, MenuItem};

use super::instances_model::{Row, languages};
use crate::ui::flags::{language_name, language_picture};
use super::model::World;
use crate::i18n;
use crate::shell::{pin_world_rooms, unpin_world_rooms, world_rooms_pinned};
use crate::state::State;
use crate::ui::{icon_button, icons};

const MENU: &str = "world-room-filters";

fn flip(list: &mut Vec<String>, value: &str) {
    match list.iter().position(|item| item == value) {
        Some(at) => {
            list.remove(at);
        }
        None => list.push(value.to_owned()),
    }
}

/// The languages heard in the listed rooms, most common first.
fn heard(s: &State, listed: &[Row]) -> Vec<String> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for room in listed {
        for code in languages(room, s.features.worldview.rooms.details.get(&room.location)) {
            *counts.entry(code).or_default() += 1;
        }
    }
    let mut codes: Vec<(String, usize)> = counts.into_iter().collect();
    codes.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    codes.into_iter().map(|(code, _)| code).collect()
}

/// The switch most people come for, then everything else as pictures on the same line.
pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>, world: &World, listed: &[Row]) -> El {
    let with_friends = s.features.worldview.rooms.filters.with_friends;
    let friends = i18n::display("dialog.world.instances.filter_with_friends");
    let refresh = i18n::display("common.actions.refresh");
    row()
        .key("world-room-bar")
        .w_full()
        .gap(2.0)
        .items_center()
        .child(crate::ui::chip(k, "world-with-friends", &friends, with_friends, |s, _| {
            let filters = &mut s.features.worldview.rooms.filters;
            filters.with_friends = !filters.with_friends;
        }))
        .child(spacer())
        .child(tag_menu(s, k, layer, listed))
        .child(icon_button(k, "world-rooms-refresh", &icons::REFRESH_CW, &refresh, false, |s, _| {
            s.features.worldview.rooms.asked.clear();
            super::load::refresh(s);
            super::instance_data::load(s);
        }))
        .child(pin(s, k, world))
}

/// Keeps this world's rooms as a tab of the side panel, or stops.
fn pin(s: &State, k: &Kit, world: &World) -> El {
    let pinned = world_rooms_pinned(s, &world.id);
    let label = i18n::display(if pinned {
        "dialog.world.instances.unpin_from_sidebar"
    } else {
        "dialog.world.instances.pin_to_sidebar"
    });
    let (id, name) = (world.id.clone(), world.name.clone());
    let picture = if pinned { &icons::PIN_OFF } else { &icons::PIN };
    icon_button(k, "world-pin", picture, &label, pinned, move |s, _| {
        let said = if pinned {
            unpin_world_rooms(s, &id);
            "dialog.world.instances.unpinned_from_sidebar"
        } else {
            pin_world_rooms(s, &id, &name);
            "dialog.world.instances.pinned_to_sidebar"
        };
        s.ui.toasts.success(i18n::display(said));
    })
}

fn tag_menu(s: &State, k: &Kit, layer: &mut Vec<El>, listed: &[Row]) -> El {
    let rooms = &s.features.worldview.rooms;
    let filters = &rooms.filters;
    let count = usize::from(filters.hide_unavailable) + usize::from(!filters.category.is_empty()) + filters.vibes.len() + filters.languages.len();
    let label = i18n::t("ui.worldview.filters", "Filters");
    let label = if count == 0 { label } else { format!("{label} ({count})") };
    let trigger = icon_button(k, "world-room-filters-button", &icons::LIST_FILTER, &label, count > 0, |s, _| s.ui.toggle(MENU));
    let mut menu = Menu::new(MENU.to_owned())
        .trigger(trigger)
        .open(s.ui.is_open(MENU))
        .on_close(|s: &mut State| s.ui.open = None);
    menu = menu
        .item(
            MenuItem::new(i18n::display("dialog.world.instances.filter_hide_unavailable"))
                .checked(filters.hide_unavailable)
                .on_select_tx(|s: &mut State, _| {
                    let filters = &mut s.features.worldview.rooms.filters;
                    filters.hide_unavailable = !filters.hide_unavailable;
                }),
        )
        .separator()
        .group_label(i18n::display("dialog.new_instance.category"));
    let all = std::iter::once((String::new(), i18n::display("dialog.world.instances.filter_category_all")));
    for (id, name) in all.chain(rooms.categories.iter().cloned()) {
        let on = filters.category == id;
        menu = menu.item(
            MenuItem::new(name)
                .checked(on)
                .on_select_tx(move |s: &mut State, _| s.features.worldview.rooms.filters.category = id.clone()),
        );
    }
    if !rooms.vibes.is_empty() {
        menu = menu.separator().group_label(i18n::display("dialog.new_instance.vibes"));
        for (id, name) in rooms.vibes.clone() {
            let on = filters.vibes.contains(&id);
            menu = menu.item(
                MenuItem::new(name)
                    .checked(on)
                    .on_select_tx(move |s: &mut State, _| flip(&mut s.features.worldview.rooms.filters.vibes, &id)),
            );
        }
    }
    let codes = heard(s, listed);
    if !codes.is_empty() {
        menu = menu.separator().group_label(i18n::display("dialog.user.label.languages"));
        for code in codes {
            let on = filters.languages.contains(&code);
            let mut item = MenuItem::new(language_name(&code));
            if let Some(flag) = language_picture(k, &code) {
                item = item.lead(flag);
            }
            menu = menu.item(
                item.checked(on)
                    .on_select_tx(move |s: &mut State, _| {
                        flip(&mut s.features.worldview.rooms.filters.languages, &code);
                    }),
            );
        }
    }
    if count > 0 {
        menu = menu.separator().item(
            MenuItem::new(i18n::display("dialog.world.instances.filter_clear")).on_select_tx(|s: &mut State, _| {
                s.ui.open = None;
                let filters = &mut s.features.worldview.rooms.filters;
                filters.hide_unavailable = false;
                filters.category.clear();
                filters.vibes.clear();
                filters.languages.clear();
            }),
        );
    }
    menu.build(k, layer)
}
