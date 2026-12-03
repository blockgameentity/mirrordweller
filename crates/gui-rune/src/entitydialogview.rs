//! The entity dialog's chrome: header, breadcrumb trail, tab strip and the
//! active tab's body. Split from [`crate::entitydialog`] so each file stays
//! inside the size cap.

use rune::tok::{radius, space, type_};
use rune::{El, col, row, text};

use crate::entitydialog::{Active, Tab};
use crate::theme::Palette;

fn tab_button(p: &Palette, active: &Active, tab: &Tab, selected: bool) -> El {
    let count = active.count_text(tab.value);
    let label = match count {
        Some(count) => format!("{} {count}", tab.label),
        None => tab.label.to_owned(),
    };
    let value = tab.value.to_owned();
    text(label)
        .key(format!("entity-dialog-tab-{}", tab.value))
        .role("tab")
        .label(tab.label.to_owned())
        .checked(selected)
        .focusable(true)
        .h(44.0)
        .px(space::S2)
        .font(type_::LABEL)
        .color(if selected { p.accent } else { p.theme.text_secondary })
        .border(if selected { 2.0 } else { 0.0 }, p.accent)
        .on_press(move |s: &mut crate::State| s.dialog.select_tab(&value))
}

fn fact_row(p: &Palette, index: usize, label: &str, value: &str) -> El {
    row()
        .key(format!("entity-dialog-fact-{index}"))
        .w_full()
        .min_h(24.0)
        .items_center()
        .justify_between()
        .gap(space::S2)
        .child(
            text(label.to_owned())
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        )
        .child(
            text(if value.is_empty() { String::from("—") } else { value.to_owned() })
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
        )
}

fn body(p: &Palette, active: &Active) -> El {
    let mut list = col()
        .key(format!("entity-dialog-pane-{}", active.tab))
        .w_full()
        .gap(2.0);
    if active.tab == "info" || active.tab == "overview" {
        if active.facts.is_empty() {
            list = list.child(
                text("Nothing recorded yet".to_owned())
                    .key("entity-dialog-empty")
                    .font(type_::LABEL)
                    .color(p.theme.text_secondary),
            );
        }
        for (index, (label, value)) in active.facts.iter().enumerate() {
            list = list.child(fact_row(p, index, label, value));
        }
        return list;
    }
    if active.rows.is_empty() {
        return list.child(
            text(format!("No {} yet", active.tab.replace('-', " ")))
                .key("entity-dialog-empty")
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        );
    }
    for (index, (primary, secondary)) in active.rows.iter().enumerate() {
        list = list.child(
            row()
                .key(format!("entity-dialog-row-{index}"))
                .w_full()
                .h(32.0)
                .items_center()
                .justify_between()
                .gap(space::S2)
                .child(text(primary.clone()).font(type_::BODY).color(p.theme.text))
                .child(
                    text(secondary.clone())
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    list
}

/// The dialog, when the store has one open.
#[must_use]
pub fn dialog(s: &crate::State, p: &Palette) -> Option<El> {
    let active = s.dialog.active.as_ref()?;
    let header = row()
        .key("entity-dialog-header")
        .w_full()
        .items_center()
        .gap(space::S2)
        .child(
            col()
                .grow(1.0)
                .child(
                    text(active.title.clone())
                        .key("entity-dialog-title")
                        .font(type_::TITLE)
                        .color(p.theme.text),
                )
                .child(
                    text(active.entity_id.clone())
                        .key("entity-dialog-id")
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        )
        .child(
            text("×".to_owned())
                .key("entity-dialog-close")
                .role("button")
                .label("Close".to_owned())
                .focusable(true)
                .size(28.0, 28.0)
                .radius(radius::SM)
                .font(type_::TITLE)
                .fill(p.theme.card)
                .color(p.theme.text)
                .on_press(|s: &mut crate::State| s.dialog.close()),
        );

    let mut crumbs = row().key("entity-dialog-crumbs").w_full().gap(space::S1);
    for (index, crumb) in s.dialog.breadcrumbs.iter().enumerate() {
        crumbs = crumbs.child(
            text(crumb.label.clone())
                .key(format!("entity-dialog-crumb-{index}"))
                .role("link")
                .label(crumb.entity_id.clone())
                .focusable(true)
                .font(type_::LABEL)
                .color(p.theme.text_secondary)
                .on_press(move |s: &mut crate::State| s.dialog.pop_to(index)),
        );
    }

    let tabs = active.tabs();
    let mut strip = row().key("entity-dialog-tabs").w_full().gap(space::S1);
    for tab in tabs.iter().filter(|tab| !tab.hidden) {
        strip = strip.child(tab_button(p, active, tab, tab.value == active.tab));
    }

    Some(
        col()
            .key("entity-dialog")
            .role("dialog")
            .label(active.title.clone())
            .w(760.0)
            .h(560.0)
            .padding(space::S3)
            .gap(space::S2)
            .radius(radius::MD)
            .fill(p.theme.bg)
            .border(1.0, p.theme.card_border)
            .child(header)
            .child(crumbs)
            .child(strip)
            .child(body(p, active)),
    )
}
