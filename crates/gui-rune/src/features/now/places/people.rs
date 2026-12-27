//! A friend as a chip in a place's line, or as a cell when there is no place.

use rune::{El, col, el, row, spacer, text};
use rune_kit::Kit;

use super::Target;
use super::rows::Entry;
use crate::entitydialog::Kind;
use crate::features::now::info::now_ms;
use crate::features::now::parts::inspect;
use crate::features::now::{decorations, labels, motion};
use crate::i18n;
use crate::state::State;
use crate::store::Friend;
use crate::ui;

fn timer(since_ms: Option<i64>) -> String {
    since_ms.map(|since| labels::duration(now_ms() - since)).unwrap_or_default()
}

fn with_menu(element: El, id: &str) -> El {
    let id = id.to_owned();
    element.on_secondary_press(move |s: &mut State, at, _| {
        s.features.now.places.menu = Some((Target::Friend(id.clone()), at));
    })
}

/// A friend inside a place's line.
pub fn chip(s: &State, k: &Kit, location: &str, friend: &Entry, roomy: bool) -> El {
    let Some(record) = s.store.roster.friends.get(&friend.id) else { return el() };
    // A time is short and says nothing when cut; words may give way, and do before the name.
    let (note, words_only) = if friend.leaving {
        (i18n::display("side_panel.pending_offline"), true)
    } else if friend.traveling {
        (i18n::display("location.traveling"), true)
    } else {
        (timer(friend.since_ms), false)
    };
    let words = record.status_text.trim().to_owned();
    let key = format!("chip-{location}-{}", friend.id);
    let (id, name) = (friend.id.clone(), record.name.clone());
    let chip = row()
        .role("button")
        .label(record.name.clone())
        .h(28.0)
        .px(5.0)
        .gap(6.0)
        .items_center()
        .radius(13.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| inspect(s, Kind::User, &id, &name, tx))
        .children(decorations::nameplate(s, record, friend.traveling, 13.0))
        .child(decorations::avatar(s, k, record, 20.0))
        .child(text(record.name.clone()).font(k.ty.ui_compact).color(k.c.text_base).truncate().shrink_by(0.01).min_w((record.name.chars().count() as f32 * 6.0).min(48.0)))
        .children(ui::favorite_mark(k, friend.favorite))
        .children((!note.is_empty()).then(|| {
            let note = text(note).font(k.ty.small).color(k.c.text_faint);
            if words_only { note.truncate().shrink().min_w(0.0) } else { note }
        }))
        .children((roomy && !words.is_empty()).then(|| {
            text(words).font(k.ty.small).color(k.c.text_muted).truncate().max_w(200.0).min_w(0.0).shrink()
        }));
    let chip = motion::blink(s, chip, friend.leaving);
    with_menu(crate::shell::person_hover(chip, key, &friend.id), &friend.id)
}

/// A friend who has no place to show.
pub fn person(s: &State, k: &Kit, friend: &Entry, height: f32) -> El {
    let Some(record) = s.store.roster.friends.get(&friend.id) else { return el().grow(1.0) };
    let (id, name) = (friend.id.clone(), friend.name.clone());
    let cell = row()
        .role("button")
        .label(friend.name.clone())
        .grow(1.0)
        .w(0.0)
        .h(height)
        .px(8.0)
        .gap(10.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| inspect(s, Kind::User, &id, &name, tx))
        .children(decorations::nameplate(s, record, friend.traveling, 8.0))
        .child(decorations::avatar(s, k, record, if height > 40.0 { height - 12.0 } else { height - 8.0 }))
        .child(names(k, record, friend, height > 40.0))
        .child(spacer());
    let cell = motion::blink(s, cell, friend.leaving);
    let key = format!("person-{}", friend.id);
    with_menu(crate::shell::person_hover(cell, key, &friend.id), &friend.id)
}

fn names(k: &Kit, record: &Friend, friend: &Entry, two_lines: bool) -> El {
    let note = if friend.leaving {
        i18n::display("side_panel.pending_offline")
    } else {
        friend.detail.clone()
    };
    let name = text(record.name.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate();
    let name = row()
        .shrink()
        .min_w(0.0)
        .gap(6.0)
        .items_center()
        .child(name)
        .children(ui::favorite_mark(k, friend.favorite));
    if two_lines {
        let note = text(note).font(k.ty.small).color(k.c.text_muted).truncate();
        return col().shrink().min_w(0.0).gap(1.0).child(name).child(note);
    }
    row()
        .shrink()
        .min_w(0.0)
        .gap(8.0)
        .items_center()
        .child(name)
        .children((!note.is_empty()).then(|| {
            text(note).font(k.ty.small).color(k.c.text_muted).truncate().shrink()
        }))
}
