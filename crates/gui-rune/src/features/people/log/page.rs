//! The history table and the controls above it.

use rune::{Align, El, Icon, Key, TextEdit, Tx, col, icon, row, text};
use rune_kit::{
    Button, ButtonVariant, Cell, IconButton, IconButtonVariant, Kit, Spinner, TableColumn,
    TextInput,
};

use super::model::Entry;
use super::{Columns, data, menus, name_of, phone};
use crate::entitydialog::Kind;
use crate::ui::table_layout::kit::{self, Persisted};
use crate::ui::table_layout::menu as columns_menu;
use crate::features::people::grid_menu;
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, Confirm, icons};

pub fn actions(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let busy = s.features.people.log.load == Load::Loading;
    let refresh = ui::refresh_button(k, "log-refresh", busy || s.store.me().is_empty(), |s: &mut State, _| data::load(s, false));
    if ui::phone() { vec![refresh] } else { vec![refresh, grid_menu::columns(Columns, s, k, layer)] }
}

fn search(s: &State, k: &Kit) -> El {
    let edit = &s.features.people.log.search;
    let mut input = TextInput::new(edit)
        .placeholder(i18n::display("view.friend_log.search_placeholder"))
        .label(i18n::display("view.friend_log.search_placeholder"))
        .leading_icon(&icons::SEARCH)
        .width(None)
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
        });
    if !edit.text.is_empty() {
        input = input.clear_button();
    }
    let input = input
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.people.log.search })
        .build(k)
        .key("log-search");
    ui::search_box(input, 240.0)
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
    let bar = ui::filter_bar(items);
    let content = match ui::loading(k, &log.load, |s: &mut State, _tx| data::load(s, false)) {
        Some(state) if log.rows.is_empty() => state,
        _ if log.shown.is_empty() && !log.has_more => empty(s, k),
        _ => body(s, k),
    };
    let anchors = [
        columns_menu::kit_header(Columns, s).build(k, layer),
        menus::entry(s, k, layer),
    ];
    let detail = (!log.detail.is_empty()).then(|| {
        text(log.detail.clone()).key("log-detail").font(k.ty.small).color(k.c.text_muted).px(crate::ui::edge()).pb(8.0)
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
    let mut footer = row().w_full().px(crate::ui::edge()).py(4.0).gap(8.0).items_center().child(
        text(i18n::t_count("ui.list.entries", "{count} entries", count))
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
    if log.window_before.is_some() {
        footer = footer.child(
            Button::new(i18n::t("ui.people.back_to_latest", "Back to latest"))
                .variant(ButtonVariant::Neutral)
                .on_press(|s: &mut State| data::load(s, false))
                .build(k)
                .key("log-latest"),
        );
    }
    // The last row asks for more by itself, except after it failed.
    if log.older_failed && !log.loading_older {
        footer = footer.child(
            Button::new(i18n::display("device_login.retry"))
                .variant(ButtonVariant::Neutral)
                .on_press(data::load_older)
                .build(k)
                .key("log-older"),
        );
    }
    let on_phone = ui::phone();
    let rows = if on_phone { phone::list(s, k) } else { table(s, k) };
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(col().key("log-table-box").w_full().grow(1.0).min_h(0.0).px(if on_phone { 0.0 } else { 8.0 }).child(rows))
        .child(footer)
}

pub(super) fn type_icon(kind: &str) -> &'static Icon {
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

pub(super) fn person(s: &State, k: &Kit, entry: &Entry) -> El {
    let shown = name_of(s, entry);
    let name = text(shown.clone()).font(k.ty.ui).color(k.c.text_base).truncate();
    let cell = row().w_full().gap(6.0).items_center();
    // A change can be cut short in a narrow window, so hovering says all of it.
    match entry.r#type.as_str() {
        "DisplayName" => cell
            .help(format!("{} → {shown}", entry.previous_display_name))
            .children(change(k, &entry.previous_display_name, name)),
        // The line below the name has the ranks there.
        "TrustLevel" if !ui::phone() => {
            let [before, after] = [&entry.previous_trust_level, &entry.trust_level].map(|rank| crate::trust::rank_name(rank));
            let new = text(after.clone()).font(k.ty.ui).color(k.c.text_base);
            let cell = cell.help(format!("{shown}: {before} → {after}")).child(name.min_w(64.0));
            // The old rank gives way before the name does.
            cell.children(change(k, &before, new))
        }
        _ => cell.child(name),
    }
}

pub(super) fn delete_button(s: &State, k: &Kit, entry: &Entry) -> El {
    let key = entry.key();
    let busy = s.features.people.log.deleting.as_ref() == Some(&key);
    let id = key.clone();
    let quick = crate::shell::shift_held(s);
    let button = if quick { ui::tinted(&icons::X, k.c.danger.icon) } else { IconButton::new(&icons::TRASH2) };
    button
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
            i18n::labelled(menus::type_label(&entry.r#type), name_of(s, &entry)),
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
        "created_at" => Cell::text(crate::features::people::host::when(&entry.created_at)).muted(),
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

pub(super) fn open_person(s: &mut State, key: &str, tx: &mut Tx) {
    let Some(entry) = s.features.people.log.by_key(key) else { return };
    let (id, name) = (entry.user_id.clone(), name_of(s, entry));
    crate::shell::inspect(s, Kind::User, &id, &name, tx);
}

fn table(s: &State, k: &Kit) -> El {
    let kit = k.clone();
    let searching = s.features.people.log.searching();
    let mut table = kit::table(
        Columns,
        s,
        |s: &State| s.features.people.log.shown.len(),
        |s: &State, i| s.features.people.log.row(i).map_or_else(String::new, Entry::key),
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
    let wide = crate::shell::page_width(s) > ui::SPREAD_FROM;
    for id in Columns.format().columns {
        let untitled = *id == "action";
        let base = TableColumn::new(*id, if untitled { String::new() } else { Columns.label(id) });
        let column = match *id {
            "created_at" => base.width(kit::date_width(136.0, 46.0)).min(130.0),
            "type" => {
                let keys: Vec<String> = super::model::GROUPS
                    .iter()
                    .flat_map(|(_, kinds)| kinds)
                    .map(|kind| format!("view.friend_log.filters.{kind}"))
                    .collect();
                base.width(kit::width_for(178.0, keys.iter().map(String::as_str), 7.0, 30.0)).min(120.0)
            }
            "displayName" => base.width(182.0).flex(1.0).min(160.0),
            _ => base.width(48.0).resizable(false).align(Align::End),
        };
        let column = if wide { ui::spread(column) } else { column };
        // Paged history is always newest first; only search results re-sort.
        let column = if searching && Columns.format().sortable.contains(id) { column.sortable() } else { column };
        table = table.column(column);
    }
    table.build(s, k).grow(1.0).min_h(0.0)
}

