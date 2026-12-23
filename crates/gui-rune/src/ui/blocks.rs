//! The page building blocks.

use std::borrow::Cow;

use rune::{El, Icon, ScrollSpec, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Kit, Spinner};

use super::icons;
use crate::state::State;
use crate::store::Load;

/// A page body: an optional filter bar that stays put above content that
/// scrolls. The shell has already drawn the title and the tabs.
#[must_use]
pub fn page(key: &str, bar: Option<El>, content: El) -> El {
    col()
        .key(key.to_owned())
        .w_full()
        .h_full()
        .min_h(0.0)
        .children(bar)
        .child(content.w_full().grow(1.0).min_h(0.0))
}

/// The row of search, chips and view options above a page's content.
#[must_use]
pub fn filter_bar(children: impl IntoIterator<Item = El>) -> El {
    row()
        .key("filter-bar")
        .w_full()
        .px(20.0)
        .pb(12.0)
        .gap(6.0)
        .items_center()
        .children(children)
}

/// A scrolling column of blocks, for pages that are not one long list.
#[must_use]
pub fn section(k: &Kit, title: &str, children: impl IntoIterator<Item = El>) -> El {
    col()
        .w_full()
        .gap(4.0)
        .pb(20.0)
        .child(text(title.to_owned()).font(k.ty.small_medium).color(k.c.text_faint).px(12.0).pb(4.0))
        .children(children)
}

/// The widest a line of a list gets, so that on an ultrawide screen its buttons
/// stay near the name they belong to.
pub const LINE_WIDTH: f32 = 1200.0;

/// A long list that only builds the rows on screen. Use it for anything that
/// can pass a hundred rows.
#[must_use]
pub fn rows(
    key: &str,
    count: usize,
    height: f32,
    row_key: impl for<'a> Fn(&'a State, usize) -> Cow<'a, str> + 'static,
    build: impl Fn(&State, usize) -> El + 'static,
) -> El {
    scrolled(key, col().w_full().max_w(LINE_WIDTH), count, height, row_key, build)
}

/// [`rows`] across the whole width: lines of cards, and tables with a heading.
#[must_use]
pub fn wide_rows(
    key: &str,
    count: usize,
    height: f32,
    row_key: impl for<'a> Fn(&'a State, usize) -> Cow<'a, str> + 'static,
    build: impl Fn(&State, usize) -> El + 'static,
) -> El {
    scrolled(key, col().w_full(), count, height, row_key, build)
}

fn scrolled(
    key: &str,
    body: El,
    count: usize,
    height: f32,
    row_key: impl for<'a> Fn(&'a State, usize) -> Cow<'a, str> + 'static,
    build: impl Fn(&State, usize) -> El + 'static,
) -> El {
    col()
        .key(key.to_owned())
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(body.key(format!("{key}-rows")).px(8.0).growth(rune::GrowthSpec::default()).focus_group().virtual_rows(count, height, row_key, build))
}

/// A filter that is on or off.
#[must_use]
pub fn chip(
    k: &Kit,
    key: &str,
    label: &str,
    on: bool,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let (fill, border, color) = if on {
        (k.c.surface_raised, k.c.border_strong, k.c.text_base)
    } else {
        (rune::Color::TRANSPARENT, k.c.border_muted, k.c.text_muted)
    };
    row()
        .key(key.to_owned())
        .role("button")
        .label(label.to_owned())
        .h(26.0)
        .px(10.0)
        .items_center()
        .radius(13.0)
        .fill(fill)
        .border(1.0, border)
        .hover_fill(k.c.hover)
        .on_press_tx(press)
        .child(text(label.to_owned()).font(k.ty.ui_compact).color(color))
}

/// A number with what it counts.
#[must_use]
pub fn stat(k: &Kit, value: &str, label: &str) -> El {
    col()
        .gap(2.0)
        .child(text(value.to_owned()).font(rune::TextStyle::new(20.0, 600.0)).color(k.c.text_base))
        .child(text(label.to_owned()).font(k.ty.small).color(k.c.text_muted))
}

/// What a page shows when it has nothing: why, and the way out.
#[must_use]
pub fn empty(k: &Kit, picture: &'static Icon, title: &str, detail: &str, action: Option<El>) -> El {
    el().key("empty").w_full().h_full().center().child(
        col()
            .items_center()
            .gap(6.0)
            .max_w(360.0)
            .child(icon(picture, 28.0).color(k.c.icon_faint))
            .child(text(title.to_owned()).font(k.ty.body_medium).color(k.c.text_base).pt(6.0))
            .child(
                text(detail.to_owned())
                    .font(k.ty.ui)
                    .color(k.c.text_muted)
                    .wrap()
                    .align(rune::Align::Center),
            )
            .children(action.map(|action| el().pt(8.0).child(action))),
    )
}

/// The page body for data that is not here yet, or `None` once it is ready.
#[must_use]
pub fn loading(
    k: &Kit,
    load: &Load,
    retry: impl Fn(&mut State, &mut Tx) + 'static,
) -> Option<El> {
    match load {
        Load::Ready => None,
        Load::Idle | Load::Loading => {
            Some(el().key("loading").w_full().h_full().center().child(Spinner::new().build(k)))
        }
        Load::Failed(error) => Some(empty(
            k,
            &icons::CIRCLE_ALERT,
            &crate::i18n::t("ui.shell.load_failed", "This could not be loaded"),
            error,
            Some(
                Button::new(crate::i18n::display("device_login.retry"))
                    .variant(ButtonVariant::Neutral)
                    .on_press_tx(retry)
                    .build(k)
                    .key("retry"),
            ),
        )),
    }
}
