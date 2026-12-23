//! The window: top bar, sections, the page, the side dock and the status bar.
//!
//! A page fills the middle. A person, world, group or avatar opens in the dock
//! beside it, so looking someone up never covers what you were doing.

pub(crate) mod config;
mod backdrop;
mod dock;
mod keys;
mod nav;
mod notices;
mod panel;
mod pins;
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
/// Writes a config row, keeping the shell's copy of it current.
pub use config::set as set_config;
/// Pins: a world's rooms in the side panel, a tool in the sidebar.
pub use pins::{is_tool_pinned, pin_tool, pin_world_rooms, unpin_tool, unpin_world_rooms, world_rooms_pinned};
pub use keys::{modifiers_changed, shift_held, window_key};

pub(crate) use dock::{can_self_invite, self_invite};

/// When `user` got to `location`, if anyone saw them arrive.
pub(crate) fn dwell_since(s: &State, user: &str, location: &str) -> Option<i64> {
    slice::read(s, |sh| {
        sh.dwell.get(user).filter(|(at, ..)| at == location).and_then(|(_, since, _)| *since)
    })
}

/// Gives a name or avatar the person's hover card. `key` must be unique on the
/// page: the card is anchored to it. Replaces any hover handler on `el`.
#[must_use]
pub fn person_hover(el: El, key: impl Into<String>, user_id: &str) -> El {
    let key = key.into();
    let (id, anchor) = (user_id.to_owned(), key.clone());
    el.key(key).on_hover_change(move |s: &mut State, over, _tx| {
        dock::hover::change(s, &id, &anchor, over);
    })
}

/// The window's width in points, for dialogs that any page may open.
pub(crate) fn window_width(s: &State) -> f32 {
    slice::read(s, |shell| shell.width)
}

/// Shows or hides the friends panel, remembered for the pages that remember it.
pub(crate) fn toggle_friends_panel(s: &mut State) {
    panel::toggle(s);
}

/// Opens the dialog that arranges the sidebar.
pub(crate) fn open_navigation(s: &mut State) {
    nav::customize::open(s);
}

/// A harsh local picture behind the window and the card of one friend open, for
/// the offline scenes.
pub fn demo_backdrop(s: &mut State) {
    crate::features::themes::demo_background(s);
    if let Some(picture) = crate::features::themes::backdrop(s) {
        backdrop::insert(s, &picture.source, backdrop::harsh());
    }
    dock::demo_hover(s, "Juno");
}

/// Builds the whole window.
pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    // Every pressable control is a Tab stop, takes focus when clicked and is
    // pressed by Enter and Space, as in the web app.
    cx.web_focus();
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
        // Dialogs and menus are all on the layer by now; hover cards and toasts
        // come after, and do not keep the auto-hidden window out.
        ui::open::set_layer_open(!layer.is_empty());
        dock::hover_overlay(s, &k, &mut layer);
        ui::overlay::build(s, &k, &mut layer);
    }
    let mut base = col()
        .key("root")
        .w_full()
        .h_full()
        .fill(k.c.page)
        .focusable(true)
        // It only holds the focus for the shortcuts: no stop and no ring.
        .tab_index(-1)
        .no_focus_ring()
        .on_layout_tx(|s: &mut State, rect, tx: &mut Tx| {
            slice::edit(s, |sh| sh.width = rect[2]);
            sync::start(s);
            // Global shortcuts need the focus somewhere inside the tree.
            if !s.focused_once {
                s.focused_once = true;
                tx.focus("root", false);
            }
        })
        .on_key_preview(keys::handle)
        .on_wheel(keys::wheel)
        .children((!covered).then(|| backdrop::behind(s, &k)).flatten())
        .child(body);
    let dark = cx.system_dark();
    if s.dark != dark && crate::features::themes::follows_system(s) {
        // A view cannot change the state: this element is new whenever the
        // two disagree, and applies the system's choice on its first layout.
        base = base.child(
            el().key(if dark { "follow-dark" } else { "follow-light" })
                .absolute(0.0, 0.0)
                .size(1.0, 1.0)
                .on_layout_tx(move |s: &mut State, _rect, _tx: &mut Tx| s.dark = dark),
        );
    }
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
    let wide = s.ui.detail_wide && s.dialog.is_open() && panel::visible(s);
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
    let title = section.map_or_else(|| crate::section::page_label(route), Section::label);
    let mut actions = Vec::new();
    for feature in FEATURES {
        actions.extend((feature.actions)(s, k, layer, route));
    }
    let head = row()
        .key("page-head")
        .w_full()
        .min_h(48.0)
        .px(20.0)
        .py(4.0)
        .gap(8.0)
        .items_center()
        .child(
            text(title.to_owned())
                .key("page-title")
                .font(rune::TextStyle::new(18.0, 650.0))
                .color(k.c.text_base),
        )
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
        );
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
        .focus_group()
        .w_full()
        .px(12.0)
        .gap(2.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
        .children(section.tabs().iter().map(|tab| {
            let (on, target) = (tab.route == route, tab.route);
            col()
                .key(format!("tab-{}", target.slug().as_key()))
                .role("tab")
                .label(tab.label())
                .focus_selected(on)
                .h(34.0)
                .px(8.0)
                .justify_center()
                .border_sides(
                    [0.0, 0.0, 2.0, 0.0],
                    if on { k.c.text_accent } else { rune::Color::TRANSPARENT },
                )
                .on_press_tx(move |s: &mut State, tx| go(s, target, tx))
                .child(
                    text(tab.label())
                        .font(if on { k.ty.ui_medium } else { k.ty.ui })
                        .color(if on { k.c.text_base } else { k.c.text_muted }),
                )
        }))
        .mb(12.0)
}

/// The feature that owns `route`.
fn page_of(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> El {
    FEATURES
        .iter()
        .find_map(|feature| (feature.page)(s, k, layer, route))
        .unwrap_or_else(col)
}

/// Reads the dashboards' names and icons again, for the sidebar. Call it once a
/// dashboard has been added, renamed or deleted.
pub(crate) fn reload_navigation(s: &mut State, _tx: &mut Tx) {
    config::reread(s, nav::layout::DASHBOARD_KEY);
}

/// Opens `route` and lets its feature load.
pub fn go(s: &mut State, route: Route, tx: &mut Tx) {
    s.navigate(route);
    s.ui.detail_wide = false;
    s.ui.open = None;
    let route = s.visible_route();
    if !panel::is_settings(route) {
        slice::edit(s, |sh| sh.settings_dock = false);
    }
    if route == Route::FriendLog {
        s.notified_keys.retain(|key| key != "friend-log");
    }
    for feature in FEATURES {
        (feature.opened)(s, route, tx);
    }
}

/// Shows a person, world, group or avatar in the dock.
pub fn inspect(s: &mut State, kind: Kind, id: &str, title: &str, tx: &mut Tx) {
    panel::show_entity(s);
    let shown = s.dialog.active.as_ref().is_some_and(|it| it.kind == kind && it.entity_id == id);
    if !shown {
        s.dialog.open(kind, id, title);
        crate::store::history::visit(s, kind, id, title);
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

#[cfg(test)]
mod tests;
