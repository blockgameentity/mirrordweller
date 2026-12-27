//! The page building blocks.

use std::borrow::Cow;

use rune::{Color, El, Icon, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Kit, Spinner};

use super::ScrollList as _;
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
    let bar = row()
        .key("filter-bar")
        .w_full()
        .px(super::edge())
        .pb(if super::phone() { 8.0 } else { 12.0 })
        .gap(6.0)
        .items_center()
        .children(children);
    if super::phone() { bar.flex_wrap() } else { bar }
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

/// A dialog's content with the margins of its title. It scrolls where the window is
/// too short, so what follows it stays in reach.
#[must_use]
pub fn dialog_body(key: &str, content: El) -> El {
    // The room at the top is for the outline of a field that comes first.
    let content = col().w_full().px(16.0).pt(2.0).pb(16.0).child(content);
    col()
        .key(key.to_owned())
        .w_full()
        .shrink()
        .min_h(0.0)
        .max_h(DIALOG_BODY)
        .scroll(rune::ScrollSpec::default())
        .child(content)
}

/// What stands over a block of facts, on a page and in the panel alike.
#[must_use]
pub fn heading(k: &Kit, words: &str) -> El {
    text(words.to_owned()).font(k.ty.ui_medium).color(k.c.text_base).wrap().w_full()
}

/// The name of a part of a list, and how many are in it.
#[must_use]
pub fn counted(k: &Kit, title: &str, count: usize) -> El {
    row()
        .gap(6.0)
        .items_center()
        .child(text(title.to_owned()).font(k.ty.small_medium).color(k.c.text_muted))
        .child(text(crate::i18n::number(count)).font(k.ty.small).color(k.c.text_faint))
}

/// The height of one line in a list of facts.
const FACT_LINE: f32 = 18.0;

/// A fact in a detail: its name on the left, its value beside it.
#[must_use]
pub fn fact(k: &Kit, label: &str, value: El) -> El {
    let label = text(label.to_owned()).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap().w_full();
    row()
        .w_full()
        .gap(8.0)
        .items_start()
        // Plain words, a link and a row of icons all stand on the line of the label.
        .child(col().w(92.0).min_h(FACT_LINE).justify_center().child(label))
        .child(col().grow(1.0).min_w(0.0).min_h(FACT_LINE).items_start().justify_center().child(value))
}

/// A scrolling column of blocks, for pages that are not one long list.
#[must_use]
pub fn section(k: &Kit, title: &str, children: impl IntoIterator<Item = El>) -> El {
    col()
        .w_full()
        .gap(4.0)
        .pb(16.0)
        .child(heading(k, title).px(12.0).pb(4.0))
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
    let build = super::roomed(build);
    col()
        .key(key.to_owned())
        .w_full()
        .h_full()
        .scroll_list(key)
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
    let build = super::roomed(build);
    let room = super::measure::room().map(f32::to_bits);
    col()
        .key(key.to_owned())
        .w_full()
        .h_full()
        .scroll_list(key)
        .child(
            col()
                .w_full()
                .key(format!("{key}-rows"))
                .px(8.0)
                .growth(rune::GrowthSpec::default())
                .focus_group()
                .virtual_overscan(AHEAD, REFILL)
                .virtual_rows(count, height, row_key, build)
                .virtual_rows_version((version, room, crate::i18n::moment::style())),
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
    chip_with(k, key, None, label, on, press)
}

/// A chip with a picture before its words.
#[must_use]
pub fn chip_with(
    k: &Kit,
    key: &str,
    picture: Option<El>,
    label: &str,
    on: bool,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let (fill, border, color) = if on {
        (k.c.surface_raised, k.c.border_strong, k.c.text_base)
    } else {
        (Color::TRANSPARENT, k.c.border_base, k.c.text_muted)
    };
    let shown = key.to_owned();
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
        // The one just chosen is not left half out of a line that slides.
        .on_press_tx(move |s: &mut State, tx| {
            press(s, tx);
            tx.scroll_into_view(shown.clone());
        })
        .gap(6.0)
        .children(picture)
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
    el().key("empty").w_full().h_full().px(16.0).center().child(
        col()
            .items_center()
            .gap(6.0)
            .w_full()
            .max_w(440.0)
            .child(icon(picture, 28.0).color(k.c.icon_faint))
            .child(
                text(super::prose::heading_words(title))
                    .font(k.ty.body_medium)
                    .color(k.c.text_base)
                    .wrap()
                    .align(rune::Align::Center)
                    .pt(6.0),
            )
            .children((!detail.trim().is_empty()).then(|| {
                text(super::prose::sentence(detail))
                    .font(k.ty.ui)
                    .color(k.c.text_muted)
                    .wrap()
                    .align(rune::Align::Center)
            }))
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
