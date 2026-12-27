//! What makes a control look like one: a line around it that can be seen, a fill of
//! its own and one height for all of them.

use rune::Color;
use rune_kit::{BySize, ButtonMetrics, IconButtonMetrics, Kit};

use super::contrast::{ratio, readable};

/// The contrast with the page of a line between things, one around a control and one
/// around what is chosen.
const DIVIDER: f32 = 1.35;
const CONTROL: f32 = 1.9;
const CHOSEN: f32 = 3.0;

/// `color`, however faint a theme made it, at `least` contrast with the page.
fn line(color: Color, page: Color, least: f32) -> Color {
    readable(super::kit::over(color, page), page, least)
}

/// Pushes the lines until they show over the worst a picture puts behind them.
pub fn over_picture(kit: &mut Kit, worst: Color) {
    let c = &mut kit.c;
    c.border_muted = readable(c.border_muted, worst, DIVIDER);
    c.border_base = readable(c.border_base, worst, DIVIDER);
    c.border_strong = readable(c.border_strong, worst, CONTROL);
    (c.border_weak, c.std_border, c.border_hover) = (c.border_base, c.border_base, c.border_strong);
}

/// Pushes the lines and fills of controls until they are plain to see.
/// A card whose colour the theme names keeps it.
pub fn draw(kit: &mut Kit, card_named: bool) {
    let c = &mut kit.c;
    let (page, ink) = (c.page, c.text_base);
    c.border_muted = line(c.border_muted, page, DIVIDER);
    c.border_base = line(c.border_base, page, CONTROL);
    c.border_strong = line(c.border_strong, page, CHOSEN);
    (c.border_weak, c.std_border, c.border_hover) = (c.border_base, c.border_base, c.border_strong);
    // Whatever text sits on it must still read.
    let lifted = |under: Color, share: f32| {
        let up = super::kit::mix(under, ink, share);
        if ratio(ink, up) >= 4.5 { up } else { under }
    };
    c.bg_button_neutral = lifted(c.layer_01, 0.05);
    if !card_named {
        c.surface_raised = lifted(c.surface_raised, 0.03);
    }
    c.hover = ink.alpha(0.09);
    c.pressed = ink.alpha(0.15);
    c.surface_hover = c.hover;
    c.text_faint = readable(c.text_faint, page, 4.2);
    c.icon_faint = readable(c.icon_faint, page, 4.2);
    c.text_muted = readable(c.text_muted, page, 6.5);
    c.icon_muted = readable(c.icon_muted, page, 6.5);

    // Half a point is a smudge on most screens.
    let e = &mut kit.elevation;
    let mut input = e.input().to_vec();
    for shadows in [&mut e.raised, &mut e.floating, &mut e.overlay, &mut e.button_neutral, &mut input] {
        for ring in shadows.iter_mut().filter(|shadow| shadow.blur == 0.0) {
            ring.spread = 1.0;
        }
    }
    kit.elevation = kit.elevation.clone().with_input(input);

    // As tall as the fields and switches beside them.
    let button = ButtonMetrics::kit(kit);
    kit.metrics.button = Some(BySize {
        small: ButtonMetrics { height: 24.0, ..button.small },
        regular: ButtonMetrics { height: 28.0, ..button.regular },
        ..button
    });
    let icon = IconButtonMetrics::kit(kit);
    kit.metrics.icon_button = Some(BySize {
        small: IconButtonMetrics { size: 24.0, ..icon.small },
        regular: IconButtonMetrics { size: 28.0, ..icon.regular },
        ..icon
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::State;

    #[test]
    fn a_control_can_be_told_from_the_page_in_both_themes() {
        let mut s = State::default();
        for dark in [false, true] {
            s.dark = dark;
            let k = crate::ui::kit(&s);
            assert!(ratio(k.c.border_base, k.c.page) >= CONTROL - 0.01, "dark: {dark}");
            assert!(ratio(k.c.border_muted, k.c.page) >= DIVIDER - 0.01, "dark: {dark}");
            assert!(k.elevation.input().iter().any(|ring| ring.blur == 0.0 && ring.spread >= 1.0));
        }
    }
}
