//! The history table and the controls above it.

use rune::{Align, El, Icon, Key, TextEdit, Tx, col, el, icon, row, spacer, text};
use rune_kit::{
    Button, ButtonVariant, Cell, IconButton, IconButtonVariant, Kit, Spinner, Table, TableColumn,
    TextInput,
};

use super::model::Entry;
use super::{Columns, data, menus, name_of};
use crate::entitydialog::Kind;
use crate::features::people::grid::{self, Layout};
use crate::features::people::grid_menu;
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, Confirm, icons};

pub fn actions(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let busy = s.features.people.log.load == Load::Loading;
    let refresh = Button::new(i18n::display("common.actions.refresh"))
        .icon(&icons::REFRESH_CW)
        .variant(ButtonVariant::Neutral)
        .disabled(busy || s.store.me().is_empty())
        .on_press(|s: &mut State| data::load(s, false))
        .build(k)
        .key("log-refresh");
    vec![refresh, grid_menu::columns::<Columns>(s, k, layer)]
}

fn search(s: &State, k: &Kit) -> El {
    TextInput::new(&s.features.people.log.search)
        .placeholder(i18n::display("view.friend_log.search_placeholder"))
        .label(i18n::display("view.friend_log.search_placeholder"))
        .leading_icon(&icons::SEARCH)
        .clear_button()
        .width(Some(240.0))
        // Enter searches; emptying the field goes back to the full history.
        .on_key(|s: &mut State, event, _tx| {
            if event.key != Key::Enter {
                return false;
            }
            let log = &mut s.features.people.log;
            log.query = log.search.text.to_owned();
            data::load(s, false);
            true
        })
        .on_change(|s: &mut State, _tx| {
            let log = &mut s.features.people.log;
            if log.search.text.is_empty() && !log.query.is_empty() {
                log.query.clear();
                data::load(s, false);
            }
        })
        .build(k)
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.people.log.search })
        .key("log-search")
}

fn clear_filters(s: &mut State) {
    let log = &mut s.features.people.log;
    log.target = None;
    log.search = TextEdit::default();
    log.query.clear();
    log.from.clear();
    log.to.clear();
    menus::set_types(s, Vec::new());
}

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let log = &s.features.people.log;
    let mut items = vec![menus::types(s, k, layer)];
    items.extend(menus::target(s, k));
    items.push(search(s, k));
    items.push(menus::dates(s, k, layer));
    items.push(spacer());
    let bar = ui::filter_bar(items);
    let content = match ui::loading(k, &log.load, |s: &mut State, _tx| data::load(s, false)) {
        Some(state) if log.rows.is_empty() => state,
        _ if log.shown.is_empty() && !log.has_more => empty(s, k),
        _ => body(s, k),
    };
    let anchors = [
        grid_menu::header::<Columns>(s, k, layer, if log.searching() { Columns::SORTABLE } else { &[] }),
        menus::entry(s, k, layer),
    ];
    let detail = (!log.detail.is_empty()).then(|| {
        text(log.detail.clone()).key("log-detail").font(k.ty.small).color(k.c.text_muted).px(20.0).pb(8.0)
    });
    let content = col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .children(anchors)
        .children(detail)
        .child(content.grow(1.0).min_h(0.0));
    ui::page("people-log", Some(bar), content)
}

fn empty(s: &State, k: &Kit) -> El {
    let log = &s.features.people.log;
    let filtered = !log.rows.is_empty()
        || log.searching()
        || !log.types.is_empty()
        || log.target.is_some();
    if !filtered {
        return ui::empty(
            k,
            &icons::HISTORY,
            &i18n::display("empty_state.friend_history_title"),
            &i18n::display("empty_state.friend_history_description"),
            None,
        );
    }
    let clear = Button::new(i18n::display("common.actions.clear"))
        .variant(ButtonVariant::Neutral)
        .on_press(clear_filters)
        .build(k)
        .key("log-clear");
    ui::empty(
        k,
        &icons::SEARCH,
        &i18n::display("view.friend_log.empty.no_friend_history_rows_match_the_current_filters"),
        &i18n::display("view.friend_log.label.broaden_the_type_filters_or_search_query_to_see_more_history"),
        Some(clear),
    )
}

fn body(s: &State, k: &Kit) -> El {
    let log = &s.features.people.log;
    let count = log.shown.len();
    let mut footer = row().w_full().px(20.0).py(4.0).gap(8.0).items_center().child(
        text(format!("{count} {}", i18n::display("view.friend_log.rows")))
            .font(k.ty.small)
            .color(k.c.text_faint),
    );
    if log.loading_older {
        footer = footer.child(Spinner::new().build(k));
    } else if log.older_failed {
        footer = footer.child(
            text(i18n::display("view.friend_log.load_older_failed"))
                .font(k.ty.small)
                .color(k.c.text_muted),
        );
    }
    if log.has_more && !log.loading_older {
        footer = footer.child(
            Button::new(i18n::display("common.load_more"))
                .variant(ButtonVariant::Ghost)
                .on_press(data::load_older)
                .build(k)
                .key("log-older"),
        );
    }
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(col().key("log-table-box").w_full().grow(1.0).min_h(0.0).px(8.0).child(table(s, k)))
        .child(footer)
}

fn type_icon(kind: &str) -> &'static Icon {
    match kind {
        "Friend" => &icons::USER_PLUS,
        "Unfriend" => &icons::USER_MINUS,
        "FriendRequest" => &icons::SEND,
        "CancelFriendRequest" => &icons::X,
        "DisplayName" => &icons::PENCIL,
        _ => &icons::SHIELD_CHECK,
    }
}

fn change(k: &Kit, before: &str, after: El) -> [El; 3] {
    [
        text(before.to_owned()).font(k.ty.ui).color(k.c.text_muted).truncate(),
        icon(&icons::ARROW_RIGHT, 14.0).color(k.c.icon_muted),
        after,
    ]
}

fn person(s: &State, k: &Kit, entry: &Entry) -> El {
    let name = text(name_of(s, entry)).font(k.ty.ui).color(k.c.text_base).truncate();
    let cell = row().w_full().gap(6.0).items_center();
    match entry.r#type.as_str() {
        "DisplayName" => cell.children(change(k, &entry.previous_display_name, name)),
        "TrustLevel" => {
            let new = text(entry.trust_level.clone()).font(k.ty.ui).color(k.c.text_base);
            cell.child(name).child(el().w(6.0)).children(change(k, &entry.previous_trust_level, new))
        }
        _ => cell.child(name),
    }
}

fn delete_button(s: &State, k: &Kit, entry: &Entry) -> El {
    let key = entry.key();
    let busy = s.features.people.log.deleting.as_ref() == Some(&key);
    let id = key.clone();
    IconButton::new(&icons::TRASH2)
        .variant(IconButtonVariant::GhostMuted)
        .label(i18n::display("common.actions.delete"))
        .help(i18n::t("ui.people.delete_hint", "Delete (Shift-click to skip the question)"))
        .disabled(busy || s.features.people.log.load == Load::Loading)
        .on_press_tx(move |s: &mut State, tx| ask_delete(s, &id, tx))
        .build(k)
        .key(format!("log-delete-{key}"))
}

pub fn ask_delete(s: &mut State, key: &str, tx: &mut Tx) {
    let Some(entry) = s.features.people.log.by_key(key).cloned() else { return };
    if tx.mods().shift {
        data::delete(s, entry);
        return;
    }
    let owner = s.store.me().to_owned();
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("confirm.delete_log"),
            format!("{}: {}", menus::type_label(&entry.r#type), name_of(s, &entry)),
            i18n::display("common.actions.delete"),
            move |s: &mut State, _tx| {
                if s.store.me() == owner {
                    data::delete(s, entry.clone());
                }
            },
        )
        .danger(),
    );
}

fn cell(s: &State, k: &Kit, at: usize, column: &str) -> Cell {
    let Some(entry) = s.features.people.log.row(at) else { return Cell::text("") };
    match column {
        "created_at" => Cell::text(crate::feedtime::exact_time(Some(&entry.created_at), true)).muted(),
        "type" => Cell::el(
            row()
                .gap(6.0)
                .items_center()
                .child(icon(type_icon(&entry.r#type), 14.0).color(k.c.icon_muted))
                .child(text(menus::type_label(&entry.r#type)).font(k.ty.ui).color(k.c.text_base).truncate()),
        ),
        "displayName" => Cell::el(person(s, k, entry)),
        "action" => Cell::el(delete_button(s, k, entry)),
        _ => Cell::text(""),
    }
}

fn open_person(s: &mut State, key: &str, tx: &mut Tx) {
    let Some(entry) = s.features.people.log.by_key(key) else { return };
    let (id, name) = (entry.user_id.clone(), name_of(s, entry));
    crate::shell::inspect(s, Kind::User, &id, &name, tx);
}

fn table(s: &State, k: &Kit) -> El {
    let kit = k.clone();
    let searching = s.features.people.log.searching();
    let mut table = grid::wire::<Columns>(
        Table::new(
            |s: &State| &s.features.people.log.grid.table,
            |s: &mut State| &mut s.features.people.log.grid.table,
            |s: &State| s.features.people.log.shown.len(),
            |s: &State, i| s.features.people.log.row(i).map_or_else(String::new, Entry::key).into(),
        ),
        s,
    )
    .name(i18n::display("table.friendLog.action"))
    .cell(move |s: &State, i, id| cell(s, &kit, i, id))
    .row(|s: &State, i, el| {
        let log = &s.features.people.log;
        let Some(entry) = log.row(i) else { return el };
        let (key, menu_key) = (entry.key(), entry.key());
        let mut el = el
            .on_press_tx(move |s: &mut State, tx| open_person(s, &key, tx))
            .on_secondary_press(move |s: &mut State, press, _| {
                s.features.people.log.menu = Some((menu_key.clone(), press));
            });
        // Reaching the last row asks for the page before it.
        if i + 1 == log.shown.len() && log.has_more && !log.older_failed {
            el = el.on_visible(|s: &mut State, visible, _| {
                if visible {
                    data::load_older(s);
                }
            });
        }
        el
    })
    .on_open(open_person);
    for id in Columns::COLUMNS {
        let base = TableColumn::new(*id, if *id == "action" { String::new() } else { Columns::label(id) });
        let column = match *id {
            "created_at" => base.width(170.0).min(110.0),
            "type" => base.width(190.0).min(120.0),
            "displayName" => base.width(280.0).flex(1.0).min(160.0),
            _ => base.width(56.0).resizable(false).align(Align::End),
        };
        // Paged history is always newest first; only search results re-sort.
        let column = if searching && Columns::SORTABLE.contains(id) { column.sortable() } else { column };
        table = table.column(column);
    }
    table.build(s, k)
}

