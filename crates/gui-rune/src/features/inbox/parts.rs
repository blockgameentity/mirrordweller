//! The pictures and times a row is drawn with.

use rune::{El, SurfaceFit, el, icon};
use rune_kit::Kit;

use crate::notifications as rules;
use crate::state::State;
use crate::ui::{self, icons};

use super::model::{Note, thumbnail};

pub(super) fn clock(millis: i64, format: &str) -> String {
    chrono::DateTime::from_timestamp_millis(millis)
        .map(|at| at.with_timezone(&chrono::Local).format(format).to_string())
        .unwrap_or_default()
}

/// The picture a row carries, else the one looked up for its sender.
fn picture_url(s: &State, note: Note) -> String {
    let own = note.picture();
    if !own.is_empty() && !rules::is_group_event_type(&note.kind()) && note.kind() != "boop" {
        return thumbnail(&own);
    }
    let id = if note.is_from_group() { note.group_id() } else { note.sender_id() };
    s.features.inbox.pictures.get(&id).cloned().unwrap_or_default()
}

fn type_icon(kind: &str) -> &'static rune::Icon {
    match kind {
        "event.announcement" | "group.event.created" => &icons::CALENDAR,
        "instance.closed" => &icons::GLOBE,
        "groupChange" => &icons::USERS,
        _ if kind.starts_with("moderation.") => &icons::CIRCLE_ALERT,
        _ if kind.starts_with("group.") => &icons::USERS,
        _ => &icons::BELL,
    }
}

pub(super) fn face(s: &State, k: &Kit, note: Note) -> El {
    let sender = note.sender_id();
    if let Some(friend) = s.store.roster.friends.get(&sender) {
        return ui::avatar(s, k, friend, 32.0);
    }
    let person = !note.is_from_group() && !sender.is_empty();
    let radius = if person { 16.0 } else { 6.0 };
    let url = picture_url(s, note);
    let frame = el().size(32.0, 32.0).radius(radius);
    if let Some(pixels) = Some(url).filter(|u| !u.is_empty()).and_then(|url| {
        s.ui.images.get(&s.backend, &url, 32.0)
    }) {
        return frame.pixels_fit(&pixels, SurfaceFit::Fill);
    }
    let symbol = if person { &icons::USER } else { type_icon(&note.kind()) };
    frame.fill(k.c.surface_raised).center().child(icon(symbol, 16.0).color(k.c.text_muted))
}

pub(super) fn picture_button(k: &Kit, title: String, url: String, size: f32, s: &State) -> El {
    let full = crate::vrchatendpoint::convert_file_url_to_image_url(Some(&url), "1024", None);
    let frame = el()
        .key("media")
        .role("button")
        .label(title.clone())
        .size(size, size)
        .radius(6.0)
        .fill(k.c.surface_raised)
        .on_press(move |s: &mut State| {
            s.features.inbox.preview = Some((title.clone(), full.clone()));
        });
    match s.ui.images.get(&s.backend, &thumbnail(&url), size) {
        Some(pixels) => frame.pixels_fit(&pixels, SurfaceFit::Fill),
        None => frame,
    }
}
