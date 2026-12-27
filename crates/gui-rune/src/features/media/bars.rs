//! Progress of long jobs and the actions on a selection.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use rune::{El, col, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Menu, MenuItem, Progress};

use super::actions::export;
use super::delete::confirm_delete_many;
use super::{print_view, share_view};
use crate::i18n::{self, display, display_with};
use crate::state::State;
use crate::ui::icons;

fn cancel_export(s: &mut State) {
    if let Some(host) = s.backend.host() {
        host.screenshots().request_export_cancel();
    }
}

fn progress_line(k: &Kit, label: String, fraction: Option<f32>, stop: Button) -> El {
    col()
        .w_full()
        .px(crate::ui::edge())
        .py(6.0)
        .gap(4.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(text(label).font(k.ty.small).color(k.c.text_muted))
                .child(spacer())
                .child(stop.variant(ButtonVariant::Neutral).control_size(ControlSize::Small).build(k)),
        )
        .child(Progress::new(fraction).build(k))
}

/// The bars for a running export or bulk delete.
pub fn progress(s: &State, k: &Kit) -> Vec<El> {
    let library = &s.features.media.library;
    let mut out = Vec::new();
    if let Some(export) = &library.export {
        let label = if export.finalizing {
            display("dialog.screenshot_metadata.export_finalizing")
        } else {
            display_with(
                "dialog.screenshot_metadata.exporting_progress",
                &[
                    ("done", &export.written_files.to_string()),
                    ("total", &export.total_files.to_string()),
                ],
            )
        };
        let fraction = (!export.finalizing)
            .then(|| export.written_bytes as f32 / export.total_bytes.max(1) as f32);
        let stop = Button::new(display("common.actions.cancel")).on_press(cancel_export);
        out.push(progress_line(k, label, fraction, stop).key("media-export"));
    }
    if let Some(deleting) = &library.deleting {
        let label = display_with(
            "view.tools.gallery_selection.deleting_progress",
            &[("done", &deleting.done.to_string()), ("total", &deleting.total.to_string())],
        );
        let cancel = Arc::clone(&deleting.cancel);
        let stop = Button::new(display("common.actions.cancel"))
            .on_press(move |_: &mut State| cancel.store(true, Ordering::Relaxed));
        let fraction = deleting.done as f32 / deleting.total.max(1) as f32;
        out.push(progress_line(k, label, Some(fraction), stop).key("media-deleting"));
    }
    if let Some((label, fraction)) = share_view::progress(s) {
        out.push(
            col()
                .key("media-sending")
                .w_full()
                .px(crate::ui::edge())
                .py(6.0)
                .gap(4.0)
                .child(text(label).font(k.ty.small).color(k.c.text_muted))
                .child(Progress::new(Some(fraction)).build(k)),
        );
    }
    out
}

/// What can be done with the pictures selected.
pub fn selection_bar(s: &State, k: &Kit, layer: &mut Vec<El>) -> Option<El> {
    let library = &s.features.media.library;
    if library.selected.is_empty() {
        return None;
    }
    let shown = &s.features.media.grid.shown;
    let all = shown.iter().all(|shot| library.selected.contains(&shot.path));
    let busy = library.deleting.is_some();
    const EXPORT: &str = "media-export-menu";
    let trigger = Button::new(display("view.tools.gallery_selection.export_zip"))
        .icon(&icons::DOWNLOAD)
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .disabled(busy || library.export.is_some())
        .on_press(|s: &mut State| s.ui.toggle(EXPORT))
        .build(k)
        .key(EXPORT);
    let mut export_menu = Menu::new(EXPORT)
        .trigger(trigger)
        .open(s.ui.is_open(EXPORT))
        .on_close(|s: &mut State| s.ui.open = None);
    for (grouped, icon, key) in [
        (true, &icons::FOLDER, "view.tools.gallery_selection.export_grouped"),
        (false, &icons::IMAGES, "view.tools.gallery_selection.export_flat"),
    ] {
        export_menu = export_menu.item(MenuItem::new(display(key)).icon(icon).on_select_tx(
            move |s: &mut State, tx| {
                s.ui.open = None;
                let paths = s.features.media.library.selected.clone();
                export(s, paths, grouped, tx);
            },
        ));
    }
    let small = |label: String, picture: &'static rune::Icon, key: &str, press: fn(&mut State)| {
        Button::new(label)
            .icon(picture)
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .disabled(busy)
            .on_press(press)
            .build(k)
            .key(key.to_owned())
    };
    Some(
        row()
            .key("media-selection")
            .w_full()
            .px(crate::ui::edge())
            .py(6.0)
            .gap(4.0)
            .items_center()
            .flex_wrap()
            .border_sides([1.0, 0.0, 0.0, 0.0], k.c.border_muted)
            .child(
                text(super::pictures::counted("view.tools.gallery_selection.count", library.selected.len()))
                    .font(k.ty.small_medium)
                    .color(k.c.text_base),
            )
            .child(spacer())
            .child(small(
                display(if all {
                    "view.tools.gallery_selection.deselect_all"
                } else {
                    "view.tools.gallery_selection.select_all"
                }),
                &icons::CHECK_CHECK,
                "media-select-all",
                select_all,
            ))
            .child(small(display("common.actions.clear"), &icons::CIRCLE, "media-clear", |s| {
                s.features.media.library.selected.clear();
                s.features.media.library.anchor = None;
            }))
            .child(export_menu.build(k, layer))
            .child(small(i18n::t("ui.media.print", "Print\u{2026}"), &icons::IMAGE, "media-print", |s| {
                let paths = s.features.media.library.selected.clone();
                print_view::open(s, paths);
            }))
            .children(share_view::buttons(s, k, layer))
            .child(small(display("common.actions.delete"), &icons::TRASH2, "media-delete", |s| {
                let paths = s.features.media.library.selected.clone();
                confirm_delete_many(s, paths);
            })),
    )
}

fn select_all(s: &mut State) {
    let shown = s.features.media.grid.shown.clone();
    let library = &mut s.features.media.library;
    let all = shown.iter().all(|shot| library.selected.contains(&shot.path));
    if all {
        library.selected.clear();
        library.anchor = None;
    } else {
        library.selected = shown.iter().map(|shot| shot.path.clone()).collect();
        library.anchor = shown.last().map(|shot| shot.path.clone());
    }
}
