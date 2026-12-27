//! One tool as a row: what it is, what it is doing, its switch and its menu.

use rune::{El, Tx, col, el, icon, row, text};
use rune_kit::{IconButton, IconButtonVariant, Kit, Menu, MenuItem, context_menu};

use super::status::{Item, Line, Tone};
use super::{groups, toggle, trigger};
use crate::features::tools::common;
use crate::i18n;
use crate::shell::{is_tool_pinned, pin_tool, unpin_tool};
use crate::state::State;
use crate::toolscatalog::Tool;
use crate::ui::{icon_by_name, icons};

/// Where a row is listed, which decides what its menu offers.
#[derive(Clone, Copy)]
pub(super) enum Place<'a> {
    /// In quick access, between the other keys shown there.
    Quick(&'a [&'static str]),
    Group,
}

fn menu_key(tool: &str) -> String {
    format!("tool-menu:{tool}")
}

fn entry(
    menu: Menu,
    icon: &'static rune::Icon,
    label: String,
    act: impl Fn(&mut State, &mut Tx) + 'static,
) -> Menu {
    menu.item(MenuItem::new(label).icon(icon).on_select_tx(move |s: &mut State, tx| {
        s.ui.open = None;
        act(s, tx);
    }))
}

pub(super) fn more(s: &State, k: &Kit, layer: &mut Vec<El>, tool: &'static Tool, place: Place<'_>) -> El {
    let key = tool.key;
    let label = i18n::display("view.tools.quick_access.actions");
    let button = IconButton::new(&icons::ELLIPSIS)
        .variant(IconButtonVariant::GhostMuted)
        .label(i18n::labelled(&label, groups::title(tool)))
        .on_press(move |s: &mut State| {
            s.features.tools.catalog.menu_at = None;
            s.ui.toggle(&menu_key(key));
        })
        .build(k)
        .key(format!("tool-more-{key}"));
    if !s.ui.is_open(&menu_key(key)) {
        return button;
    }
    let catalog = &s.features.tools.catalog;
    let mut menu = match catalog.menu_at {
        Some(at) => context_menu(menu_key(key), button, Some(at)),
        None => Menu::new(menu_key(key)).trigger(button).open(true),
    }
    .on_close(|s: &mut State| s.ui.open = None);
    menu = entry(menu, &icons::MAXIMIZE2, i18n::display("common.actions.open"), move |s, tx| trigger(s, key, tx));
    let listed = catalog.quick.iter().any(|it| it == key);
    if listed {
        if let Place::Quick(shown) = place {
            let keys = shown.to_vec();
            let at = keys.iter().position(|it| *it == key);
            for (up, label, on) in [
                (true, i18n::display("side_panel.settings.custom_tabs.move_up"), at.is_some_and(|at| at > 0)),
                (
                    false,
                    i18n::display("side_panel.settings.custom_tabs.move_down"),
                    at.is_some_and(|at| at + 1 < keys.len()),
                ),
            ] {
                if on {
                    let keys = keys.clone();
                    menu = entry(menu, if up { &icons::ARROW_UP } else { &icons::ARROW_DOWN }, label, move |s, _| {
                        groups::shift(&mut s.features.tools.catalog.quick, &keys, key, up);
                        super::save_quick(s);
                    });
                }
            }
        }
        menu = entry(menu, &icons::STAR_OFF, i18n::display("view.tools.quick_access.remove"), move |s, _| {
            groups::remove(&mut s.features.tools.catalog.quick, key);
            super::save_quick(s);
        });
    } else {
        menu = entry(menu, &icons::STAR, i18n::display("view.tools.quick_access.add"), move |s, _| {
            if groups::add(&mut s.features.tools.catalog.quick, key) {
                super::save_quick(s);
            } else {
                s.ui.toasts.info(i18n::display("view.tools.quick_access.already_added"));
            }
        });
    }
    if tool.nav_eligible {
        menu = sidebar_entry(s, menu, key);
    }
    menu.build(k, layer)
}

fn sidebar_entry(s: &State, menu: Menu, key: &'static str) -> Menu {
    let pinned = is_tool_pinned(s, key);
    let label = i18n::display("view.tools.quick_access.sidebar_shortcut");
    let item = MenuItem::new(label).icon(&icons::PANEL_LEFT).checked(pinned).on_select_tx(move |s: &mut State, _tx| {
        s.ui.open = None;
        if pinned {
            unpin_tool(s, key);
        } else {
            pin_tool(s, key);
        }
        // Neither does anything before the stored sidebar has been read.
        if is_tool_pinned(s, key) == pinned {
            s.ui.toasts.error(i18n::display(if pinned {
                "view.tools.toast.failed_to_unpin_tool_from_navigation"
            } else {
                "view.tools.toast.failed_to_pin_tool_to_navigation"
            }));
        } else {
            s.ui.toasts.success(i18n::display(if pinned {
                "nav_menu.custom_nav.unpinned"
            } else {
                "nav_menu.custom_nav.pinned"
            }));
        }
    });
    menu.item(item)
}

fn tone_color(k: &Kit, tone: Tone) -> rune::Color {
    match tone {
        Tone::Active => k.c.text_accent,
        Tone::Neutral => k.c.text_faint,
    }
}

fn status_text(k: &Kit, key: &str, line: &Line<'_>) -> Option<El> {
    (!line.text.is_empty()).then(|| {
        let color = tone_color(k, line.tone);
        row()
            .key(format!("tool-status-{key}"))
            .gap(6.0)
            .items_center()
            .child(el().size(6.0, 6.0).radius(3.0).fill(color))
            .child(text(line.text.clone()).font(k.ty.small).color(color))
    })
}

fn switch(k: &Kit, tool: &'static str, item: Option<&str>, label: &str, on: bool) -> El {
    let key = format!("tool-switch-{tool}-{}", item.unwrap_or_default());
    let item = item.map(str::to_owned);
    common::switch(k, &key, label, on, move |s, _| toggle::set(s, tool, item.clone(), !on))
}

/// A rule or an app under its tool.
fn item_row(k: &Kit, tool: &'static str, item: &Item) -> El {
    let color = if item.on { k.c.text_base } else { k.c.text_muted };
    row()
        .key(format!("tool-item-{tool}-{}", item.id))
        .w_full()
        .py(4.0)
        .pl(40.0)
        .pr(48.0)
        .gap(12.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .child(
            col()
                .key(format!("tool-item-open-{tool}-{}", item.id))
                .role("button")
                .label(item.label.clone())
                .focusable(true)
                .grow(1.0)
                .w(0.0)
                .on_press_tx(move |s: &mut State, tx| trigger(s, tool, tx))
                .child(text(item.label.clone()).font(k.ty.small_medium).color(color).truncate())
                .child(text(item.detail.clone()).font(k.ty.small).color(k.c.text_faint).truncate()),
        )
        .child(switch(k, tool, Some(&item.id), &item.label, item.on))
}

/// The row of `tool`, with its rules or apps under it when they are unfolded.
pub(super) fn tool_row(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    tool: &'static Tool,
    place: Place<'_>,
) -> El {
    let key = tool.key;
    let title = groups::title(tool);
    let catalog = &s.features.tools.catalog;
    let line = catalog.status.line(key);
    let open = !catalog.collapsed.contains(key);
    let items = line.as_ref().map_or(&[][..], |line| line.items);

    let words = col()
        .key(format!("tool-open-{key}"))
        .role("button")
        .label(title.clone())
        .focusable(true)
        .grow(1.0)
        .w(0.0)
        .gap(2.0)
        .on_press_tx(move |s: &mut State, tx| trigger(s, key, tx))
        .child(text(title.clone()).font(k.ty.ui_medium).color(k.c.text_base).wrap())
        .child(text(groups::description(tool)).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap())
        .children(line.as_ref().and_then(|line| status_text(k, key, line)));

    let fold = (!items.is_empty()).then(|| {
        let label = i18n::display("view.tools.status.show_details");
        IconButton::new(if open { &icons::CHEVRON_UP } else { &icons::CHEVRON_DOWN })
            .variant(IconButtonVariant::GhostMuted)
            .label(i18n::labelled(&label, &title))
            .help(label)
            .on_press(move |s: &mut State| {
                let collapsed = &mut s.features.tools.catalog.collapsed;
                if !collapsed.remove(key) {
                    collapsed.insert(key);
                }
            })
            .build(k)
            .key(format!("tool-fold-{key}"))
    });

    let editing = catalog.editing;
    let arrange = editing.then(|| {
        let listed = catalog.quick.iter().any(|it| it == key);
        let label = i18n::display(if listed {
            "view.tools.quick_access.remove"
        } else {
            "view.tools.quick_access.add"
        });
        IconButton::new(if listed { &icons::MINUS } else { &icons::PLUS })
            .variant(IconButtonVariant::GhostMuted)
            .label(i18n::labelled(&label, &title))
            .help(label)
            .on_press(move |s: &mut State| {
                let quick = &mut s.features.tools.catalog.quick;
                if listed {
                    groups::remove(quick, key);
                } else {
                    groups::add(quick, key);
                }
                super::save_quick(s);
            })
            .build(k)
            .key(format!("tool-arrange-{key}"))
    });
    // Arranging is about the tools themselves, so their rules stay folded away.
    let items = if editing { &[][..] } else { items };
    let fold = fold.filter(|_| !editing);

    let head = row()
        .key(format!("tool-{key}"))
        .w_full()
        .py(8.0)
        .px(12.0)
        .gap(12.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_secondary_press(move |s: &mut State, at, _tx| {
            s.features.tools.catalog.menu_at = Some(at);
            s.ui.open = Some(menu_key(key));
        })
        .child(icon(icon_by_name(tool.nav_icon), 16.0).color(k.c.icon_muted))
        .child(words)
        .children(is_tool_pinned(s, key).then(|| {
            icon(&icons::PANEL_LEFT, 16.0)
                .color(k.c.icon_muted)
                .label(i18n::display("view.tools.quick_access.sidebar_shortcut"))
                .key(format!("tool-pinned-{key}"))
        }))
        .children(
            line.as_ref()
                .and_then(|line| line.on)
                .map(|on| switch(k, key, None, &title, on)),
        )
        .children(fold)
        .children(arrange)
        .child(more(s, k, layer, tool, place));

    col()
        .key(format!("tool-block-{key}"))
        .w_full()
        .child(head)
        .children(items.iter().filter(|_| open).map(|item| item_row(k, key, item)))
}
