//! The pieces the cards share.

use rune::{col, el, icon, row, spacer, text, El, Icon, SurfaceFit};
use rune_kit::Kit;

use super::control;
use crate::state::State;
use crate::ui::icons;

/// A titled block of the overview.
pub fn card(k: &Kit, key: &str, title: &str) -> El {
    col()
        .key(key.to_owned())
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .padding(16.0)
        .radius(10.0)
        .border(1.0, k.c.border_muted)
        .child(
            text(title.to_owned()).font(k.ty.small_medium).color(k.c.text_muted).wrap().w_full(),
        )
}

/// The line under a card's title: how many it is about, and what changes the list. Beside
/// the title, a switch would squeeze that into three lines.
pub fn counted(k: &Kit, words: String, switch: Option<El>) -> El {
    row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(caption(k, words).w(0.0).grow(1.0))
        .children(switch)
}

/// The big number of a card with its unit.
pub fn headline(k: &Kit, value: &str) -> El {
    text(value.to_owned()).font(rune::TextStyle::new(28.0, 650.0)).color(k.c.text_base)
}

pub fn caption(k: &Kit, words: impl Into<String>) -> El {
    text(words.into()).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap().w_full()
}

/// A number in a column `width` wide, against its right edge.
pub fn at_end(number: El, width: f32) -> El {
    row().w(width).justify_end().child(number)
}

/// A share drawn as a filled track. The number beside it says the same.
pub fn bar(k: &Kit, width: f32, fraction: f64) -> El {
    let fraction = (fraction as f32).clamp(0.0, 1.0);
    let fill = if fraction > 0.0 { (width * fraction).max(2.0) } else { 0.0 };
    row()
        .size(width, 4.0)
        .radius(2.0)
        .fill(k.c.surface_raised)
        .child(el().size(fill, 4.0).radius(2.0).fill(k.c.icon_accent))
}

/// The same over all the room there is.
pub fn long_bar(k: &Kit, fraction: f64) -> El {
    let fraction = (fraction as f32).clamp(0.0, 1.0);
    let part = |share: f32| el().h(4.0).w(0.0).grow(share).radius(2.0);
    row()
        .grow(1.0)
        .w(0.0)
        .h(4.0)
        .radius(2.0)
        .fill(k.c.surface_raised)
        .child(part(fraction).fill(k.c.icon_accent))
        .child(part(1.0 - fraction))
}

/// A picture, or a quiet placeholder while there is none.
pub fn picture(
    s: &State,
    k: &Kit,
    url: &str,
    width: f32,
    height: f32,
    radius: f32,
    fallback: &'static Icon,
) -> El {
    let size = move || el().size(width, height);
    framed(s, k, url, width.max(height), size, radius, fallback)
}

/// The same, as wide as the card it is in.
pub fn banner(s: &State, k: &Kit, url: &str, height: f32, fallback: &'static Icon) -> El {
    framed(s, k, url, 480.0, move || el().w_full().h(height), 8.0, fallback)
}

fn framed(
    s: &State,
    k: &Kit,
    url: &str,
    wanted: f32,
    size: impl Fn() -> El,
    radius: f32,
    fallback: &'static Icon,
) -> El {
    let frame = size().radius(radius).clip_rounded(radius);
    match s.ui.images.get(&s.backend, url, wanted) {
        Some(pixels) => frame.child(size().pixels_fit(&pixels, SurfaceFit::Fill)),
        None => frame
            .fill(k.c.surface_raised)
            .center()
            .child(icon(fallback, (wanted / 2.0).min(18.0)).color(k.c.icon_faint)),
    }
}

/// A round picture of a person.
pub fn face(s: &State, k: &Kit, id: &str, size: f32) -> El {
    let url = match s.store.roster.friends.get(id) {
        Some(friend) if !friend.icon_url.is_empty() => friend.icon_url.as_str(),
        _ => s.features.activity.pictures.get(id).map_or("", String::as_str),
    };
    picture(s, k, url, size, size, size / 2.0, &icons::USER)
}

/// A row that opens or closes a card's details.
pub fn disclosure(k: &Kit, key: &'static str, label: &str, open: bool) -> El {
    let chevron = if open { &icons::CHEVRON_UP } else { &icons::CHEVRON_DOWN };
    row()
        .key(key)
        .role("button")
        .label(label.to_owned())
        .expanded(open)
        .w_full()
        .h(30.0)
        .px(6.0)
        .gap(6.0)
        .radius(6.0)
        .items_center()
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| control::toggle_expanded(s, key))
        .child(text(label.to_owned()).font(k.ty.ui).color(k.c.text_muted))
        .child(spacer())
        .child(icon(chevron, 14.0).color(k.c.icon_muted))
}
