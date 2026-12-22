//! The shell: title bar, sidebar, content pane and footer.
//!
//! Layout follows `src/components/layout/AppShellLayout.tsx`, `AppTitleBar`,
//! `AppNavMenu` and `AppStatusBar`: a 44px title bar, a collapsible 232px
//! sidebar of nav rows with their icons, a scrolling content pane and a 28px
//! status bar.

use rune::tok::{radius, space, type_};
use rune::{Cx, El, Key, KeyEvent, ScrollSpec, Tx, col, el, row, text};

use crate::nav::{self, MenuItem};
use crate::shortcuts;
use crate::state::{Renderer, Route, State};
use crate::theme;

/// Builds the whole window from `s`.
pub fn view(s: &State, _cx: &mut Cx<State>) -> El {
    let p = theme::palette_for(s.dark, &s.theme_color);
    let mut root = col()
        .key("root")
        .w_full()
        .h_full()
        .fill(p.theme.bg)
        // The window's global shortcuts need focus somewhere inside the tree,
        // so the root claims it on the first layout pass.
        .focusable(true)
        .on_layout_tx(|s: &mut State, _r, tx: &mut Tx| {
            if !s.focused_once {
                s.focused_once = true;
                tx.focus("root", false);
            }
        })
        .on_key_preview(handle_key)
        .child(crate::titlebar::titlebar(s, p.accent))
        .child(
            row()
                .w_full()
                .h_full()
                .min_h(0.0)
                .grow(1.0)
                .child(sidebar(s, &p))
                .child(content(s, &p))
                .children(side_panel(s, &p)),
        )
        .child(footer(s, &p));
    if let Some(menu) = crate::titlebar::menu_overlay(s) {
        root = root.child(menu);
    }
    if let Some(menu) = crate::tableviewmenu::overlay(s) {
        root = root.child(menu);
    }
    if let Some(overlay) = overlay(s, &p) {
        root = root.child(overlay);
    }
    root
}

/// The right-hand panel, when the shell has it open.
fn side_panel(s: &State, p: &theme::Palette) -> Option<El> {
    if !s.side_panel_open {
        return None;
    }
    Some(crate::sidepanel::panel(s, p))
}

/// Overlays drawn on top of the shell: the privacy lock, the quick search
/// dialog, its password dialog and the shortcut help.
fn overlay(s: &State, p: &theme::Palette) -> Option<El> {
    let body = if s.privacy_lock.phase.covering() && !s.privacy_lock.open {
        crate::privacylock::overlay(s, p)
    } else if s.assistant.open {
        crate::assistant::dialog(s, p)
    } else if s.dialog.is_open() {
        match crate::entitydialog::dialog(s, p) {
            Some(body) => body,
            None => return None,
        }
    } else if s.quick_search_open {
        crate::quicksearch::dialog(s, p)
    } else if s.privacy_lock.open {
        crate::privacylock::dialog(s, p)
    } else if s.shortcuts_open {
        shortcuts_dialog(p)
    } else {
        return None;
    };
    Some(
        el()
            .key("overlay")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .center()
            .fill(p.theme.shadow)
            .child(body),
    )
}

/// Global keyboard handling, the equivalent of `dispatchGlobalShortcut` plus the
/// handlers in `useGlobalKeyboardShortcuts`.
///
/// Returns `true` when the chord is consumed, so the focused widget and focus
/// navigation don't also act on it.
fn handle_key(s: &mut State, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    let Some(definition) = shortcuts::find(ev) else {
        return false;
    };
    let repeat = false; // Rune's preview only fires on key-down.
    if !definition.allow_repeat && repeat {
        return false;
    }
    match definition.id {
        "nav-position" => {
            if !s.signed_in {
                return false;
            }
            let position = match &ev.key {
                Key::Text(text) => text.trim().parse::<usize>().ok(),
                _ => None,
            };
            let Some(position) = position else {
                return false;
            };
            s.navigate_to_position(position);
            true
        }
        "settings" => {
            if !s.signed_in {
                return false;
            }
            s.navigate(Route::Settings);
            true
        }
        "collapse-nav" => {
            s.nav_collapsed = !s.nav_collapsed;
            true
        }
        "friends-sidebar" => {
            s.side_panel_open = !s.side_panel_open;
            true
        }
        "keyboard-shortcuts" => {
            s.shortcuts_open = !s.shortcuts_open;
            true
        }
        "theme-safe-mode" => {
            s.theme_safe_mode = !s.theme_safe_mode;
            // The toast the web build shows for this lives in the status bar.
            s.last_notice = Some(if s.theme_safe_mode {
                "shortcuts.theme_safe_mode_on".to_owned()
            } else {
                "shortcuts.theme_safe_mode_off".to_owned()
            });
            true
        }
        "quick-search" | "direct-access" => {
            s.toggle_quick_search();
            true
        }
        "zoom-in" | "zoom-in-plus" => {
            s.zoom_in();
            true
        }
        "zoom-out" => {
            s.zoom_out();
            true
        }
        "zoom-reset" => {
            s.zoom_level = crate::themes::DEFAULT_ZOOM_LEVEL;
            s.zoom = 1.0;
            true
        }
        // The print guard has no window surface to act on; the chord is still
        // swallowed so the web view's browser shortcuts cannot fire.
        _ => definition.always_prevent_default,
    }
}

fn content(s: &State, p: &theme::Palette) -> El {
    let route = s.visible_route();
    // The web build has no shell-level page header: a page declares its own
    // `PageHeader` (settings, themes) or opens straight onto its toolbar.
    // A route is drawn inside `PageScaffold`: the page pads itself and its body
    // takes the height the shell gives it.
    let pane = crate::page_scaffold::scaffold("content", p, false).grow(1.0).w(0.0);
    pane.child(
        crate::page_scaffold::body("page-body").children(page_rows(s, p, route)),
    )
}

/// Rows the current page shows.
pub(crate) fn page_rows(s: &State, p: &theme::Palette, route: Route) -> Vec<El> {
    use crate::components;

    if route == Route::Settings {
        let mut extras = vec![
            components::section_header(p, "section-interface", "Interface"),
            renderer_row(s, p),
            theme_swatches(s, p),
            components::section_header(p, "section-status-bar", "Status bar"),
            status_bar_toggles(s, p),
            group_instance_row(s, p),
            theme_row(s, p),
            shortcut_row(s, p),
            components::section_header(p, "section-navigation", "Navigation"),
            nav_summary(s, p),
        ];
        if let Some(notice) = &s.last_notice {
            extras.push(notice_row(p, notice));
        }
        // The manifest's cards sit under the rows the shell itself owns.
        return crate::settingspage::page(s, p, extras);
    }
    if route == Route::Login {
        return crate::login::page(s, p);
    }
    if route == Route::Moderation || route == Route::FriendLog {
        return vec![moderation_table(s, p)];
    }
    // Every route has a renderer, so there is no placeholder branch: a page
    // with no rows to draw is a bug, not a step still to be wired.
    let rows = crate::pages::page(s, p, route);
    debug_assert!(
        !rows.is_empty() || route == Route::Settings,
        "{route:?} rendered nothing"
    );
    rows
}
#[path = "view_part.rs"]
mod part;
pub(crate) use part::*;
#[path = "view_swatches.rs"]
mod swatches;
pub(crate) use swatches::*;
