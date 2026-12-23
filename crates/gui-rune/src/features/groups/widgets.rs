//! The small pieces the groups pages share.

use rune::{El, ScrollSpec, SurfaceFit, TextEdit, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, Kit, Menu, MenuItem, Select, TextInput};

use crate::i18n;
use crate::state::State;
use crate::ui::icons;

pub type Edit = fn(&mut State) -> &mut TextEdit;

/// A sentence with a number in it, singular or plural. `known` is the
/// dictionary's single form, which other languages keep until it has `key`'s.
pub fn counted(known: &str, key: &str, count: usize, one: &str, other: &str) -> String {
    let number = count.to_string();
    let own = i18n::lookup(&format!("{key}_{}", i18n::plural_category(count)));
    let english = if count == 1 { one } else { other };
    match own {
        Some(text) => text.replace("{count}", &number),
        None if i18n::language() == "en" => english.replace("{count}", &number),
        None => i18n::display_with(known, &[("count", &number)]),
    }
}

pub fn button(
    k: &Kit,
    key: &str,
    label: &str,
    variant: ButtonVariant,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Button::new(label.to_owned()).variant(variant).on_press_tx(press).build(k).key(key.to_owned())
}

pub fn icon_button(
    k: &Kit,
    key: &str,
    picture: &'static rune::Icon,
    label: &str,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    IconButton::new(picture)
        .label(label.to_owned())
        .help(label.to_owned())
        .on_press_tx(press)
        .build(k)
        .key(key.to_owned())
}

pub fn search(k: &Kit, key: &str, edit: &TextEdit, hint: &str, on: Edit) -> El {
    TextInput::new(edit)
        .label(hint.to_owned())
        .placeholder(hint.to_owned())
        .on_edit(on)
        .build(k)
        .key(key.to_owned())
}

/// A drop-down over `options`, showing the one at `current`.
pub fn select(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    (key, label): (&'static str, &str),
    options: Vec<String>,
    current: usize,
    pick: impl Fn(&mut State, usize, &mut Tx) + Clone + 'static,
) -> El {
    let chosen = options.get(current).cloned();
    let labels = options.clone();
    Select::new(key, &labels)
        .label(label.to_owned())
        .current(chosen.as_deref())
        .open(s.ui.is_open(key))
        .on_toggle(move |s: &mut State| s.ui.toggle(key))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(move |s: &mut State, picked: &str, tx| {
            s.ui.open = None;
            if let Some(at) = options.iter().position(|known| known == picked) {
                pick(s, at, tx);
            }
        })
        .build(k, layer)
}

/// A menu row that closes the menu and then acts.
pub fn item(label: &str, act: impl Fn(&mut State, &mut Tx) + 'static) -> MenuItem {
    MenuItem::new(label.to_owned()).on_select_tx(move |s: &mut State, tx| {
        s.ui.open = None;
        act(s, tx);
    })
}

/// A menu kept open by `key`, under `trigger`.
pub fn menu(s: &State, key: &str, trigger: El) -> Menu {
    Menu::new(key.to_owned())
        .trigger(trigger)
        .open(s.ui.is_open(key))
        .on_close(|s: &mut State| s.ui.open = None)
}

/// The "…" button that opens the menu `key`.
pub fn more(k: &Kit, key: &str, label: &str) -> El {
    let name = key.to_owned();
    icon_button(k, &format!("{key}-button"), &icons::ELLIPSIS, label, move |s, _| s.ui.toggle(&name))
}

/// A square picture, or `fallback` while there is none.
pub fn picture(s: &State, k: &Kit, url: &str, size: f32, radius: f32, fallback: &'static rune::Icon) -> El {
    let face = el().size(size, size).radius(radius);
    match s.ui.images.get(&s.backend, url, size).filter(|_| !url.is_empty()) {
        Some(pixels) => face.pixels_fit(&pixels, SurfaceFit::Fill),
        None => face.fill(k.c.surface_raised).center().child(icon(fallback, size * 0.5).color(k.c.icon_faint)),
    }
}

/// Two lines that give up their width first.
pub fn words(k: &Kit, title: &str, detail: &str) -> El {
    let mut block = col()
        .grow(1.0)
        .w(0.0)
        .child(text(title.to_owned()).font(k.ty.ui_medium).color(k.c.text_base).truncate());
    if !detail.is_empty() {
        block = block.child(text(detail.to_owned()).font(k.ty.small).color(k.c.text_muted).truncate());
    }
    block
}

pub fn note(k: &Kit, content: &str) -> El {
    text(content.to_owned()).font(k.ty.small).color(k.c.text_muted).wrap()
}

/// A section's header that opens and closes it.
pub fn header(
    k: &Kit,
    key: &str,
    title: &str,
    count: usize,
    open: bool,
    toggle: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let chevron = if open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
    row()
        .key(key.to_owned())
        .role("button")
        .label(title.to_owned())
        .w_full()
        .h(32.0)
        .px(12.0)
        .gap(6.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press_tx(toggle)
        .child(icon(chevron, 14.0).color(k.c.icon_faint))
        .child(text(format!("{title} · {count}")).font(k.ty.small_medium).color(k.c.text_muted))
}

/// A column that scrolls when the window is short.
pub fn scrolling(key: &str, max: f32, body: El) -> El {
    col().key(key.to_owned()).w_full().max_h(max).scroll(ScrollSpec::default()).child(body)
}

/// One of several, as chips that wrap instead of squeezing their labels.
pub fn choices(
    k: &Kit,
    key: &str,
    labels: Vec<String>,
    current: Option<usize>,
    pick: impl Fn(&mut State, usize, &mut Tx) + Clone + 'static,
) -> El {
    let mut line = row().key(key.to_owned()).gap(4.0).items_center().flex_wrap();
    for (at, label) in labels.iter().enumerate() {
        let pick = pick.clone();
        let chip = crate::ui::chip(k, &format!("{key}-{at}"), label, current == Some(at), move |s, tx| {
            pick(s, at, tx);
        });
        line = line.child(chip.checked(current == Some(at)));
    }
    line
}

/// A dialog's content with the kit's side margins; it gives way in a short window.
pub fn dialog_body(key: &str, content: El) -> El {
    col().key(key.to_owned()).w_full().shrink().min_h(0.0).px(16.0).pb(16.0).child(content)
}
