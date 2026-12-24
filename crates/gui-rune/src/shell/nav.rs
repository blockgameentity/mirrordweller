//! The left navigation: the sections, what the user pinned, open group
//! instances and Settings.

pub(super) mod customize;
mod pinned;
pub mod layout;

pub use customize::{Draft, overlay};
pub(in crate::shell) use customize::{icon_menu, menu_button};

use rune::{El, Icon, PointerPress, Tx, col, el, icon, row, spacer, text};
use rune_kit::{Kit, Menu, MenuItem};

use self::pinned::{group_cards, pinned};
use self::layout::{DASHBOARD_PREFIX, Dashboard, Layout, Leaf, pinned_tool};
use super::{config, slice};
use crate::i18n;
use crate::section::Section;
use crate::state::{Route, State};
use crate::toolscatalog::Action;
use crate::ui::{icon_table, icons};

/// Group instances listed under the pins.
const GROUP_CARDS: usize = 8;

/// The stored layout and the dashboards it may name, cached across frames.
#[must_use]
pub(super) fn current_rc(s: &State) -> std::rc::Rc<(Layout, Vec<Dashboard>)> {
    use std::cell::RefCell;
    use std::rc::Rc;

    struct CachedNav {
        boards_raw: Option<String>,
        nav_raw: Option<String>,
        parsed: Rc<(Layout, Vec<Dashboard>)>,
    }

    thread_local! {
        static CACHE: RefCell<Option<CachedNav>> = const { RefCell::new(None) };
    }

    slice::read(s, |sh| {
        let boards_raw = config::get(sh, layout::DASHBOARD_KEY);
        let nav_raw = config::get(sh, crate::nav::NAV_CONFIG_KEY);
        CACHE.with(|cell| {
            let mut slot = cell.borrow_mut();
            if let Some(entry) = slot.as_ref() {
                if entry.boards_raw.as_deref() == boards_raw
                    && entry.nav_raw.as_deref() == nav_raw
                {
                    return Rc::clone(&entry.parsed);
                }
            }
            let boards = layout::dashboards(boards_raw);
            let parsed = Rc::new((Layout::parse(nav_raw, &boards), boards));
            *slot = Some(CachedNav {
                boards_raw: boards_raw.map(str::to_owned),
                nav_raw: nav_raw.map(str::to_owned),
                parsed: Rc::clone(&parsed),
            });
            parsed
        })
    })
}

/// The stored layout and the dashboards it may name.
#[must_use]
pub fn current(s: &State) -> (Layout, Vec<Dashboard>) {
    (*current_rc(s)).clone()
}

/// Stores a layout and lets the older pages read it too.
pub fn save(s: &mut State, layout: &Layout) {
    let json = layout.to_json();
    config::set(s, crate::nav::NAV_CONFIG_KEY, json.to_string());
    let center = slice::read(s, |sh| config::get(sh, "notificationLayout") != Some("table"));
    s.apply_stored_nav(Some(&json), center);
}

#[must_use]
pub fn title(key: &str, boards: &[Dashboard]) -> String {
    crate::nav::definition(key).map_or_else(
        || {
            if let Some(tool) = pinned_tool(key) {
                return i18n::display(tool.title_key);
            }
            boards
                .iter()
                .find(|board| board.key() == key)
                .map_or_else(|| key.to_owned(), |board| board.name.clone())
        },
        |found| i18n::display(found.label_key),
    )
}

#[must_use]
pub fn glyph(leaf: &Leaf, boards: &[Dashboard]) -> &'static Icon {
    if !leaf.icon.is_empty() {
        return icon_table::by_name(&leaf.icon);
    }
    let own = crate::nav::definition(&leaf.key)
        .map(|found| found.icon)
        .or_else(|| pinned_tool(&leaf.key).map(|tool| tool.nav_icon));
    let board = boards.iter().find(|board| board.key() == leaf.key);
    icon_table::by_name(own.or(board.map(|b| b.icon.as_str())).unwrap_or_default())
}

#[must_use]
pub fn folder_title(name: &str, name_key: &str) -> String {
    if !name_key.is_empty() {
        i18n::display(name_key)
    } else if name.is_empty() {
        i18n::display("nav_menu.custom_nav.folder_name_placeholder")
    } else {
        name.to_owned()
    }
}

/// Whether `key` is a standard page pin that duplicates one of the top-level
/// `Section::ALL` entries immediately above the pins divider.
fn duplicates_section(key: &str) -> bool {
    if crate::nav::is_tool_nav_key(key) {
        return false;
    }
    let Some(route) = crate::nav::definition(key).and_then(|d| d.route) else {
        return false;
    };
    Section::ALL
        .iter()
        .any(|section| section.tabs().first().is_some_and(|tab| tab.route == route))
}

/// The pins the sidebar lists: the inbox lives in the top bar unless the user
/// reads notifications as a page, and pins that duplicate a top-level section
/// above the divider are omitted.
fn visible(s: &State, key: &str) -> bool {
    if duplicates_section(key) {
        return false;
    }
    key != "notification"
        || slice::read(s, |sh| config::get(sh, "notificationLayout") == Some("table"))
}

/// Shows the page or dashboard behind a pin.
pub fn activate(s: &mut State, key: &str, tx: &mut Tx) {
    if let Some(id) = key.strip_prefix(DASHBOARD_PREFIX) {
        super::go(s, Route::Dashboard, tx);
        let id = id.to_owned();
        crate::features::dashboard::select(s, &id, tx);
        slice::edit(s, |sh| sh.dashboard = id);
    } else if let Some(route) = crate::nav::definition(key).and_then(|found| found.route) {
        super::go(s, route, tx);
    } else if let Some(tool) = pinned_tool(key) {
        match tool.action {
            Action::Dialog("group-calendar") => crate::features::groups::open_calendar(s, tx),
            Action::Dialog(_) | Action::StoreAction { .. } => {
                crate::features::tooldialogs::open(s, tool.key, tx);
            }
            // Pages have a definition; opening a folder stays with the Tools page.
            Action::Route(_) | Action::AppApi { .. } => super::go(s, Route::Tools, tx),
        }
    }
}

/// `Ctrl+1` to `Ctrl+9`: the pins when there are any, else the sections.
pub fn jump(s: &mut State, position: usize, tx: &mut Tx) -> bool {
    let (layout, _) = current(s);
    let pins: Vec<String> = layout
        .leaves()
        .into_iter()
        .filter(|leaf| visible(s, &leaf.key))
        .map(|leaf| leaf.key.clone())
        .collect();
    if pins.is_empty() {
        let Some(section) = Section::ALL.get(position) else { return false };
        super::go(s, section.tabs()[0].route, tx);
    } else {
        let Some(key) = pins.get(position) else { return false };
        activate(s, key, tx);
    }
    true
}

/// Whether something under `route` has news.
fn unseen(s: &State, key: &str) -> bool {
    s.notified_keys.iter().any(|it| it == key)
        || (key == "notification" && s.notification_unseen > 0)
        || (key == "tool-inventory" && crate::features::gallery::unseen_bundles(s))
}

struct Entry<'a> {
    key: String,
    glyph: &'static Icon,
    label: &'a str,
    on: bool,
    slim: bool,
    dot: bool,
    hint: Option<usize>,
    indent: bool,
}

fn entry(k: &Kit, e: Entry<'_>) -> El {
    let color = if e.on { k.c.text_base } else { k.c.text_muted };
    let mut item = row()
        .key(e.key)
        .role("button")
        .label(e.label.to_owned())
        .w_full()
        .h(32.0)
        .px(10.0)
        .gap(10.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .children(e.on.then(|| crate::ui::motion::chosen(k, "nav").radius(8.0)))
        .child(icon(e.glyph, 16.0).color(if e.on { k.c.text_accent } else { k.c.icon_muted }));
    if e.indent && !e.slim {
        item = item.pl(24.0);
    }
    let dot = e.dot.then(|| el().size(6.0, 6.0).radius(3.0).fill(k.c.text_accent));
    if e.slim {
        return item.help(e.label.to_owned()).children(dot.map(|dot| dot.ml(-12.0).mb(12.0)));
    }
    item.child(
        text(e.label.to_owned())
            .font(if e.on { k.ty.ui_medium } else { k.ty.ui })
            .color(color)
            .grow(1.0)
            .w(0.0)
            .truncate(),
    )
    .children(dot)
    .children(e.hint.map(|n| text(n.to_string()).font(k.ty.small).color(k.c.text_faint)))
}

fn open_menu(s: &mut State, key: &str, at: PointerPress) {
    let target = slice::Target::Nav(key.to_owned());
    slice::edit(s, |sh| {
        sh.context = Some(slice::Context { target, at });
        sh.submenu = None;
    });
}

fn is_slim(s: &State) -> bool {
    if super::is_portrait(s) {
        return !slice::read(s, |sh| sh.portrait_nav_expanded);
    }
    let width = slice::read(s, |sh| sh.width);
    s.nav_collapsed || (width > 0.0 && width < super::NARROW_WINDOW)
}

/// How wide the sections are drawn.
pub(super) fn width(s: &State) -> f32 {
    if super::is_phone(s) {
        0.0
    } else if is_slim(s) {
        52.0
    } else if super::is_ultrawide(s) {
        204.0
    } else {
        184.0
    }
}

/// Compact bottom navigation bar for phone-sized viewports.
pub(super) fn bottom_bar(s: &State, k: &Kit) -> El {
    let section_now = Section::of(s.route);
    let page_active = !super::panel::visible(s);
    let mut items = Vec::with_capacity(Section::ALL.len() + 1);
    for section in Section::ALL {
        let on = page_active && section_now == Some(section);
        let dot = section.tabs().iter().any(|tab| {
            crate::nav::DEFINITIONS
                .iter()
                .any(|d| d.route == Some(tab.route) && unseen(s, d.key))
        });
        items.push(
            bottom_entry(k, section.key(), section.icon(), &section.label(), on, dot)
                .on_press_tx(move |s: &mut State, tx| {
                    let route = s.ui.last_in_section.get(&section).copied();
                    super::go(s, route.unwrap_or(section.tabs()[0].route), tx);
                }),
        );
    }
    let settings_on = page_active && matches!(s.route, Route::Settings | Route::Themes);
    items.push(
        bottom_entry(
            k,
            "nav-settings",
            &icons::SETTINGS,
            &crate::i18n::display("common.settings"),
            settings_on,
            false,
        )
        .on_press_tx(|s: &mut State, tx| super::go(s, Route::Settings, tx)),
    );
    row()
        .key("sidebar")
        .role("navigation")
        .w_full()
        .h(44.0)
        .px(4.0)
        .gap(2.0)
        .items_center()
        .fill(k.c.bg_deep)
        .border_sides([1.0, 0.0, 0.0, 0.0], k.c.border_muted)
        .children(items)
}

fn bottom_entry(
    k: &Kit,
    key: &str,
    glyph: &'static Icon,
    label: &str,
    on: bool,
    dot: bool,
) -> El {
    let badge = dot.then(|| {
        el().pin(Some(4.0), None, Some(6.0), None)
            .size(6.0, 6.0)
            .radius(3.0)
            .fill(k.c.text_accent)
    });
    let mut item = col()
        .key(key.to_owned())
        .role("button")
        .label(label.to_owned())
        .help(label.to_owned())
        .grow(1.0)
        .w(0.0)
        .h(36.0)
        .center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .child(icon(glyph, 18.0).color(if on { k.c.text_accent } else { k.c.icon_muted }))
        .children(badge);
    if on {
        item = item.fill(k.c.surface_raised);
    }
    item
}

pub(super) fn build(s: &State, k: &Kit) -> El {
    let section_now = Section::of(s.route);
    let slim = is_slim(s);
    let hints = slice::read(s, |sh| sh.hints) && !slim;
    let pins = pinned(s, k, slim, hints);
    let no_pins = pins.is_empty();
    let sections = Section::ALL.into_iter().enumerate().map(|(i, section)| {
        entry(
            k,
            Entry {
                key: section.key().to_owned(),
                glyph: section.icon(),
                label: &section.label(),
                on: section_now == Some(section),
                slim,
                dot: section.tabs().iter().any(|tab| {
                    crate::nav::DEFINITIONS
                        .iter()
                        .any(|d| d.route == Some(tab.route) && unseen(s, d.key))
                }),
                hint: (hints && no_pins).then_some(i + 1),
                indent: false,
            },
        )
        .on_press_tx(move |s: &mut State, tx| {
            // Coming back to a section returns to the page last used there.
            let route = s.ui.last_in_section.get(&section).copied();
            super::go(s, route.unwrap_or(section.tabs()[0].route), tx);
        })
    });
    let middle = col()
        .key("nav-middle")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(2.0)
        .scroll(rune::ScrollSpec::default())
        .children(sections)
        .children((!no_pins).then(|| {
            el().w_full().h(1.0).fill(k.c.border_muted).my(4.0)
        }))
        .children(pins)
        .children((!slim).then(|| group_cards(s, k)).flatten());
    let settings = entry(
        k,
        Entry {
            key: "nav-settings".to_owned(),
            glyph: &icons::SETTINGS,
            label: &crate::i18n::display("common.settings"),
            on: matches!(s.route, Route::Settings | Route::Themes),
            slim,
            dot: false,
            hint: None,
            indent: false,
        },
    )
    .on_press_tx(|s: &mut State, tx| super::go(s, Route::Settings, tx));
    let narrow = slice::read(s, |sh| sh.width > 0.0 && sh.width < super::NARROW_WINDOW);
    let collapse = (!narrow || super::is_portrait(s)).then(|| {
        let label = if slim {
            i18n::t("ui.shell.expand", "Expand")
        } else {
            i18n::t("ui.shell.collapse", "Collapse")
        };
        entry(
            k,
            Entry {
                key: "nav-collapse".to_owned(),
                glyph: &icons::PANEL_LEFT,
                label: &label,
                on: false,
                slim,
                dot: false,
                hint: None,
                indent: false,
            },
        )
        .on_press(|s: &mut State| {
            if super::is_portrait(s) {
                slice::edit(s, |sh| sh.portrait_nav_expanded = !sh.portrait_nav_expanded);
            } else {
                s.nav_collapsed = !s.nav_collapsed;
            }
        })
    });
    col()
        .key("sidebar")
        .role("navigation")
        .h_full()
        .w(width(s))
        .px(8.0)
        .py(8.0)
        .gap(2.0)
        .fill(k.c.bg_deep)
        .border_sides([0.0, 1.0, 0.0, 0.0], k.c.border_muted)
        .on_secondary_press(|s: &mut State, at, _tx| open_menu(s, "", at))
        .child(middle)
        .child(spacer().grow(0.0))
        .child(settings)
        .children(collapse)
}

/// The right-click menu of the sidebar, on a pin or on empty space.
pub fn context_menu(s: &State, k: &Kit, layer: &mut Vec<El>, key: &str, at: PointerPress) {
    let (layout, _) = current(s);
    let pinned = layout.keys().contains(key);
    let unseen_any = s.notification_unseen > 0 || !s.notified_keys.is_empty();
    let key = key.to_owned();
    super::dock::self_menu::at("shell-nav-menu", at, k, layer, |mut menu: Menu| {
        menu = menu.item(
            MenuItem::new(i18n::display("nav_menu.mark_all_read"))
                .icon(&icons::CHECK_CHECK)
                .disabled(!unseen_any)
                .on_select_tx(super::topbar::mark_all_read),
        );
        if key.starts_with(DASHBOARD_PREFIX) {
            let target = key.clone();
            menu = menu.item(
                MenuItem::new(i18n::display("nav_menu.edit_dashboard"))
                    .icon(&icons::PENCIL)
                    .on_select_tx(move |s: &mut State, tx| activate(s, &target, tx)),
            );
        }
        if pinned {
            let target = key.clone();
            menu = menu.item(
                MenuItem::new(i18n::display("nav_menu.custom_nav.unpin_from_nav"))
                    .icon(&icons::PIN_OFF)
                    .on_select(move |s: &mut State| {
                        let (mut layout, _) = current(s);
                        layout.hide(&target);
                        save(s, &layout);
                        s.ui.toasts.success(i18n::display("nav_menu.custom_nav.unpinned"));
                    }),
            );
        }
        menu.separator().item(
            MenuItem::new(i18n::display("nav_menu.custom_nav.header"))
                .icon(&icons::SLIDERS_HORIZONTAL)
                .on_select(customize::open),
        )
    });
}
