use super::*;
use rune::spacer;

use crate::statusbar;
use crate::statusbar_parts::{self as parts, DotState};
use crate::widgets;

/// The status bar, mirroring `StatusBarFooter`: the connection and presence
/// segments on the left, the background-task and clock segments on the right,
/// then the session toggles.
///
/// The footer is `h-6` rows of `text-xs` at `px-2`, with the connection dots
/// pinned in sidebar mode. A segment the user hides from the bar's context menu
/// drops out, except the two connection dots, which sidebar mode always keeps.
pub(crate) fn footer(s: &State, p: &theme::Palette) -> El {
    use crate::statusbar::Segment;

    let visible = |segment: Segment| s.status_bar.is_visible(segment);
    // `sidebarWindowMode` shows only the connections and the session actions.
    let sidebar = s.window_sidebar_mode;
    let mut left = row().key("status-left").items_center().gap(space::S1);
    if sidebar || visible(Segment::Servers) {
        left = left.child(parts::segment_button(
            p,
            "servers",
            "status_bar.servers",
            "",
            if s.server_status_ok() {
                DotState::Active
            } else {
                DotState::Danger
            },
            |s: &mut State| s.last_notice = Some("status_bar.view_status".to_owned()),
        ));
    }
    if sidebar || visible(Segment::Ws) {
        left = left.child(parts::segment_with_dot(
            p,
            "realtime",
            "status_bar.realtime_connection",
            "",
            if s.realtime_connected {
                DotState::Active
            } else {
                DotState::Idle
            },
        ));
    }
    if !sidebar {
        if visible(Segment::Vrchat) {
            left = left.child(parts::segment_with_dot(
                p,
                "vrchat",
                "component.app_status_bar.vrchat",
                "",
                if s.signed_in {
                    DotState::Active
                } else {
                    DotState::Idle
                },
            ));
        }
        if visible(Segment::Steamvr) && s.steamvr_running {
            left = left.child(parts::segment_with_dot(
                p,
                "steamvr",
                "component.app_status_bar.steamvr",
                "",
                DotState::Active,
            ));
        }
        if visible(Segment::InstanceQueue) {
            if let Some(position) = s.instance_queue {
                left = left.child(parts::segment_with_dot(
                    p,
                    "instance-queue",
                    "status_bar.instance_queue",
                    &position.to_string(),
                    DotState::Warn,
                ));
            }
        }
        if visible(Segment::NowPlaying) {
            if let Some(playing) = s.now_playing.as_deref() {
                left = left.child(parts::segment_label(p, "now-playing", playing));
            }
        }
    }

    let mut right = row().key("status-right").items_center().gap(space::S1);
    if !sidebar {
        if visible(Segment::Clocks) {
            for (index, offset) in s.clock_offsets.iter().enumerate().take(3) {
                right = right.child(parts::segment_label(
                    p,
                    &format!("clocks-{index}"),
                    &statusbar::format_clock_label(*offset),
                ));
            }
        }
        if visible(Segment::Zoom) {
            right = right.child(parts::segment_label(
                p,
                "zoom",
                &format!("{:.0}%", s.zoom * 100.0),
            ));
        }
        if visible(Segment::Uptime) {
            right = right.child(parts::segment_label(
                p,
                "uptime",
                &statusbar::format_app_uptime(s.uptime_ms),
            ));
        }
        if visible(Segment::Proxy) && s.proxy_enabled {
            right = right.child(parts::segment_with_dot(
                p,
                "proxy",
                "status_bar.proxy",
                "",
                DotState::Active,
            ));
        }
    }
    // `sessionActions`: chatbox, do-not-disturb, game isolation, background mode.
    for (key, glyph, label, toggle) in [
        ("chatbox-toggle", "C", "status_bar.chatbox_open", true),
        ("dnd", "D", "status_bar.do_not_disturb", true),
        ("game-isolation", "I", "status_bar.game_isolation", true),
        ("background-mode", "Z", "status_bar.start_background_mode", false),
    ] {
        right = right.child(
            el()
                .key(key)
                .role("button")
                .label(crate::i18n::display(label))
                .focusable(true)
                .size(20.0, 20.0)
                .center()
                .radius(radius::SM)
                .fill(if toggle { p.theme.card } else { p.theme.control_off })
                .on_press(move |s: &mut State| s.last_notice = Some(label.to_owned()))
                .child(
                    text(glyph.to_owned())
                        .key(format!("{key}-glyph"))
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }

    row()
        .key("status-bar")
        .w_full()
        .h(theme::FOOTER_HEIGHT)
        .px(space::S2)
        .items_center()
        .gap(space::S1)
        .fill(p.theme.card)
        .border(1.0, p.theme.separator)
        .child(left)
        .child(spacer())
        .child(right)
}

/// The keyboard shortcut help dialog, the equivalent of
/// `KeyboardShortcutsDialog`: every labelled chord, grouped in registry order.
pub(crate) fn shortcuts_dialog(p: &theme::Palette) -> El {
    let mut groups = col().w_full().gap(space::S2);
    for (group, items) in shortcuts::help_groups() {
        let mut rows = col().w_full().gap(2.0);
        for (label, keys) in items {
            rows = rows.child(
                row()
                    .key(format!("shortcut-{label}"))
                    .w_full()
                    .items_center()
                    .justify_between()
                    .py(2.0)
                    .child(
                        text(crate::i18n::display(label))
                            .font(type_::LABEL)
                            .color(p.theme.text),
                    )
                    .child(widgets::kbd_group(
                        p,
                        &format!("shortcut-keys-{label}"),
                        &shortcuts::chord_caps(keys),
                    )),
            );
        }
        groups = groups.child(
            col()
                .key(format!("shortcut-group-{}", group.title_key()))
                .w_full()
                .gap(2.0)
                .child(
                    text(crate::i18n::display(group.title_key()))
                        .font(type_::SECTION)
                        .color(p.theme.text_secondary),
                )
                .child(rows),
        );
    }
    el()
        .key("shortcuts-dialog")
        .role("dialog")
        .label(crate::i18n::display("app_menu.keyboard_shortcuts"))
        .w(520.0)
        .padding(space::S3)
        .gap(space::S2)
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    text(crate::i18n::display("app_menu.keyboard_shortcuts"))
                        .font(type_::TITLE)
                        .color(p.theme.text),
                )
                .child(
                    widgets::button(p, "shortcuts-close", "common.actions.close", widgets::ButtonVariant::Ghost, widgets::ButtonSize::IconSm)
                        .focusable(true)
                        .on_press(|s: &mut State| s.shortcuts_open = false),
                ),
        )
        .child(groups)
}




#[path = "view_sidebar.rs"]
mod sidebar_part;
pub(crate) use sidebar_part::*;
