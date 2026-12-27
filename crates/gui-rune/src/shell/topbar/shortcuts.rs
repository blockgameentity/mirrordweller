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
    let tray = cfg!(windows).then(|| tray_group(s, k));
    Dialog::new("shell-shortcuts", i18n::display("shortcuts.title"))
        .open(true)
        .width(460.0)
        .fit()
        .child(
            col()
                .key("shortcut-list")
                .w_full()
                .max_h(440.0)
                .px(16.0)
                .pt(2.0)
                .pb(16.0)
                .gap(18.0)
                .scroll(ScrollSpec::default())
                .children(groups)
                .children(tray),
        )
        .on_close(|s: &mut State| s.shortcuts_open = false)
        .build(k, layer);
}

/// The system-wide shortcut, which only Windows has.
fn tray_group(s: &State, k: &Kit) -> El {
    let set = crate::features::desktop::tray_binding(s);
    let line = row()
        .w_full()
        .min_h(30.0)
        .gap(4.0)
        .items_center()
        .child(text(i18n::display("shortcuts.tray.title")).font(k.ty.ui).color(k.c.text_base))
        .child(spacer());
    let (line, inactive) = match set {
        Some((keys, active)) => (line.child(cap(k, keys)), !active),
        None => {
            let unset = i18n::display("shortcuts.tray.unset");
            (line.child(text(unset).font(k.ty.small).color(k.c.text_muted)), false)
        }
    };
    col()
        .key("shortcuts-tray")
        .w_full()
        .gap(2.0)
        .child(
            text(i18n::display("shortcuts.tray.global"))
                .font(k.ty.small_medium)
                .color(k.c.text_muted),
        )
        .child(line)
        .children(inactive.then(|| {
            let why = i18n::display("shortcuts.tray.inactive");
            text(why).font(crate::ui::small_print(k)).color(k.c.warning.fg).wrap()
        }))
}
