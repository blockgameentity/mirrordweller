//! The tools page: search, quick access, recently used and the four groups.

use rune::{El, ScrollSpec, TextEdit, col, el, row, text};
use rune_kit::shell::SidebarRow;
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, TextInput};

use super::row::{Place, more, tool_row};
use super::{groups, trigger};
use crate::ui::ClearWhen as _;
use crate::i18n;
use crate::shell::is_tool_pinned;
use crate::state::State;
use crate::toolscatalog::{self, Tool};
use crate::ui::{self, icon_by_name, icons};

/// The narrowest a column of tools gets.
const COLUMN: f32 = 400.0;

fn search(s: &State, k: &Kit) -> El {
    let input = TextInput::new(&s.features.tools.catalog.query)
        .label(i18n::display("view.tools.filter_placeholder"))
        .placeholder(i18n::display("view.tools.filter_placeholder"))
        .width(None)
        .leading_icon(&icons::SEARCH)
        .clear_when_filled(&s.features.tools.catalog.query.text)
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.tools.catalog.query })
        .build(k);
    ui::search_box(input, 260.0)
}

fn available(s: &State, key: &str) -> Option<&'static Tool> {
    toolscatalog::tool(key)
        .filter(|tool| !s.features.tools.catalog.unavailable.contains_key(tool.key))
}

fn recent_chips(k: &Kit, tools: &[&'static Tool]) -> Vec<El> {
    if tools.is_empty() {
        return Vec::new();
    }
    let mut chips =
        vec![text(i18n::display("view.tools.recent")).font(k.ty.small).color(k.c.text_faint)];
    chips.extend(tools.iter().map(|tool| {
        let key = tool.key;
        Button::new(groups::title(tool))
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .icon(icon_by_name(tool.nav_icon))
            .on_press_tx(move |s: &mut State, tx| trigger(s, key, tx))
            .build(k)
            .key(format!("tool-recent-{key}"))
    }));
    chips
}

fn set_editing(s: &mut State, on: bool) {
    s.features.tools.catalog.editing = on;
}

/// The line under quick access: what was used last, and arranging.
fn quick_foot(k: &Kit, recent: &[&'static Tool], editing: bool) -> El {
    let label = i18n::display(if editing {
        "view.tools.quick_access.done"
    } else {
        "view.tools.quick_access.edit"
    });
    let chips = if editing { Vec::new() } else { recent_chips(k, recent) };
    let toggle = Button::new(label)
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press(move |s: &mut State| set_editing(s, !editing))
        .build(k)
        .key("tools-quick-edit");
    row()
        .key("tools-quick-foot")
        .w_full()
        .px(12.0)
        .pt(4.0)
        .gap(6.0)
        .items_center()
        .child(
            row()
                .key("tools-recent")
                .grow(1.0)
                .w(0.0)
                .gap(6.0)
                .items_center()
                .flex_wrap()
                .children(chips),
        )
        .child(toggle)
}

/// A quick access tool while arranging: its handle, its name and its menu.
fn drag_row(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    tool: &'static Tool,
    shown: &[&'static str],
    at: usize,
) -> El {
    let catalog = &s.features.tools.catalog;
    let keys = shown.to_vec();
    SidebarRow::new(groups::title(tool))
        .icon(&icons::GRIP_VERTICAL)
        .height(36.0)
        .trailing(more(s, k, layer, tool, Place::Quick(shown)))
        .reorder(
            &catalog.drag,
            at,
            shown.len(),
            |s: &mut State| &mut s.features.tools.catalog.drag,
            move |s: &mut State, from, to| {
                if groups::reorder(&mut s.features.tools.catalog.quick, &keys, from, to) {
                    super::save_quick(s);
                }
            },
        )
        .build(k)
        .key(format!("tool-drag-{}", tool.key))
}

fn quick_section(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let catalog = &s.features.tools.catalog;
    let quick: Vec<&'static Tool> =
        catalog.quick.iter().filter_map(|key| available(s, key)).collect();
    let keys: Vec<&'static str> = quick.iter().map(|tool| tool.key).collect();
    let recent: Vec<&'static Tool> = catalog
        .recent
        .iter()
        .filter_map(|key| available(s, key))
        .filter(|tool| !keys.contains(&tool.key) && !is_tool_pinned(s, tool.key))
        .collect();
    let editing = catalog.editing;
    let mut rows: Vec<El> = quick
        .iter()
        .enumerate()
        .map(|(at, &tool)| {
            if editing {
                drag_row(s, k, layer, tool, &keys, at)
            } else {
                tool_row(s, k, layer, tool, Place::Quick(&keys))
            }
        })
        .collect();
    if rows.is_empty() && editing {
        let hint = i18n::display("view.tools.quick_access.empty");
        rows.push(
            row()
                .key("tools-quick-empty")
                .role("button")
                .label(hint.clone())
                .focusable(true)
                .w_full()
                .px(12.0)
                .py(8.0)
                .radius(8.0)
                .hover_fill(k.c.hover)
                .on_press(|s: &mut State| set_editing(s, true))
                .child(text(hint).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap()),
        );
    }
    rows.push(quick_foot(k, &recent, editing));
    ui::section(k, &i18n::display("view.tools.quick_access.header"), rows).key("tools-quick")
}

/// Jumps to a heading of the page.
fn jumps(s: &State, k: &Kit) -> Vec<El> {
    let mut targets =
        vec![("tools-quick".to_owned(), i18n::display("view.tools.quick_access.header"))];
    targets.extend(groups::GROUPS.iter().filter(|&group| group.tools.iter().any(|key| available(s, key).is_some())).map(|group| (format!("tools-group-{}", group.key), i18n::t(group.title.0, group.title.1))));
    targets
        .into_iter()
        .map(|(target, label)| {
            let key = format!("tools-jump-{target}");
            ui::chip(k, &key, &label, false, move |_: &mut State, tx| tx.scroll_key_to(target.clone(), 8.0))
        })
        .collect()
}

/// Rules, apps and backups change inside dialogs this page opens, so what it
/// shows is read again whenever it has the window back.
fn returned() -> El {
    el().key("tools-returned").size(1.0, 1.0).on_visible(|s: &mut State, on, _tx| {
        if on {
            super::status_load::load_local(s);
        }
    })
}

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let catalog = &s.features.tools.catalog;
    let query = catalog.query.text.trim();
    let filtering = !query.is_empty();
    let mut blocks = Vec::new();
    let quick = !catalog.quick.is_empty() || !catalog.recent.is_empty() || catalog.editing;
    if !filtering && quick {
        blocks.push((catalog.quick.len() as f32 + 3.0, quick_section(s, k, layer)));
    }
    let mut shown = 0;
    for group in &groups::GROUPS {
        let tools: Vec<&'static Tool> = group
            .tools
            .iter()
            .filter_map(|key| available(s, key))
            // A tool in quick access or the sidebar is listed there, not twice.
            .filter(|tool| {
                filtering
                    || catalog.editing
                    || !(catalog.quick.iter().any(|it| it == tool.key)
                        || is_tool_pinned(s, tool.key))
            })
            .filter(|tool| groups::matches(tool, query))
            .collect();
        if tools.is_empty() {
            continue;
        }
        shown += tools.len();
        let rows: Vec<El> =
            tools.iter().map(|&tool| tool_row(s, k, layer, tool, Place::Group)).collect();
        let title = i18n::t(group.title.0, group.title.1);
        let block = ui::section(k, &title, rows).key(format!("tools-group-{}", group.key));
        blocks.push((tools.len() as f32 + 1.0, block));
    }
    let content = if filtering && shown == 0 {
        ui::empty(
            k,
            &icons::SEARCH,
            &i18n::display("view.tools.filter_empty"),
            &i18n::t("ui.tools.filter_hint", "Search by a tool's name or what it does."),
            None,
        )
    } else {
        col()
            .key("tools-scroll")
            .w_full()
            .h_full()
            .min_h(0.0)
            .px(8.0)
            .pt(if ui::phone() { 4.0 } else { 0.0 })
            .scroll(ScrollSpec::default())
            .child(ui::flow::columns(crate::shell::page_width(s) - 16.0, COLUMN, blocks).key("tools-column"))
    };
    if s.ui.open.is_none() {
        layer.push(returned());
    }
    let mut jumps = if filtering { Vec::new() } else { jumps(s, k) };
    if !quick && !filtering {
        // Nothing is there yet, so its heading would stand over nothing.
        jumps.remove(0);
        let label = i18n::display("view.tools.quick_access.edit");
        jumps.push(ui::icon_button(k, "tools-quick-edit", &icons::PENCIL, &label, false, |s, _| set_editing(s, true)));
    }
    let bar = if ui::phone() {
        col().w_full().child(ui::filter_bar([search(s, k)])).child(ui::chip_bar("tools-jumps", jumps))
    } else {
        ui::filter_bar(std::iter::once(search(s, k)).chain(jumps)).flex_wrap()
    };
    ui::page("tools", Some(bar), content)
}
