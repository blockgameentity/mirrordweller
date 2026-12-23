use super::*;
use crate::ui::kit::rgb;

fn near(a: Option<Color>, b: Color) -> bool {
    a.is_some_and(|a| {
        (a.r - b.r).abs() < 0.01 && (a.g - b.g).abs() < 0.01 && (a.b - b.b).abs() < 0.01
    })
}

#[test]
fn the_dark_block_wins_only_in_the_dark() {
    let css = "/* theme */ @import url(x.css);
        :root { --background: #ffffff; --primary: #ff0000; }
        .dark { --background: #000000; }";
    assert!(near(read(&[css], true).background, rgb(0)));
    assert!(near(read(&[css], false).background, rgb(0xff_ff_ff)));
    assert!(near(read(&[css], true).accent, rgb(0xff_00_00)));
    assert_eq!(read(&[css], true).card, None);
}

#[test]
fn variables_functions_and_layers_resolve() {
    let css = "@layer theme { :root, :host { --brand: rgb(0 128 255 / 50%);
        --primary: var(--brand); --card: var(--nope, hsl(0, 100%, 50%));
        --muted: 0 0% 100%; --border: color-mix(in oklab, #000 50%, #fff);
        --foreground: oklch(1 0 0); --destructive: var(--destructive); } }";
    let p = read(&[css], true);
    let accent = p.accent.expect("accent");
    assert!((accent.a - 0.5).abs() < 0.01);
    assert!(near(p.card, rgb(0xff_00_00)));
    assert!(near(p.muted, rgb(0xff_ff_ff)));
    assert!(near(p.foreground, rgb(0xff_ff_ff)));
    let border = p.border.expect("border");
    assert!((border.r - 0.5).abs() < 0.01);
    assert_eq!(p.danger, None);
}

#[test]
fn rules_for_other_elements_and_later_sheets_are_handled() {
    let theme = ".sidebar { --primary: #111111; } .dark .card { --card: #222222; }
        @media (max-width: 600px) { :root { --background: #333333; } }
        :root.dark { --foreground: #444444; }";
    let mine = ":root { --foreground: #555555; --primary: #666666; }";
    let p = read(&[theme, mine], true);
    assert!(near(p.accent, rgb(0x66_66_66)));
    assert_eq!(p.card, None);
    assert_eq!(p.background, None);
    // Higher specificity beats a later sheet, as in a browser.
    assert!(near(p.foreground, rgb(0x44_44_44)));
}

#[test]
fn broken_input_sets_nothing() {
    for css in ["", "}{", ":root { --primary: banana; ", ":root{--primary:#12}", "/* open"] {
        assert_eq!(read(&[css], true), Palette::empty(true), "{css}");
    }
}
