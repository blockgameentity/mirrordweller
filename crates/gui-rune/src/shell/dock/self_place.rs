//! Where the signed-in user is, under their name: the world and, in a group's
//! instance, the group, each a link.

use rune::{El, icon, row, text};
use rune_kit::Kit;

use crate::entitydialog::Kind as Entity;
use crate::i18n;
use crate::location::{is_real_instance, parse_location};
use crate::shell::slice::Shell;
use crate::state::State;
use crate::ui::icons;

#[derive(Clone, Copy)]
enum PlaceKind {
    World,
    Traveling,
    Locked,
}

pub struct Place {
    words: String,
    world: String,
    kind: PlaceKind,
    group: Option<(String, String)>,
}

/// `None` when there is no place to name.
pub fn of(s: &State, sh: &Shell, location: &str, destination: &str) -> Option<Place> {
    let traveling = location == "traveling";
    let tag = if traveling { destination } else { location };
    let words = if traveling {
        super::text::traveling(s, sh, destination)
    } else {
        super::text::place(s, sh, location)
    };
    if words.is_empty() {
        return None;
    }
    let real = is_real_instance(tag);
    let parsed = parse_location(tag);
    let kind = if traveling {
        PlaceKind::Traveling
    } else if location == "private" || (parsed.age_gate && !sh.prefs.show_age_gated) {
        PlaceKind::Locked
    } else {
        PlaceKind::World
    };
    let group = parsed.group_id.filter(|_| real).and_then(|id| {
        let name = sh.group_names.get(&id)?.clone();
        Some((id, name))
    });
    let world = if real { parsed.world_id } else { String::new() };
    Some(Place { words, world, kind, group })
}

fn link(k: &Kit, key: &'static str, words: String, kind: Entity, id: String) -> El {
    let line = text(words.clone()).font(k.ty.small).color(k.c.text_faint).truncate();
    if id.is_empty() {
        return line.key(key);
    }
    let title = words.clone();
    row()
        .key(key)
        .role("button")
        .label(words.clone())
        .help(words)
        .focusable(true)
        .radius(4.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            let title = if kind == Entity::Group { title.as_str() } else { "" };
            crate::shell::inspect(s, kind, &id, title, tx);
        })
        .child(line)
}

pub fn line(k: &Kit, place: Place) -> El {
    let label = i18n::display("dialog.previous_instances.label.location");
    let badge = match place.kind {
        PlaceKind::World => icon(&icons::MAP_PIN, 11.0).color(k.c.icon_muted),
        PlaceKind::Traveling => icon(&icons::ARROW_RIGHT, 11.0).color(k.c.text_accent),
        PlaceKind::Locked => icon(&icons::LOCK, 10.0).color(k.c.icon_faint),
    };
    let at = link(k, "self-world", place.words, Entity::World, place.world);
    let group = place
        .group
        .map(|(id, name)| link(k, "self-group", name, Entity::Group, id).shrink());
    row()
        .key("self-place")
        .label(label)
        .w_full()
        .gap(4.0)
        .items_center()
        .child(badge)
        .child(at.shrink())
        .children(group)
}
