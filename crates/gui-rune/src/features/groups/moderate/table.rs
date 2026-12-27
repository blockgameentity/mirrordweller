//! The members, bans, invites, requests and blocks as tables.

use std::rc::Rc;

use rune::{Align, El, col, row, spacer, text};
use rune_kit::{ButtonVariant, Cell, Checkbox, Kit, Spinner, Table, TableColumn, TableStyle};
use serde_json::Value;

use super::cells::{cell, open_user};
use super::{Moderate, Tab, grid, grid_menu, load, record};
use crate::features::groups::host::str_of;
use crate::features::groups::widgets::{button, icon_button, search, select};
use crate::i18n;
use crate::state::State;
use crate::ui::table_layout::kit::{self, Persisted};
use crate::ui::{self, icons};

const ROW: f32 = 44.0;

/// Why a list has no rows, when `search` is what it was searched for.
#[must_use]
pub fn nothing(search: &str) -> String {
    if search.trim().is_empty() {
        i18n::t("ui.list.empty", "This list is empty")
    } else {
        i18n::display("common.no_matching_records")
    }
}

/// The rows the filter leaves, in the chosen order.
#[must_use]
pub fn visible(moderate: &Moderate) -> Vec<&Value> {
    let table = moderate.table();
    // Members are searched and sorted by VRChat.
    if moderate.tab == Tab::Members {
        return table.rows.iter().collect();
    }
    let needle = table.filter.text.trim().to_lowercase();
    let mut rows: Vec<&Value> = table
        .rows
        .iter()
        .filter(|row| needle.is_empty() || record::haystack(&moderate.profile, row).contains(&needle))
        .collect();
    if let Some((column, dir)) = moderate.grids.0[moderate.tab as usize].table.sort() {
        rows.sort_by(|a, b| {
            let order = match column {
                "user" => record::label(a).to_lowercase().cmp(&record::label(b).to_lowercase()),
                "status" => record::status(a).cmp(record::status(b)),
                _ => record::date(a).cmp(record::date(b)),
            };
            if dir == rune_kit::SortDir::Descending { order.reverse() } else { order }
        });
    }
    rows
}

/// Whether rows of `tab` can be selected.
#[must_use]
pub fn selectable(tab: Tab) -> bool {
    matches!(tab, Tab::Members | Tab::Bans)
}

/// The bar wraps, so the search gives up width before the buttons go to a second line.
fn search_field(input: El) -> El {
    if ui::phone() {
        return ui::search_box(input, 220.0);
    }
    input.grow(1.0).w(0.0).min_w(130.0).max_w(220.0)
}

fn member_controls(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let moderate = &s.features.groups.moderate;
    let query = &moderate.members;
    let box_ = rune_kit::TextInput::new(&query.search).leading_icon(&icons::SEARCH)
        .label(i18n::display("dialog.group.members.search"))
        .placeholder(i18n::display("dialog.group.members.search"))
        .on_edit(|s: &mut State| &mut s.features.groups.moderate.members.search)
        .on_change(load::typed)
        .build(k)
        .key("member-search");
    let box_ = search_field(box_);
    let mut out = vec![box_];
    if query.searching() {
        return out;
    }
    let sorts = vec![
        i18n::display("dialog.group.members.sorting.joined_at_desc"),
        i18n::display("dialog.group.members.sorting.joined_at_asc"),
    ];
    let current = usize::from(query.oldest_first);
    out.push(select(s, k, layer, ("member-sort", &i18n::display("dialog.screenshot_metadata.sort")), sorts, current, |s, at, _| {
        s.features.groups.moderate.members.oldest_first = at == 1;
        load::members(s, false);
    }));
    let roles = moderate.profile["roles"].as_array().map(Vec::as_slice).unwrap_or_default();
    let mut names = vec![i18n::display("dialog.group.label.all_roles")];
    let mut ids = vec![String::new()];
    for role in roles {
        names.push(str_of(role, "name").to_owned());
        ids.push(str_of(role, "id").to_owned());
    }
    let current = ids.iter().position(|id| *id == query.role).unwrap_or(0);
    out.push(select(s, k, layer, ("member-role", &i18n::display("dialog.group.label.role")), names, current, move |s, at, _| {
        s.features.groups.moderate.members.role = ids.get(at).cloned().unwrap_or_default();
        load::members(s, false);
    }));
    out
}

fn filter_control(s: &State, k: &Kit) -> El {
    let moderate = &s.features.groups.moderate;
    let label = i18n::display_with(
        "dialog.group.dynamic.search_value",
        &[("value", &i18n::display(moderate.tab.label_key()))],
    );
    let input = search(k, "moderation-filter", &moderate.table().filter, &label, |s: &mut State| {
        &mut s.features.groups.moderate.table_mut().filter
    });
    search_field(input)
}

fn toolbar(s: &State, k: &Kit, layer: &mut Vec<El>, rows: &[Value]) -> El {
    let shown = rows.len();
    let moderate = &s.features.groups.moderate;
    let tab = moderate.tab;
    let loaded = moderate.table().rows.len();
    let mut bar = row().key("moderation-toolbar").w_full().px(16.0).gap(6.0).items_center().flex_wrap();
    if selectable(tab) {
        bar = bar.child(select_all(s, k, rows));
        let picked = moderate.table().selected.len();
        // A short window scrolls the desk, which leaves the bar below the fold.
        if picked > 0 && moderate.short() {
            let label = i18n::display_with("dialog.group_member_moderation.selected_users_count", &[("count", &picked.to_string())]);
            bar = bar.child(button(k, "moderation-picked", &label, ButtonVariant::Neutral, |_, tx| {
                tx.scroll_to("moderation-desk", 0.0, 10_000.0);
            }));
        }
    }
    let count = if tab == Tab::Members {
        bar = bar.children(member_controls(s, k, layer));
        i18n::display_with("dialog.group_member_moderation.loaded_count", &[("count", &loaded.to_string())])
    } else {
        bar = bar.child(filter_control(s, k));
        format!("{shown}/{loaded}")
    };
    let buttons = row()
        .gap(6.0)
        .items_center()
        .children((!moderate.listed()).then(|| grid_menu::button(s, k, layer, tab)))
        .child(icon_button(
            k,
            "moderation-export",
            &icons::DOWNLOAD,
            &i18n::t("ui.groups.export_json", "Export JSON"),
            super::view::export_json,
        ));
    bar = bar
        .child(text(count).font(k.ty.small).color(k.c.text_muted))
        .child(spacer())
        .child(buttons);
    if tab == Tab::Bans && super::can(&moderate.profile, "group-bans-manage") {
        bar = bar.child(button(
            k,
            "moderation-import",
            &i18n::display("dialog.group_member_moderation.import_bans"),
            ButtonVariant::Neutral,
            |s, _| super::import::open(s),
        ));
    }
    bar
}

/// Row height and the pinned checkbox column.
pub fn styled(table: Table<State>, k: &Kit, tab: Tab) -> Table<State> {
    let mut style = TableStyle::from_kit(k);
    style.row_height = if tab == Tab::Logs { 58.0 } else { ROW };
    // The kit pins only leading columns, so the flexing ones share the width
    // and the actions stay on screen; dragging them wider scrolls sideways.
    table.style(style).frozen_columns(usize::from(selectable(tab)))
}

/// The box in the toolbar (the kit's headers hold only text): every row on screen, or none of them.
fn select_all(s: &State, k: &Kit, rows: &[Value]) -> El {
    let selected = &s.features.groups.moderate.table().selected;
    let users: Vec<String> =
        rows.iter().map(|row| record::user_id(row).to_owned()).filter(|id| !id.is_empty()).collect();
    let all = !users.is_empty() && users.iter().all(|id| selected.contains(id));
    Checkbox::new(all)
        .label(i18n::display("dialog.group_member_moderation.select_all"))
        .on_toggle(move |s: &mut State| {
            let selected = &mut s.features.groups.moderate.table_mut().selected;
            for id in &users {
                if all {
                    selected.remove(id);
                } else {
                    selected.insert(id.clone());
                }
            }
        })
        .build(k)
        .key("select-all")
}

fn actions_width(tab: Tab) -> f32 {
    match tab {
        Tab::Requests => 176.0,
        Tab::Members | Tab::Invites => 92.0,
        _ => 104.0,
    }
}

/// Flexing by React's widths, so they fit the desk. Saved widths win.
fn column(tab: Tab, id: &str) -> TableColumn {
    let title = match id {
        "select" => String::new(),
        "detail" => format!(
            "{} / {}",
            i18n::display("dialog.group_member_moderation.roles"),
            i18n::display("dialog.group_member_moderation.description"),
        ),
        _ => grid_menu::label(tab, id),
    };
    let base = TableColumn::new(id, title);
    let sized = match id {
        "select" => base.width(36.0).min(36.0).resizable(false),
        "user" => base.flex(300.0).min(80.0),
        "detail" => base.flex(240.0).min(60.0),
        "status" => base.flex(140.0).min(64.0),
        "date" => base.flex(170.0).min(96.0),
        _ => base.width(actions_width(tab)).min(actions_width(tab)).resizable(false).align(Align::End),
    };
    grid::sortable(tab, id, sized)
}

/// Reaching the last member asks for the page after it.
pub fn more_on_last(s: &State, tab: Tab, at: usize, count: usize, row: El) -> El {
    let members = &s.features.groups.moderate.members;
    if tab != Tab::Members || at + 1 != count || !members.has_more {
        return row;
    }
    row.on_visible(|s: &mut State, seen, _| {
        if seen {
            load::members(s, true);
        }
    })
}

fn build(s: &State, k: &Kit, rows: Rc<Vec<Value>>) -> El {
    let moderate = &s.features.groups.moderate;
    let tab = moderate.tab;
    let (count, ids, cells, opened) = (rows.len(), rows.clone(), rows.clone(), rows.clone());
    let kit = k.clone();
    let table = kit::table(
        tab,
        s,
        move |_: &State| count,
        move |_: &State, at| ids.get(at).map_or_else(String::new, |it| format!("{at}-{}", record::user_id(it))),
    );
    let mut table = styled(table, k, tab)
        .name(i18n::display(tab.label_key()))
    .cell(move |s: &State, at, id| {
        cells.get(at).map_or_else(|| Cell::text(""), |entry| Cell::el(cell(s, &kit, entry, id)))
    })
    .row(move |s: &State, at, el| more_on_last(s, tab, at, count, el))
    .on_open(move |s: &mut State, row_id, tx| {
        let found = row_id.split('-').next().and_then(|at| at.parse::<usize>().ok()).and_then(|at| opened.get(at));
        if let Some(entry) = found {
            open_user(s, record::user_id(entry), &record::label(entry), tx);
        }
    });
    for id in tab.format().columns {
        table = table.column(column(tab, id));
    }
    table.build(s, k)
}

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let moderate = &s.features.groups.moderate;
    let tab = moderate.tab;
    let rows: Rc<Vec<Value>> = Rc::new(visible(moderate).into_iter().cloned().collect());
    let bar = toolbar(s, k, layer, &rows);
    let load_state = &moderate.table().load;
    let body = if let Some(state) = ui::loading(k, load_state, move |s, _| load::tab(s, tab)) {
        state
    } else if rows.is_empty() {
        ui::empty(k, &icons::USERS_ROUND, &nothing(&moderate.table().filter.text), "", None)
    } else if moderate.listed() {
        super::phone::users(s, k, rows)
    } else {
        col().w_full().h_full().px(16.0).child(build(s, k, rows).grow(1.0).min_h(0.0))
    };
    let menu = grid_menu::header(s, k, layer, tab);
    let mut out = col()
        .w_full()
        .h_full()
        .gap(8.0)
        .child(bar)
        .child(col().w_full().h(0.0).grow(1.0).child(body))
        .child(menu);
    if tab == Tab::Members && moderate.members.loading_more {
        out = out.child(row().w_full().justify_center().py(4.0).child(Spinner::new().build(k)));
    }
    if selectable(tab) && !moderate.table().selected.is_empty() {
        out = out.child(super::bulk::bar(s, k, layer));
    }
    out
}
