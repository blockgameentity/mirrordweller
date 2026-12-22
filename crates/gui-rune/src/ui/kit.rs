//! Colours and type, as one `rune-kit` kit.
//!
//! The neutrals stay quiet so that world pictures, people and the four VRChat
//! status colours carry the page. The accent marks one thing: what to do next.

use rune::Color;
use rune_kit::{Kit, PaletteSeed};

use crate::state::State;

/// The kit for the current scheme and accent.
#[must_use]
pub fn kit(s: &State) -> Kit {
    let (bg, fg) = if s.dark {
        (rgb(0x0f_12_14), rgb(0xe8_ec_ee))
    } else {
        (rgb(0xf7_f9_f9), rgb(0x17_1c_1f))
    };
    Kit::from_palette(PaletteSeed { bg, fg, accent: accent(&s.theme_color, s.dark) })
}

/// The accent behind a stored theme colour key or `#rrggbb`.
#[must_use]
pub fn accent(key: &str, dark: bool) -> Color {
    let (on_dark, on_light) = match key {
        "blue" => (0x5a_a9_ff, 0x1c_6f_d1),
        "violet" => (0xa9_90_ff, 0x6b_4f_d0),
        "red" => (0xff_7a_72, 0xc9_38_30),
        "rose" => (0xff_7f_a6, 0xc2_33_66),
        "orange" => (0xff_a0_5c, 0xb8_5a_12),
        "yellow" => (0xf2_c5_4b, 0x8f_6a_00),
        "green" => (0x63_cf_88, 0x1f_7d_42),
        _ => match u32::from_str_radix(key.trim_start_matches('#'), 16) {
            Ok(rgb) if key.starts_with('#') && key.len() == 7 => (rgb, rgb),
            _ => (0x5c_c8_bd, 0x11_7a_70),
        },
    };
    rgb(if dark { on_dark } else { on_light })
}

/// VRChat's status colours. They mean the same thing on every page and are used
/// for nothing else.
#[must_use]
pub fn status_color(status: &str) -> Color {
    rgb(match status {
        "join me" => 0x4a_a8_ff,
        "active" => 0x43_c4_78,
        "ask me" => 0xf0_a0_3c,
        "busy" => 0xe5_56_4f,
        _ => 0x7a_85_8c,
    })
}

/// `0xrrggbb` as a colour.
#[must_use]
pub fn rgb(value: u32) -> Color {
    let channel = |shift: u32| rune::color::srgb_decode(((value >> shift) & 0xff) as f32 / 255.0);
    Color { r: channel(16), g: channel(8), b: channel(0), a: 1.0 }
}
