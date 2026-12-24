//! The viewer's row of actions.

use super::viewer::{back, current, neighbors};
use super::viewer::{step, toggle_details, toggle_favorite};
use rune::{El, Tx, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit};
use super::actions;
use crate::i18n::{self, display};
use crate::state::State;
use crate::ui::icons;

fn tool(
    k: &Kit,
    id: &str,
    picture: &'static rune::Icon,
    label: String,
    disabled: bool,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    IconButton::new(picture)
        .label(label.clone())
        .help(label)
        .variant(IconButtonVariant::Ghost)
        .disabled(disabled)
        .on_press_tx(press)
        .build(k)
        .key(id.to_owned())
}

pub fn toolbar(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let media = &s.features.media;
    let path = current(s);
    let (previous, next) = neighbors(s);
    let found = media.search.found.len();
    let back_label = if !media.search.scope.is_empty() {
        i18n::display_with("dialog.screenshot_metadata.back_to_results", &[("count", &found.to_string())])
    } else {
        i18n::t("ui.media.screenshots", "Screenshots")
    };
    let name = media.detail.meta.as_ref().map_or_else(
        || super::model::file_name(&path).to_owned(),
        |meta| meta.name.clone(),
    );
    let shown = &media.grid.shown;
    let position = match shown.iter().position(|shot| shot.path == path) {
        Some(at) if shown.len() > 1 => format!("{}/{}", at + 1, shown.len()),
        _ => String::new(),
    };
    let favorite = media.library.favorites.paths.contains(&path);
    let missing = media.detail.meta.is_none();
    let (copy, print, folder, star_off) = (path.clone(), path.clone(), path.clone(), !favorite);
    let delete = path.clone();
    let details_label = display(if media.detail.hide_details {
        "dialog.screenshot_metadata.show_details"
    } else {
        "dialog.screenshot_metadata.hide_details"
    });
    let mut bar = row()
        .key("viewer-bar")
        .w_full()
        .px(12.0)
        .pb(8.0)
        .gap(2.0)
        .items_center()
        .flex_wrap()
        .child(
            Button::new(back_label)
                .icon(&icons::ARROW_LEFT)
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press(back)
                .build(k)
                .key("viewer-back"),
        )
        .child(
            row()
                .grow(1.0)
                .shrink()
                .min_w(80.0)
                .gap(8.0)
                .items_center()
                .child(text(name).font(k.ty.ui).color(k.c.text_base).truncate().shrink())
                .child(text(position).font(k.ty.small).color(k.c.text_faint)),
        );
    bar = bar
        .child(tool(
            k,
            "viewer-prev",
            &icons::CHEVRON_LEFT,
            display("message.image.previous"),
            previous.is_none(),
            |s, tx| step(s, false, tx),
        ))
        .child(tool(
            k,
            "viewer-next",
            &icons::CHEVRON_RIGHT,
            display("message.image.next"),
            next.is_none(),
            |s, tx| step(s, true, tx),
        ))
        .child(
            tool(
                k,
                "viewer-favorite",
                &icons::STAR,
                display(if star_off {
                    "dialog.screenshot_metadata.favorite"
                } else {
                    "dialog.screenshot_metadata.unfavorite"
                }),
                missing,
                |s, _| toggle_favorite(s),
            )
            .color(if favorite { k.c.warning.icon } else { k.c.icon_base }),
        )
        .child(tool(
            k,
            "viewer-copy",
            &icons::COPY,
            display("dialog.screenshot_metadata.copy_image"),
            missing,
            move |s, _| actions::copy_image(s, &copy),
        ))
        .child(tool(
            k,
            "viewer-print",
            &icons::IMAGE,
            display("view.tools.screenshot_print.menu"),
            missing,
            move |s, _| super::print_view::open(s, vec![print.clone()]),
        ))
        .child(tool(
            k,
            "viewer-folder",
            &icons::FOLDER_OPEN,
            display("dialog.screenshot_metadata.open_folder"),
            missing,
            move |s, _| actions::open_folder(s, &folder),
        ))
        .child(tool(
            k,
            "viewer-full",
            &icons::MONITOR,
            display("dialog.screenshot_metadata.fullscreen"),
            false,
            |s, _| s.features.media.full = true,
        ))
        .child(tool(
            k,
            "viewer-details",
            &icons::INFO,
            details_label,
            false,
            |s, _| toggle_details(s),
        ))
        .child(super::menu::more(s, k, layer, &path, missing))
        .child(tool(
            k,
            "viewer-delete",
            &icons::TRASH2,
            display("dialog.screenshot_metadata.delete_file"),
            missing || media.detail.deleting,
            move |s, _| super::delete::confirm_delete(s, &delete),
        ));
    bar
}

