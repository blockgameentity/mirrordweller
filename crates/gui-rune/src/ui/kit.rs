//! Colours and type, as one `rune-kit` kit.
//!
//! The neutrals stay quiet so that world pictures, people and the four VRChat
//! status colours carry the page. The accent marks one thing: what to do next.

use std::cell::RefCell;

use rune::{Color, TextStyle};
use rune::color::{srgb_decode, srgb_encode};
use rune_kit::{DialogMetrics, Kit, PaletteSeed, StateColors};

use super::contrast::{ratio, readable, readable_on};
use crate::features::themes::{self, Palette};
use crate::state::State;

/// What the kit was built from.
#[derive(PartialEq)]
struct Inputs {
    dark: bool,
    color: String,
    theme: Option<Palette>,
    /// How much page colour lies over a background picture, when one is in use.
    scrim: Option<u8>,
}

thread_local! {
    /// The last kit built: every frame asks, and the answer rarely changes.
    static BUILT: RefCell<Option<(Inputs, Kit)>> = const { RefCell::new(None) };
}

/// The kit for the current scheme and accent, in a CSS theme's colours when one
/// is on.
#[must_use]
pub fn kit(s: &State) -> Kit {
    let theme = themes::palette(s);
    let dark = theme.map_or(s.dark, |theme| theme.dark);
    let scrim = themes::backdrop(s).map(|picture| picture.scrim);
    BUILT.with_borrow_mut(|built| {
        if let Some((inputs, kit)) = built {
            let same = inputs.dark == dark && inputs.color == s.theme_color;
            if same && inputs.theme == theme && inputs.scrim == scrim {
                return kit.clone();
            }
        }
        let mut kit = build(dark, &s.theme_color, theme);
        if let Some(scrim) = scrim {
            over_picture(&mut kit, scrim);
        }
        let inputs = Inputs { dark, color: s.theme_color.clone(), theme, scrim };
        *built = Some((inputs, kit.clone()));
        kit
    })
}

fn build(dark: bool, color: &str, theme: Option<Palette>) -> Kit {
    let (mut bg, mut fg) = if dark {
        (rgb(0x11_11_13), rgb(0xed_ed_ef))
    } else {
        (rgb(0xfa_fa_fa), rgb(0x18_18_1b))
    };
    let mut main = accent(color, dark);
    if let Some(theme) = theme {
        bg = theme.background.map_or(bg, |c| over(c, bg));
        fg = theme.foreground.map_or(fg, |c| over(c, bg));
        // A theme may set one of the two only, or two that do not go together.
        fg = readable(fg, bg, 4.5);
        main = theme.accent.map_or(main, |c| over(c, bg));
    }
    let mut kit = Kit::from_palette(PaletteSeed { bg, fg, accent: main });
    if let Some(theme) = theme {
        paint(&mut kit, &theme, bg, fg, main);
    }
    super::lines::draw(&mut kit, theme.is_some_and(|theme| theme.card.is_some()));
    // A knob in the text colour is lost on an accent that is nearly as bright.
    let page = kit.c.page;
    kit.c.knob_on =
        if ratio(page, main) >= 8.0 { page } else { readable(kit.c.knob_on, main, 8.0) };
    // The knob's shading would turn a dark knob grey.
    let mut look = rune_kit::SwitchLook::flat(&kit);
    if kit.dark {
        // A bright knob on a dark track mirrors a dark knob on a bright one: off and on
        // would look the same. Off is an outline with a grey knob, so only on is bright.
        kit.c.knob = kit.c.icon_faint;
        (look.track_border, look.track_border_off) = (1.0, kit.c.border_base);
        look.track_border_on = main;
    }
    kit.metrics.switch_look = Some(look);
    // The library draws a dialog's title larger where a line of explanation follows it.
    kit.metrics.dialog = Some(DialogMetrics {
        title: Some(TextStyle { size: 15.0, ..kit.ty.ui_medium }.lh(20.0)),
        ..DialogMetrics::kit(&kit)
    });
    if !kit.dark {
        // The palette paints knobs in the text colour, which is near black here.
        kit.c.knob = Color::WHITE;
        kit.c.knob_on = Color::WHITE;
    }
    kit
}

/// The kit for a slider, whose knob is bright: only a switch dims the shared knob
/// colour, to say it is off.
#[must_use]
pub fn bright_knobs(kit: &Kit) -> Kit {
    let mut kit = kit.clone();
    if kit.dark {
        kit.c.knob = kit.c.text_base;
    }
    kit
}

/// The page colour at `scrim` percent over white in the dark theme, or black in
/// the light one: the worst a background picture can put behind text.
fn worst_behind(kit: &Kit, scrim: u8) -> Color {
    let share = f32::from(scrim) / 100.0;
    let end = if kit.dark { 1.0 } else { 0.0 };
    // The window blends the scrim in sRGB.
    let blend = |v: f32| srgb_decode(srgb_encode(v) * share + end * (1.0 - share));
    let page = kit.c.page;
    Color { r: blend(page.r), g: blend(page.g), b: blend(page.b), a: 1.0 }
}

/// Pushes the text and icon colours until they read over any picture.
fn over_picture(kit: &mut Kit, scrim: u8) {
    let worst = worst_behind(kit, scrim);
    let c = &mut kit.c;
    for color in [
        &mut c.text_base,
        &mut c.text_muted,
        &mut c.text_weak,
        &mut c.text_faint,
        &mut c.text_accent,
        &mut c.icon_muted,
        &mut c.icon_faint,
        &mut c.icon_accent,
    ] {
        *color = readable(*color, worst, 4.5);
    }
    super::lines::over_picture(kit, worst);
}

/// A translucent colour as it looks over `under`.
pub(super) fn over(top: Color, under: Color) -> Color {
    let mix = |a: f32, b: f32| b + (a - b) * top.a;
    Color { r: mix(top.r, under.r), g: mix(top.g, under.g), b: mix(top.b, under.b), a: 1.0 }
}

pub(super) fn mix(a: Color, b: Color, share: f32) -> Color {
    over(Color { a: share, ..b }, a)
}

/// Puts the theme's other colours where the interface uses them. A surface the
/// text would not read on is left out, and coloured text is pushed until it does.
fn paint(kit: &mut Kit, theme: &Palette, bg: Color, fg: Color, main: Color) {
    let surface =
        |c: Option<Color>| c.map(|c| over(c, bg)).filter(|c| ratio(fg, *c) >= 4.5);
    let c = &mut kit.c;
    if let Some(card) = surface(theme.card) {
        (c.layer_01, c.surface_raised, c.surface_raised_base) = (card, card, card);
        c.bg_button_neutral = card;
    }
    if let Some(popover) = surface(theme.popover) {
        (c.layer_02, c.surface_float) = (popover, popover);
    }
    if let Some(sidebar) = surface(theme.sidebar) {
        c.bg_deep = sidebar;
    }
    if let Some(muted) = surface(theme.muted) {
        (c.surface_base, c.surface_weak, c.layer_03) = (muted, muted, muted);
    }
    if let Some(border) = theme.border {
        let border = over(border, bg);
        (c.border_muted, c.border_base, c.border_weak, c.std_border) =
            (border, border, border, border);
        c.border_strong = mix(border, fg, 0.3);
    }
    let surfaces = [c.page, c.bg_deep, c.surface_raised];
    let text = |color: Color, least: f32| readable_on(color, &surfaces, least);
    c.text_base = text(c.text_base, 4.5);
    let muted = theme.muted_foreground.map_or(c.text_muted, |m| over(m, bg));
    let muted = text(muted, 4.5);
    (c.text_muted, c.icon_muted, c.text_weak) = (muted, muted, muted);
    c.text_faint = text(c.text_faint, 3.0);
    c.icon_faint = c.text_faint;
    c.text_accent = text(main, 4.5);
    c.icon_accent = c.text_accent;
    c.bg_accent = main;
    let on_accent = theme.accent_foreground.map_or(bg, |f| over(f, main));
    let on_accent = readable(on_accent, main, 4.5);
    (c.submit_fg, c.submit_icon) = (on_accent, on_accent);
    let state = |color: Option<Color>, kept: StateColors| {
        let Some(color) = color.map(|color| over(color, bg)) else { return kept };
        let tint = mix(bg, color, 0.12);
        StateColors {
            bg: tint,
            fg: readable(text(color, 4.5), tint, 4.5),
            border: mix(bg, color, 0.35),
            icon: text(color, 3.0),
        }
    };
    c.danger = state(theme.danger, c.danger);
    c.success = state(theme.success, c.success);
    c.warning = state(theme.warning, c.warning);
    c.info = state(theme.info, c.info);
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
            // Ink: the pictures and the status colours are the only colour.
            _ => (0xed_ed_ef, 0x18_18_1b),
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

/// What a status is called, by its stored name.
#[must_use]
pub fn status_name(status: &str) -> String {
    let key = match status {
        "join me" => "join_me",
        "active" => "online",
        "ask me" => "ask_me",
        "busy" => "busy",
        _ => "offline",
    };
    crate::i18n::display(&format!("dialog.user.status.{key}"))
}

/// `0xrrggbb` as a colour.
#[must_use]
pub fn rgb(value: u32) -> Color {
    let channel = |shift: u32| srgb_decode(((value >> shift) & 0xff) as f32 / 255.0);
    Color { r: channel(16), g: channel(8), b: channel(0), a: 1.0 }
}

/// A drop-down as wide as its longest choice needs, within reason. On a phone long names give
/// way, so that what stands beside it keeps its line.
#[must_use]
pub fn select_width(options: &[String]) -> f32 {
    select_between(options, 130.0, if super::phone() { 180.0 } else { 280.0 })
}

/// As `select_width`, between a `least` and a `most` of its own.
#[must_use]
pub fn select_between(options: &[String], least: f32, most: f32) -> f32 {
    (widest(options) + 46.0).clamp(least, most)
}

/// How wide the open list of a drop-down is at least: its longest choice and the tick
/// beside it. A phone's narrow field still opens a list that can be read.
#[must_use]
pub fn menu_width<S: AsRef<str>>(options: &[S]) -> f32 {
    (widest(options) + 60.0).clamp(160.0, 340.0)
}

/// About how wide the longest of `options` is drawn.
fn widest<S: AsRef<str>>(options: &[S]) -> f32 {
    options.iter().map(|option| drawn_width(option.as_ref())).fold(0.0, f32::max)
}

/// About how wide a line of `words` is drawn.
#[must_use]
pub fn drawn_width(words: &str) -> f32 {
    words.chars().map(|letter| if letter >= '\u{2e80}' { 13.0 } else { 7.2 }).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_odd_theme_stays_readable() {
        // Dark text on a dark window, a card the text cannot sit on, faint everything.
        let mut theme = Palette::empty(true);
        theme.background = Some(rgb(0x10_10_10));
        theme.foreground = Some(rgb(0x18_18_18));
        theme.card = Some(rgb(0xff_ff_ff));
        theme.accent = Some(rgb(0x12_12_30));
        theme.accent_foreground = Some(rgb(0x141432));
        theme.muted_foreground = Some(rgb(0x11_11_11));
        theme.danger = Some(rgb(0x20_00_00));
        let kit = build(true, "blue", Some(theme));
        let c = &kit.c;
        for surface in [c.page, c.bg_deep, c.surface_raised] {
            for text in [c.text_base, c.text_muted, c.text_accent, c.danger.fg] {
                assert!(ratio(text, surface) >= 4.4);
            }
        }
        assert!(ratio(c.submit_fg, c.bg_accent) >= 4.4);
    }

    #[test]
    fn text_reads_over_the_harshest_picture() {
        for dark in [false, true] {
            for scrim in [90, 80, 68] {
                let mut kit = build(dark, "blue", None);
                over_picture(&mut kit, scrim);
                let worst = worst_behind(&kit, scrim);
                let c = &kit.c;
                for text in [c.text_base, c.text_muted, c.text_faint, c.text_accent] {
                    assert!(ratio(text, worst) >= 4.4, "dark: {dark}, scrim: {scrim}");
                }
                for line in [c.border_muted, c.border_base] {
                    assert!(ratio(line, worst) >= 1.3, "dark: {dark}, scrim: {scrim}");
                    assert!(ratio(line, c.page) >= 1.3, "dark: {dark}, scrim: {scrim}");
                }
            }
        }
    }

    #[test]
    fn a_theme_colours_the_surfaces_it_names() {
        let mut theme = Palette::empty(true);
        theme.background = Some(rgb(0x1a_10_24));
        theme.sidebar = Some(rgb(0x14_0c_1c));
        theme.card = Some(rgb(0x26_18_33));
        let kit = build(true, "blue", Some(theme));
        assert_eq!(kit.c.page, rgb(0x1a_10_24));
        assert_eq!(kit.c.bg_deep, rgb(0x14_0c_1c));
        assert_eq!(kit.c.surface_raised, rgb(0x26_18_33));
    }
}
