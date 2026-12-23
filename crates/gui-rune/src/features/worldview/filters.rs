//! The row above the rooms: two switches, a menu of tags and a refresh.

use std::collections::BTreeMap;

use rune::{El, row};
use rune_kit::{Kit, Menu, MenuItem};

use super::instances_model::{Row, languages};
use super::widgets::small;
use crate::i18n;
use crate::state::State;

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

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>, listed: &[Row]) -> El {
    let filters = &s.features.worldview.rooms.filters;
    let mut bar = row().key("world-room-bar").w_full().flex_wrap().gap(4.0).items_center();
    bar = bar.child(crate::ui::chip(
        k,
        "world-with-friends",
        &i18n::display("dialog.world.instances.filter_with_friends"),
        filters.with_friends,
        |s, _| {
            let filters = &mut s.features.worldview.rooms.filters;
            filters.with_friends = !filters.with_friends;
        },
    ));
    bar = bar.child(crate::ui::chip(
        k,
        "world-hide-unavailable",
        &i18n::display("dialog.world.instances.filter_hide_unavailable"),
        filters.hide_unavailable,
        |s, _| {
            let filters = &mut s.features.worldview.rooms.filters;
            filters.hide_unavailable = !filters.hide_unavailable;
        },
    ));
    bar = bar.child(tag_menu(s, k, layer, listed));
    bar.child(small(k, "world-rooms-refresh", i18n::display("common.actions.refresh"), |s, _| {
        let rooms = &mut s.features.worldview.rooms;
        rooms.asked.clear();
        super::load::refresh(s);
        super::instance_data::load(s);
    }))
}

fn tag_menu(s: &State, k: &Kit, layer: &mut Vec<El>, listed: &[Row]) -> El {
    let rooms = &s.features.worldview.rooms;
    let filters = &rooms.filters;
    let count = usize::from(!filters.category.is_empty()) + filters.vibes.len() + filters.languages.len();
    let label = i18n::t("ui.worldview.filters", "Filters");
    let label = if count == 0 { label } else { format!("{label} ({count})") };
    let trigger = small(k, "world-room-filters-button", label, |s, _| s.ui.toggle(MENU));
    let mut menu = Menu::new(MENU.to_owned())
        .trigger(trigger)
        .open(s.ui.is_open(MENU))
        .on_close(|s: &mut State| s.ui.open = None);
    menu = menu.group_label(i18n::display("dialog.new_instance.category"));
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
            let name = crate::trust::language_display_name(&code);
            menu = menu.item(
                MenuItem::new(name)
                    .checked(on)
                    .on_select_tx(move |s: &mut State, _| {
                        flip(&mut s.features.worldview.rooms.filters.languages, &code);
                    }),
            );
        }
    }
    if filters.tagged() {
        menu = menu.separator().item(
            MenuItem::new(i18n::display("dialog.world.instances.filter_clear")).on_select_tx(|s: &mut State, _| {
                s.ui.open = None;
                let filters = &mut s.features.worldview.rooms.filters;
                filters.category.clear();
                filters.vibes.clear();
                filters.languages.clear();
            }),
        );
    }
    menu.build(k, layer)
}
