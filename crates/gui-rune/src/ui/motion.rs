//! How things arrive, answer the pointer and leave.
//!
//! Motion always follows something the user did: what the runtime brings by itself
//! lands at once, so an idle window draws nothing. "Reduce effects" turns it all off.

use std::cell::Cell;

use rune::{Anim, Color, Curve, Easing, El, Spring, Transition, el, icon};
use rune_kit::Kit;

thread_local! {
    static STILL: Cell<bool> = const { Cell::new(false) };
}

/// Set once per view: whether the user asked for no motion.
pub fn begin(still: bool) {
    STILL.set(still);
}

fn still() -> bool {
    STILL.get()
}

/// It arrives by `from`, and what it replaces is gone at once.
fn arrive(element: El, from: Transition) -> El {
    if still() {
        return element;
    }
    element.transition(Transition::asymmetric(from.combined(Transition::opacity()), Transition::none()))
}

/// A page or a tab's content: it rises into place. Its key must name what it shows.
#[must_use]
pub fn rise(element: El) -> El {
    arrive(element, Transition::offset(0.0, 10.0))
}

/// Something opened in the side column: it comes in from the edge.
#[must_use]
pub fn slide_in(element: El) -> El {
    arrive(element, Transition::offset(24.0, 0.0))
}

/// A card beside what the pointer rests on: it fades both ways.
#[must_use]
pub fn float(element: El) -> El {
    if still() {
        return element;
    }
    element
        .transition(Transition::offset(8.0, 0.0).combined(Transition::opacity()))
        .transition_motion(Curve::tween(0.16, Easing::EASE_OUT), Curve::tween(0.14, Easing::EASE_IN))
        .motion(Spring::new(0.28, 0.0))
}

/// It gives a little under a press.
#[must_use]
pub fn press(element: El) -> El {
    if still() { element } else { element.press_scale(0.97) }
}

/// The highlight under the pointer eases in and out, everywhere in the window.
#[must_use]
pub fn hovers(root: El) -> El {
    if still() {
        return root.hover_motion_within(Anim::INSTANT, Anim::INSTANT);
    }
    root.hover_motion_within(Curve::tween(0.09, Easing::EASE_OUT), Curve::tween(0.18, Easing::EASE_OUT))
}

/// The line under the open tab of `strip`, which glides to the next one.
#[must_use]
pub fn underline(k: &Kit, strip: &str) -> El {
    let line = el()
        .key("underline")
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .h(2.0)
        .radius(1.0)
        .fill(k.c.text_accent);
    if still() { line } else { line.matched(format!("underline-{strip}")).matched_in_place() }
}

/// The arrow of a heading that folds: it turns as its rows open.
#[must_use]
pub fn chevron(open: bool, size: f32, color: Color) -> El {
    let turn = if open { std::f32::consts::FRAC_PI_2 } else { 0.0 };
    let glyph = icon(&super::icons::CHEVRON_RIGHT, size).color(color).rotate(turn);
    if still() { glyph.rotate_motion(Anim::INSTANT) } else { glyph }
}

/// The fill behind the chosen one of `strip`, which glides to the next one.
#[must_use]
pub fn chosen(k: &Kit, strip: &str) -> El {
    let fill = el()
        .key("chosen")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(6.0)
        .fill(k.c.surface_raised);
    if still() { fill } else { fill.matched(format!("chosen-{strip}")).matched_in_place() }
}
