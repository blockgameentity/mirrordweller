//! The page building blocks.

use std::borrow::Cow;

use rune::{Color, El, Icon, ScrollSpec, Tx, col, el, icon, row, text};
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

/// The most a dialog's scrolling body takes. The dialog itself never outgrows the
/// window, so on a small one the body gets less and scrolls sooner.
pub const DIALOG_BODY: f32 = 860.0;

/// Two rows of filters, or one where the page is `wide` enough for both.
#[must_use]
pub fn filter_bars(wide: bool, first: Vec<El>, second: Vec<El>) -> El {
    if wide {
        return filter_bar(first.into_iter().chain(second));
    }
    col()
        .w_full()
        .child(filter_bar(first).key("filter-bar-first").flex_wrap().pb(8.0))
        .child(filter_bar(second).key("filter-bar-second").flex_wrap())
}

/// A scrolling column of blocks, for pages that are not one long list.
#[must_use]
pub fn section(k: &Kit, title: &str, children: impl IntoIterator<Item = El>) -> El {
    col()
        .w_full()
        .gap(4.0)
        .pb(16.0)
        .child(text(title.to_owned()).font(k.ty.small_medium).color(k.c.text_faint).px(12.0).pb(4.0))
        .children(children)
}

/// How much of a long list is built above and below what shows, in screens. Rune's own two
/// screens each way make every redraw, and what the list keeps, more than twice as large.
pub const AHEAD: f32 = 0.5;
/// How close to the end of what is built a scroll may come before more is.
pub const REFILL: f32 = 0.25;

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
    col()
        .key(key.to_owned())
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(col().w_full().key(format!("{key}-rows")).px(8.0).growth(rune::GrowthSpec::default()).focus_group().virtual_overscan(AHEAD, REFILL).virtual_rows(count, height, row_key, build))
}

/// Like [`rows`], but skips rebuilding visible virtual rows when `version` is unchanged.
#[must_use]
pub fn rows_versioned(
    key: &str,
    count: usize,
    height: f32,
    version: impl std::hash::Hash,
    row_key: impl for<'a> Fn(&'a State, usize) -> Cow<'a, str> + 'static,
    build: impl Fn(&State, usize) -> El + 'static,
) -> El {
    col()
        .key(key.to_owned())
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .key(format!("{key}-rows"))
                .px(8.0)
                .growth(rune::GrowthSpec::default())
                .focus_group()
                .virtual_overscan(AHEAD, REFILL)
                .virtual_rows(count, height, row_key, build)
                .virtual_rows_version(version),
        )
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
        (Color::TRANSPARENT, k.c.border_base, k.c.text_muted)
    };
    super::motion::press(row())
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

/// The room at each side of a tab's name.
pub const TAB_PAD: f32 = 7.0;

/// A tab of a detail's strip: underlined while open, like the tabs of a page.
#[must_use]
pub fn tab(k: &Kit, key: &str, name: &str, on: bool, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    col()
        .key(key.to_owned())
        .role("tab")
        .focus_selected(on)
        .label(name.to_owned())
        .h(34.0)
        .px(TAB_PAD)
        .justify_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press_tx(press)
        .child(
            text(name.to_owned())
                .font(if on { k.ty.ui_medium } else { k.ty.ui })
                .color(if on { k.c.text_base } else { k.c.text_muted }),
        )
        .children(on.then(|| super::motion::underline(k, "detail")))
}
