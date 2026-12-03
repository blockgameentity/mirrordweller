//! `ListSectionHeader`, ported from `src/components/layout/ListSectionHeader.tsx`:
//! the collapsible heading a sidebar list puts above its rows — a `ghost sm`
//! full-width button with the title, an optional `outline` count badge and a
//! chevron that points down when open and right when closed.

use rune::tok::{space, type_};
use rune::{El, el, text};

use crate::theme::Palette;
use crate::widgets::{BadgeVariant, ButtonSize, ButtonVariant, badge, button};

/// `ListSectionHeader`: `pt-2` on every header but the first, so the sections
/// read as separate groups.
#[must_use]
pub fn list_section_header(
    p: &Palette,
    key: &str,
    title: &str,
    count: Option<usize>,
    open: bool,
    is_first: bool,
) -> El {
    let mut group = el().key(format!("list-section-{key}")).w_full();
    if !is_first {
        group = group.pt(space::S2);
    }
    // `aria-expanded:bg-transparent aria-expanded:text-inherit`: the header
    // keeps the ghost fill whether or not it is open, so only the chevron moves.
    let mut header = button(
        p,
        &format!("list-section-{key}-trigger"),
        title,
        ButtonVariant::Ghost,
        ButtonSize::Sm,
    )
    .w_full()
    .items_center()
    .justify_between()
    .gap(space::S2)
    .checked(open)
    .child(
        text(crate::i18n::label(title).to_owned())
            .key(format!("list-section-{key}-title"))
            .w_full()
            .font(type_::LABEL)
            .color(p.theme.text),
    );
    if let Some(label) = section_count_label(count) {
        header = header.child(badge(
            p,
            &format!("list-section-{key}-count"),
            &label,
            BadgeVariant::Outline,
        ));
    }
    group.child(header.child(
        text(section_chevron(open).to_owned())
            .key(format!("list-section-{key}-chevron"))
            .font(type_::MONO_CAPTION)
            .color(p.theme.text_secondary),
    ))
}

/// The chevron a header shows: `▾` open, `▸` closed, which is `-rotate-90` on
/// the chevron icon.
#[must_use]
pub fn section_chevron(open: bool) -> &'static str {
    if open { "▾" } else { "▸" }
}

/// The count badge's text, or nothing when the section has no count. Zero is a
/// count and still shows.
#[must_use]
pub fn section_count_label(count: Option<usize>) -> Option<String> {
    count.map(|count| count.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette() -> Palette {
        crate::theme::palette(true)
    }

    #[test]
    fn the_chevron_follows_the_open_state() {
        assert_eq!(section_chevron(true), "▾");
        assert_eq!(section_chevron(false), "▸");
    }

    #[test]
    fn the_count_label_is_absent_when_there_is_no_count_and_zero_still_shows() {
        assert_eq!(section_count_label(None), None);
        assert_eq!(section_count_label(Some(0)), Some("0".to_owned()));
        assert_eq!(section_count_label(Some(12)), Some("12".to_owned()));
    }

    #[test]
    fn a_header_builds_for_both_states_with_and_without_a_count() {
        for open in [true, false] {
            for count in [None, Some(0), Some(3)] {
                for is_first in [true, false] {
                    let _ = list_section_header(&palette(), "online", "Online", count, open, is_first);
                }
            }
        }
    }
}
