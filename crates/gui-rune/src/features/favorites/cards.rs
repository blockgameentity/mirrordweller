//! One favorite drawn as a row or a picture card.

use rune::{col, el, row, text, El, SurfaceFit, Tx};
use rune_kit::{Button, ButtonVariant, Checkbox, Kit};

use super::items::Item;
use super::menus;
use super::model::Src;
use crate::favorites::Kind;
use crate::i18n;
use crate::state::State;

pub const CARD_WIDTH: f32 = 176.0;
const PICTURE_HEIGHT: f32 = CARD_WIDTH * 3.0 / 4.0;

/// What the pointer does on a row or card.
fn pressable(el: El, s: &State, kind: Kind, it: &Item) -> El {
    let selecting = !s.features.favorites.pages[kind as usize].selected.is_empty();
    let (key, menu_key) = (it.key.clone(), it.key.clone());
    let (id, title) = (it.id.clone(), it.title.clone());
    el.key(format!("favorite-{}", it.key))
        .role("button")
        .label(it.title.clone())
        .hover_fill(rune_kit_hover(s))
        .on_press_tx(move |s: &mut State, tx: &mut Tx| {
            if selecting || tx.mods().shift {
                super::select::toggle(s, kind, &key, tx);
            } else {
                menus::open(s, kind, &id, &title, tx);
            }
        })
        .on_secondary_press(move |s: &mut State, press, _| {
            s.features.favorites.pages[kind as usize].menu = Some((menu_key.clone(), press));
        })
}

fn rune_kit_hover(s: &State) -> rune::Color {
    crate::ui::kit(s).c.hover
}

fn tick(s: &State, k: &Kit, kind: Kind, it: &Item) -> El {
    let on = s.features.favorites.pages[kind as usize].selected.contains(&it.key);
    let key = it.key.clone();
    Checkbox::new(on)
        .on_toggle_tx(move |s: &mut State, tx| super::select::toggle(s, kind, &key, tx))
        .build(k)
        .key(format!("favorite-tick-{}", it.key))
        .label(i18n::display_with("ui.favorites.select_item", &[("name", &it.title)]))
        .shrink()
}

fn title_of(it: &Item) -> String {
    if it.loading {
        i18n::t("ui.favorites.loading", "Loading\u{2026}")
    } else {
        it.title.clone()
    }
}

/// The short facts under a title.
fn notes(s: &State, kind: Kind, it: &Item, searching: bool) -> Vec<String> {
    let mut notes = Vec::new();
    if kind == Kind::Avatar && menus::current_avatar(s) == it.id {
        notes.push(i18n::display("dialog.avatar.actions.current_avatar"));
    }
    if it.private {
        notes.push(i18n::display(match kind {
            Kind::Avatar => "dialog.avatar.tags.private",
            _ => "dialog.world.tags.private",
        }));
    }
    if it.players > 0 {
        notes.push(i18n::plural("ui.favorites.players", it.players as usize));
    }
    if searching {
        let source = if it.src == Src::Local {
            i18n::t("ui.favorites.local", "Local")
        } else {
            "VRChat".to_owned()
        };
        notes.push(format!("{source} / {}", it.group_label));
    }
    notes
}

fn picture(s: &State, k: &Kit, it: &Item, width: f32, height: f32, round: f32) -> El {
    let frame = el().size(width, height).radius(round).shrink();
    match s.ui.images.get(&s.backend, &it.image, width.max(height)) {
        Some(pixels) => frame.clip_rounded(round).pixels_fit(&pixels, SurfaceFit::Fill),
        None => frame.fill(k.c.surface_raised),
    }
}

fn words(k: &Kit, s: &State, kind: Kind, it: &Item, searching: bool) -> El {
    let mut lines = col().gap(1.0).grow(1.0).min_w(0.0).child(
        text(title_of(it)).font(k.ty.ui_medium).color(k.c.text_base).truncate(),
    );
    if !it.subtitle.is_empty() {
        let color = if it.unavailable { k.c.danger.fg } else { k.c.text_muted };
        lines = lines.child(text(it.subtitle.clone()).font(k.ty.small).color(color).truncate());
    }
    let notes = notes(s, kind, it, searching);
    if !notes.is_empty() {
        let line = notes.join(" \u{b7} ");
        lines = lines.child(text(line).font(k.ty.small).color(k.c.text_faint).truncate());
    }
    lines
}

fn join(k: &Kit, it: &Item) -> El {
    let location = it.location.clone();
    Button::new(i18n::t("ui.favorites.join", "Join"))
        .variant(ButtonVariant::Neutral)
        .on_press_tx(move |s: &mut State, tx| {
            crate::features::invites::launch(s, &location, tx);
        })
        .build(k)
        .key(format!("favorite-join-{}", it.key))
        .shrink()
}

pub fn line(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    kind: Kind,
    it: &Item,
    searching: bool,
) -> El {
    let mut face = el().shrink().child(picture(s, k, it, 40.0, 40.0, 8.0));
    if kind == Kind::Friend {
        face = picture(s, k, it, 32.0, 32.0, 16.0);
    }
    let mut row = row().w_full().h(56.0).px(8.0).gap(10.0).items_center().radius(8.0);
    row = row.child(tick(s, k, kind, it)).child(face);
    if kind == Kind::Friend && !it.status.is_empty() {
        let dot = el().size(8.0, 8.0).radius(4.0).fill(crate::ui::status_color(&it.status));
        row = row.child(dot.shrink());
    }
    row = row.child(words(k, s, kind, it, searching));
    if kind == Kind::Friend && menus::joinable(&it.location) {
        row = row.child(join(k, it));
    }
    row = row.child(menus::more(s, k, layer, kind, it));
    pressable(row, s, kind, it)
}

pub fn card(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    kind: Kind,
    it: &Item,
    searching: bool,
) -> El {
    let foot = row()
        .w_full()
        .px(8.0)
        .py(8.0)
        .gap(6.0)
        .items_start()
        .child(tick(s, k, kind, it))
        .child(words(k, s, kind, it, searching))
        .child(menus::more(s, k, layer, kind, it));
    let card = col()
        .w(CARD_WIDTH)
        .shrink()
        .radius(10.0)
        .border(1.0, k.c.border_muted)
        .child(picture(s, k, it, CARD_WIDTH, PICTURE_HEIGHT, 10.0))
        .child(foot);
    pressable(card, s, kind, it)
}
