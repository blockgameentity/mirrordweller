//! The title bar, ported from `src/components/layout/AppTitleBar.tsx` and
//! `AppMenuBar.tsx`.
//!
//! A 32px strip: the `VRCX-0` application menu and the `Help` menu at the start
//! of the drag region, the action cluster at the end, and the window controls
//! (`h-full w-9 rounded-none border-0`) past them.

use rune::tok::{radius, space, type_};
use rune::{El, col, el, row, spacer, text};

use crate::state::State;
use crate::theme::Palette;

#[path = "titlebar_actions.rs"]
mod actions;
#[path = "titlebar_menu.rs"]
mod menu;
use menu::*;

/// One dropdown panel: its entries, an item at a time.
fn panel(p: &Palette, menu: Menu) -> El {
    let mut list = col()
        .key(format!("{}-popup", menu.key()))
        .w(208.0)
        .min_w(192.0)
        .padding(space::S1)
        .gap(1.0)
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border);
    for (index, entry) in menu.entries().iter().enumerate() {
        match entry {
            Entry::Separator => {
                list = list.child(
                    el()
                        .key(format!("{}-separator-{index}", menu.key()))
                        .w_full()
                        .h(1.0)
                        .shrink()
                        .fill(p.theme.separator),
                );
            }
            Entry::Label(label) => {
                // `MenubarLabel`: 11px, medium, uppercase, muted.
                list = list.child(
                    text(crate::i18n::label(label).to_uppercase())
                        .key(format!("{}-label-{index}", menu.key()))
                        .font(rune::TextStyle::new(11.0, 500.0))
                        .color(p.theme.text_secondary)
                        .padding(space::S2),
                );
            }
            Entry::Item {
                key,
                label,
                shortcut,
                enabled,
                action,
            } => {
                // `MenubarItem`: `min-h-7 min-w-48 text-xs`.
                let mut item = row()
                    .key(format!("{}-item-{}", menu.key(), key.replace('.', "-")))
                    .role("menuitem")
                    .label(crate::i18n::label(label).to_owned())
                    .focusable(*enabled)
                    .w_full()
                    .h(28.0)
                    .px(space::S2)
                    .items_center()
                    .gap(space::S2)
                    .radius(radius::SM)
                    .child(
                        text(crate::i18n::label(label).to_owned())
                            .font(rune::TextStyle::new(12.0, 400.0))
                            .color(if *enabled { p.theme.text } else { p.theme.text_secondary }),
                    )
                    .child(spacer());
                if let Some(shortcut) = shortcut {
                    item = item.child(
                        text((*shortcut).to_owned())
                            .font(type_::MONO_CAPTION)
                            .color(p.theme.text_secondary),
                    );
                }
                if *enabled {
                    let action = *action;
                    item = item.on_press(move |s: &mut State| {
                        s.titlebar_menu = None;
                        action(s);
                    });
                }
                list = list.child(item);
            }
        }
    }
    list
}

/// A menu trigger: the brand, or `Help` with the build badge beside it.
fn trigger(s: &State, p: &Palette, menu: Menu, label: &str) -> El {
    let open = s.titlebar_menu.as_deref() == Some(menu.key());
    let value = match menu {
        Menu::App => "app".to_owned(),
        Menu::Help => "help".to_owned(),
    };
    let mut base = row()
        .key(menu.key())
        .role("menuitem")
        .label(crate::i18n::label(label).to_owned())
        .checked(open)
        .focusable(true)
        .h_full()
        .px(space::S3)
        .items_center()
        .gap(6.0)
        .on_press(move |s: &mut State| {
            s.titlebar_menu = if s.titlebar_menu.as_deref() == Some(menu.key()) {
                None
            } else {
                Some(value.clone())
            };
        })
        .child(
            text(crate::i18n::label(label).to_owned())
                .font(rune::TextStyle::new(12.0, 400.0))
                .color(if open { p.theme.text } else { p.theme.text_secondary }),
        );
    // `AppMenuBar` puts the build badge in the Help trigger.
    if menu == Menu::Help {
        if let Some(badge) = crate::release::build_badge() {
            base = base.child(crate::widgets::badge(
                p,
                "titlebar-build-badge",
                &badge,
                crate::widgets::BadgeVariant::Secondary,
            ));
        }
    }
    base
}

/// A window control at the far edge: `h-full w-9`, no radius, no border.
fn window_button(
    p: &Palette,
    key: &str,
    glyph: &str,
    label: &str,
    on_press: fn(&mut State),
) -> El {
    el()
        .key(key)
        .role("button")
        .label(crate::i18n::display(label))
        .focusable(true)
        .w(36.0)
        .h_full()
        .center()
        .fill(rune::Color::TRANSPARENT)
        .on_press(on_press)
        .child(
            text(glyph.to_owned())
                .key(format!("{key}-glyph"))
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
        )
}

/// The whole strip.
pub(crate) fn titlebar(s: &State, accent: rune::Color) -> El {
    let p = crate::theme::palette_for(s.dark, &s.theme_color);
    let mut bar = row()
        .key("titlebar")
        .w_full()
        .h(crate::theme::TITLEBAR_HEIGHT)
        .items_center()
        .fill(p.theme.card)
        .border(1.0, p.theme.separator);
    // The menus only exist once a session is up, as the web bar gates them.
    if s.signed_in {
        bar = bar
            .child(
                el()
                    .key("titlebar-mark")
                    .size(14.0, 14.0)
                    .radius(4.0)
                    .fill(accent),
            )
            .child(trigger(s, &p, Menu::App, crate::TITLE))
            .child(trigger(s, &p, Menu::Help, "app_menu.help"));
    }
    bar = bar
        .child(spacer())
        .child(actions::actions(s, &p))
        .child(
            row()
                .key("titlebar-window-controls")
                .h_full()
                .items_center()
                .padding(space::S2)
                .child(window_button(
                    &p,
                    "titlebar-minimize",
                    "_",
                    "app_menu.label.minimize_window",
                    |s: &mut State| {
                        s.last_notice = Some("app_menu.label.minimize_window".to_owned());
                    },
                ))
                .child(window_button(
                    &p,
                    "titlebar-maximize",
                    "□",
                    if s.window_sidebar_mode {
                        "app_menu.label.restore_window"
                    } else {
                        "app_menu.label.maximize_window"
                    },
                    |s: &mut State| {
                        s.last_notice = Some("app_menu.label.maximize_window".to_owned());
                    },
                ))
                .child(window_button(
                    &p,
                    "titlebar-close",
                    "✕",
                    "app_menu.action.close_window",
                    |s: &mut State| {
                        s.last_notice = Some("app_menu.action.close_window".to_owned());
                    },
                )),
        );
    bar
}

/// The open menu's popup, drawn above the shell so it can leave the title bar's
/// bounds and still take clicks.
#[must_use]
pub(crate) fn menu_overlay(s: &State) -> Option<El> {
    let menu = s.titlebar_menu.as_deref().and_then(parse)?;
    let p = crate::theme::palette_for(s.dark, &s.theme_color);
    let x = match menu {
        Menu::App => 8.0,
        Menu::Help => 84.0,
    };
    Some(
        el()
            .key("titlebar-menu-layer")
            .absolute(x, crate::theme::TITLEBAR_HEIGHT)
            .w(208.0)
            .h(menu.entries().len() as f32 * 29.0)
            .child(panel(&p, menu)),
    )
}

