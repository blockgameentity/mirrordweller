use super::*;

pub(crate) fn notice_row(p: &theme::Palette, notice: &str) -> El {
    el()
        .key("notice")
        .w_full()
        .padding(space::S2)
        .radius(radius::SM)
        .fill(p.theme.card)
        .child(
            text(notice.to_owned())
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        )
}

/// A label + description + trailing control row, the shape of `SettingsCard`.
pub(crate) fn setting_row(p: &theme::Palette, key: &str, title: &str, description: &str, control: El) -> El {
    row()
        .key(key)
        .w_full()
        .padding(space::S3)
        .items_center()
        .justify_between()
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(
            col()
                .gap(2.0)
                .child(text(title.to_owned()).font(type_::BODY).color(p.theme.text))
                .child(
                    text(description.to_owned())
                        .font(type_::LABEL)
                        .color(p.theme.text_secondary),
                ),
        )
        .child(control)
}

/// A switch, the shape of the shadcn `Switch` the settings tabs use.
pub(crate) fn switch(p: &theme::Palette, key: &str, label: &str, on: bool, enabled: bool) -> El {
    let knob = el()
        .key(format!("{key}-knob"))
        .size(18.0, 18.0)
        .radius(9.0)
        .fill(p.theme.knob)
        .absolute(if on { 18.0 } else { 2.0 }, 2.0);
    el()
        .key(key)
        .role("switch")
        .label(label.to_owned())
        .checked(on)
        .focusable(enabled)
        .size(38.0, 22.0)
        .radius(11.0)
        .fill(if on { p.accent } else { p.theme.control_off })
        .child(knob)
}

/// The CPU/software renderer toggle.
pub(crate) fn renderer_row(s: &State, p: &theme::Palette) -> El {
    let on = s.renderer == Renderer::Gpu;
    let enabled = s.gpu_available;
    let why = if enabled {
        "Draws with the GPU; turn off to render on the CPU only"
    } else {
        "This machine has no usable GPU, so software rendering is forced"
    };
    let mut control = switch(p, "renderer-toggle", s.renderer.label(), on, enabled);
    if enabled {
        control = control.on_press(|s: &mut State| s.toggle_renderer());
    }
    setting_row(p, "renderer-card", s.renderer.label(), why, control)
}

pub(crate) fn group_instance_row(s: &State, p: &theme::Palette) -> El {
    setting_row(
        p,
        "group-instances-card",
        "Active group instances",
        "Shows group instances with players in the sidebars",
        switch(
            p,
            "group-instances-toggle",
            "Active group instances",
            s.show_group_instances,
            true,
        )
        .on_press(|s: &mut State| s.show_group_instances = !s.show_group_instances),
    )
}

pub(crate) fn theme_row(s: &State, p: &theme::Palette) -> El {
    row()
        .key("theme-toggle")
        .role("button")
        .label("Theme")
        .focusable(true)
        .w_full()
        .padding(space::S3)
        .items_center()
        .justify_between()
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .on_press(|s: &mut State| s.dark = !s.dark)
        .child(
            text(if s.dark { "Dark theme" } else { "Light theme" })
                .font(type_::BODY)
                .color(p.theme.text),
        )
        .child(
            text("Click to switch")
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        )
}

pub(crate) fn shortcut_row(s: &State, p: &theme::Palette) -> El {
    setting_row(
        p,
        "shortcuts-row",
        "Keyboard shortcuts",
        &shortcuts::chord_label(
            &[shortcuts::Token::Mod, shortcuts::Token::Char('/')],
            false,
        ),
        switch(p, "shortcuts-toggle", "Keyboard shortcuts", s.shortcuts_open, true)
            .on_press(|s: &mut State| s.shortcuts_open = !s.shortcuts_open),
    )
}

pub(crate) fn nav_summary(s: &State, p: &theme::Palette) -> El {
    let rows: Vec<&MenuItem> = s.nav.menu.iter().collect();
    let mut list = col().w_full().gap(2.0);
    for item in rows {
        list = list.child(
            row()
                .key(format!("nav-summary-{}", item.key))
                .w_full()
                .items_center()
                .gap(space::S2)
                .child(
                    text(item.icon.clone())
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                )
                .child(
                    text(crate::i18n::display(&item.title_key))
                        .font(type_::LABEL)
                        .color(p.theme.text),
                ),
        );
    }
    el()
        .key("nav-summary")
        .w_full()
        .padding(space::S3)
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(list)
}

#[path = "view_footer.rs"]
mod footer;
pub(crate) use footer::*;
