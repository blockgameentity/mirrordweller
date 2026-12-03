//! The settings manifest's rows, split from [`crate::settingspage`] so both
//! files stay inside the size cap: one `Field` per entry and the card that
//! holds them, as `SettingsField.tsx` and the tab cards lay them out.

use rune::tok::{radius, space, type_};
use rune::{El, col, el, row, text};

use crate::settingsmanifest::{self, Entry};
use crate::theme::Palette;

use crate::settingspage::{short_label, toggle_value};

/// One manifest row: the label, the description and the control it needs,
/// inside a card, the shape of the web's `SettingRow`.
pub(crate) fn entry_row(s: &crate::State, p: &Palette, entry: &Entry) -> El {
    let mut labels = col()
        .key(format!("setting-{}-labels", entry.id))
        .grow(1.0)
        .gap(2.0)
        .child(
            text(short_label(entry.label_key))
                .key(format!("setting-label-{}", entry.id))
                .font(type_::BODY)
                .color(p.theme.text),
        );
    if let Some(description) = entry.description_key {
        labels = labels.child(
            text(short_label(description))
                .key(format!("setting-description-{}", entry.id))
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        );
    }
    if entry.requires_restart {
        // `Badge variant="outline"` beside the label, as `Field` renders the
        // restart requirement.
        labels = labels.child(crate::widgets::badge(
            p,
            &format!("setting-restart-{}", entry.id),
            "view.settings.field.restart_required",
            crate::widgets::BadgeVariant::Outline,
        ));
    }
    let control = match entry.pref_key {
        // A row with no stored value opens something instead of toggling.
        None => crate::widgets::button(
            p,
            &format!("setting-open-{}", entry.id),
            "common.actions.open",
            crate::widgets::ButtonVariant::Outline,
            crate::widgets::ButtonSize::Sm,
        )
        .focusable(true),
        Some(pref) => {
            let on = toggle_value(&s.settings_toggles, entry);
            let key = pref.to_owned();
            let id = entry.id.to_owned();
            row()
                .key(format!("setting-toggle-{id}"))
                .role("switch")
                .label(crate::i18n::display(entry.label_key))
                .checked(on)
                .focusable(true)
                .size(38.0, 22.0)
                .radius(11.0)
                .fill(if on { p.accent } else { p.theme.control_off })
                .on_press(move |s: &mut crate::State| {
                    let next = !s.settings_toggles.get(&key).copied().unwrap_or(false);
                    s.settings_toggles.insert(key.clone(), next);
                })
                .child(
                    el()
                        .key(format!("setting-toggle-knob-{id}"))
                        .size(18.0, 18.0)
                        .radius(9.0)
                        .fill(p.theme.knob)
                        .absolute(if on { 18.0 } else { 2.0 }, 2.0),
                )
        }
    };
    // `Field`: `grid gap-3 border-b border-stroke-subtle py-3
    // lg:grid-cols-[minmax(0,1fr)_240px] lg:items-center`, with the control in
    // its own end-aligned column and the modified marker as a leading bar.
    let mut row_el = row()
        .key(format!("setting-{}", entry.id))
        .w_full()
        .items_center()
        .gap(space::S3)
        .py(space::S3)
        .child(labels);
    let modified = entry.pref_key.is_some_and(|pref| {
        s.settings_toggles
            .get(pref)
            .is_some_and(|value| *value != entry.default_on())
    });
    let mut controls = row()
        .key(format!("setting-controls-{}", entry.id))
        .w(240.0)
        .shrink()
        .items_center()
        .justify_end()
        .gap(space::S2);
    if modified {
        controls = controls.child(
            crate::widgets::button(
                p,
                &format!("setting-reset-{}", entry.id),
                "view.settings.field.reset",
                crate::widgets::ButtonVariant::Ghost,
                crate::widgets::ButtonSize::IconSm,
            )
            .focusable(true),
        );
    }
    row_el = row_el.child(controls.child(control));
    if modified {
        row_el = row_el.child(
            el()
                .key(format!("setting-modified-{}", entry.id))
                .w(2.0)
                .h(16.0)
                .radius(1.0)
                .fill(p.accent),
        );
    }
    row_el
}


/// One card: its heading, then the rows on a single surface, each separated by
/// a hairline the way the web build's cards are.
pub(crate) fn card_block(p: &Palette, card_id: &str, entries: Vec<El>) -> El {
    let mut body = col().key(format!("settings-rows-{card_id}")).w_full();
    for (index, entry) in entries.into_iter().enumerate() {
        if index > 0 {
            body = body.child(
                el()
                    .key(format!("settings-separator-{card_id}-{index}"))
                    .w_full()
                    .h(1.0)
                    .fill(p.theme.separator),
            );
        }
        body = body.child(entry);
    }
    let mut out = col()
        .key(format!("settings-card-{card_id}"))
        .w_full()
        .gap(space::S1);
    if let Some(card) = settingsmanifest::card(card_id) {
        out = out.child(
            text(short_label(card.title_key))
                .key(format!("settings-card-title-{card_id}"))
                .font(type_::SECTION)
                .color(p.theme.text_secondary),
        );
    }
    out.child(
        col()
            .key(format!("settings-card-surface-{card_id}"))
            .w_full()
            .radius(radius::MD)
            .fill(p.theme.card)
            .border(1.0, p.theme.card_border)
            .child(body),
    )
}

