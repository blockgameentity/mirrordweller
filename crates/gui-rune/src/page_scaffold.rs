//! `PageScaffold`, ported from `src/components/layout/PageScaffold.tsx`.
//!
//! Every page the web build renders sits inside this scaffold: a full-height
//! column that never scrolls as a whole, a toolbar of rows above the body, and a
//! body that takes the remaining height. The pieces are separate functions here
//! for the same reason they are separate components there.

use rune::tok::{radius, space, type_};
use rune::{El, col, el, row, text};

use crate::theme::Palette;

/// The scaffold's padding, `p-4` on a page and `p-3` when embedded.
const PAGE_PADDING: f32 = 16.0;
/// The embedded scaffold's padding, `p-3`.
const EMBEDDED_PADDING: f32 = 12.0;

/// `PageScaffold`: the column every page is drawn in. `embedded` is the variant
/// a dialog or a page-inside-a-page uses, with tighter padding.
#[must_use]
pub fn scaffold(key: &str, p: &Palette, embedded: bool) -> El {
    col()
        .key(key)
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(if embedded {
            EMBEDDED_PADDING
        } else {
            PAGE_PADDING
        })
        .gap(space::S3)
        .fill(p.theme.bg)
}

/// `PageToolbar`: the shrink-wrapped block of toolbar rows at the top.
#[must_use]
pub fn toolbar(key: &str) -> El {
    col().key(key).w_full().gap(space::S2)
}

/// `PageToolbarRow`: one row of controls, wrapping as the width runs out.
#[must_use]
pub fn toolbar_row(key: &str) -> El {
    row().key(key).w_full().items_center().gap(space::S2)
}

/// `PageHeader`: the title block, `p-1.5` and one hairline apart.
#[must_use]
pub fn header(key: &str) -> El {
    col().key(key).w_full().padding(6.0).gap(space::S1)
}

/// `PageTitle`: `text-base`, medium, the page's name.
#[must_use]
pub fn title(key: &str, p: &Palette, label: &str) -> El {
    // `text-base leading-5 font-medium`: 16px at weight 500, not the 13px
    // `TITLE` token, which is the data table's heading.
    text(label.to_owned())
        .key(key)
        .font(rune::TextStyle::new(16.0, 500.0))
        .color(p.theme.text)
}

/// `PageDescription`: `text-sm` in the secondary colour, under the title.
#[must_use]
pub fn description(key: &str, p: &Palette, label: &str) -> El {
    text(label.to_owned())
        .key(key)
        .font(type_::LABEL)
        .color(p.theme.text_secondary)
}

/// `PageBackButton`: the ghost button with a leading arrow that returns to the
/// page a detail page was opened from.
#[must_use]
pub fn back_button(
    key: &str,
    p: &Palette,
    label: &str,
    on_press: fn(&mut crate::State),
) -> El {
    // `ghost sm -ml-1 h-8 px-1.5 rounded-md font-medium`: a ghost button with
    // a negative lead so the arrow lines up with the body's own edge.
    crate::widgets::button(
        p,
        key,
        label,
        crate::widgets::ButtonVariant::Ghost,
        crate::widgets::ButtonSize::Sm,
    )
    .ml(-4.0)
    .h(32.0)
    .px(6.0)
    .gap(6.0)
    .radius(radius::MD)
    .focusable(true)
    .on_press(on_press)
        .child(
            text("<".to_owned())
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
        )
        .child(
            text(label.to_owned())
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        )
}

/// `PageBody`: the growing region under the toolbar, which is where a page puts
/// its tables and lists.
#[must_use]
pub fn body(key: &str) -> El {
    col().key(key).w_full().h_full().min_h(0.0).grow(1.0).gap(space::S3)
}

/// `PageFooter`: the row of counts and actions at the bottom, tabular figures.
#[must_use]
pub fn footer(key: &str) -> El {
    row().key(key).w_full().items_center().justify_between().gap(space::S3)
}

/// The four `EmptyState` variants, whose only difference is the minimum height.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptyVariant {
    Page,
    Panel,
    Table,
    Inline,
}

impl EmptyVariant {
    /// The minimum height the variant reserves, from
    /// `emptyStateVariantClassName`.
    #[must_use]
    pub fn min_height(self) -> f32 {
        match self {
            Self::Page => 288.0,
            Self::Panel => 192.0,
            Self::Table => 96.0,
            Self::Inline => 0.0,
        }
    }
}

/// `EmptyTitle`: `text-sm font-medium`.
const EMPTY_TITLE: rune::TextStyle = rune::TextStyle::new(14.0, 500.0);
/// `EmptyDescription`: `text-sm` in the muted colour.
const EMPTY_DESCRIPTION: rune::TextStyle = rune::TextStyle::new(14.0, 400.0);
/// `EmptyHeader`'s `max-w-sm`.
const EMPTY_HEADER_WIDTH: f32 = 384.0;

/// `EmptyState`: the centred block a page shows when it has nothing to list,
/// ported from the shadcn `Empty` and `EmptyHeader`: a dashed rounded box with
/// `p-6`, a `gap-4` column capped at `max-w-sm`, an optional `size-8` icon and a
/// title over its description. A blank description falls back to
/// `common.error.failed_to_load_data`, as the component's guard does.
#[must_use]
pub fn empty_state(
    key: &str,
    p: &Palette,
    variant: EmptyVariant,
    title_label: &str,
    description_label: &str,
    glyph: Option<&str>,
) -> El {
    let description_label = if description_label.is_empty() {
        crate::i18n::display("common.error.failed_to_load_data")
    } else {
        crate::i18n::display(description_label)
    };
    let mut content = col()
        .key(format!("{key}-header"))
        .w_full()
        .max_w(EMPTY_HEADER_WIDTH)
        .items_center()
        .gap(space::S2);
    if let Some(glyph) = glyph {
        content = content.child(
            el()
                .key(format!("{key}-icon"))
                .size(32.0, 32.0)
                .center()
                .radius(radius::LG)
                .fill(p.theme.control_off)
                .child(
                    text(glyph.to_owned())
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text),
                ),
        );
    }
    if !title_label.is_empty() {
        content = content.child(
            text(crate::i18n::display(title_label))
                .key(format!("{key}-title"))
                .font(EMPTY_TITLE)
                .color(p.theme.text),
        );
    }
    content = content.child(
        text(description_label)
            .key(format!("{key}-description"))
            .font(EMPTY_DESCRIPTION)
            .color(p.theme.text_secondary),
    );
    el()
        .key(key)
        .w_full()
        .min_h(variant.min_height())
        .padding(space::S6)
        .center()
        .radius(radius::LG)
        .border(1.0, p.theme.card_border)
        .border_dash(4.0, 4.0)
        .child(content)
}

/// `LoadingState`: the empty state with a spinner and a label.
#[must_use]
pub fn loading_state(key: &str, p: &Palette, variant: EmptyVariant, label: &str) -> El {
    let content = row()
        .key(format!("{key}-row"))
        .items_center()
        .gap(space::S2)
        .child(
            el()
                .key(format!("{key}-spinner"))
                .size(16.0, 16.0)
                .radius(8.0)
                .border(2.0, p.accent),
        )
        .child(
            text(label.to_owned())
                .key(format!("{key}-label"))
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        );
    el()
        .key(key)
        .w_full()
        .min_h(variant.min_height())
        .padding(space::S6)
        .center()
        .radius(radius::LG)
        .border(1.0, p.theme.card_border)
        .border_dash(4.0, 4.0)
        .child(content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;

    fn palette() -> Palette {
        theme::palette(true)
    }

    #[test]
    fn the_scaffold_pads_a_page_more_than_an_embedded_one() {
        let p = palette();
        // Both variants build; the page one carries the wider padding constant.
        let _ = scaffold("page", &p, false);
        let _ = scaffold("page", &p, true);
        assert!(PAGE_PADDING > EMBEDDED_PADDING);
    }

    #[test]
    fn the_empty_variants_reserve_the_heights_the_web_build_does() {
        assert_eq!(EmptyVariant::Page.min_height(), 288.0);
        assert_eq!(EmptyVariant::Panel.min_height(), 192.0);
        assert_eq!(EmptyVariant::Table.min_height(), 96.0);
        assert_eq!(EmptyVariant::Inline.min_height(), 0.0);
    }

    #[test]
    fn the_blocks_all_build() {
        let p = palette();
        let _ = toolbar("toolbar");
        let _ = toolbar_row("row");
        let _ = header("header");
        let _ = title("title", &p, "Friends");
        let _ = description("description", &p, "Where everyone is");
        let _ = body("body");
        let _ = footer("footer");
        let _ = back_button("back", &p, "Back", |s: &mut crate::State| {
            s.navigate(crate::state::Route::Feed);
        });
        // An empty description falls back to the load-error key, an empty title
        // drops the heading row, and both draw with or without an icon.
        for variant in [
            EmptyVariant::Page,
            EmptyVariant::Panel,
            EmptyVariant::Table,
            EmptyVariant::Inline,
        ] {
            let _ = empty_state("empty", &p, variant, "Nothing", "", None);
            let _ = empty_state("empty", &p, variant, "", "Try again", Some("?"));
            let _ = loading_state("loading", &p, variant, "Loading");
        }
    }
}
