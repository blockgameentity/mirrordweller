//! The override style sheet and the folder a theme is tried out from.

use rune::{El, TextEdit, col, el, row, text};
use rune_kit::{ButtonVariant, Kit, TextArea};

use super::view::{button, heading, hint, warning};
use super::{community, local, Palette};
use crate::i18n::{self, display, display_with};
use crate::state::State;

/// The colours a theme ends up changing here.
pub(super) fn swatches(k: &Kit, palette: &Palette) -> El {
    let chips = palette.set().into_iter().map(|(name, color)| {
        row()
            .gap(4.0)
            .items_center()
            .child(el().size(14.0, 14.0).radius(4.0).fill(color).border(1.0, k.c.border_muted))
            .child(text(swatch_name(name)).font(k.ty.small).color(k.c.text_muted))
    });
    row().w_full().gap(10.0).flex_wrap().children(chips)
}

fn swatch_name(name: &str) -> String {
    let (key, english) = match name {
        "Background" => ("ui.themes.swatch_background", "Background"),
        "Text" => ("ui.themes.swatch_text", "Text"),
        "Accent" => ("ui.themes.swatch_accent", "Accent"),
        "Card" => ("ui.themes.swatch_card", "Card"),
        "Sidebar" => ("ui.themes.swatch_sidebar", "Sidebar"),
        "Border" => ("ui.themes.swatch_border", "Border"),
        "Muted" => ("ui.themes.swatch_muted", "Muted"),
        "Muted text" => ("ui.themes.swatch_muted_text", "Muted text"),
        "Danger" => ("ui.themes.swatch_danger", "Danger"),
        "Success" => ("ui.themes.swatch_success", "Success"),
        "Warning" => ("ui.themes.swatch_warning", "Warning"),
        "Info" => ("ui.themes.swatch_info", "Info"),
        _ => return name.to_owned(),
    };
    i18n::t(key, english)
}

pub(super) fn custom_css(s: &State, k: &Kit) -> El {
    let slice = &s.features.themes;
    let applied = slice.community.as_ref().is_some_and(|c| c.override_css_enabled && !c.override_css.is_empty());
    let status = display(if applied {
        "view.themes.custom_css.status_on"
    } else {
        "view.themes.custom_css.status_off"
    });
    let open = slice.css_open;
    let toggle = display(if open { "view.themes.custom_css.hide_editor" } else { "view.themes.custom_css.edit" });
    let mut block = col().key("themes-css").w_full().gap(8.0).child(
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(heading(k, &display("view.themes.custom_css.header")))
            .child(text(status).font(k.ty.small).color(k.c.text_muted).grow(1.0))
            .child(button(k, "css-toggle", &toggle, ButtonVariant::Neutral, |s, _tx| {
                s.features.themes.css_open = !s.features.themes.css_open;
            })),
    );
    if !open {
        return block;
    }
    let field = TextArea::new(&slice.css)
        .label(display("view.themes.custom_css.header"))
        .placeholder(display("view.community_themes.override.placeholder"))
        .rows(8)
        .width(None)
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.themes.css })
        .on_change(|s: &mut State, _tx| s.features.themes.css_dirty = true)
        .build(k)
        .key("css-field")
        .w_full();
    let mut actions = vec![button(
        k,
        "css-apply",
        &display("view.community_themes.action.apply_override"),
        ButtonVariant::Neutral,
        |s, _tx| community::save_override(s),
    )];
    if applied {
        actions.push(button(
            k,
            "css-off",
            &display("view.community_themes.action.disable_override"),
            ButtonVariant::Neutral,
            |s, _tx| community::disable_override(s),
        ));
    }
    if !slice.css.text.trim().is_empty() {
        actions.push(button(
            k,
            "css-clear",
            &display("view.community_themes.action.clear_override"),
            ButtonVariant::Danger,
            |s, _tx| community::clear_override(s),
        ));
    }
    block = block
        .child(hint(k, &i18n::t(
            "ui.themes.css_limits",
            "Only colour variables apply here (--background, --foreground, --primary, --card, --border, --muted, --destructive and the like, in :root, .dark or .light). Other CSS rules are saved but have no effect.",
        )))
        .child(field)
        .child(row().gap(6.0).flex_wrap().children(actions));
    if let Some(palette) = super::palette(s).filter(|p| !p.set().is_empty()) {
        block = block.child(swatches(k, &palette));
    }
    block
}

pub(super) fn developer(s: &State, k: &Kit) -> El {
    let slice = &s.features.themes;
    let open = slice.folder_open || slice.preview.is_some();
    let toggle = display(if open { "view.themes.developer.hide" } else { "view.themes.developer.show" });
    let mut head = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(heading(k, &display("view.community_themes.developer.header")).grow(1.0));
    head = head.child(button(k, "dev-toggle", &toggle, ButtonVariant::Neutral, |s, _tx| {
        s.features.themes.folder_open = !s.features.themes.folder_open;
    }));
    let block = col().key("themes-dev").w_full().gap(8.0).child(head);
    if !open {
        return block;
    }
    let folder = if slice.folder.is_empty() {
        display("view.community_themes.developer.no_folder")
    } else {
        slice.folder.clone()
    };
    let mut actions = vec![button(
        k,
        "dev-pick",
        &display("view.community_themes.developer.select_folder"),
        ButtonVariant::Neutral,
        local::pick,
    )];
    if !slice.folder.is_empty() {
        actions.push(button(k, "dev-reload", &display("view.community_themes.developer.reload"), ButtonVariant::Neutral, |s, _tx| {
            if !s.features.themes.folder_busy {
                local::read_folder(s, false);
            }
        }));
        let watch = display(if slice.watching {
            "view.community_themes.developer.stop_watch"
        } else {
            "view.community_themes.developer.start_watch"
        });
        actions.push(button(k, "dev-watch", &watch, ButtonVariant::Neutral, |s, _tx| local::toggle_watch(s)));
    }
    if slice.preview.is_some() {
        actions.push(button(k, "dev-stop", &display("view.community_themes.developer.stop_preview"), ButtonVariant::Neutral, |s, _tx| {
            local::stop(s);
        }));
    }
    let mut block = block
        .child(hint(k, &display("view.community_themes.developer.description")))
        .child(text(folder).font(k.ty.mono).color(k.c.text_muted).wrap())
        .child(row().gap(6.0).flex_wrap().children(actions));
    if let Some(error) = &slice.folder_error {
        block = block.child(warning(k, error));
    }
    if let Some(preview) = &slice.preview {
        let version = if preview.version.is_empty() { "-" } else { &preview.version };
        let accent = display(if preview.accent_mode {
            "view.community_themes.value.yes"
        } else {
            "view.community_themes.value.no"
        });
        block = block.child(hint(k, &format!(
            "{} · {}: {version} · {}: {accent} · {}: {}",
            display_with("view.themes.developer.preview_active", &[("name", &preview.name)]),
            display("view.community_themes.field.version"),
            display("view.community_themes.field.accent_mode"),
            display("view.community_themes.developer.css_size"),
            preview.css.len(),
        )));
    }
    block
}
