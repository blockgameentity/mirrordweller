//! The "hot" tab: the fullest world large, the others as cards.

use std::borrow::Cow;

use rune::{El, col, el, row, text};
use rune_kit::Kit;

use super::super::util;
use super::hot::{self, HotWorld};
use super::results::{CAPTION, Target, card, columns, pressable};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};

const GAP: f32 = 8.0;

fn target(world: &HotWorld) -> Target {
    Target { kind: Kind::World, id: world.id.clone(), name: world.name.clone() }
}

fn subtitle(world: &HotWorld) -> String {
    let rooms = i18n::plural(
        "view.friends_locations.world_instances",
        world.instances,
    );
    format!("{} \u{b7} {rooms}", world.author)
}

/// How many friends have been there lately, if any.
fn visited(s: &State, id: &str, short: bool) -> Option<String> {
    let count = s.features.worlds.discover.hot.feed().visited.get(id).copied()?;
    let key = if short {
        "view.search.hot.friends_visited_short"
    } else {
        "view.search.hot.friends_visited"
    };
    (count > 0).then(|| i18n::plural(key, usize::try_from(count).unwrap_or(0)))
}

/// Up to three faces of the friends there now.
fn friends(s: &State, k: &Kit, id: &str) -> Option<El> {
    let there = hot::friends_in(s, id);
    if there.is_empty() {
        return None;
    }
    let help = there.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", ");
    let label = i18n::plural("view.search.hot.friends_here", there.len());
    let mut faces = row()
        .key(format!("here-{id}"))
        .gap(2.0)
        .items_center()
        .label(label.clone())
        .help(format!("{label}: {help}"));
    for friend in there.iter().take(3) {
        faces = faces.child(ui::avatar(s, k, friend, 20.0));
    }
    if there.len() > 3 {
        faces = faces.child(
            text(format!("+{}", there.len() - 3)).font(k.ty.small).color(k.c.text_muted),
        );
    }
    Some(faces)
}

fn hero(s: &State, k: &Kit, world: &HotWorld, height: f32) -> El {
    let picture_w = (height * 1.6).floor();
    let url = if world.image.is_empty() { &world.thumbnail } else { &world.image };
    let mut facts = row().gap(12.0).items_center().child(
        row()
            .gap(4.0)
            .items_center()
            .child(rune::icon(&icons::USERS, 14.0).color(k.c.icon_muted))
            .child(text(world.users.to_string()).font(k.ty.ui_medium).color(k.c.text_base)),
    );
    if let Some(faces) = friends(s, k, &world.id) {
        facts = facts.child(faces);
    }
    if let Some(seen) = visited(s, &world.id, false) {
        facts = facts.child(text(seen).font(k.ty.small).color(k.c.text_muted).truncate());
    }
    let body = col()
        .grow(1.0)
        .w(0.0)
        .h(height)
        .gap(6.0)
        .justify_center()
        .child(text(world.name.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate())
        .child(text(subtitle(world)).font(k.ty.small).color(k.c.text_muted).truncate())
        .child(facts)
        .child(
            text(world.description.replace('\n', " "))
                .font(k.ty.small)
                .color(k.c.text_faint)
                .truncate(),
        );
    let content = row()
        .w_full()
        .h(height)
        .gap(12.0)
        .items_center()
        .child(util::picture(s, k, url, (picture_w, height), 8.0, &icons::GLOBE))
        .child(body);
    row()
        .w_full()
        .px(12.0)
        .child(pressable(content, k, format!("hot-{}", world.id), target(world)).grow(1.0))
}

fn tile(s: &State, k: &Kit, world: &HotWorld, width: f32, image: f32) -> El {
    let url = if world.thumbnail.is_empty() { &world.image } else { &world.thumbnail };
    let mut detail = format!("{} \u{b7} {}", world.users, subtitle(world));
    if let Some(seen) = visited(s, &world.id, true) {
        detail = format!("{seen} \u{b7} {detail}");
    }
    let mut picture = el()
        .size(width, image)
        .child(util::picture(s, k, url, (width, image), 8.0, &icons::GLOBE));
    if let Some(faces) = friends(s, k, &world.id) {
        picture = picture.child(faces.pin(None, None, Some(4.0), Some(4.0)));
    }
    card(picture, k, world.name.clone(), detail, width)
}

pub fn build(s: &State, k: &Kit) -> El {
    let hot = &s.features.worlds.discover.hot;
    let feed = hot.feed();
    if let Some(state) = ui::loading(k, &feed.load, |s: &mut State, _tx| hot::load(s, true)) {
        return state;
    }
    if feed.worlds.is_empty() {
        return ui::empty(k, &icons::GLOBE, &i18n::display("view.search.hot.empty"), "", None);
    }
    let (per_row, width, image) = columns(s.features.worlds.discover.width);
    let height = image + CAPTION + GAP;
    // The first row holds the hero; every row is as tall as the others.
    let rows = 1 + (feed.worlds.len() - 1).div_ceil(per_row);
    let key = format!("discover-hot-{}-{}", u8::from(hot.discover), feed.seq);
    ui::rows(
        &key,
        rows,
        height,
        |_, at| Cow::Owned(format!("hot-row-{at}")),
        move |s, at| {
            let k = ui::kit(s);
            let worlds = &s.features.worlds.discover.hot.feed().worlds;
            if at == 0 {
                let hero = worlds.first().map_or_else(el, |w| hero(s, &k, w, height - GAP));
                return col().w_full().h(height).child(hero);
            }
            let mut line = row().w_full().h(height).px(12.0).gap(GAP).items_start();
            for world in worlds.iter().skip(1 + (at - 1) * per_row).take(per_row) {
                let body = tile(s, &k, world, width, image);
                line = line.child(pressable(body, &k, format!("hot-{}", world.id), target(world)));
            }
            line
        },
    )
}
