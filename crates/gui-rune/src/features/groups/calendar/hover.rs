//! The card beside a timeline bar while the pointer rests on it.

use std::time::Duration;

use chrono::Local;
use rune::{Align, El, Side, SurfaceFit, col, el, row, text};
use rune_kit::Kit;
use serde_json::Value;

use super::{actions, card, model};
use crate::features::groups::widgets::picture;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

const OPEN_DELAY: Duration = Duration::from_millis(400);
const WIDTH: f32 = 288.0;

#[derive(Debug, Clone, Default)]
pub struct Hover {
    /// The event whose bar the pointer is on.
    pub event: Option<String>,
    pub open: bool,
    seq: u64,
}

pub fn change(s: &mut State, event: &str, over: bool) {
    let hover = &mut s.features.groups.calendar.hover;
    // Leaving one bar may be reported after entering the next.
    if !over && hover.event.as_deref() != Some(event) {
        return;
    }
    hover.seq += 1;
    hover.open = false;
    hover.event = over.then(|| event.to_owned());
    if !over {
        return;
    }
    let seq = hover.seq;
    s.backend.call(
        "calendar_hover",
        |_host| async move {
            tokio::time::sleep(OPEN_DELAY).await;
            Ok::<_, String>(())
        },
        move |s, _: Result<(), String>, _| {
            let hover = &mut s.features.groups.calendar.hover;
            hover.open = hover.seq == seq;
        },
    );
}

fn body(s: &State, k: &Kit, event: &Value) -> El {
    let calendar = &s.features.groups.calendar;
    let group = model::group_id(event);
    let profile = calendar.profiles.get(group);
    let height = WIDTH * 9.0 / 16.0;
    // On a short window the picture gives way, so the words are not cut off.
    let base = el().w(WIDTH).h(height).shrink().min_h(0.0).center().fill(k.c.surface_raised).clip_rounded(0.0);
    let banner = s.ui.images.get(&s.backend, actions::image(event, profile), WIDTH);
    let banner = match banner {
        Some(pixels) => base.child(el().w(WIDTH).h_full().pixels_fit(&pixels, SurfaceFit::Fill)),
        None => base.child(rune::icon(&icons::IMAGE, 24.0).color(k.c.icon_faint)),
    };
    let icon = profile.and_then(|it| it["iconUrl"].as_str()).unwrap_or_default();
    let line = |value: String| text(value).font(crate::ui::small_print(k)).color(k.c.text_muted).w_full().wrap_anywhere();
    let mut words = col()
        .w_full()
        .gap(6.0)
        .padding(12.0)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(picture(s, k, icon, 16.0, 4.0, &icons::BOXES))
                .child(line(calendar.group_name(group).to_owned()).grow(1.0).w(0.0).truncate()),
        )
        .child(text(model::title(event)).font(k.ty.ui_medium).color(k.c.text_base).w_full().wrap_anywhere().max_lines(2))
        .child(line(model::range(event, true)))
        .children(card::status_line(k, event, card::Place::Discover, Local::now()))
        .child(line(actions::facts(event).join(" \u{b7} ")));
    if actions::is_following(s, event) {
        words = words.child(
            text(format!("\u{2605} {}", i18n::display("group_event_hover_card.following")))
                .font(k.ty.small_medium)
                .color(k.c.warning.fg),
        );
    }
    let about = model::description(event);
    if !about.is_empty() {
        words = words.child(line(about).max_lines(4));
    }
    col().key("event-hover-card").w(WIDTH).shrink().min_h(0.0).clip_rounded(k.radius.lg).child(banner).child(words)
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let calendar = &s.features.groups.calendar;
    let Some(id) = calendar.hover.event.as_deref().filter(|_| calendar.hover.open) else {
        return;
    };
    let Some(event) = calendar.events.iter().find(|event| model::id(event) == id) else {
        return;
    };
    let surface = crate::ui::floating(k, body(s, k, event), k.radius.lg);
    layer.push(surface.anchored_fit(format!("bar-{id}"), Side::Bottom, Align::Start, 6.0));
}
