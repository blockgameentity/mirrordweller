//! Small pieces both pages draw.

use rune::{El, Icon, PointerPress, SurfaceFit, Tx, el, icon};
use rune_kit::{IconButton, IconButtonVariant, Kit};

use crate::entitydialog::Kind;
use crate::state::State;
use crate::ui::icons;

/// A rounded picture, or a placeholder while there is none.
pub fn picture(s: &State, k: &Kit, url: &str, width: f32, height: f32) -> El {
    let pixels = if url.is_empty() { None } else { super::decorations::picture(s, url, width) };
    match pixels {
        Some(pixels) => el()
            .size(width, height)
            
            .radius(6.0)
            .pixels_fit(&pixels, SurfaceFit::Fill),
        None => el()
            .size(width, height)
            
            .radius(6.0)
            .fill(k.c.surface_raised)
            .center()
            .child(icon(&icons::GLOBE, 16.0).color(k.c.icon_faint)),
    }
}

/// An icon-only button that names itself.
pub fn icon_button(
    k: &Kit,
    key: &str,
    glyph: &'static Icon,
    label: &str,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    IconButton::new(glyph)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.to_owned())
        .help(label.to_owned())
        .on_press_tx(press)
        .build(k)
        .key(key.to_owned())
}

/// Where a menu opens for the press being handled; the Menu key has no point.
pub fn press_at(tx: &mut Tx) -> PointerPress {
    tx.press_point().map_or(PointerPress { x: 240.0, y: 160.0 }, |point| PointerPress {
        x: point.window_x,
        y: point.window_y,
    })
}

pub fn inspect(s: &mut State, kind: Kind, id: &str, name: &str, tx: &mut Tx) {
    crate::shell::inspect(s, kind, id, name, tx);
}
