//! The journey: day by day, where the user was, with whom, and what they shot.

use rune::{col, el, row, text, El, ScrollSpec, SurfaceFit, Tx};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, Spinner};

use super::journey_load::{self, Shot};
use super::journey_model;
use super::model::day_heading;
use super::{journey_row, overview, parts};
use crate::features::media::{self, Open};
use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};

fn spinner(k: &Kit) -> El {
    el().key("loading").w_full().h_full().center().child(Spinner::new().build(k))
}

fn day(s: &State, k: &Kit, layer: &mut Vec<El>, key: &str, start: usize, end: usize) -> El {
    let slice = &s.features.activity;
    let visits = &slice.journey.visits[start..end];
    let favorite = |id: &str| s.store.favorites.is_friend_favorite(id);
    let (worlds, friends) = journey_model::day_summary(visits, favorite);
    let photos: i64 = visits
        .iter()
        .filter_map(|v| slice.journey.photos.get(&journey_model::visit_key(v)))
        .map(|p| p.total)
        .sum();
    let mut summary = vec![i18n::plural("view.activity.journey.world_count", worlds)];
    if friends > 0 {
        summary.push(i18n::plural("view.activity.journey.friend_count", friends));
    }
    if photos > 0 {
        let count = usize::try_from(photos).unwrap_or(0);
        summary.push(i18n::plural("view.activity.journey.photo_count", count));
    }
    let head = row()
        .key(format!("activity-day-{key}-head"))
        .w_full()
        .gap(10.0)
        .pt(8.0)
        .pb(8.0)
        .items_end()
        .flex_wrap()
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
        .child(
            text(day_heading(key, slice.prefs.iso_dates))
                .role("heading")
                .font(k.ty.body_medium)
                .color(k.c.text_base),
        )
        .child(text(summary.join(" · ")).font(k.ty.small).color(k.c.text_muted));
    let entries: Vec<El> =
        visits.iter().map(|visit| journey_row::entry(s, k, layer, visit, key)).collect();
    col().key(format!("activity-day-{key}")).w_full().gap(6.0).child(head).children(entries)
}

fn list(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let journey = &s.features.activity.journey;
    let mut body = col().key("activity-journey").w_full().px(20.0).pb(20.0).gap(14.0);
    for (key, start, end) in journey_model::by_day(&journey.visits) {
        body = body.child(day(s, k, layer, &key, start, end));
    }
    if !journey.error.is_empty() {
        body = body.child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(text(journey.error.clone()).font(k.ty.ui).color(k.c.danger.fg).wrap().grow(1.0))
                .child(
                    Button::new(i18n::display("common.actions.refresh"))
                        .variant(ButtonVariant::Neutral)
                        .on_press(journey_load::reload)
                        .build(k)
                        .key("activity-journey-retry"),
                ),
        );
    }
    if journey.loading {
        body = body.child(row().w_full().justify_center().py(12.0).child(Spinner::new().build(k)));
    } else if journey.has_more() {
        // Seen means the end is near: ask for the week before.
        body = body.child(
            el().key(format!("activity-journey-more-{}", journey.loaded))
                .w_full()
                .h(24.0)
                .on_visible(|s: &mut State, on: bool, _tx: &mut Tx| {
                    if on {
                        journey_load::load_more(s);
                    }
                }),
        );
    }
    col()
        .key("activity-journey-scroll")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(body)
}

/// The screenshot shown large, with the way into the screenshot manager.
fn preview(k: &Kit, layer: &mut Vec<El>, shot: &Shot) {
    let frame = el().size(640.0, 360.0).clip_rounded(8.0).fill(k.c.surface_raised);
    let ready = |image: &&std::sync::Arc<rune::Image>| image.is_ready() && image.error().is_none();
    let best = shot.full.as_ref().filter(ready).or_else(|| shot.image.as_ref().filter(ready));
    let path = shot.path.clone();
    let frame = match best {
        Some(image) => {
            frame.child(el().size(640.0, 360.0).pixels_fit(image.pixels(), SurfaceFit::Fit))
        }
        None => frame,
    };
    Dialog::new("activity-shot", shot.name.clone())
        .open(true)
        .width(680.0)
        .fit()
        .child(
            col()
                .w_full()
                .px(16.0)
                .pb(16.0)
                .gap(8.0)
                .child(frame)
                .child(parts::caption(k, shot.path.clone()))
                .child(
                    row().child(
                        Button::new(i18n::display("view.activity.journey.open_in_screenshots"))
                            .variant(ButtonVariant::Neutral)
                            .on_press_tx(move |s: &mut State, tx: &mut Tx| {
                                s.features.activity.journey.preview = None;
                                media::open_screenshots(s, Open::Path(path.clone()), tx);
                            })
                            .build(k)
                            .key("activity-shot-manager"),
                    ),
                ),
        )
        .on_close(|s: &mut State| s.features.activity.journey.preview = None)
        .build(k, layer);
}

pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let journey = &s.features.activity.journey;
    if let Some(shot) = &journey.preview {
        preview(k, layer, shot);
    }
    if journey.visits.is_empty() {
        if !journey.error.is_empty() {
            return ui::empty(
                k,
                &icons::CIRCLE_ALERT,
                &i18n::display("view.activity.error.failed_to_load"),
                &journey.error,
                Some(
                    Button::new(i18n::display("common.actions.refresh"))
                        .variant(ButtonVariant::Neutral)
                        .on_press(journey_load::reload)
                        .build(k)
                        .key("activity-journey-retry"),
                ),
            );
        }
        if journey.busy() || !s.features.activity.prefs.loaded {
            return spinner(k);
        }
        if !journey.has_more() {
            if journey.range.is_some() {
                return ui::empty(
                    k,
                    &icons::CALENDAR_DAYS,
                    &i18n::display("view.activity.journey.empty.filtered_title"),
                    &i18n::display("view.activity.journey.empty.description"),
                    None,
                );
            }
            return overview::no_history(k);
        }
    }
    list(s, k, layer)
}
