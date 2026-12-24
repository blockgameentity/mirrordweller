//! People: the avatar, the row and the chip, drawn the same way everywhere.

use rune::{Color, El, SurfaceFit, col, el, row, text};
use rune_kit::Kit;

use super::kit::status_color;
use crate::entitydialog::Kind;
use crate::state::State;
use crate::store::{Friend, Presence};

/// A round picture with the status dot, or the initial while it loads.
#[must_use]
pub fn avatar(s: &State, k: &Kit, friend: &Friend, size: f32) -> El {
    let face = match s.ui.images.get(&s.backend, &friend.icon_url, size) {
        Some(pixels) => {
            el().size(size, size).radius(size / 2.0).pixels_fit(&pixels, SurfaceFit::Fill)
        }
        None => el()
            .size(size, size)
            .radius(size / 2.0)
            .fill(k.c.surface_raised)
            .center()
            .child(
                text(friend.name.chars().next().unwrap_or('?').to_uppercase().to_string())
                    .font(k.ty.small_medium)
                    .color(k.c.text_muted),
            ),
    };
    el().size(size, size).child(face).child(status_dot(k, friend, size))
}

/// How they are, on the corner of a picture of `size`.
#[must_use]
pub fn status_dot(k: &Kit, friend: &Friend, size: f32) -> El {
    let dot = (size * 0.3).clamp(8.0, 14.0);
    // On the website the dot is hollow: the person is there, but not in a world.
    let (fill, ring) = match friend.presence {
        _ if friend.leaving => (status_color("offline"), k.c.page),
        Presence::InGame(_) => (status_color(&friend.status), k.c.page),
        Presence::Website => (k.c.page, status_color(&friend.status)),
        Presence::Offline => (Color::TRANSPARENT, Color::TRANSPARENT),
    };
    el().pin(None, None, Some(-1.0), Some(-1.0)).size(dot, dot).radius(dot / 2.0).fill(fill).border(2.0, ring)
}

/// A person as a row: who, and one line about them. A press opens the profile.
#[must_use]
pub fn person_row(s: &State, k: &Kit, friend: &Friend, detail: &str, trailing: Option<El>) -> El {
    let (id, name) = (friend.id.clone(), friend.name.clone());
    row()
        .key(format!("person-{}", friend.id))
        .role("button")
        .label(friend.name.clone())
        .w_full()
        .h(44.0)
        .px(8.0)
        .gap(10.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, Kind::User, &id, &name, tx);
        })
        .child(avatar(s, k, friend, 30.0))
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .child(text(friend.name.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate())
                .child(text(detail.to_owned()).font(k.ty.small).color(k.c.text_muted).truncate()),
        )
        .children(trailing)
}

/// A person inside a line of others, such as who is in an instance.
#[must_use]
pub fn person_chip(s: &State, k: &Kit, friend: &Friend) -> El {
    let (id, name) = (friend.id.clone(), friend.name.clone());
    row()
        .key(format!("chip-{}", friend.id))
        .role("button")
        .label(friend.name.clone())
        .h(26.0)
        .px(6.0)
        .gap(6.0)
        .items_center()
        .radius(13.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, Kind::User, &id, &name, tx);
        })
        .child(avatar(s, k, friend, 18.0))
        .child(text(friend.name.clone()).font(k.ty.ui_compact).color(k.c.text_base).truncate())
}

/// What VRChat calls a platform, in words. Nothing for the website.
#[must_use]
pub fn platform_name(platform: &str) -> String {
    match platform {
        "standalonewindows" | "pc" => "PC".to_owned(),
        "android" => "Android".to_owned(),
        "ios" => "iOS".to_owned(),
        "web" => String::new(),
        other => other.to_owned(),
    }
}

/// A group's picture, or its sign while it loads or when it has none.
#[must_use]
pub fn group_icon(s: &State, k: &Kit, url: &str, size: f32) -> El {
    let base = el().size(size, size).radius((size * 0.25).round());
    match s.ui.images.get(&s.backend, url, size) {
        Some(pixels) => base.pixels_fit(&pixels, SurfaceFit::Fill),
        None => base
            .fill(k.c.surface_raised)
            .center()
            .child(rune::icon(&super::icons::USERS_ROUND, (size * 0.55).round()).color(k.c.icon_muted)),
    }
}
