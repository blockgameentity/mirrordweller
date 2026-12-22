//! The friend table and the controls above it.

use rune::{Align, El, TextEdit, col, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Kit, Table, TableColumn, TextInput};

use super::cells::Cells;
use super::loads::{mutual_active, opted_out, profiles_active};
use super::layout::Friends;
use super::{actions as unfriend, layout, menus, refilter};
use crate::entitydialog::Kind;
use crate::features::people::grid::{self, Layout};
use crate::features::people::grid_menu;
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, icons};

pub fn actions(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let list = &s.features.people.list;
    let signed_out = s.store.me().is_empty();
    let mutual = Button::new(i18n::display("view.friend_list.load_mutual_friends"))
        .icon(&icons::WAYPOINTS)
        .variant(ButtonVariant::Ghost)
        .disabled(signed_out || mutual_active(s) || opted_out(s))
        .on_press(super::loads::start_mutual)
        .build(k)
        .key("load-mutual");
    let loading = profiles_active(&list.profiles.now.status);
    let label = i18n::display("view.friend_list.load");
    let label = if loading {
        format!("{label} ({} / {})", list.profiles.now.processed, list.profiles.now.total)
    } else {
        label
    };
    let details = Button::new(label)
        .icon(&icons::USER_ROUND)
        .variant(ButtonVariant::Neutral)
        .disabled(signed_out)
        .on_press(super::loads::start_profiles)
        .build(k)
        .key("load-details");
    vec![mutual, details, menus::more(s, k, layer)]
}

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let content = match ui::loading(k, &s.store.roster.load, |s: &mut State, _tx| {
        crate::features::people::host::reload_friends(s);
    }) {
        Some(state) if s.store.roster.friends.is_empty() => state,
        _ => body(s, k),
    };
    let anchors = [
        grid_menu::header::<Friends>(s, k, layer, &super::row::SORTABLE),
        menus::friend(s, k, layer),
    ];
    let bar = bar(s, k, layer);
    ui::page("people-friends", Some(bar), col().w_full().h_full().min_h(0.0).children(anchors).child(content.grow(1.0).min_h(0.0)))
}

fn search(s: &State, k: &Kit) -> El {
    TextInput::new(&s.features.people.list.search)
        .placeholder(i18n::display("view.friend_list.search_placeholder"))
        .label(i18n::display("view.friend_list.search_placeholder"))
        .leading_icon(&icons::SEARCH)
        .clear_button()
        .width(Some(240.0))
        .on_change(|s: &mut State, _tx| refilter(s))
        .build(k)
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.people.list.search })
        .key("friend-search")
}

fn bar(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let list = &s.features.people.list;
    let mut items = Vec::new();
    if list.bulk {
        let count = list.selected.len().to_string();
        items.push(
            text(i18n::display_with("view.friend_list.bulk_selected", &[("count", &count)]))
                .font(k.ty.ui)
                .color(k.c.text_base),
        );
    } else {
        let ready = s.store.favorites.load == Load::Ready;
        let label = i18n::display("view.friend_list.favorites_only_tooltip");
        if ready {
            items.push(ui::chip(k, "favorites-only", &label, list.favorites_only, |s, _| {
                let list = &mut s.features.people.list;
                list.favorites_only = !list.favorites_only;
                refilter(s);
            }));
        } else {
            let why = i18n::display("view.friend_list.label.favorites_are_still_hydrating");
            items.push(text(why).font(k.ty.small).color(k.c.text_faint));
        }
    }
    items.push(search(s, k));
    if list.bulk {
        items.push(spacer());
        items.push(
            Button::new(i18n::display("view.friend_list.bulk_unfriend_selection"))
                .icon(&icons::USER_MINUS)
                .variant(ButtonVariant::Danger)
                .disabled(list.selected.is_empty() || list.bulk_running)
                .on_press(unfriend::ask_bulk)
                .build(k)
                .key("bulk-unfriend"),
        );
        items.push(
            Button::new(i18n::display("common.actions.cancel"))
                .variant(ButtonVariant::Ghost)
                .disabled(list.bulk_running)
                .on_press(|s: &mut State| menus::set_bulk(s, false))
                .build(k)
                .key("bulk-cancel"),
        );
    } else {
        items.push(menus::scopes(s, k, layer));
        items.push(spacer());
        items.push(grid_menu::columns::<Friends>(s, k, layer));
    }
    let bar = ui::filter_bar(items);
    if !mutual_active(s) {
        return bar;
    }
    let mutual = &list.mutual;
    let progress = i18n::display_with(
        "view.friend_list.loading.loading_mutual_friends_progress",
        &[
            ("current", &mutual.processed_friends.to_string()),
            ("total", &mutual.total_friends.to_string()),
        ],
    );
    col()
        .w_full()
        .child(bar)
        .child(text(progress).key("mutual-progress").font(k.ty.small).color(k.c.text_muted).px(20.0).pb(8.0))
}

fn body(s: &State, k: &Kit) -> El {
    let list = &s.features.people.list;
    if list.shown.is_empty() {
        let hint = if list.favorites_only {
            "view.friend_list.label.try_turning_off_favorites_only_or_broadening_the_search_query"
        } else {
            "view.friend_list.label.the_current_search_filters_excluded_every_friend_in_the_roster"
        };
        return ui::empty(
            k,
            &icons::USERS,
            &i18n::display("view.friend_list.empty.no_friends_match_the_current_filters"),
            &i18n::display(hint),
            None,
        );
    }
    let shown = list.shown.len();
    let summary = i18n::plural("view.friend_list.label.showing_summary", list.all.len())
        .replace("{shown}", &shown.to_string())
        .replace("<b>", "")
        .replace("</b>", "");
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(col().key("friend-table-box").w_full().grow(1.0).min_h(0.0).px(8.0).child(table(s, k)))
        .child(row().w_full().px(20.0).py(4.0).child(text(summary).font(k.ty.small).color(k.c.text_faint)))
}

fn column(id: &str) -> TableColumn {
    let title = match id {
        "bulkSelect" | "unfriend" => String::new(),
        _ => Friends::label(id),
    };
    let base = TableColumn::new(id, title);
    let sized = match id {
        "bulkSelect" => base.width(44.0).resizable(false),
        "friendNumber" => base.width(70.0).min(50.0).align(Align::End),
        "avatar" => base.width(56.0).resizable(false),
        "displayName" => base.width(200.0).flex(1.0).min(140.0),
        "rank" => base.width(120.0).min(90.0),
        "status" => base.width(220.0).min(120.0),
        "language" => base.width(110.0).min(70.0),
        "bioLink" => base.width(130.0).min(70.0),
        "joinCount" | "mutualFriends" => base.width(120.0).min(80.0).align(Align::End),
        "timeTogether" => base.width(130.0).min(90.0).align(Align::End),
        "lastSeen" | "lastActivity" | "lastLogin" => base.width(170.0).min(110.0),
        "dateJoined" => base.width(120.0).min(90.0),
        _ => base.width(56.0).resizable(false),
    };
    if super::row::SORTABLE.contains(&id) { sized.sortable() } else { sized }
}

pub fn open_friend(s: &mut State, id: &str, tx: &mut rune::Tx) {
    let Some(name) = s.features.people.list.by_id(id).map(|r| r.name.clone()) else { return };
    crate::shell::inspect(s, Kind::User, id, &name, tx);
}

fn table(s: &State, k: &Kit) -> El {
    let cells = Cells::new(k);
    let mut table = grid::wire::<Friends>(
        Table::new(
            |s: &State| &s.features.people.list.grid.table,
            |s: &mut State| &mut s.features.people.list.grid.table,
            |s: &State| s.features.people.list.shown.len(),
            |s: &State, i| s.features.people.list.row(i).map_or("", |r| r.id.as_str()).into(),
        ),
        s,
    )
    .name(i18n::display("table.friendList.displayName"))
    .cell(move |s: &State, i, id| cells.cell(s, i, id))
    .row(|s: &State, i, el| {
        let Some(friend) = s.features.people.list.row(i) else { return el };
        let (id, menu_id) = (friend.id.clone(), friend.id.clone());
        el.on_press_tx(move |s: &mut State, tx| open_friend(s, &id, tx))
            .on_secondary_press(move |s: &mut State, press, _| {
                s.features.people.list.menu = Some((menu_id.clone(), press));
            })
    })
    .on_open(open_friend);
    let mut ids: Vec<&str> = layout::COLUMNS.to_vec();
    // The mode decides whether the checkboxes show, not the column settings.
    if !s.features.people.list.bulk {
        ids.retain(|id| *id != "bulkSelect");
    }
    for id in ids {
        table = table.column(column(id));
    }
    table.build(s, k)
}
