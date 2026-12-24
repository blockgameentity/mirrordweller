//! The window: top bar, sections, the page, the side dock and the status bar.
//!
//! A page fills the middle. A person, world, group or avatar opens in the dock
//! beside it, so looking someone up never covers what you were doing.

pub(crate) mod config;
mod ahead;
mod backdrop;
mod dock;
mod keys;
mod nav;
mod notices;
mod page;
mod panel;
mod pins;
mod slice;
mod status;
mod sync;
mod topbar;

use rune::{Cx, El, Tx, col, el, row};
use rune_kit::Kit;

use crate::entitydialog::{Active, Kind};
use crate::features::FEATURES;
use crate::state::{Route, State};
use crate::ui;

/// Below this width the shell switches to a phone layout: bottom navigation and
/// a full-width dock on demand so the page is never squeezed beside it.
const PHONE_WINDOW: f32 = 640.0;
/// Below this, as a small window zoomed in is, whatever is open takes the whole page.
const TINY_WINDOW: f32 = 700.0;
/// Below this width the dock and the sections give the page room.
const NARROW_WINDOW: f32 = 1000.0;
/// Portrait monitors up to this width (e.g. 1080x1920) default to a slim rail.
const PORTRAIT_MAX_WIDTH: f32 = 1280.0;
/// From this width whatever is open stands beside the friends list, not in its place.
const WIDE_WINDOW: f32 = 1800.0;
/// Ultrawide monitors (2560x1080, 3440x1440+): roomier chrome and readable measures.
const ULTRAWIDE_WINDOW: f32 = 2400.0;
/// Narrowest full-page detail that uses the multi-column side-by-side header.
const DETAIL_WIDE_MIN: f32 = 760.0;

/// Events the shell shows itself; the features have their own.
pub use sync::on_event;
pub(crate) use sync::now_ms;
/// Writes a config row, keeping the shell's copy of it current.
pub use config::set as set_config;
/// Pins: a world's rooms in the side panel, a tool in the sidebar.
pub use pins::{is_tool_pinned, pin_tool, pin_world_rooms, unpin_tool, unpin_world_rooms, world_rooms_pinned};
pub use keys::{modifiers_changed, shift_held, window_key};

pub(crate) use dock::{can_self_invite, self_invite};
pub(crate) use dock::groups_data::{GroupRoom, group_rooms};

/// Monotonic revision bumped whenever the shell slice changes.
pub(crate) fn rev(s: &State) -> u64 {
    slice::read(s, |sh| sh.rev)
}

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

/// The pointer entered or left something that opens a person, world, group or
/// avatar: its page is read before the press.
pub fn hovered(s: &mut State, kind: Kind, id: &str, over: bool) {
    ahead::hovered(s, kind, id, over);
}

/// The window's width in points, for dialogs that any page may open.
pub(crate) fn window_width(s: &State) -> f32 {
    slice::read(s, |shell| shell.width)
}

/// The window was shown or hidden: nothing is drawn while it is hidden.
pub fn shown(s: &mut State, shown: bool) {
    s.ui.images.tidy(!shown);
    if !shown {
        backdrop::clear(s);
        crate::features::media::release_pictures(s);
        ahead::give_back(s);
    }
}

/// The window's height in points, zero before it is drawn.
pub(crate) fn window_height(s: &State) -> f32 {
    slice::read(s, |shell| shell.height)
}

/// Phone-sized viewport (e.g. 390x844).
pub(crate) fn is_phone(s: &State) -> bool {
    let width = window_width(s);
    width > 0.0 && width < PHONE_WINDOW
}

/// Portrait desktop monitor (e.g. 1080x1920): tall aspect ratio with desktop width.
pub(crate) fn is_portrait(s: &State) -> bool {
    let (width, height) = slice::read(s, |sh| (sh.width, sh.height));
    width >= PHONE_WINDOW && width <= PORTRAIT_MAX_WIDTH && height > width * 1.15
}

/// Ultrawide monitor (e.g. 2560x1080, 3440x1440).
pub(crate) fn is_ultrawide(s: &State) -> bool {
    window_width(s) >= ULTRAWIDE_WINDOW
}

/// The width an opened profile has: the whole page once expanded.
pub(crate) fn detail_width(s: &State) -> f32 {
    if full_page(s) { page_width(s) } else { 0.0 }
}

/// Whether the opened detail has enough horizontal room for wide side-by-side layout.
pub(crate) fn detail_is_wide(s: &State) -> bool {
    full_page(s) && page_width(s) >= DETAIL_WIDE_MIN
}

/// The width the page itself has, beside the sections and the side columns.
pub(crate) fn page_width(s: &State) -> f32 {
    let window = window_width(s);
    // Not drawn yet: the size a new window opens with.
    let window = if window > 0.0 { window } else { crate::SIZE.0 };
    let sides = if panel::visible(s) && !full_page(s) && !is_phone(s) { dock::width(s) } else { 0.0 };
    (window - nav::width(s) - sides).max(0.0)
}

fn is_tiny(s: &State) -> bool {
    let width = window_width(s);
    width > 0.0 && width < TINY_WINDOW
}

fn is_wide(s: &State) -> bool {
    window_width(s) >= WIDE_WINDOW
}

/// Whether the open entity takes the place of the page.
pub(crate) fn full_page(s: &State) -> bool {
    (s.ui.detail_wide || is_tiny(s)) && s.dialog.is_open() && panel::visible(s)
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

/// The Groups tab with one very busy group, for the offline scenes.
pub fn demo_groups(s: &mut State) {
    dock::groups_data::demo(s);
    dock::tabs::select(s, "groups");
}

/// The same groups on Now, for the offline scenes.
pub fn demo_group_rooms(s: &mut State) {
    dock::groups_data::demo(s);
}

/// Builds the whole window.
pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    // Every pressable control is a Tab stop, takes focus when clicked and is
    // pressed by Enter and Space, as in the web app.
    cx.web_focus();
    cx.zoom(s.zoom);
    s.ui.images.begin_view(cx.env().scale * s.zoom);
    slice::read(s, |sh| sh.touched.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    crate::features::desktop::app::observe_state(s);
    ui::motion::begin(slice::read(s, |sh| config::flag(sh, "reducedMotionAndBlur", false)));
    let k = ui::kit(s);
    let mut layer = Vec::new();
    let covered = s.privacy_lock.phase.covering();
    let body = if covered {
        el().w_full().h_full()
    } else if s.signed_in {
        signed_in(s, &k, &mut layer)
    } else {
        page::page_of(s, &k, &mut layer, Route::Login)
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
    let mut base = ui::motion::hovers(col())
        .key("root")
        .w_full()
        .h_full()
        .fill(k.c.page)
        .focusable(true)
        // It only holds the focus for the shortcuts: no stop and no ring.
        .tab_index(-1)
        .no_focus_ring()
        .on_layout_tx(|s: &mut State, rect, tx: &mut Tx| {
            if slice::read(s, |sh| sh.width != rect[2] || sh.height != rect[3]) {
                slice::edit(s, |sh| (sh.width, sh.height) = (rect[2], rect[3]));
            }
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
    clear_of_bars(rune_kit::root(base, layer), &k, s.zoom, cx)
}

/// Keeps everything clear of a phone's status and navigation bars, camera cutout and on-screen
/// keyboard, which the window reaches under. Desktop windows have none of them.
fn clear_of_bars(page: El, k: &Kit, zoom: f32, cx: &Cx<State>) -> El {
    // Reported in unzoomed points.
    let [top, right, bottom, left] = cx.safe_area().map(|inset| inset / zoom);
    let bottom = bottom.max(cx.keyboard_inset() / zoom);
    if [top, right, bottom, left] == [0.0; 4] {
        return page;
    }
    col()
        .key("clear-of-bars")
        .w_full()
        .h_full()
        .fill(k.c.page)
        .pt(top)
        .pr(right)
        .pb(bottom)
        .pl(left)
        .child(el().w_full().grow(1.0).min_h(0.0).child(page))
}

fn signed_in(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let frame = col().w_full().h_full().child(topbar::build(s, k));
    if s.window_sidebar_mode {
        return frame
            .child(dock::full(s, k, layer).w_full().grow(1.0).min_h(0.0))
            .child(status::build(s, k, layer));
    }
    let full = full_page(s);
    let wide = detail_is_wide(s);
    if is_phone(s) {
        let main = if full {
            dock::detail(s, k, layer, false)
        } else if panel::visible(s) {
            dock::full(s, k, layer)
        } else {
            page::main_pane(s, k, layer, s.route)
        };
        return frame
            .child(main.w_full().grow(1.0).min_h(0.0))
            .child(nav::bottom_bar(s, k))
            .child(status::build(s, k, layer));
    }
    let main = if full {
        dock::detail(s, k, layer, wide)
    } else {
        page::main_pane(s, k, layer, s.route)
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
                .children((panel::visible(s) && !full).then(|| dock::build(s, k, layer))),
        )
        .child(status::build(s, k, layer))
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
    if is_phone(s) {
        close_detail(s);
        slice::edit(s, |sh| sh.phone_dock = false);
    }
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
    dock::hover::dismiss(s);
    crate::features::worldview::dismiss_hover(s);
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
