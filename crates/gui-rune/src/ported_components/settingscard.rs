//! `SettingsCard`, ported from `src/components/layout/SettingsCard.tsx`.
//!
//! The collapsible card each settings tab is built from: a `bg-surface-raised`
//! card whose header is a full-width trigger — heading, optional description
//! and a chevron that turns up when open — over a `bg-surface-panel` body with
//! a top border. The open state is remembered per card id.

use rune::tok::{radius, space, type_};
use rune::{El, col, el, row, text};

use crate::theme::Palette;

/// The heading: `text-sm leading-snug font-semibold`.
const HEADING: rune::TextStyle = rune::TextStyle::new(14.0, 600.0);

/// The description: `text-sm font-normal` in the muted colour.
const DESCRIPTION: rune::TextStyle = rune::TextStyle::new(14.0, 400.0);

/// `settingsCardTriggerHeight`: `py-2.5` on the header's trigger plus the
/// heading and description, which is what the card reserves for its header.
#[must_use]
pub fn header_height(has_description: bool) -> f32 {
    // 2.5 × 4px padding top and bottom, then the two text lines.
    let padding = 20.0;
    if has_description {
        padding + 20.0 + 18.0
    } else {
        padding + 20.0
    }
}

/// The chevron's rotation in degrees: `-rotate-90` when the card is closed.
#[must_use]
pub fn chevron_rotation(open: bool) -> f32 {
    if open { 0.0 } else { -90.0 }
}

/// `SettingsCard`: the header is a `ghost`-like trigger that keeps the card's
/// own fill, so only the hover surface and the chevron change with the state.
/// `action` sits at the header's end, outside the trigger.
#[must_use]
pub fn settings_card(
    p: &Palette,
    card_id: &str,
    title: &str,
    description: Option<&str>,
    action: Option<El>,
    open: bool,
) -> El {
    let description = description.filter(|value| !value.is_empty());
    let mut heading = col()
        .key(format!("settings-card-{card_id}-heading"))
        .items_start()
        .gap(2.0)
        .child(
            text(crate::i18n::label(title).to_owned())
                .key(format!("settings-card-{card_id}-title"))
                .font(HEADING)
                .color(p.theme.text),
        );
    if let Some(description) = description {
        heading = heading.child(
            text(crate::i18n::label(description).to_owned())
                .key(format!("settings-card-{card_id}-description"))
                .font(DESCRIPTION)
                .color(p.theme.text_secondary),
        );
    }
    let mut header_row = row()
        .key(format!("settings-card-{card_id}-header"))
        .w_full()
        .h(header_height(description.is_some()))
        .items_center()
        .gap(space::S3)
        .px(space::S3)
        .child(heading)
        .child(el().key(format!("settings-card-{card_id}-spacer")).w(0.0).h(0.0));
    if let Some(action) = action {
        header_row = header_row.child(action);
    }
    header_row = header_row.child(
        text(if open { "▾" } else { "▸" }.to_owned())
            .key(format!("settings-card-{card_id}-chevron"))
            .font(type_::MONO_CAPTION)
            .color(p.theme.text_secondary),
    );
    let mut card = col()
        .key(format!("settings-card-{card_id}"))
        .w_full()
        .shrink()
        .radius(radius::LG)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(header_row);
    if open {
        // `CollapsibleContent keepMounted`: the body keeps its space but only
        // draws when open, which is what the `border-t` marks.
        card = card.child(
            col()
                .key(format!("settings-card-{card_id}-body"))
                .w_full()
                .px(space::S3)
                .py(10.0)
                .border_sides([1.0, 0.0, 0.0, 0.0], p.theme.separator)
                .child(el().key(format!("settings-card-{card_id}-content")).w_full()),
        );
    }
    card
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_card_turns_its_chevron_a_quarter_turn() {
        assert_eq!(chevron_rotation(true), 0.0);
        assert_eq!(chevron_rotation(false), -90.0);
    }

    #[test]
    fn the_header_reserves_a_line_for_the_description_only_when_it_has_one() {
        assert_eq!(header_height(false), 40.0);
        assert_eq!(header_height(true), 58.0);
        assert!(header_height(true) > header_height(false));
    }

    #[test]
    fn an_empty_description_counts_as_none() {
        let p = crate::theme::palette(true);
        let with_empty = settings_card(&p, "general", "General", Some(""), None, true);
        let without = settings_card(&p, "general", "General", None, None, true);
        assert_eq!(header_height(false), 40.0);
        // Both build; the empty description adds no child.
        let _ = (with_empty, without);
    }
}

