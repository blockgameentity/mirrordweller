//! How the open instances of a world are drawn.

use rune::{El, col, el, icon, row, spacer, text};
use rune_kit::Kit;

use super::rooms::{Room, visited};
use crate::entitydialog::Kind as Entity;
use crate::location::parse_location;
use crate::shell::slice::{self, Context, Target};
use crate::state::State;
use crate::store::Friend;
use crate::ui::{self, icons};

fn cover(s: &State, k: &Kit, url: &str) -> El {
    match s.ui.images.get(&s.backend, url, 44.0) {
        Some(pixels) => el().size(44.0, 32.0).radius(6.0).pixels_fit(&pixels, rune::SurfaceFit::Fill),
        None => el()
            .size(44.0, 32.0)
            .radius(6.0)
            .fill(k.c.surface_raised)
            .center()
            .child(icon(&icons::DOOR_OPEN, 14.0).color(k.c.icon_muted)),
    }
}

/// Up to three faces and how many more.
fn faces(s: &State, k: &Kit, ids: &[String]) -> Option<El> {
    let friends: Vec<&Friend> =
        ids.iter().filter_map(|id| s.store.roster.friends.get(id)).collect();
    if friends.is_empty() {
        return None;
    }
    let names = friends.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", ");
    Some(
        row()
            .key(format!("faces-{names}"))
            .label(names.clone())
            .help(names)
            .gap(2.0)
            .items_center()
            .flex_wrap()
            .children(friends.iter().map(|f| ui::avatar(s, k, f, 18.0))),
    )
}

pub(super) fn draw(s: &State, k: &Kit, world_id: &str, room: &Room) -> El {
    let parsed = parse_location(&room.location);
    let group = parsed.group_id.clone().unwrap_or_default();
    let access = crate::accesstype::AccessType::parse(&parsed.access_type_name)
        .map_or_else(|| parsed.access_type_name.clone(), |it| it.label().to_owned());
    let (world_name, image, heading, detail) = slice::read(s, |sh| {
        let world = sh.rooms.get(world_id);
        let field = |key: &str| {
            world.and_then(|w| w[key].as_str()).unwrap_or_default().to_owned()
        };
        let population = sh.population.get(&room.location);
        let users = room.occupants.or_else(|| population.and_then(|p| p.users));
        let capacity = population
            .filter(|p| room.occupants.is_none() && p.capacity > 0)
            .map(|p| p.capacity)
            .or_else(|| world.and_then(|w| w["capacity"].as_u64()))
            .filter(|n| *n > 0);
        let show = |n: Option<u64>| n.map_or_else(|| "?".to_owned(), |n| n.to_string());
        let group_name = sh.group_names.get(&group).cloned();
        let mut detail = vec![format!("{}/{}", show(users), show(capacity))];
        if group_name.is_some() {
            detail.push(access.clone());
        }
        detail.push(format!("#{}", parsed.instance_name));
        if !room.current {
            detail.extend(visited(sh, &room.location));
        }
        let image = match field("thumbnailImageUrl") {
            url if url.is_empty() => field("imageUrl"),
            url => url,
        };
        (field("name"), image, group_name.unwrap_or_else(|| access.clone()), detail.join(" · "))
    });
    let (world, title) = (world_id.to_owned(), world_name);
    let menu = room.location.clone();
    let current = room.current;
    row()
        .key(format!("room-{}", room.location))
        .role("button")
        .label(format!("{heading}, {detail}"))
        .w_full()
        .h(48.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, Entity::World, &world, &title, tx);
        })
        .on_secondary_press(move |s: &mut State, at, _tx| {
            let target = Target::Instance(menu.clone());
            slice::edit(s, |sh| sh.context = Some(Context { target, at }));
        })
        .child(cover(s, k, &image))
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .child(
                    row()
                        .gap(4.0)
                        .items_center()
                        .children(current.then(|| {
                            icon(&icons::MAP_PINNED, 12.0).color(k.c.text_accent)
                        }))
                        .child(text(heading).font(k.ty.ui_medium).color(k.c.text_base).truncate()),
                )
                .child(
                    row()
                        .gap(5.0)
                        .items_center()
                        .children(crate::ui::location_flag(k, &room.location))
                        .child(text(detail).font(k.ty.small).color(k.c.text_muted).truncate().shrink().min_w(0.0))
                        .children(crate::ui::age_mark_at(k, &room.location, "room")),
                ),
        )
        .children(faces(s, k, &room.friends))
}

pub(super) fn message(k: &Kit, words: String) -> El {
    row()
        .key("message")
        .w_full()
        .padding(12.0)
        .justify_center()
        .child(text(words).font(k.ty.ui).color(k.c.text_muted).wrap())
        .child(spacer())
}
