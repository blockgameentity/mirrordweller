//! One favorite drawn as a row or a picture card.

use rune::{col, el, icon, row, text, Color, El, PointerPress, SurfaceFit, Tx};
use rune_kit::{Button, ButtonVariant, Checkbox, IconButton, IconButtonVariant, Kit};

use super::items::Item;
use super::menus;
use super::model::Src;
use crate::favorites::{Density, Kind};
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::store::Friend;
use crate::ui::icons;

pub const CARD_MIN: f32 = 160.0;
pub const CARD_MAX: f32 = 320.0;
/// Title and subtitle under a card's picture, and the line a note adds.
const WORDS_HEIGHT: f32 = 52.0;
const NOTE_HEIGHT: f32 = 16.0;

#[must_use]
pub fn card_height(width: f32, noted: bool) -> f32 {
    width * 0.75 + WORDS_HEIGHT + if noted { NOTE_HEIGHT } else { 0.0 }
}

/// What the pointer does on a row or card.
fn pressable(mut el: El, s: &State, k: &Kit, kind: Kind, it: &Item) -> El {
    if it.unavailable || it.deleted {
        el = el.help(it.subtitle.clone());
    }
    let selecting = !s.features.favorites.pages[kind as usize].selected.is_empty();
    let (key, menu_key) = (it.key.clone(), it.key.clone());
    let (id, title) = (it.id.clone(), it.title.clone());
    el.key(format!("favorite-{}", it.key))
        .role("button")
        .label(it.title.clone())
        .hover_fill(k.c.hover)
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

fn tick(s: &State, k: &Kit, kind: Kind, it: &Item) -> El {
    let on = s.features.favorites.pages[kind as usize].selected.contains(&it.key);
    let key = it.key.clone();
    Checkbox::new(on)
        .on_toggle_tx(move |s: &mut State, tx| super::select::toggle(s, kind, &key, tx))
        .build(k)
        .key(format!("favorite-tick-{}", it.key))
        .label(i18n::t("ui.favorites.select_item", "Select {name}").replace("{name}", &it.title))
        .shrink()
}

/// Opens the same menu a right click does, where it was pressed.
pub fn more(k: &Kit, kind: Kind, key: &str) -> El {
    let id = format!("favorite-more-{key}");
    let key = key.to_owned();
    IconButton::new(&icons::ELLIPSIS)
        .variant(IconButtonVariant::GhostMuted)
        .label(i18n::display("accessibility.more"))
        .on_press_tx(move |s: &mut State, tx| {
            // A key press has no point: the menu then opens near the list's top.
            let at = tx
                .press_point()
                .map_or(PointerPress { x: 240.0, y: 200.0 }, |point| point.window());
            s.features.favorites.pages[kind as usize].menu = Some((key.clone(), at));
        })
        .build(k)
        .key(id)
        .shrink()
}

fn title_of(it: &Item) -> String {
    if it.loading {
        i18n::t("ui.favorites.loading", "Loading…")
    } else {
        it.title.clone()
    }
}

/// The short facts under a title.
pub fn notes(s: &State, kind: Kind, it: &Item, searching: bool) -> Vec<String> {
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
    if searching {
        let source = if it.src == Src::Local {
            i18n::display("dialog.favorite_import.label.local")
        } else {
            "VRChat".to_owned()
        };
        notes.push(format!("{source} / {}", it.group_label));
    }
    notes
}

/// Whether a card has more under its title than its author.
#[must_use]
pub fn has_third_line(s: &State, kind: Kind, it: &Item, searching: bool) -> bool {
    let second = !it.location.is_empty() || !it.subtitle.is_empty();
    it.unavailable || (second && !notes(s, kind, it, searching).is_empty())
}

fn picture(s: &State, k: &Kit, it: &Item, width: f32, height: f32, round: f32) -> El {
    let frame = el().size(width, height).radius(round).shrink();
    let missing = it.unavailable || it.deleted;
    let pixels = (!missing).then(|| s.ui.images.get(&s.backend, &it.image, width.max(height)));
    match pixels.flatten() {
        Some(pixels) => frame.clip_rounded(round).pixels_fit(&pixels, SurfaceFit::Fill),
        None if it.loading => frame.fill(k.c.surface_raised),
        None => {
            let glyph = if it.deleted {
                &icons::TRASH2
            } else if it.unavailable {
                &icons::TRIANGLE_ALERT
            } else {
                &icons::IMAGE
            };
            let side = (height * 0.4).min(28.0);
            frame.fill(k.c.surface_raised).center().child(icon(glyph, side).color(k.c.icon_muted))
        }
    }
}

/// How many are in a world: a dot and the number, as React's badge.
fn players(k: &Kit, count: i64) -> El {
    let said = i18n::t_count(
        "ui.favorites.players_online",
        "{count} players online",
        usize::try_from(count).unwrap_or(0),
    );
    let dot = el().size(6.0, 6.0).radius(3.0).fill(crate::ui::status_color("active")).shrink();
    row()
        .gap(4.0)
        .items_center()
        .shrink()
        .label(said.clone())
        .help(said)
        .child(dot)
        .child(text(crate::i18n::number(count)).font(k.ty.small).color(k.c.text_muted))
}

/// A part of a location line that opens what it names.
fn link(
    k: &Kit,
    key: String,
    words: String,
    color: Color,
    kind: crate::entitydialog::Kind,
    id: String,
) -> El {
    let title = words.clone();
    row()
        .key(key)
        .role("link")
        .label(words.clone())
        .shrink()
        .radius(3.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, kind, &id, &title, tx);
        })
        .child(text(words).font(k.ty.small).color(color).truncate())
}

/// Where a friend is: world, region and access, then the group.
fn location(s: &State, k: &Kit, it: &Item) -> El {
    let parsed = parse_location(&it.location);
    let names = &s.features.favorites.details;
    let world = names
        .world_names
        .get(&parsed.world_id)
        .filter(|name| !name.is_empty())
        .cloned()
        .unwrap_or_else(|| "\u{2026}".to_owned());
    let access = super::items::access_label(&it.location);
    let mut line = row().w_full().gap(4.0).min_w(0.0).items_center().child(link(
        k,
        format!("favorite-world-{}", it.key),
        world,
        k.c.text_accent,
        crate::entitydialog::Kind::World,
        parsed.world_id.clone(),
    ));
    line = line.children(crate::ui::location_flag(k, &it.location));
    if !access.is_empty() {
        line = line.child(text(access).font(k.ty.small).color(k.c.text_muted));
    }
    // A phone has room for a letter of it at most.
    if let Some(group_id) = parsed.group_id.filter(|_| !crate::ui::phone()) {
        if let Some(name) = names.group_names.get(&group_id).filter(|name| !name.is_empty()) {
            // Growing from nothing, it gets what the world and access leave over.
            let group = link(
                k,
                format!("favorite-in-group-{}", it.key),
                name.clone(),
                k.c.text_muted,
                crate::entitydialog::Kind::Group,
                group_id,
            );
            line = line.child(group.grow(1.0));
        }
    }
    line
}

fn words(s: &State, k: &Kit, kind: Kind, it: &Item, searching: bool, counted: bool) -> El {
    let mut lines = col().gap(1.0).grow(1.0).min_w(0.0).child(
        text(title_of(it)).font(k.ty.ui_medium).color(k.c.text_base).truncate(),
    );
    if !it.location.is_empty() {
        lines = lines.child(location(s, k, it));
    } else if !it.subtitle.is_empty() || (counted && it.players > 0) {
        let color = if it.unavailable { k.c.danger.fg } else { k.c.text_muted };
        let mut second = row().w_full().min_w(0.0).gap(6.0).items_center();
        if counted && it.players > 0 {
            second = second.child(players(k, it.players));
        }
        if !it.subtitle.is_empty() {
            let words = text(it.subtitle.clone()).font(k.ty.small).color(color);
            // Why it cannot be shown is read in full.
            second = second.child(if it.unavailable {
                words.wrap().grow(1.0).w(0.0)
            } else {
                words.truncate().min_w(0.0)
            });
        }
        lines = lines.child(second);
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
    Button::new(i18n::display("component.instance_action_bar.join"))
        .variant(ButtonVariant::Neutral)
        .on_press_tx(move |s: &mut State, tx| {
            crate::features::invites::launch(s, &location, tx);
        })
        .build(k)
        .key(format!("favorite-join-{}", it.key))
        .shrink()
}

pub fn line(s: &State, kind: Kind, it: &Item, searching: bool) -> El {
    let k = &crate::ui::kit(s);
    let roomy = kind == Kind::Friend
        && s.features.favorites.prefs.density[kind as usize] == Density::Standard;
    let (height, portrait) = if roomy { (70.0, 44.0) } else { (56.0, 36.0) };
    let face = if kind == Kind::Friend {
        face(s, k, it, portrait)
    } else {
        picture(s, k, it, 40.0, 40.0, 8.0)
    };
    let mut row = row().w_full().h(height).px(6.0).gap(8.0).items_center().radius(8.0);
    row = row.child(tick(s, k, kind, it)).child(face);
    row = row.child(words(s, k, kind, it, searching, true));
    if kind == Kind::Friend && menus::joinable(&it.location) {
        row = row.child(join(k, it));
    }
    row = row.child(more(k, kind, &it.key));
    pressable(row, s, k, kind, it)
}

/// `noted`: some card beside it has a third line, so all of them leave room for one.
pub fn card(
    s: &State,
    kind: Kind,
    it: &Item,
    searching: bool,
    width: f32,
    noted: bool,
) -> El {
    let k = &crate::ui::kit(s);
    let foot = row()
        .w_full()
        .h(card_height(width, noted) - width * 0.75 - 2.0)
        .px(8.0)
        .py(6.0)
        .gap(6.0)
        .items_start()
        .child(tick(s, k, kind, it))
        .child(words(s, k, kind, it, searching, false))
        .child(more(k, kind, &it.key));
    let card = col()
        .w(width)
        .h(card_height(width, noted))
        .shrink()
        .radius(10.0)
        .border(1.0, k.c.border_muted)
        // The picture lies inside the border, not on it.
        .padding(1.0)
        .child(cover(s, k, it, width - 2.0))
        .child(foot);
    pressable(card, s, k, kind, it)
}

/// A card's picture, with the player count in its corner.
fn cover(s: &State, k: &Kit, it: &Item, width: f32) -> El {
    let height = width * 0.75;
    let mut cover = col().size(width, height).shrink().child(picture(s, k, it, width, height, 9.0));
    if it.players > 0 {
        let badge = row()
            .px(6.0)
            .py(2.0)
            .radius(9.0)
            .fill(k.c.bg_base)
            .child(players(k, it.players))
            .absolute(6.0, 6.0);
        cover = cover.child(badge);
    }
    cover
}

/// The dock's avatar: the picture, or the initial, with the status dot.
fn face(s: &State, k: &Kit, it: &Item, size: f32) -> El {
    if let Some(friend) = s.store.roster.friends.get(&it.id) {
        return crate::ui::avatar(s, k, friend, size).shrink();
    }
    let unknown = Friend {
        id: it.id.clone(),
        name: it.title.clone(),
        icon_url: it.image.clone(),
        ..Friend::default()
    };
    crate::ui::avatar(s, k, &unknown, size).shrink()
}
