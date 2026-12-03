use super::*;

/// The sidebar, mirroring `AppNavMenu`: a scrolling list of rows and folders,
/// with the settings and collapse rows in its footer, each carrying the
/// shortcut badge the web build shows beside it.
pub(crate) fn sidebar(s: &State, p: &theme::Palette) -> El {
    let width = if s.nav_collapsed {
        theme::NAV_WIDTH_COLLAPSED
    } else {
        theme::NAV_WIDTH
    };
    let positions = nav::shortcut_entries(&s.nav.menu);
    let mut list = col().w_full().gap(2.0).py(space::S2);
    for item in &s.nav.menu {
        list = list.child(nav_row(s, p, item, &positions));
    }

    col()
        .key("sidebar")
        .w(width)
        .h_full()
        .min_h(0.0)
        .fill(p.theme.card)
        .border(1.0, p.theme.separator)
        .child(
            el()
                .w_full()
                .h_full()
                .min_h(0.0)
                .grow(1.0)
                .scroll(ScrollSpec::default())
                .child(list),
        )
        .child(sidebar_footer(s, p))
}

/// The `SidebarFooter`: the settings row, then the collapse row, both with the
/// chord that reaches them.
fn sidebar_footer(s: &State, p: &theme::Palette) -> El {
    let settings_active = s.visible_route() == Route::Settings;
    let label = if s.nav_collapsed {
        "nav_tooltip.expand_nav"
    } else {
        "nav_tooltip.collapse_nav"
    };
    col()
        .key("nav-footer")
        .w_full()
        .px(space::S2)
        .py(space::S2)
        .gap(2.0)
        .border(1.0, p.theme.separator)
        .child(footer_row(
            s,
            p,
            "nav-settings",
            "nav_tooltip.settings",
            ",",
            settings_active,
            |s: &mut State| s.navigate(Route::Settings),
        ))
        .child(footer_row(
            s,
            p,
            "nav-collapse",
            label,
            "B",
            false,
            |s: &mut State| s.nav_collapsed = !s.nav_collapsed,
        ))
}

/// One footer row: its glyph, its label, and the shortcut badge.
fn footer_row(
    s: &State,
    p: &theme::Palette,
    key: &str,
    label: &str,
    chord: &str,
    active: bool,
    on_press: fn(&mut State),
) -> El {
    let mut row = row()
        .key(key)
        .role("button")
        .label(label.to_owned())
        .focusable(true)
        .w_full()
        .h(theme::NAV_ROW_HEIGHT)
        .px(space::S3)
        .items_center()
        .gap(space::S2)
        .radius(radius::SM)
        .fill(if active { p.theme.hover } else { p.theme.card })
        .on_press(on_press)
        .child(
            text(icon_glyph(if key == "nav-settings" {
                "lucide:Settings"
            } else {
                "lucide:PanelLeft"
            }))
            .font(type_::MONO_CAPTION)
            .color(p.theme.text_secondary),
        );
    if !s.nav_collapsed {
        row = row.child(
            text(crate::i18n::label(label).to_owned())
                .font(type_::LABEL)
                .color(if active { p.theme.text } else { p.theme.text_secondary }),
        );
    }
    if s.shortcut_hints_visible {
        row = row.child(shortcut_badge(p, key, chord));
    }
    row
}

/// The `SidebarMenuBadge` a row shows: the chord that reaches it.
fn shortcut_badge(p: &theme::Palette, key: &str, chord: &str) -> El {
    el()
        .key(format!("{key}-shortcut"))
        .padding(1.0)
        .radius(radius::SM)
        .fill(p.theme.control_off)
        .child(
            text(chord.to_owned())
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
        )
}

/// One sidebar entry: a row, or a folder of rows with its heading.
pub(crate) fn nav_row(
    s: &State,
    p: &theme::Palette,
    item: &MenuItem,
    positions: &[(usize, &MenuItem)],
) -> El {
    if item.children.is_empty() {
        return row_button(s, p, item, positions);
    }
    let mut folder = col().w_full().gap(2.0);
    if !s.nav_collapsed {
        folder = folder.child(
            row()
                .key(format!("nav-folder-{}", item.key))
                .w_full()
                .px(space::S3)
                .pt(space::S2)
                .items_center()
                .gap(space::S2)
                .child(
                    text(icon_glyph(&item.icon))
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                )
                .child(
                    text(crate::i18n::label(&item.title_key).to_owned())
                        .font(type_::SECTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    for child in &item.children {
        folder = folder.child(row_button(s, p, child, positions));
    }
    folder
}

/// A row: its icon, its label, its `1`–`9` position and its notification dot.
pub(crate) fn row_button(
    s: &State,
    p: &theme::Palette,
    item: &MenuItem,
    positions: &[(usize, &MenuItem)],
) -> El {
    let Some(route) = item.route else {
        return el();
    };
    let active = s.visible_route() == route;
    let fill = if active { p.theme.hover } else { p.theme.card };
    let text_color = if active { p.theme.text } else { p.theme.text_secondary };
    let mut row = nav_row_base(item);
    row = row
        .w_full()
        .h(theme::NAV_ROW_HEIGHT)
        .px(space::S3)
        .items_center()
        .gap(space::S2)
        .radius(radius::SM)
        .fill(fill)
        .on_press(move |s: &mut State| s.navigate(route))
        .child(
            text(icon_glyph(&item.icon))
                .key(format!("nav-icon-{}", item.key))
                .font(type_::MONO_CAPTION)
                .color(text_color),
        );
    if !s.nav_collapsed {
        row = row.child(
            text(crate::i18n::label(&item.title_key).to_owned())
                .key(format!("nav-label-{}", item.key))
                .font(type_::BODY)
                .color(text_color),
        );
    }
    if s.notified_keys.iter().any(|key| key == &item.key) {
        row = row.child(
            el()
                .key(format!("nav-dot-{}", item.key))
                .size(6.0, 6.0)
                .radius(3.0)
                .fill(p.accent),
        );
    }
    if s.shortcut_hints_visible && !s.nav_collapsed {
        if let Some((position, _)) = positions.iter().find(|(_, row)| row.key == item.key) {
            row = row.child(shortcut_badge(p, &format!("nav-{}", item.key), &position.to_string()));
        }
    }
    row
}

pub(crate) fn nav_row_base(item: &MenuItem) -> El {
    row()
        .key(format!("nav-{}", item.key))
        .role("link")
        .label(crate::i18n::label(&item.title_key).to_owned())
        .focusable(true)
}

/// A short stand-in for the Lucide glyph, since the shell draws no SVG icons.
pub(crate) fn icon_glyph(icon: &str) -> String {
    let name = icon.strip_prefix("lucide:").unwrap_or(icon);
    name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()
}
