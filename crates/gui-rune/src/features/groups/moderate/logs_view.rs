//! The audit log's toolbar, rows and export dialog.

use std::rc::Rc;

use rune::{El, col, row, spacer, text};
use rune_kit::{ButtonVariant, Cell, Checkbox, Dialog, Kit, TableColumn, TextArea};
use serde_json::Value;

use super::logs::{self, COLUMNS};
use super::{Tab, grid, grid_menu};
use crate::entitydialog::Kind as Entity;
use crate::features::now::info;
use crate::features::groups::host::str_of;
use crate::features::groups::widgets::{button, dialog_body, icon_button, item, menu, search};
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::ui::table_layout::kit::{self, Persisted};
use crate::ui::{self, icons};

fn type_menu(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let logs_state = &s.features.groups.moderate.logs;
    let label = if logs_state.chosen.is_empty() {
        i18n::display("dialog.group_member_moderation.filter_type")
    } else {
        format!("{}/{}", logs_state.chosen.len(), logs_state.types.len())
    };
    let trigger = button(k, "log-types-button", &label, ButtonVariant::Neutral, |s, _| {
        s.ui.toggle("log-types");
    });
    let mut list = menu(s, "log-types", trigger);
    for kind in &logs_state.types {
        let name = kind.clone();
        let on = logs_state.chosen.contains(kind);
        let entry = rune_kit::MenuItem::new(logs::type_name(kind)).checked(on).on_select_tx(
            move |s: &mut State, _| {
                // The menu stays open so several types can be ticked.
                let chosen = &mut s.features.groups.moderate.logs.chosen;
                if !chosen.remove(&name) {
                    chosen.insert(name.clone());
                }
                logs::load(s);
            },
        );
        list = list.item(entry);
    }
    list = list.separator().item(item(&i18n::display("common.actions.clear"), |s, _| {
        s.features.groups.moderate.logs.chosen.clear();
        logs::load(s);
    }).icon(&icons::X));
    list.build(k, layer)
}

fn toolbar(s: &State, k: &Kit, layer: &mut Vec<El>, shown: usize) -> El {
    let logs_state = &s.features.groups.moderate.logs;
    let hint = i18n::display("dialog.group.posts.search_placeholder");
    let count = logs_state.rows.len();
    let count = if shown == count { String::new() } else { format!("{shown}/{count}") };
    row()
        .key("log-toolbar")
        .w_full()
        .px(16.0)
        .gap(6.0)
        .items_center()
        .flex_wrap()
        .child(ui::search_box(
            search(k, "log-search", &logs_state.search, &hint, |s: &mut State| {
                &mut s.features.groups.moderate.logs.search
            }),
            220.0,
        ))
        .child(type_menu(s, k, layer))
        .child(text(count).font(k.ty.small).color(k.c.text_muted))
        .children((!ui::phone()).then(spacer))
        .children((!s.features.groups.moderate.listed()).then(|| grid_menu::button(s, k, layer, Tab::Logs)))
        .child(export_menu(s, k, layer))
}

/// The two kinds of file the log can be saved as.
fn export_menu(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let name = i18n::display("view.favorite.export");
    let trigger = icon_button(k, "log-export-button", &icons::DOWNLOAD, &name, |s, _| s.ui.toggle("log-export-menu"));
    menu(s, "log-export-menu", trigger)
        .item(item(&i18n::t("ui.groups.export_json", "Export JSON"), super::view::export_json).icon(&icons::DATABASE))
        .item(item(&i18n::display("dialog.group_member_moderation.export_logs"), |s, _| {
            s.features.groups.moderate.logs.export_open = true;
        }).icon(&icons::FILE_TEXT))
        .build(k, layer)
}

/// The filtered events in the header's order.
#[must_use]
pub fn shown(moderate: &super::Moderate) -> Vec<&Value> {
    logs::visible(&moderate.logs, moderate.grids.0[Tab::Logs as usize].table.sort())
}

fn cell(s: &State, k: &Kit, entry: &Value, column: &str) -> El {
    let small = |value: String| text(value).font(k.ty.small).color(k.c.text_muted).truncate().w_full();
    let or_dash = |value: &str| if value.is_empty() { "\u{2014}".to_owned() } else { value.to_owned() };
    match column {
        "created" => small(or_dash(&super::cells::day_over_time(&s.features.groups.moderate, logs::created(entry)))).wrap().max_lines(2),
        "type" => {
            let kind = str_of(entry, "eventType");
            let name = if kind.is_empty() { or_dash(kind) } else { logs::type_name(kind) };
            text(name).font(k.ty.small_medium).color(k.c.text_base).wrap().max_lines(2).w_full()
        }
        "actor" => {
            let id = str_of(entry, "actorId").to_owned();
            let shown = logs::actor(entry);
            text(or_dash(&shown))
                .key(format!("actor-{}", str_of(entry, "id")))
                .role("button")
                .label(shown.clone())
                .font(k.ty.ui_medium)
                .color(k.c.text_base)
                .truncate()
                .w_full()
                .on_press_tx(move |s: &mut State, tx| {
                    if !id.is_empty() {
                        crate::shell::inspect(s, Entity::User, &id, &shown, tx);
                    }
                })
        }
        "description" => {
            let about = or_dash(str_of(entry, "description"));
            let words = text(about.clone()).font(crate::ui::small_print(k)).color(k.c.text_base).wrap().max_lines(3).w_full().help(about);
            let target = str_of(entry, "targetId");
            if target.starts_with("wrld_") { world_target(s, k, entry, target, words) } else { words }
        }
        _ => {
            let data = logs::data_lines(&entry["data"]);
            let out = small(or_dash(&data)).wrap().max_lines(3);
            if data.is_empty() { out } else { out.help(data) }
        }
    }
}

/// The world an entry is about, by name, above its description.
fn world_target(s: &State, k: &Kit, entry: &Value, target: &str, words: El) -> El {
    let name = info::world_name(s, target, None);
    let id = parse_location(target).world_id;
    let title = name.clone();
    let link = text(name.clone())
        .key(format!("world-{}", str_of(entry, "id")))
        .role("button")
        .label(name)
        .font(k.ty.small_medium)
        .color(k.c.text_base)
        .truncate()
        .w_full()
        .on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, Entity::World, &id, &title, tx);
        });
    col().w_full().gap(2.0).child(link).child(words)
}

fn column(id: &str) -> TableColumn {
    let base = TableColumn::new(id, grid_menu::label(Tab::Logs, id));
    let sized = match id {
        "created" => base.flex(180.0).min(96.0),
        "type" => base.flex(190.0).min(80.0),
        "actor" => base.flex(200.0).min(100.0),
        _ => base.flex(320.0).min(100.0),
    };
    grid::sortable(Tab::Logs, id, sized)
}

fn build(s: &State, k: &Kit, rows: Rc<Vec<Value>>) -> El {
    let (count, ids, cells) = (rows.len(), rows.clone(), rows);
    let kit = k.clone();
    let table = kit::table(
        Tab::Logs,
        s,
        move |_: &State| count,
        move |_: &State, at| ids.get(at).map_or_else(String::new, |it| format!("{at}-{}", str_of(it, "id"))),
    );
    let mut table = super::table::styled(table, k, Tab::Logs)
        .name(i18n::display("dialog.group_member_moderation.logs"))
    .cell(move |s: &State, at, id| {
        cells.get(at).map_or_else(|| Cell::text(""), |entry| Cell::el(cell(s, &kit, entry, id)))
    });
    for id in Tab::Logs.format().columns {
        table = table.column(column(id));
    }
    table.build(s, k)
}

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let logs_state = &s.features.groups.moderate.logs;
    let rows: Rc<Vec<Value>> = Rc::new(shown(&s.features.groups.moderate).into_iter().cloned().collect());
    let bar = toolbar(s, k, layer, rows.len());
    let body = if let Some(state) = ui::loading(k, &logs_state.load, |s, _| logs::load(s)) {
        state
    } else if rows.is_empty() {
        let title = i18n::display_with(
            "dialog.group.dynamic.no_value",
            &[("value", &i18n::display("dialog.group_member_moderation.logs"))],
        );
        ui::empty(k, &icons::SHIELD_USER, &title, "", None)
    } else if s.features.groups.moderate.listed() {
        super::phone::log(k, rows)
    } else {
        col().w_full().h_full().px(16.0).child(build(s, k, rows).grow(1.0).min_h(0.0))
    };
    let menu = grid_menu::header(s, k, layer, Tab::Logs);
    col()
        .w_full()
        .h_full()
        .gap(8.0)
        .child(bar)
        .child(col().w_full().h(0.0).grow(1.0).child(body))
        .child(menu)
}

pub fn export_dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let logs_state = &s.features.groups.moderate.logs;
    if !logs_state.export_open {
        return;
    }
    let rows: Vec<&Value> = logs_state.rows.iter().collect();
    let content = logs::csv(&rows, &logs_state.skipped);
    let mut columns = Vec::new();
    for (key, label) in COLUMNS {
        columns.push(
            Checkbox::new(!logs_state.skipped.contains(key))
                .label(i18n::display(label))
                .on_toggle(move |s: &mut State| {
                    let skipped = &mut s.features.groups.moderate.logs.skipped;
                    if !skipped.remove(key) {
                        skipped.insert(key);
                    }
                })
                .build(k),
        );
    }
    let preview = rune::TextEdit::new(content.clone());
    let copy = button(
        k,
        "csv-copy",
        &i18n::display("common.actions.copy"),
        ButtonVariant::Contrast,
        move |s, tx| {
            tx.copy(content.clone());
            s.ui.toasts.success(i18n::display("dialog.group_member_moderation.export_logs_copied"));
        },
    );
    let content = col()
        .w_full()
        .gap(12.0)
        .child(crate::ui::ticks(columns))
        .child(TextArea::new(&preview).rows(12).width(None).label("CSV").build(k).key("csv-preview"))
        .child(row().w_full().justify_end().child(copy));
    Dialog::new("log-export", i18n::display("dialog.group_member_moderation.export_logs"))
        .open(true)
        .width(640.0)
        .fit()
        .child(dialog_body("log-export-body", content))
        .on_close(|s: &mut State| s.features.groups.moderate.logs.export_open = false)
        .build(k, layer);
}
