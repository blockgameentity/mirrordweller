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
    region: String,
    /// How it is entered and how full it is; a group's name says the first.
    meta: String,
    summary: String,
    world: String,
    kind: PlaceKind,
    group: Option<(String, String)>,
}

/// `None` when there is no place to name.
pub fn of(s: &State, sh: &Shell, location: &str, destination: &str) -> Option<Place> {
    let traveling = location == "traveling";
    let tag = if traveling { destination } else { location };
    let summary = if traveling {
        super::text::traveling(s, sh, destination)
    } else {
        super::text::place(s, sh, location)
    };
    if summary.is_empty() {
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
    let (words, region, meta) = super::text::world_place(s, sh, tag)
        .map_or_else(|| (summary.clone(), String::new(), String::new()), |it| (it.name, it.region, it.meta));
    Some(Place { words, region, meta, summary, world, kind, group })
}

fn link(k: &Kit, key: &'static str, line: El, words: String, kind: Entity, id: String) -> El {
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
    // Drawn as the friends' lines below it are.
    let named = !place.world.is_empty();
    let (font, color) = if named { (k.ty.small_medium, k.c.text_base) } else { (k.ty.small, k.c.text_faint) };
    let least = (place.words.chars().count() as f32 * 5.5).min(130.0);
    let world = text(place.words).font(font).color(color).truncate();
    let at = link(k, "self-world", world, place.summary, Entity::World, place.world).shrink().min_w(least);
    let faint = |words: String| text(words).font(k.ty.small).color(k.c.text_faint).truncate();
    let rest = match place.group {
        Some((id, name)) => Some(link(k, "self-group", faint(name.clone()), name, Entity::Group, id)),
        None => (!place.meta.is_empty()).then(|| faint(place.meta)),
    };
    row()
        .key("self-place")
        .label(label)
        .w_full()
        .gap(4.0)
        .items_center()
        .child(badge)
        .child(at)
        .children(crate::ui::region_flag(k, &place.region))
        .children(rest.is_some().then(|| faint("\u{b7}".into())))
        .children(rest.map(|rest| rest.shrink().min_w(0.0)))
}
