//! The friend table and the controls above it.

use rune::{Align, El, TextEdit, col, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Kit, Spinner, TableColumn, TextInput};

use super::cells::Cells;
use super::loads::{mutual_active, profiles_active};
use super::layout::Friends;
use super::{actions as unfriend, layout, menus, refilter};
use crate::entitydialog::Kind;
use crate::ui::table_layout::kit::{self, Persisted};
use crate::ui::table_layout::menu as columns_menu;
use crate::features::people::grid_menu;
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, icons};

pub fn actions(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let list = &s.features.people.list;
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
        .disabled(s.store.me().is_empty())
        .on_press(super::loads::start_profiles)
        .build(k)
        .help(i18n::t(
            "ui.people.load_details_help",
            "Reads every friend's full profile: bio, language, join date and last activity. Takes a while with many friends.",
        ))
        .key("load-details");
    vec![details, menus::more(s, k, layer)]
}

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let list = &s.features.people.list;
    let roster = &s.store.roster;
    let content = match ui::loading(k, &roster.load, |s: &mut State, _tx| {
        crate::features::people::host::reload_friends(s);
    }) {
        _ if !roster.friends.is_empty() => body(s, k),
        // A failure says so; anything else unfinished is still on its way.
        Some(state) if matches!(roster.load, Load::Failed(_)) => state,
        Some(_) => waiting(k),
        None => ui::empty(
            k,
            &icons::USERS,
            &i18n::t("ui.people.no_friends", "You have no friends yet"),
            &i18n::t("ui.people.no_friends_hint", "People you befriend in VRChat will appear here."),
            None,
        ),
    };
    let anchors = [
        columns_menu::kit_header(Friends, s).build(k, layer),
        menus::friend(s, k, layer),
    ];
    let bar = bar(s, k, layer);
    let mut content = col().w_full().h_full().min_h(0.0).children(anchors).child(content.grow(1.0).min_h(0.0));
    // Reached without `opened` (a restored route): build the rows now.
    if list.all.is_empty() && !roster.friends.is_empty() {
        content = content.on_layout_tx(|s: &mut State, _rect, _tx| super::rebuild(s));
    }
    let page = ui::page("people-friends", Some(bar), content);
    if crate::shell::page_width(s) > 2120.0 {
        return col()
            .w_full()
            .h_full()
            .min_h(0.0)
            .items_center()
            .child(page.max_w(2040.0));
    }
    page
}

fn waiting(k: &Kit) -> El {
    ui::empty(
        k,
        &icons::USERS,
        &i18n::t("ui.people.loading_friends", "Loading your friends…"),
        &i18n::t("ui.people.loading_friends_hint", "This can take a moment after signing in."),
        Some(Spinner::new().build(k)),
    )
}

fn clear_filters(s: &mut State) {
    let list = &mut s.features.people.list;
    list.favorites_only = false;
    list.search = TextEdit::default();
    list.scopes.clear();
    refilter(s);
}

fn search(s: &State, k: &Kit, compact: bool) -> El {
    let edit = &s.features.people.list.search;
    let mut input = TextInput::new(edit)
        .placeholder(i18n::display("view.friend_list.search_placeholder"))
        .label(i18n::display("view.friend_list.search_placeholder"))
        .leading_icon(&icons::SEARCH)
        .width(if compact { None } else { Some(240.0) })
        .on_change(|s: &mut State, _tx| refilter(s));
    if !edit.text.is_empty() {
        input = input.clear_button();
    }
    let field = input
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.people.list.search })
        .build(k)
        .key("friend-search");
    if compact {
        col().grow(1.0).w(0.0).min_w(96.0).max_w(260.0).child(field)
    } else {
        field
    }
}

fn bar(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let list = &s.features.people.list;
    let width = crate::shell::page_width(s);
    let phone = crate::shell::is_phone(s);
    let narrow = width > 0.0 && width < 600.0;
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
        let label = i18n::display("view.feed.label.favorites_only");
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
    items.push(search(s, k, narrow));
    if list.bulk {
        if !narrow {
            items.push(spacer());
        }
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
                .variant(ButtonVariant::Neutral)
                .disabled(list.bulk_running)
                .on_press(|s: &mut State| menus::set_bulk(s, false))
                .build(k)
                .key("bulk-cancel"),
        );
    } else {
        items.push(menus::scopes(s, k, layer));
        if !narrow {
            items.push(spacer());
        }
        items.push(grid_menu::columns(Friends, s, k, layer));
    }
    let mut bar = ui::filter_bar(items);
    if narrow {
        bar = bar.flex_wrap();
    }
    if phone {
        bar = bar.px(12.0).pb(8.0);
    }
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
        .child(text(progress).key("mutual-progress").font(k.ty.small).color(k.c.text_muted).px(if phone { 12.0 } else { 20.0 }).pb(8.0))
}

fn body(s: &State, k: &Kit) -> El {
    let list = &s.features.people.list;
    let phone = crate::shell::is_phone(s);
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
            Some(
                Button::new(i18n::display("common.actions.clear"))
                    .variant(ButtonVariant::Neutral)
                    .on_press(clear_filters)
                    .build(k)
                    .key("friends-clear"),
            ),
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
        .child(col().key("friend-table-box").w_full().grow(1.0).min_h(0.0).px(if phone { 4.0 } else { 8.0 }).child(table(s, k)))
        .child(row().w_full().px(if phone { 12.0 } else { 20.0 }).py(4.0).child(text(summary).font(k.ty.small).color(k.c.text_faint)))
}

fn column(id: &str, phone: bool) -> TableColumn {
    let title = match id {
        "bulkSelect" | "avatar" | "unfriend" => String::new(),
        _ => Friends.label(id),
    };
    let base = TableColumn::new(id, title);
    let sized = match id {
        "bulkSelect" => base.width(44.0).resizable(false),
        "friendNumber" => base.width(if phone { 44.0 } else { 64.0 }).min(40.0).align(Align::End),
        "avatar" => base.width(if phone { 38.0 } else { 56.0 }).resizable(false),
        "displayName" => base.width(if phone { 114.0 } else { 150.0 }).flex(1.0).min(if phone { 84.0 } else { 120.0 }),
        "rank" => base.width(if phone { 96.0 } else { kit::width_for(110.0, rank_keys(), 7.2, 24.0) }).min(84.0),
        "status" => base.width(if phone { 124.0 } else { 180.0 }).flex(1.0).min(if phone { 84.0 } else { 120.0 }),
        "language" => base.width(110.0).min(70.0),
        "bioLink" => base.width(100.0).min(70.0),
        "joinCount" | "mutualFriends" => base.width(110.0).min(80.0).align(Align::End),
        "timeTogether" => base.width(130.0).min(90.0).align(Align::End),
        "lastSeen" | "lastActivity" | "lastLogin" => base.width(170.0).min(110.0),
        "dateJoined" => base.width(120.0).min(90.0),
        _ => base.width(56.0).resizable(false),
    };
    if super::row::SORTABLE.contains(&id) { sized.sortable() } else { sized }
}

fn rank_keys() -> impl Iterator<Item = &'static str> {
    crate::trust::TRUST_COLORS.iter().map(|entry| entry.label_key)
}

pub fn open_friend(s: &mut State, id: &str, tx: &mut rune::Tx) {
    let Some(name) = s.features.people.list.by_id(id).map(|r| r.name.clone()) else { return };
    crate::shell::inspect(s, Kind::User, id, &name, tx);
}

fn table(s: &State, k: &Kit) -> El {
    let cells = Cells::new(k);
    let phone = crate::shell::is_phone(s);
    let mut table = kit::table(
        Friends,
        s,
        |s: &State| s.features.people.list.shown.len(),
        |s: &State, i| s.features.people.list.row(i).map_or_else(String::new, |r| r.id.clone()),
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
    if phone {
        ids.retain(|id| matches!(*id, "bulkSelect" | "avatar" | "displayName" | "rank" | "status"));
    }
    for id in ids {
        table = table.column(column(id, phone));
    }
    table.build(s, k).grow(1.0).min_h(0.0)
}
