//! The toolbar above a page, and the bar of actions on ticked items.

use rune::{row, text, El, TextEdit, Tx};
use rune_kit::{
    Button, ButtonVariant, IconButton, IconButtonVariant, Kit, Menu, MenuItem, Select,
    SelectAppearance, TextInput,
};

use super::items::Item;
use super::model::{GroupView, Src};
use super::{order, select, transfer};
use crate::favorites::{Density, Kind, SortValue, DENSITY_OPTIONS};
use crate::i18n;
use crate::state::State;
use crate::ui::{filter_bar, icons};

fn say(key: &str) -> String {
    i18n::display(key)
}

fn sort_label(sort: SortValue) -> String {
    say(match sort {
        SortValue::Name => "view.search.avatar.sort_name",
        SortValue::Date => "view.favorite.label.sort_by_date",
        SortValue::Players => "view.favorite.label.sort_by_players",
        SortValue::Custom => "view.favorite.label.sort_by_custom",
    })
}

fn search(s: &State, k: &Kit, kind: Kind) -> El {
    let page = &s.features.favorites.pages[kind as usize];
    let placeholder = match kind {
        Kind::Avatar => "view.favorite.avatars.search",
        Kind::World if page.by_tag => "view.favorite.worlds.search_tags",
        Kind::World => "view.favorite.worlds.search",
        Kind::Friend => "common.actions.search",
    };
    let mut input = TextInput::new(&page.search)
        .placeholder(say(placeholder))
        .width(None)
        .leading_icon(&icons::SEARCH)
        .on_change(move |s: &mut State, tx| {
            let page = &mut s.features.favorites.pages[kind as usize];
            page.clear_selection();
            page.ordering = false;
            if page.query().is_some() {
                super::synced(s, tx);
            }
        });
    if !page.search.text.is_empty() {
        input = input.clear_button();
    }
    let input = input
        .on_edit(move |s: &mut State| -> &mut TextEdit {
            &mut s.features.favorites.pages[kind as usize].search
        })
        .build(k)
        .key("favorites-search");
    crate::ui::search_box(input, 160.0)
}

fn sort(s: &State, k: &Kit, layer: &mut Vec<El>, kind: Kind) -> El {
    let offered: Vec<SortValue> =
        [SortValue::Name, SortValue::Date, SortValue::Players, SortValue::Custom]
            .into_iter()
            .filter(|sort| sort.allowed_for(kind))
            .collect();
    let labels: Vec<String> = offered.iter().copied().map(sort_label).collect();
    let current = sort_label(s.features.favorites.prefs.sort[kind as usize]);
    let ordering = s.features.favorites.pages[kind as usize].ordering;
    let id = "favorites-sort";
    Select::new(id, &labels)
        .match_trigger_width()
        .menu_min_width(crate::ui::kit::menu_width(&labels))
        .label(say("dialog.previous_instances.label.sort_by"))
        .appearance(SelectAppearance::Field)
        .width(crate::ui::kit::select_width(&labels))
        .current(Some(&current))
        .open(s.ui.is_open(id) && !ordering)
        .on_toggle(move |s: &mut State| s.ui.toggle(id))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(move |s: &mut State, picked: &str, _tx| {
            s.ui.open = None;
            if s.features.favorites.pages[kind as usize].ordering {
                return;
            }
            if let Some(sort) = offered.iter().find(|sort| sort_label(**sort) == picked) {
                super::prefs::set_sort(s, kind, *sort);
            }
        })
        .build(k, layer)
}

/// What the list is searched by and how it is drawn.
fn view_menu(s: &State, k: &Kit, layer: &mut Vec<El>, kind: Kind) -> El {
    let id = "favorites-view";
    let label = say("view.friends_locations.density");
    let trigger = IconButton::new(&icons::SLIDERS_HORIZONTAL)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label.clone())
        .on_press(move |s: &mut State| s.ui.toggle(id))
        .build(k)
        .key(id)
        .shrink();
    let mut menu = Menu::new(id)
        .trigger(trigger)
        .open(s.ui.is_open(id))
        .on_close(|s: &mut State| s.ui.open = None);
    if kind == Kind::World {
        let by_tag = s.features.favorites.pages[kind as usize].by_tag;
        menu = menu.group_label(i18n::display("view.favorite.worlds.search_mode"));
        for (tagged, key) in [
            (false, "view.favorite.worlds.search_mode_name"),
            (true, "view.favorite.worlds.search_mode_tag"),
        ] {
            menu = menu.item(MenuItem::new(say(key)).checked(by_tag == tagged).on_select_tx(
                move |s: &mut State, tx| {
                    s.ui.open = None;
                    let page = &mut s.features.favorites.pages[kind as usize];
                    page.by_tag = tagged;
                    page.clear_selection();
                    super::synced(s, tx);
                },
            ));
        }
        menu = menu.separator();
    }
    menu = menu.group_label(label);
    let current = s.features.favorites.prefs.density[kind as usize];
    let densities = [Density::Standard, Density::Compact];
    for ((value, key), density) in DENSITY_OPTIONS.into_iter().zip(densities) {
        menu = menu.item(MenuItem::new(say(key)).checked(value == current.key()).on_select_tx(
            move |s: &mut State, _| {
                s.ui.open = None;
                super::prefs::set_density(s, kind, density);
            },
        ));
    }
    menu.build(k, layer)
}

pub fn toolbar(s: &State, k: &Kit, layer: &mut Vec<El>, kind: Kind) -> El {
    let phone = crate::shell::is_phone(s);
    let items = if phone {
        vec![
            search(s, k, kind),
            sort(s, k, layer, kind),
            view_menu(s, k, layer, kind),
        ]
    } else {
        vec![
            search(s, k, kind),
            rune::el().grow(1.0),
            sort(s, k, layer, kind),
            view_menu(s, k, layer, kind),
        ]
    };
    let mut bar = filter_bar(items).flex_wrap();
    if phone {
        bar = bar.px(12.0).pb(8.0);
    }
    bar
}

fn button(
    k: &Kit,
    key: &str,
    label: String,
    disabled: bool,
    run: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Button::new(label)
        .variant(ButtonVariant::Neutral)
        .disabled(disabled)
        .on_press_tx(run)
        .build(k)
        .key(key.to_owned())
        .shrink()
}

struct Targets {
    id: &'static str,
    label: &'static str,
    copy: bool,
}

fn target_menu(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    kind: Kind,
    chosen: &[Item],
    disabled: bool,
    what: Targets,
) -> El {
    let Targets { id, label, copy } = what;
    let targets = transfer::targets(s, kind, chosen, copy);
    let trigger = Button::new(say(label))
        .variant(ButtonVariant::Neutral)
        .disabled(disabled || targets.is_empty())
        .on_press(move |s: &mut State| s.ui.toggle(id))
        .build(k)
        .key(id)
        .shrink();
    let mut menu = Menu::new(id)
        .trigger(trigger)
        .open(s.ui.is_open(id))
        .on_close(|s: &mut State| s.ui.open = None);
    let entry = |menu: Menu, group: &GroupView| {
        let (src, key) = (group.src, group.key.clone());
        menu.item(
            MenuItem::new(format!("{} ({})", group.label, group.counted()))
                .disabled(transfer::over_capacity(group, chosen.len()))
                .on_select_tx(move |s: &mut State, _| transfer::run(s, kind, src, &key, copy)),
        )
    };
    for group in targets.iter().filter(|group| group.src == Src::Remote) {
        menu = entry(menu, group);
    }
    if targets.iter().any(|group| group.src == Src::Remote) {
        menu = menu.separator();
    }
    for group in targets.iter().filter(|group| group.src == Src::Local) {
        menu = entry(menu, group);
    }
    if copy && !targets.iter().any(|group| group.src == Src::Remote) {
        let hint = say("view.favorite.label.online_favorites_copy_hint");
        menu = menu.separator().group_label(hint);
    }
    menu.build(k, layer)
}

pub fn selection(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    kind: Kind,
    items: &[Item],
) -> El {
    let chosen = select::ticked(s, kind, items);
    let disabled = chosen.is_empty()
        || (kind == Kind::Avatar && chosen.iter().any(|item| item.src != Src::Remote));
    let all = !items.is_empty() && chosen.len() == items.len();
    let count = i18n::plural("view.favorite.selection.count", chosen.len());
    let mut bar = row()
        .key("favorites-selection")
        .w_full()
        .px(8.0)
        .pb(6.0)
        .gap(4.0)
        .flex_wrap()
        .items_center()
        .child(text(count).font(k.ty.small_medium).color(k.c.text_muted).shrink());
    let label = if all { "view.favorite.deselect_all" } else { "view.favorite.select_all" };
    bar = bar.child(button(k, "favorites-select-all", say(label), false, move |s, _| {
        select::select_all(s, kind);
    }));
    let clear = say("common.actions.clear");
    bar = bar.child(button(k, "favorites-unselect", clear, false, move |s, _| {
        select::clear(s, kind);
    }));
    if order::can_move_selection(s, kind) {
        let top = say("view.favorite.order.move_to_top");
        bar = bar.child(button(k, "favorites-top", top, false, move |s, _| {
            order::move_selection(s, kind, true);
        }));
        let bottom = say("view.favorite.order.move_to_bottom");
        bar = bar.child(button(k, "favorites-bottom", bottom, false, move |s, _| {
            order::move_selection(s, kind, false);
        }));
    }
    let ids = say("view.favorite.action.copy_ids");
    bar = bar.child(button(k, "favorites-copy-ids", ids, chosen.is_empty(), move |s, tx| {
        select::copy_ids(s, kind, tx);
    }));
    if chosen.iter().all(|item| item.src != Src::History) {
        let copy = Targets {
            id: "favorites-copy-to",
            label: "view.favorite.action.copy_to",
            copy: true,
        };
        bar = bar.child(target_menu(s, k, layer, kind, &chosen, disabled, copy));
        let moving = Targets {
            id: "favorites-move-to",
            label: "view.favorite.action.move_to",
            copy: false,
        };
        bar = bar.child(target_menu(s, k, layer, kind, &chosen, disabled, moving));
        let remove = say("view.favorite.bulk_unfavorite");
        bar = bar.child(
            Button::new(remove)
                .variant(ButtonVariant::Danger)
                .disabled(disabled)
                .on_press_tx(move |s: &mut State, _| select::ask_remove(s, kind))
                .build(k)
                .key("favorites-unfavorite")
                .shrink(),
        );
    }
    bar
}
