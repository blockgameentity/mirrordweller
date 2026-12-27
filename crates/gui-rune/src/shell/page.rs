//! The middle of the window: a page under its title, tabs and buttons.

use rune::{El, col, row, text};
use rune_kit::Kit;

use super::{go, page_width};
use crate::features::FEATURES;
use crate::section::Section;
use crate::state::{Route, State};
use crate::ui;

const TAB: f32 = 38.0;
const PHONE_TAB: f32 = 40.0;
/// The narrowest page whose title, tabs and buttons share a line.
const ONE_LINE_HEAD: f32 = 900.0;
/// What the buttons of a page take of that line at most, with a long word on one of them.
const HEAD_BUTTONS: f32 = 300.0;
/// The pages whose buttons are icons, and few: they stand beside the tabs on a phone. The others
/// take a line of their own.
const PHONE_BESIDE: [Route; 20] = [
    Route::MyGroups,
    Route::FavoriteGroups,
    Route::GroupModeration,
    Route::GameLog,
    Route::FriendList,
    Route::FavoriteFriends,
    Route::FavoriteWorlds,
    Route::FavoriteAvatars,
    Route::MyAvatars,
    Route::Activity,
    Route::BrowseHistory,
    Route::FriendLog,
    Route::ChartsMutual,
    Route::Moderation,
    Route::InstanceHistory,
    Route::Search,
    Route::ScreenshotMetadata,
    Route::Gallery,
    Route::Inventory,
    Route::VrchatLog,
];

/// The page with its title, its section's tabs and its own actions.
pub(super) fn main_pane(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> El {
    let section = Section::of(route);
    let mut actions = Vec::new();
    for feature in FEATURES {
        actions.extend((feature.actions)(s, k, layer, route));
    }
    // Now's columns reach up to the line under the tabs; its bar brings the space.
    let under = if route == Route::FriendLocations { 0.0 } else { 10.0 };
    let tabs = section.map(|section| (section, tabs(k, section, route, super::is_phone(s))));
    let head = if super::is_phone(s) {
        phone_head(k, tabs, actions, PHONE_BESIDE.contains(&route), under)
    } else {
        let title = section.map_or_else(|| crate::section::page_label(route), Section::label);
        // With room for it, the tabs stand beside the title instead of under it.
        // The same for every page of a section, or the tabs would jump from one to the next.
        let needed = section.map_or(0.0, |section| title_width(&title) + tabs_width(section) + HEAD_BUTTONS);
        head(k, title, tabs, actions, page_width(s) >= needed.max(ONE_LINE_HEAD), under)
    };
    let page = page_of(s, k, layer, route).w_full().grow(1.0).min_h(0.0);
    let page = ui::motion::rise(
        col().key(format!("page-{}", route.slug().as_key())).w_full().grow(1.0).min_h(0.0).child(page),
    );
    col().key("content").h_full().min_h(0.0).children(head).child(page)
}

/// What a phone's top bar says: the section, or the page that belongs to none.
pub(super) fn heading(s: &State) -> String {
    if super::panel::among_friends(s) {
        return crate::i18n::display("app.routes.friends");
    }
    place(s)
}

/// The section of the page, or the page's own name where it belongs to none.
pub(super) fn place(s: &State) -> String {
    Section::of(s.route).map_or_else(|| crate::section::page_label(s.route), Section::label)
}

fn head(k: &Kit, title: String, tabs: Option<(Section, El)>, actions: Vec<El>, together: bool, under: f32) -> Vec<El> {
    let has_tabs = tabs.is_some();
    let (beside, below) = if together { (tabs, None) } else { (None, tabs) };
    let line = row()
        .key("page-head")
        .w_full()
        .min_h(if beside.is_some() { 44.0 } else { 48.0 })
        .px(crate::ui::edge())
        .py(if beside.is_some() { 0.0 } else { 4.0 })
        .gap(if beside.is_some() { 16.0 } else { 8.0 })
        .items_center()
        .child(
            text(title)
                .key("page-title")
                .font(rune::TextStyle::new(18.0, 650.0))
                .color(k.c.text_base),
        )
        .children(beside.map(|(_, tabs)| tabs.shrink()))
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
    match below {
        Some((section, tabs)) => vec![line, underlined(k, sideways(section, tabs.px(12.0)).w_full()).mb(under)],
        None if has_tabs => vec![underlined(k, line).mb(under)],
        None => vec![line],
    }
}

/// A phone has the title in its top bar: here are the tabs, and the page's buttons `beside` them
/// or under them.
fn phone_head(k: &Kit, tabs: Option<(Section, El)>, actions: Vec<El>, beside: bool, under: f32) -> Vec<El> {
    let buttons = |actions: Vec<El>| {
        row().key("page-head").min_h(40.0).px(ui::edge() - 2.0).gap(4.0).items_center().children(actions)
    };
    let tabs = tabs.map(|(section, tabs)| sideways(section, tabs.px(4.0)));
    match tabs {
        None if actions.is_empty() => vec![rune::el().h(10.0)],
        None => vec![underlined(k, buttons(actions).w_full().flex_wrap()).mb(under)],
        Some(tabs) if actions.is_empty() => vec![underlined(k, tabs.w_full()).mb(under)],
        Some(tabs) if beside => {
            let line = row().w_full().items_center().child(tabs.grow(1.0).w(0.0));
            vec![underlined(k, line.child(buttons(actions))).mb(under)]
        }
        Some(tabs) => vec![underlined(k, tabs.w_full()), buttons(actions).w_full().py(8.0).flex_wrap()],
    }
}

/// One line, moved sideways where it does not fit. Each section has its own, or one would
/// open moved as far as the one before it.
fn sideways(section: Section, tabs: El) -> El {
    row().key(format!("tabs-line-{section:?}")).min_w(0.0).scroll_x().scroll_edge_fade(24.0).scroll_margin(32.0).child(tabs)
}

/// About how wide the title is, with the space around it.
fn title_width(title: &str) -> f32 {
    ui::kit::drawn_width(title) * 1.4 + 2.0 * ui::edge() + 32.0
}

/// About how wide the tabs of a section are beside each other.
fn tabs_width(section: Section) -> f32 {
    section.tabs().iter().map(|tab| ui::kit::drawn_width(&tab.label()) + 18.0).sum()
}

fn underlined(k: &Kit, line: El) -> El {
    line.border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
}

fn tabs(k: &Kit, section: Section, route: Route, phone: bool) -> El {
    let (height, pad) = if phone { (PHONE_TAB, 10.0) } else { (TAB, 8.0) };
    row()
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
                .h(height)
                .px(pad)
                .justify_center()
                .radius(6.0)
                .hover_fill(k.c.hover)
                .on_press_tx(move |s: &mut State, tx| {
                    go(s, target, tx);
                    tx.scroll_into_view(format!("tab-{}", target.slug().as_key()));
                })
                .child(
                    text(tab.label())
                        .font(if on { k.ty.ui_medium } else { k.ty.ui })
                        .color(if on { k.c.text_base } else { k.c.text_muted }),
                )
                .children(on.then(|| ui::motion::underline(k, "page")))
                // However the page was reached, its tab is not left out of sight.
                .children(on.then(|| {
                    rune::el().key(format!("reveal-{}", target.slug().as_key())).size(0.0, 0.0).on_mount(
                        move |_: &mut State, tx| tx.scroll_into_view(format!("tab-{}", target.slug().as_key())),
                    )
                }))
        }))
}

/// The feature that owns `route`.
pub(super) fn page_of(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> El {
    FEATURES
        .iter()
        .find_map(|feature| (feature.page)(s, k, layer, route))
        .unwrap_or_else(col)
}
