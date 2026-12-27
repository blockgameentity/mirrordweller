//! Where someone is, as the line under their name or beside it.

use rune::{El, icon, row, text};
use rune_kit::Kit;

use super::text::{PlaceInfo, WorldPlace};
use crate::i18n;
use crate::ui::icons;

fn world_row(k: &Kit, glyph: &'static rune::Icon, tint: rune::Color, world: &WorldPlace) -> El {
    let min_name = (world.name.chars().count() as f32 * 5.5).min(130.0);
    row()
        .w_full()
        .gap(4.0)
        .items_center()
        .child(icon(glyph, 11.0).color(tint))
        .child(
            text(world.name.clone())
                .font(k.ty.small_medium)
                .color(k.c.text_base)
                .truncate()
                .shrink()
                .min_w(min_name),
        )
        .children(crate::ui::region_flag(k, &world.region))
        .children((!world.meta.is_empty()).then(|| {
            text(format!("· {}", world.meta))
                .font(k.ty.small)
                .color(k.c.text_faint)
                .truncate()
                .shrink()
                .min_w(0.0)
        }))
}

pub(super) fn locked_label(place: &PlaceInfo) -> Option<String> {
    match place {
        PlaceInfo::Private => Some(i18n::display("location.private")),
        PlaceInfo::AgeRestricted => {
            Some(i18n::display("dialog.user.info.instance_age_restricted"))
        }
        _ => None,
    }
}

pub(super) fn right_meta(
    k: &Kit,
    locked: Option<String>,
    stay: Option<String>,
    over_plate: bool,
) -> Option<El> {
    if locked.is_none() && stay.is_none() {
        return None;
    }
    let mut tag = row().gap(3.0).items_center();
    if let Some(label) = locked {
        let shown = match stay {
            Some(ref time) => format!("{label} · {time}"),
            None => label,
        };
        tag = tag
            .child(icon(&icons::LOCK, 10.0).color(k.c.icon_faint))
            .child(text(shown).font(k.ty.small).color(k.c.text_faint));
    } else if let Some(time) = stay {
        tag = tag.child(text(time).font(k.ty.small).color(k.c.text_faint));
    }
    if over_plate {
        tag = tag.px(5.0).py(1.0).radius(4.0).fill(k.c.bg_deep.alpha(0.72));
    }
    Some(tag)
}

pub(super) fn place_line(k: &Kit, place: &PlaceInfo) -> Option<El> {
    match place {
        PlaceInfo::None => None,
        PlaceInfo::World(world) => {
            Some(world_row(k, &icons::MAP_PIN, k.c.icon_muted, world))
        }
        PlaceInfo::Traveling(Some(world)) => {
            Some(world_row(k, &icons::ARROW_RIGHT, k.c.text_accent, world))
        }
        PlaceInfo::Traveling(None) => Some(
            row()
                .w_full()
                .gap(4.0)
                .items_center()
                .child(icon(&icons::ARROW_RIGHT, 11.0).color(k.c.text_accent))
                .child(
                    text(i18n::display("location.traveling"))
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .truncate(),
                ),
        ),
        PlaceInfo::Private | PlaceInfo::AgeRestricted => {
            let label = locked_label(place)?;
            Some(
                row()
                    .w_full()
                    .gap(4.0)
                    .items_center()
                    .child(icon(&icons::LOCK, 10.0).color(k.c.icon_faint))
                    .child(text(label).font(k.ty.small).color(k.c.text_faint).truncate()),
            )
        }
    }
}

/// What stands beside the name in a compact row, and whether a lock says the rest.
pub(super) fn compact_secondary(k: &Kit, status: &str, place: &PlaceInfo) -> (Option<El>, bool) {
    let words = |shown: &str, color| {
        text(shown.to_owned()).font(k.ty.small).color(color).truncate().grow(1.0).w(0.0)
    };
    let line = |glyph, tint, words: El| {
        Some(row().grow(1.0).w(0.0).gap(4.0).items_center().child(icon(glyph, 10.0).color(tint)).child(words))
    };
    let own = (!status.is_empty()).then(|| words(status, k.c.text_muted));
    match place {
        PlaceInfo::World(world) => {
            (line(&icons::MAP_PIN, k.c.icon_muted, words(&world.name, k.c.text_muted)), false)
        }
        PlaceInfo::Traveling(world) => {
            let name = world.as_ref().map_or_else(|| i18n::display("location.traveling"), |it| it.name.clone());
            (line(&icons::ARROW_RIGHT, k.c.text_accent, words(&name, k.c.text_muted)), false)
        }
        PlaceInfo::Private | PlaceInfo::AgeRestricted if own.is_some() => (own, true),
        PlaceInfo::Private | PlaceInfo::AgeRestricted => {
            let label = locked_label(place).unwrap_or_default();
            (line(&icons::LOCK, k.c.icon_faint, words(&label, k.c.text_faint)), false)
        }
        PlaceInfo::None => (own, false),
    }
}
