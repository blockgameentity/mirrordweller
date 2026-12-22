//! The keyboard shortcuts dialog.

use rune::{El, ScrollSpec, col, row, spacer, text};
use rune_kit::{Dialog, Kit};

use crate::i18n;
use crate::shortcuts::{chord_caps, help_groups};
use crate::state::State;

fn cap(k: &Kit, label: String) -> El {
    row()
        .px(6.0)
        .h(20.0)
        .items_center()
        .radius(4.0)
        .fill(k.c.surface_base)
        .border(1.0, k.c.border_muted)
        .child(text(label).font(k.ty.small).color(k.c.text_muted))
}

pub(in crate::shell) fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if !s.shortcuts_open {
        return;
    }
    let groups = help_groups().into_iter().map(|(group, items)| {
        col()
            .key(group.title_key())
            .w_full()
            .gap(2.0)
            .child(
                text(i18n::display(group.title_key()))
                    .font(k.ty.small_medium)
                    .color(k.c.text_muted),
            )
            .children(items.into_iter().map(|(label, keys)| {
                row()
                    .key(label)
                    .w_full()
                    .min_h(30.0)
                    .gap(4.0)
                    .items_center()
                    .child(text(i18n::display(label)).font(k.ty.ui).color(k.c.text_base))
                    .child(spacer())
                    .children(chord_caps(keys).into_iter().map(|it| cap(k, it)))
            }))
    });
    Dialog::new("shell-shortcuts", i18n::display("shortcuts.title"))
        .open(true)
        .width(460.0)
        .child(
            col()
                .key("shortcut-list")
                .w_full()
                .h(440.0)
                .gap(18.0)
                .pr(8.0)
                .scroll(ScrollSpec::default())
                .children(groups),
        )
        .on_close(|s: &mut State| s.shortcuts_open = false)
        .build(k, layer);
}
