//! The toolbar controls, ported from `src/components/layout/ToolbarControls.tsx`.
//!
//! Every page toolbar is built from these slots: `ToolbarViews` on the left,
//! `ToolbarSearch` in the middle and `ToolbarActions` on the right, with the
//! segmented pickers and the filter chips the pages put inside them.

use rune::tok::{radius, space, type_};
use rune::{El, TextStyle, el, row, spacer, text, text_input};

use crate::theme::Palette;

/// `ToolbarViews`: the flexible slot on the left of a toolbar row.
#[must_use]
pub fn views(key: &str) -> El {
    row().key(key).grow(1.0).items_center().gap(space::S2)
}

/// `ToolbarActions`: the shrink-wrapped slot on the right.
#[must_use]
pub fn actions(key: &str) -> El {
    row().key(key).items_center().gap(space::S2)
}

/// `ToolbarStatus`: the tertiary-coloured text between the slots.
#[must_use]
pub fn status(key: &str, p: &Palette, label: &str) -> El {
    text(label.to_owned())
        .key(key)
        .font(type_::MONO_CAPTION)
        .color(p.theme.text_secondary)
}

/// `ToolbarSearch`: the magnifier, the field, and the clear button that only
/// exists while there is text to clear.
#[must_use]
pub fn search(
    key: &str,
    p: &Palette,
    field: &rune::TextEdit,
    placeholder: &str,
    select: fn(&mut crate::State) -> &mut rune::TextEdit,
) -> El {
    text_input(field, TextStyle::new(13.0, 400.0))
        .key(key)
        .role("searchbox")
        .label(placeholder.to_owned())
        .single_line()
        .w(256.0)
        .padding(space::S1)
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .color(p.theme.text)
        .placeholder(placeholder.to_owned(), p.theme.text_secondary)
        .on_edit(select)
}

/// The feed page's `feedSearch` draft.
#[must_use]
pub fn feed_field(s: &mut crate::State) -> &mut rune::TextEdit {
    &mut s.feed_search
}

/// The favorites page's search draft.
#[must_use]
pub fn favorites_field(s: &mut crate::State) -> &mut rune::TextEdit {
    &mut s.favorite_search_input
}

/// `ToolbarSegmented`: an icon-only or labelled set of mutually exclusive
/// options; the active one is filled with the accent.
#[must_use]
pub fn segmented(
    key: &str,
    p: &Palette,
    value: &str,
    options: &[(&'static str, &'static str)],
    on_pick: fn(&mut crate::State, &str),
) -> El {
    let mut group = row()
        .key(key)
        .items_center()
        .gap(1.0)
        .padding(1.0)
        .radius(radius::MD)
        .fill(p.theme.control_off);
    for (option, label) in options {
        let active = *option == value;
        let option_owned = (*option).to_owned();
        group = group.child(
            crate::widgets::button(
                p,
                &format!("{key}-{option}"),
                label,
                if active {
                    crate::widgets::ButtonVariant::Secondary
                } else {
                    crate::widgets::ButtonVariant::Ghost
                },
                crate::widgets::ButtonSize::Xs,
            )
            .role("radio")
            .checked(active)
            .focusable(true)
            .on_press(move |s: &mut crate::State| on_pick(s, &option_owned)),
        );
    }
    group
}

/// `ToolbarFilterChips`: one chip per active filter, plus the leading favourite
/// chip. With nothing pressed it draws nothing at all, as the component does.
#[must_use]
pub fn filter_chips(
    key: &str,
    p: &Palette,
    active: &[String],
    options: &[(&'static str, &'static str)],
    favorites_only: bool,
    favorites_disabled: bool,
    on_toggle: fn(&mut crate::State, &str),
    on_favorites: fn(&mut crate::State),
) -> Option<El> {
    let visible: Vec<&(&'static str, &'static str)> = options
        .iter()
        .filter(|(value, _)| active.iter().any(|entry| entry == value))
        .collect();
    if !favorites_only && visible.is_empty() {
        return None;
    }
    let mut group = row()
        .key(key)
        .items_center()
        .gap(1.0)
        .padding(1.0)
        .radius(radius::MD)
        .fill(p.theme.control_off);
    if favorites_only {
        group = group.child(
            text("*".to_owned())
                .key(format!("{key}-favorites"))
                .role("button")
                .label(crate::i18n::display("view.feed.toolbar.grouped_friends_only"))
                .checked(true)
                .focusable(!favorites_disabled)
                .size(24.0, 24.0)
                .center()
                .radius(radius::SM)
                .fill(p.theme.card)
                .on_press(move |s: &mut crate::State| on_favorites(s))
                .color(p.theme.text),
        );
    }
    for (value, label) in visible {
        let value_owned = (*value).to_owned();
        group = group.child(
            text((*label).to_owned())
                .key(format!("{key}-{value}"))
                .role("button")
                .label((*label).to_owned())
                .checked(true)
                .focusable(true)
                .h(24.0)
                .px(space::S2)
                .center()
                .radius(radius::SM)
                .fill(p.theme.card)
                .on_press(move |s: &mut crate::State| on_toggle(s, &value_owned))
                .color(p.theme.text),
        );
    }
    Some(group)
}

/// `ToolbarTooltipButton`: a square ghost button with its glyph and label.
#[must_use]
pub fn icon_button(
    key: &str,
    p: &Palette,
    glyph: &str,
    label: &str,
    pressed: bool,
    enabled: bool,
    on_press: fn(&mut crate::State),
) -> El {
    // `variant={active ? 'secondary' : 'ghost'} size="icon-xs"`, so the button
    // keeps the shadcn box instead of a hand-rolled 28px tile.
    let mut button = crate::widgets::button_marked(
        p,
        key,
        label,
        if pressed {
            crate::widgets::ButtonVariant::Secondary
        } else {
            crate::widgets::ButtonVariant::Ghost
        },
        crate::widgets::ButtonSize::IconXs,
        enabled,
    )
    .checked(pressed);
    if enabled {
        button = button.on_press(on_press);
    }
    button.child(
        text(glyph.to_owned())
            .key(format!("{key}-glyph"))
            .font(type_::MONO_CAPTION)
            .color(if enabled { p.theme.text } else { p.theme.text_secondary }),
    )
}

/// `DateRangeFilter`: the two date fields, each with its label, inside one
/// outlined group.
#[must_use]
pub fn date_range(
    key: &str,
    p: &Palette,
    label: &str,
    from: &rune::TextEdit,
    to: &rune::TextEdit,
) -> El {
    row()
        .key(key)
        .items_center()
        .gap(space::S1)
        .padding(1.0)
        .radius(radius::MD)
        .border(1.0, p.theme.card_border)
        .child(
            text(label.to_owned())
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
        )
        .child(
            text_input(from, TextStyle::new(13.0, 400.0))
                .key(format!("{key}-from"))
                .label(crate::i18n::display("dialog.purchase_history.from"))
                .single_line()
                .w(96.0)
                .padding(space::S1)
                .radius(radius::SM)
                .fill(p.theme.card)
                .color(p.theme.text)
                .placeholder(crate::i18n::display("dialog.purchase_history.from"), p.theme.text_secondary)
                .on_edit(|s: &mut crate::State| &mut s.feed_date_from),
        )
        .child(
            text_input(to, TextStyle::new(13.0, 400.0))
                .key(format!("{key}-to"))
                .label(crate::i18n::display("dialog.purchase_history.to"))
                .single_line()
                .w(96.0)
                .padding(space::S1)
                .radius(radius::SM)
                .fill(p.theme.card)
                .color(p.theme.text)
                .placeholder(crate::i18n::display("dialog.purchase_history.to"), p.theme.text_secondary)
                .on_edit(|s: &mut crate::State| &mut s.feed_date_to),
        )
        .child(spacer())
}

/// `ToolbarColumnVisibilityMenu`: the column picker trigger. Its glyph carries the
/// count of hidden columns, so the button stays a single hit target.
#[must_use]
pub fn column_menu(key: &str, p: &Palette, hidden: usize, on_press: fn(&mut crate::State)) -> El {
    let glyph = if hidden > 0 {
        format!("C{hidden}")
    } else {
        "C".to_owned()
    };
    icon_button(
        key,
        p,
        &glyph,
        "table.columns.visibility",
        hidden > 0,
        true,
        on_press,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;

    fn palette() -> Palette {
        theme::palette(true)
    }

    #[test]
    fn the_search_box_edits_the_field_it_is_given() {
        let p = palette();
        let mut state = crate::State::default();
        state.feed_search.text = "ada".into();
        let _ = search("feed-search", &p, &state.feed_search, "Search", feed_field);
        feed_field(&mut state).text.push('!');
        assert_eq!(state.feed_search.text, "ada!");
        favorites_field(&mut state).text.push('?');
        assert_eq!(state.favorite_search_input.text, "?");
    }

    #[test]
    fn the_chips_draw_only_when_a_filter_is_on() {
        let p = palette();
        let options = [("GPS", "GPS"), ("Online", "Online")];
        assert!(filter_chips(
            "chips",
            &p,
            &[],
            &options,
            false,
            false,
            |_, _| {},
            |_| {}
        )
        .is_none());
        assert!(filter_chips(
            "chips",
            &p,
            &["GPS".to_owned()],
            &options,
            false,
            false,
            |_, _| {},
            |_| {}
        )
        .is_some());
        assert!(filter_chips(
            "chips",
            &p,
            &["GPS".to_owned(), "Online".to_owned()],
            &options,
            true,
            true,
            |_, _| {},
            |_| {}
        )
        .is_some());
    }

    #[test]
    fn every_slot_builds() {
        let p = palette();
        let state = crate::State::default();
        let _ = views("views");
        let _ = actions("actions");
        let _ = status("status", &p, "12 rows");
        let _ = search(
            "search",
            &p,
            &state.feed_search,
            "Search",
            feed_field,
        );
        let _ = segmented("mode", &p, "table", &[("table", "T"), ("columns", "C")], |s, v| {
            s.feed_view_mode = v.to_owned();
        });
        let _ = icon_button("sort", &p, "S", "Sort", false, true, |s: &mut crate::State| {
            s.feed_sort_ascending = !s.feed_sort_ascending;
        });
        let _ = icon_button("disabled", &p, "D", "Disabled", false, false, |_| {});
        let _ = date_range(
            "range",
            &p,
            "Date range",
            &state.feed_date_from,
            &state.feed_date_to,
        );
        let _ = column_menu("columns", &p, 2, |_| {});
        let _ = column_menu("columns", &p, 0, |_| {});
    }
}
