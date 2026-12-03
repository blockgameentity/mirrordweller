//! The action cluster at the right of the title bar, ported from
//! `useTitleBarActions.tsx`: quick search, the notification bell with its
//! unread badge, the assistant, the theme toggle, always-on-top, sidebar mode,
//! the friends-sidebar toggle and the group separator.
//!
//! Each is a `ghost icon-sm` button, `size-7 rounded-md`, with the muted colour
//! the web build's `TITLE_BAR_ICON_BUTTON_CLASS` sets.

use rune::tok::{radius, type_};
use rune::{El, row, spacer, text};

use crate::state::{Route, State};
use crate::theme::Palette;
use crate::widgets::{ButtonSize, ButtonVariant, button, separator_vertical};

/// A title bar icon button: `ghost icon-sm`, `size-7`, with its a11y label.
fn icon(p: &Palette, key: &str, glyph: &str, label: &str, enabled: bool, pressed: bool, on_press: fn(&mut State)) -> El {
    let mut base = button(
        p,
        key,
        label,
        if pressed {
            ButtonVariant::Secondary
        } else {
            ButtonVariant::Ghost
        },
        ButtonSize::IconSm,
    )
    .checked(pressed)
    .focusable(enabled);
    if enabled {
        base = base.on_press(on_press);
    }
    base.child(
        text(glyph.to_owned())
            .key(format!("{key}-glyph"))
            .font(type_::MONO_CAPTION)
            .color(if enabled { p.theme.text } else { p.theme.text_secondary }),
    )
}

/// The quick search control: an `xs` ghost button with the search glyph, its
/// label and the `Ctrl K` chord, as `useTitleBarActions` draws it.
fn quick_search(p: &Palette) -> El {
    button(
        p,
        "titlebar-quick-search",
        "app_menu.quick_search",
        ButtonVariant::Ghost,
        ButtonSize::Xs,
    )
    .w(176.0)
    .items_center()
    .gap(6.0)
    .child(
        text("⌕".to_owned())
            .key("titlebar-quick-search-glyph")
            .font(type_::MONO_CAPTION)
            .color(p.theme.text_secondary),
    )
    .child(
        text(crate::i18n::label("app_menu.quick_search").to_owned())
            .key("titlebar-quick-search-label")
            .font(type_::LABEL)
            .color(p.theme.text_secondary),
    )
    .child(spacer())
    .child(quick_search_chord(p))
    .on_press(|s: &mut State| s.toggle_quick_search())
}

/// The bell, with the unread count as a rounded badge in its corner.
fn notification(s: &State, p: &Palette) -> El {
    let label = if s.notification_unseen > 0 {
        crate::i18n::translate("side_panel.notification_center.title_with_count")
            .map_or_else(
                || crate::i18n::display("side_panel.notification_center.title"),
                |template| template.replace("{count}", &s.notification_unseen.to_string()),
            )
    } else {
        crate::i18n::display("side_panel.notification_center.title")
    };
    let mut base = icon(
        p,
        "titlebar-notifications",
        "!",
        &label,
        s.signed_in,
        false,
        |s: &mut State| s.navigate(Route::Notification),
    );
    if s.notification_unseen > 0 {
        let count = if s.notification_unseen > 99 {
            "99+".to_owned()
        } else {
            s.notification_unseen.to_string()
        };
        base = base.child(
            row()
                .key("titlebar-notifications-badge")
                .h(12.0)
                .min_w(12.0)
                .px(2.0)
                .radius(radius::SM)
                .fill(p.accent)
                .items_center()
                .center()
                .child(
                    text(count)
                        .font(rune::TextStyle::new(7.0, 500.0))
                        .color(p.theme.bg),
                ),
        );
    }
    base
}

/// The cluster, in `useTitleBarActions`'s order.
pub(super) fn actions(s: &State, p: &Palette) -> El {
    let side_panel_label = if s.side_panel_open {
        "app_menu.hide_friends_sidebar"
    } else {
        "app_menu.show_friends_sidebar"
    };
    row()
        .key("titlebar-actions")
        .h_full()
        .items_center()
        .gap(1.0)
        .px(4.0)
        .child(quick_search(p))
        .child(notification(s, p))
        .child(icon(
            p,
            "titlebar-assistant",
            "✦",
            "assistant.title",
            true,
            false,
            |s: &mut State| s.assistant.open = true,
        ))
        .child(icon(
            p,
            "titlebar-appearance",
            "◐",
            "nav_tooltip.toggle_theme",
            true,
            false,
            |s: &mut State| s.dark = !s.dark,
        ))
        .child(icon(
            p,
            "titlebar-always-on-top",
            "⇧",
            "app_menu.always_on_top",
            true,
            s.window_always_on_top,
            |s: &mut State| s.window_always_on_top = !s.window_always_on_top,
        ))
        .child(icon(
            p,
            "titlebar-sidebar-mode",
            "◫",
            if s.window_sidebar_mode {
                "app_menu.restore_full_window"
            } else {
                "app_menu.enter_sidebar_mode"
            },
            true,
            s.window_sidebar_mode,
            |s: &mut State| s.window_sidebar_mode = !s.window_sidebar_mode,
        ))
        .child(separator_vertical(p, "titlebar-actions-separator"))
        .child(icon(
            p,
            "titlebar-side-panel",
            "▤",
            side_panel_label,
            true,
            s.side_panel_open,
            |s: &mut State| s.side_panel_open = !s.side_panel_open,
        ))
}

/// The `Ctrl K` chord drawn beside the quick search label, which the web build
/// shows from `760px` up.
#[must_use]
pub(super) fn quick_search_chord(p: &Palette) -> El {
    crate::widgets::kbd_group(p, "titlebar-quick-search-keys", &["Ctrl".to_owned(), "K".to_owned()])
}


