//! What a phone gets that a desktop window does not: a narrower page margin, and rows of
//! chips that slide sideways instead of stacking up. The shell says which it is before each
//! view, so a page need not ask.

use std::cell::Cell;

use rune::{El, el, row};

use crate::state::State;

thread_local! {
    static PHONE: Cell<bool> = const { Cell::new(false) };
    static ROOM: Cell<Option<f32>> = const { Cell::new(None) };
}

/// A panel narrower than this shows its page as a phone would.
const NARROW: f32 = 640.0;

/// The width of the panel being drawn, when a page is drawn inside one.
#[must_use]
pub fn room() -> Option<f32> {
    ROOM.get()
}

/// Draws with `room` as the page's width. Rows drawn later, as they come into view, are
/// given the room their list was drawn with.
pub fn inside<T>(room: Option<f32>, draw: impl FnOnce() -> T) -> T {
    let before = ROOM.replace(room);
    let drawn = draw();
    ROOM.set(before);
    drawn
}

/// Told by the shell before anything is drawn.
pub fn begin(phone: bool) {
    PHONE.set(phone);
}

#[must_use]
pub fn phone() -> bool {
    PHONE.get() || room().is_some_and(|width| width < NARROW)
}

/// Rows drawn as they come into view, which is after their page and what it was told about
/// its panel. Every list that builds rows itself puts its builder through this.
pub fn roomed(build: impl Fn(&State, usize) -> El + 'static) -> impl Fn(&State, usize) -> El + 'static {
    let room = room();
    move |s, at| inside(room, || build(s, at))
}

/// The space between the page's sides and what is on it.
#[must_use]
pub fn edge() -> f32 {
    if phone() { 12.0 } else { 20.0 }
}

/// A line of chips from side to side of the page. It wraps where there is room to, and slides
/// under the finger on a phone.
#[must_use]
pub fn chip_bar(key: &str, chips: impl IntoIterator<Item = El>) -> El {
    let chips = row().px(edge()).gap(6.0).items_center().children(chips);
    if phone() {
        // The room after the last chip, to scroll all the way to.
        let end = el().key(format!("{key}-end")).size(edge(), 1.0);
        let chips = chips.pr(0.0).child(end.ml(-6.0));
        row().key(key.to_owned()).w_full().pb(8.0).scroll_x().scroll_edge_fade(24.0).scroll_margin(32.0).child(chips)
    } else {
        chips.key(key.to_owned()).w_full().flex_wrap().pb(8.0)
    }
}

/// One line that slides sideways where it does not fit. What scrolls is cut at its edge, so the
/// line has a hair of room around it for the outline of what is in it.
#[must_use]
pub fn sliding(line: El) -> El {
    row().min_w(0.0).scroll_x().scroll_edge_fade(24.0).scroll_margin(32.0).child(row().padding(1.0).child(line))
}

/// A search box in a bar, `width` wide; on a phone it takes the room that is left. Build the
/// input with `.width(None)`.
#[must_use]
pub fn search_box(input: El, width: f32) -> El {
    if phone() { input.grow(1.0).w(0.0).min_w(110.0) } else { input.w(width).shrink() }
}
