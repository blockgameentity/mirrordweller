//! The window: top bar, sections, the page, the side dock and the status bar.
//!
//! A page fills the middle. A person, world, group or avatar opens in the dock
//! beside it, so looking someone up never covers what you were doing.

mod config;
mod dock;
mod keys;
mod nav;
mod panel;
mod slice;
mod status;
mod sync;
mod topbar;

use rune::{Cx, El, Tx, col, el, row, text};
use rune_kit::Kit;

use crate::entitydialog::{Active, Kind};
use crate::features::FEATURES;
use crate::section::Section;
use crate::state::{Route, State};
use crate::ui;

/// Below this width the dock and the sections give the page room.
const NARROW_WINDOW: f32 = 1000.0;

/// Events the shell shows itself; the features have their own.
pub use sync::on_event;

/// Builds the whole window.
pub fn view(s: &State, _cx: &mut Cx<State>) -> El {
    let k = ui::kit(s);
    let mut layer = Vec::new();
    let covered = s.privacy_lock.phase.covering();
    let body = if covered {
        el().w_full().h_full()
    } else if s.signed_in {
        signed_in(s, &k, &mut layer)
    } else {
        page_of(s, &k, &mut layer, Route::Login)
    };
    if !covered {
        for feature in FEATURES {
            (feature.overlays)(s, &k, &mut layer);
        }
        dock::overlay(s, &k, &mut layer);
        nav::overlay(s, &k, &mut layer);
        topbar::shortcuts_overlay(s, &k, &mut layer);
        ui::overlay::build(s, &k, &mut layer);
    }
    let base = col()
        .key("root")
        .w_full()
        .h_full()
        .fill(k.c.page)
        .focusable(true)
        .on_layout_tx(|s: &mut State, rect, tx: &mut Tx| {
            slice::edit(s, |sh| (sh.width, sh.height) = (rect[2], rect[3]));
            sync::start(s);
            // Global shortcuts need the focus somewhere inside the tree.
            if !s.focused_once {
                s.focused_once = true;
                tx.focus("root", false);
            }
        })
        .on_key_preview(keys::handle)
        .on_key_up(keys::released)
        .on_wheel(keys::wheel)
        .child(body);
    if covered {
        // Nothing behind the lock may stay in the tree, not even for a reader.
        (crate::features::lock::FEATURE.overlays)(s, &k, &mut layer);
    }
    rune_kit::root(base, layer)
}

fn signed_in(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let frame = col().w_full().h_full().child(topbar::build(s, k, layer));
    if s.window_sidebar_mode {
        return frame
            .child(dock::full(s, k, layer).w_full().grow(1.0).min_h(0.0))
            .child(status::build(s, k, layer));
    }
    let wide = s.ui.detail_wide && s.dialog.is_open();
    let main = if wide {
        dock::detail(s, k, layer, true)
    } else {
        main_pane(s, k, layer, s.route)
    };
    frame
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_stretch()
                .child(nav::build(s, k))
                .child(main.grow(1.0).w(0.0))
                .children((panel::visible(s) && !wide).then(|| dock::build(s, k, layer))),
        )
        .child(status::build(s, k, layer))
}

/// The page with its title, its section's tabs and its own actions.
fn main_pane(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> El {
    let section = Section::of(route);
    let title = section.map_or_else(|| title_of(route), Section::label);
    let mut actions = Vec::new();
    for feature in FEATURES {
        actions.extend((feature.actions)(s, k, layer, route));
    }
    let head = row()
        .key("page-head")
        .w_full()
        .h(48.0)
        .px(20.0)
        .gap(8.0)
        .items_center()
        .child(
            text(title.to_owned())
                .key("page-title")
                .font(rune::TextStyle::new(18.0, 650.0))
                .color(k.c.text_base),
        )
        .child(rune::spacer())
        .children(actions);
    col()
        .key("content")
        .h_full()
        .min_h(0.0)
        .child(head)
        .children(section.map(|section| tabs(k, section, route)))
        .child(page_of(s, k, layer, route).w_full().grow(1.0).min_h(0.0))
}

fn tabs(k: &Kit, section: Section, route: Route) -> El {
    row()
        .key("tabs")
        .role("tablist")
        .w_full()
        .px(12.0)
        .gap(2.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
        .children(section.tabs().iter().map(|tab| {
            let (on, target) = (tab.route == route, tab.route);
            col()
                .key(format!("tab-{}", target.slug().as_key()))
                .role("tab")
                .label(tab.label)
                .h(34.0)
                .px(8.0)
                .justify_center()
                .border_sides(
                    [0.0, 0.0, 2.0, 0.0],
                    if on { k.c.text_accent } else { rune::Color::TRANSPARENT },
                )
                .on_press_tx(move |s: &mut State, tx| go(s, target, tx))
                .child(
                    text(tab.label)
                        .font(if on { k.ty.ui_medium } else { k.ty.ui })
                        .color(if on { k.c.text_base } else { k.c.text_muted }),
                )
        }))
        .mb(12.0)
}

fn title_of(route: Route) -> &'static str {
    match route {
        Route::Settings => "Settings",
        Route::Themes => "Themes",
        Route::Notification => "Inbox",
        _ => "",
    }
}

/// The feature that owns `route`, or the older page until one takes it over.
fn page_of(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> El {
    FEATURES
        .iter()
        .find_map(|feature| (feature.page)(s, k, layer, route))
        .unwrap_or_else(|| {
            let p = crate::theme::palette_for(s.dark, &s.theme_color);
            col()
                .key("legacy-page")
                .px(20.0)
                .scroll(rune::ScrollSpec::default())
                .children(crate::view::page_rows(s, &p, route))
        })
}

/// Opens `route` and lets its feature load.
pub fn go(s: &mut State, route: Route, tx: &mut Tx) {
    s.navigate(route);
    s.ui.detail_wide = false;
    s.ui.open = None;
    let route = s.visible_route();
    if route == Route::FriendLog {
        s.notified_keys.retain(|key| key != "friend-log");
    }
    for feature in FEATURES {
        (feature.opened)(s, route, tx);
    }
}

/// Shows a person, world, group or avatar in the dock.
pub fn inspect(s: &mut State, kind: Kind, id: &str, title: &str, tx: &mut Tx) {
    panel::set(s, true);
    let shown = s.dialog.active.as_ref().is_some_and(|it| it.kind == kind && it.entity_id == id);
    if !shown {
        s.dialog.open(kind, id, title);
        inspected(s, tx);
    }
}

/// Back to the entity opened before this one, or to the friends list.
pub fn back(s: &mut State, tx: &mut Tx) {
    s.dialog.breadcrumbs.pop();
    match s.dialog.breadcrumbs.last().cloned() {
        Some(crumb) => {
            s.dialog.active = Some(Active::new(crumb.kind, &crumb.entity_id, &crumb.label));
            inspected(s, tx);
        }
        None => close_detail(s),
    }
}

/// Closes the entity and returns the dock to the friends list.
pub fn close_detail(s: &mut State) {
    s.dialog.close();
    s.ui.detail_wide = false;
}

fn inspected(s: &mut State, tx: &mut Tx) {
    for feature in FEATURES {
        (feature.inspected)(s, tx);
    }
}
