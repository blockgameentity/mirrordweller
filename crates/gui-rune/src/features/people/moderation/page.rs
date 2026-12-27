//! The moderation table and the controls above it.

use rune::{Align, El, Icon, TextEdit, Tx, col, icon, row, text};
use rune_kit::{
    Button, ButtonVariant, Cell, IconButton, IconButtonVariant, Kit, MenuItem, TableColumn,
    TextInput,
};

use super::{Columns, data, menu as row_menu, phone, refilter, set_range};
use crate::entitydialog::Kind;
use crate::features::people::dates::Bind;
use crate::ui::table_layout::kit::{self, Persisted};
use crate::ui::table_layout::menu as columns_menu;
use crate::features::people::grid_menu::{self, menu};
use crate::features::people::host;
use crate::i18n;
use crate::moderation::{Row, TYPES, row_key};
use crate::state::State;
use crate::store::Load;
use crate::ui::date_range::Picker;
use crate::ui::{self, icons};

pub fn type_label(kind: &str) -> String {
    if TYPES.contains(&kind) {
        i18n::display(&format!("view.moderation.filters.{kind}"))
    } else {
        kind.to_owned()
    }
}

pub fn target_name(row: &Row) -> &str {
    if row.target_display_name.is_empty() { &row.target_user_id } else { &row.target_display_name }
}

pub(super) fn source_name(row: &Row) -> &str {
    if row.source_display_name.is_empty() { &row.source_user_id } else { &row.source_display_name }
}

pub fn actions(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let busy = s.features.people.moderation.load == Load::Loading;
    let refresh = ui::refresh_button(k, "moderation-refresh", busy || s.store.me().is_empty(), |s: &mut State, _| {
            s.features.people.moderation.detail.clear();
            data::refresh(s);
        });
    // Rows have no columns to pick, and no headers to sort by.
    let view = if ui::phone() { grid_menu::sorting(Columns, s, k, layer) } else { grid_menu::columns(Columns, s, k, layer) };
    vec![refresh, view]
}

pub(super) fn set_types(s: &mut State, types: Vec<String>) {
    host::save(s, host::TYPE_FILTERS_MODERATION, serde_json::json!(types).to_string());
    s.features.people.moderation.types = types;
    refilter(s);
}

fn types(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let chosen = &s.features.people.moderation.types;
    let label = i18n::display("table.moderation.type");
    let label = match chosen.len() {
        0 => label,
        n => format!("{label} ({n})"),
    };
    let trigger = Button::new(label)
        .icon(&icons::LIST_FILTER)
        .variant(ButtonVariant::Neutral)
        .on_press(|s: &mut State| s.ui.toggle("moderation-types"))
        .build(k)
        .key("moderation-types-button");
    let mut menu = menu(s, "moderation-types".to_owned(), trigger);
    for kind in TYPES {
        let on = chosen.iter().any(|t| t == kind);
        menu = menu.item(MenuItem::new(type_label(kind)).checked(on).on_select(
            move |s: &mut State| {
                let mut types = s.features.people.moderation.types.clone();
                if types.iter().any(|t| t == kind) {
                    types.retain(|t| t != kind);
                } else {
                    types.push((*kind).to_owned());
                }
                set_types(s, types);
            },
        ));
    }
    menu.build(k, layer)
}

fn search(s: &State, k: &Kit) -> El {
    let name = i18n::display("common.actions.search");
    let edit = &s.features.people.moderation.search;
    let mut input = TextInput::new(edit)
        .placeholder(name.clone())
        .label(name)
        .leading_icon(&icons::SEARCH)
        .width(None)
        .on_change(|s: &mut State, _tx| refilter(s));
    if !edit.text.is_empty() {
        input = input.clear_button();
    }
    let input = input
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.people.moderation.search })
        .build(k)
        .key("moderation-search");
    ui::search_box(input, 240.0)
}

/// Narrows the list by the day each moderation was made.
fn dates(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let bind = Bind {
        key: "moderation-dates",
        chosen: |s| (&s.features.people.moderation.from, &s.features.people.moderation.to),
        picker: |s| &s.features.people.moderation.picker,
        edit: |s| &mut s.features.people.moderation.picker,
        open: |s| {
            let options = crate::features::people::dates::options(s);
            let moderation = &mut s.features.people.moderation;
            moderation.picker = Picker::for_days(&moderation.from, &moderation.to, options);
        },
        clear: |s, _tx| set_range(s, String::new(), String::new()),
        apply: |s, range, _tx| {
            let (from, to) = range.days();
            set_range(s, from, to);
        },
    };
    crate::features::people::dates::button(s, k, layer, bind)
}

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let moderation = &s.features.people.moderation;
    let bar = ui::filter_bar([types(s, k, layer), search(s, k), dates(s, k, layer)]);
    let content = match ui::loading(k, &moderation.load, |s: &mut State, _tx| data::refresh(s)) {
        Some(state) if moderation.rows.is_empty() => state,
        _ if moderation.shown.is_empty() => empty(s, k),
        _ => body(s, k),
    };
    let header = columns_menu::kit_header(Columns, s).build(k, layer);
    let detail = (!moderation.detail.is_empty()).then(|| {
        text(moderation.detail.clone())
            .key("moderation-detail")
            .font(k.ty.small)
            .color(k.c.text_muted)
            .px(crate::ui::edge())
            .pb(8.0)
    });
    let content = col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(header)
        .children(detail)
        .child(content.grow(1.0).min_h(0.0))
        .child(row_menu::entry(s, k, layer));
    ui::page("people-moderation", Some(bar), content)
}

fn empty(s: &State, k: &Kit) -> El {
    let (title, detail) = if s.features.people.moderation.rows.is_empty() {
        (
            i18n::t("ui.people.no_moderation", "Nothing moderated"),
            i18n::t(
                "ui.people.no_moderation_hint",
                "People you block or mute in VRChat will appear here.",
            ),
        )
    } else {
        (
            i18n::display("view.moderation.empty.no_moderation_rows_match_the_current_filters"),
            i18n::display(
                "view.moderation.label.broaden_the_type_filters_or_search_query_to_see_more_results",
            ),
        )
    };
    ui::empty(k, &icons::SHIELD, &title, &detail, None)
}

fn body(s: &State, k: &Kit) -> El {
    let moderation = &s.features.people.moderation;
    let count = moderation.shown.len();
    let noun = if count == 1 {
        i18n::display("view.moderation.label.moderation_row")
    } else {
        i18n::display("view.moderation.label.moderation_rows")
    };
    let on_phone = ui::phone();
    let rows = if on_phone { phone::list(s, k) } else { table(s, k) };
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(
            col().key("moderation-table-box").w_full().grow(1.0).min_h(0.0).px(if on_phone { 0.0 } else { 8.0 }).child(rows),
        )
        .child(
            row()
                .w_full()
                .px(crate::ui::edge())
                .py(4.0)
                .child(text(format!("{count} {noun}")).font(k.ty.small).color(k.c.text_faint)),
        )
}

pub(super) fn type_icon(kind: &str) -> &'static Icon {
    match kind {
        "block" => &icons::BAN,
        "unblock" => &icons::USER_ROUND_CHECK,
        "mute" => &icons::VOLUME_X,
        "unmute" => &icons::VOLUME2,
        "muteChat" => &icons::BELL_OFF,
        "unmuteChat" => &icons::MESSAGE_SQUARE_TEXT,
        _ => &icons::HAND,
    }
}

pub(super) fn delete_button(s: &State, k: &Kit, entry: &Row) -> El {
    let key = row_key(entry);
    let busy = s.features.people.moderation.deleting.as_ref() == Some(&key);
    let id = key.clone();
    let quick = crate::shell::shift_held(s);
    let button = if quick { ui::tinted(&icons::X, k.c.danger.icon) } else { IconButton::new(&icons::TRASH2) };
    button
        .variant(IconButtonVariant::GhostMuted)
        .label(i18n::display("common.actions.delete"))
        .help(i18n::t("ui.people.delete_hint", "Delete (Shift-click to skip the question)"))
        .disabled(busy)
        .on_press_tx(move |s: &mut State, tx| data::ask_delete(s, &id, tx))
        .build(k)
        .key(format!("moderation-delete-{key}"))
}

fn person(k: &Kit, key: String, id: &str, name: &str) -> El {
    let (id, title) = (id.to_owned(), name.to_owned());
    row()
        .key(key)
        .w_full()
        .role("button")
        .label(name.to_owned())
        .on_press_tx(move |s: &mut State, tx: &mut Tx| {
            if !id.is_empty() {
                crate::shell::inspect(s, Kind::User, &id, &title, tx);
            }
        })
        .child(text(name.to_owned()).font(k.ty.ui).color(k.c.text_base).truncate())
}

fn cell(s: &State, k: &Kit, at: usize, column: &str) -> Cell {
    let Some(entry) = s.features.people.moderation.row(at) else { return Cell::text("") };
    let key = row_key(entry);
    match column {
        "created" => Cell::text(crate::features::people::host::when(&entry.created)).muted(),
        "type" => {
            let color = if entry.moderation_type == "block" { k.c.danger.icon } else { k.c.icon_muted };
            Cell::el(
                row()
                    .gap(6.0)
                    .items_center()
                    .child(icon(type_icon(&entry.moderation_type), 14.0).color(color))
                    .child(
                        text(type_label(&entry.moderation_type))
                            .font(k.ty.ui)
                            .color(k.c.text_base)
                            .truncate(),
                    ),
            )
        }
        "sourceDisplayName" => Cell::el(person(
            k,
            format!("source-{key}"),
            &entry.source_user_id,
            source_name(entry),
        )),
        "targetDisplayName" => Cell::el(person(
            k,
            format!("target-{key}"),
            &entry.target_user_id,
            target_name(entry),
        )),
        // Only your own moderations can be lifted.
        "action" if entry.source_user_id == s.store.me() => Cell::el(delete_button(s, k, entry)),
        _ => Cell::text(""),
    }
}

pub(super) fn open_target(s: &mut State, key: &str, tx: &mut Tx) {
    let Some(entry) = s.features.people.moderation.by_key(key) else { return };
    let (id, name) = (entry.target_user_id.clone(), target_name(entry).to_owned());
    crate::shell::inspect(s, Kind::User, &id, &name, tx);
}

fn table(s: &State, k: &Kit) -> El {
    let kit = k.clone();
    let mut table = kit::table(
        Columns,
        s,
        |s: &State| s.features.people.moderation.shown.len(),
        |s: &State, i| s.features.people.moderation.row(i).map_or_else(String::new, row_key),
    )
    .name(i18n::display("table.moderation.action"))
    .cell(move |s: &State, i, id| cell(s, &kit, i, id))
    .on_open(open_target)
    .row(|s: &State, i, el| {
        let Some(entry) = s.features.people.moderation.row(i) else { return el };
        let key = row_key(entry);
        el.on_secondary_press(move |s: &mut State, press, _| row_menu::open(s, key.clone(), press))
    });
    // Little room goes to what was done to whom; who did it is nearly always you.
    let narrow = crate::shell::page_width(s) < 640.0;
    let wide = crate::shell::page_width(s) > ui::SPREAD_FROM;
    let shown = Columns.format().columns.iter().filter(|id| !narrow || **id != "sourceDisplayName");
    for id in shown {
        let title = if *id == "action" { String::new() } else { Columns.label(id) };
        let base = TableColumn::new(*id, title);
        let column = match *id {
            "created" => base.width(kit::date_width(146.0, 46.0)).min(130.0),
            "type" => {
                let keys: Vec<String> = TYPES.iter().map(|kind| format!("view.moderation.filters.{kind}")).collect();
                base.width(kit::width_for(128.0, keys.iter().map(String::as_str), 6.8, 40.0)).min(110.0)
            }
            "sourceDisplayName" => base.width(200.0).min(80.0),
            "targetDisplayName" => base.width(130.0).flex(2.0).min(100.0),
            _ => base.width(48.0).resizable(false).align(Align::End),
        };
        let column = if wide { ui::spread(column) } else { column };
        let column = if Columns.format().sortable.contains(id) { column.sortable() } else { column };
        table = table.column(column);
    }
    table.build(s, k).grow(1.0).min_h(0.0)
}
