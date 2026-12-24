//! The middle of the window: a page under its title, tabs and buttons.

use rune::{El, col, row, text};
use rune_kit::Kit;

use super::{go, page_width};
use crate::features::FEATURES;
use crate::section::Section;
use crate::state::{Route, State};
use crate::ui;

/// The page with its title, its section's tabs and its own actions.
pub(super) fn main_pane(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> El {
    let section = Section::of(route);
    let title = section.map_or_else(|| crate::section::page_label(route), Section::label);
    let mut actions = Vec::new();
    for feature in FEATURES {
        actions.extend((feature.actions)(s, k, layer, route));
    }
    let width = page_width(s);
    let phone = super::is_phone(s);
    let wrap_tabs = width > 0.0 && width < 520.0;
    // With room for it, the tabs stand beside the title instead of under it.
    let together = width >= ONE_LINE_HEAD;
    // Now's columns reach up to the line under the tabs; its bar brings the space.
    let under = if route == Route::FriendLocations { 0.0 } else { 10.0 };
    let pad_x = if phone { 12.0 } else { 20.0 };
    let tab_pad_x = if phone { 6.0 } else { 12.0 };
    let (beside, below) = match section.map(|section| tabs(k, section, route, phone, wrap_tabs)) {
        Some(tabs) if together => (Some(tabs.shrink()), None),
        other => (None, other.map(|tabs| underlined(k, tabs.w_full().px(tab_pad_x)).mb(under))),
    };
    let head = if phone && !actions.is_empty() {
        col()
            .key("page-head")
            .w_full()
            .px(pad_x)
            .py(6.0)
            .gap(6.0)
            .child(
                text(title.to_owned())
                    .key("page-title")
                    .font(rune::TextStyle::new(18.0, 650.0))
                    .color(k.c.text_base),
            )
            .child(row().w_full().gap(6.0).items_center().flex_wrap().children(actions))
    } else {
        row()
            .key("page-head")
            .w_full()
            .min_h(if beside.is_some() { 44.0 } else { 48.0 })
            .px(pad_x)
            .py(if beside.is_some() { 0.0 } else { 4.0 })
            .gap(if beside.is_some() { 16.0 } else { 8.0 })
            .items_center()
            .child(
                text(title.to_owned())
                    .key("page-title")
                    .font(rune::TextStyle::new(18.0, 650.0))
                    .color(k.c.text_base),
            )
            .children(beside)
            // Buttons that a narrow window or a longer language cannot fit beside
            // each other take a second line.
            .child(
                row()
                    .grow(1.0)
                    .w(0.0)
                    .gap(8.0)
                    .items_center()
                    .justify_end()
                    .flex_wrap()
                    .children(actions),
            )
    };
    let head = if below.is_none() && section.is_some() { underlined(k, head).mb(under) } else { head };
    let page = page_of(s, k, layer, route).w_full().grow(1.0).min_h(0.0);
    let page = ui::motion::rise(col().key(format!("page-{}", route.slug().as_key())).w_full().grow(1.0).min_h(0.0).child(page));
    col()
        .key("content")
        .h_full()
        .min_h(0.0)
        .child(head)
        .children(below)
        .child(page)
}

const TAB: f32 = 38.0;
const PHONE_TAB: f32 = 32.0;
/// The narrowest page whose title, tabs and buttons share a line.
const ONE_LINE_HEAD: f32 = 900.0;

fn underlined(k: &Kit, line: El) -> El {
    line.border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
}

fn tabs(k: &Kit, section: Section, route: Route, phone: bool, wrap: bool) -> El {
    let tab_h = if phone { PHONE_TAB } else { TAB };
    let tab_px = if phone { 7.0 } else { 8.0 };
    let list = row()
        .key("tabs")
        .role("tablist")
        .focus_group()
        .gap(2.0)
        .children(section.tabs().iter().map(|tab| {
            let (on, target) = (tab.route == route, tab.route);
            col()
                .key(format!("tab-{}", target.slug().as_key()))
                .role("tab")
                .label(tab.label())
                .focus_selected(on)
                .h(tab_h)
                .px(tab_px)
                .justify_center()
                .radius(6.0)
                .hover_fill(k.c.hover)
                .on_press_tx(move |s: &mut State, tx| go(s, target, tx))
                .child(
                    text(tab.label())
                        .font(if on { k.ty.ui_medium } else { k.ty.ui })
                        .color(if on { k.c.text_base } else { k.c.text_muted }),
                )
                .children(on.then(|| ui::motion::underline(k, "page")))
        }));
    if wrap { list.flex_wrap() } else { list }
}

/// The feature that owns `route`.
pub(super) fn page_of(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> El {
    FEATURES
        .iter()
        .find_map(|feature| (feature.page)(s, k, layer, route))
        .unwrap_or_else(col)
}
