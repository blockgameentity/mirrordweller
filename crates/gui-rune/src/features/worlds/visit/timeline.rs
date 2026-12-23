//! The visit as a timeline: a lane for each person and one for avatars.

use rune::{Color, El, ScrollSpec, col, el, row, text};
use rune_kit::Kit;

use super::super::util;
use super::table::{clock, mark, no_rows, open_player, player_name};
use super::{Details, Place, Stay, model, panel};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;

const NAME: f32 = 140.0;

/// One colour for each avatar, so a change and a return are both visible.
fn avatar_color(k: &Kit, at: usize) -> Color {
    [k.c.icon_accent, k.c.success.icon, k.c.warning.icon, k.c.danger.icon, k.c.icon_muted][at % 5]
}

/// The times along the top: both ends and as many between as fit.
fn axis(k: &Kit, start: i64, end: i64, track: f32) -> El {
    let count = ((track / 90.0) as i64).clamp(2, 6);
    let format = if end - start <= 30 * 60_000 { "%H:%M:%S" } else { "%H:%M" };
    let mut marks = row().w(track);
    for i in 0..count {
        let at = start + (end - start) * i / (count - 1);
        let label = text(util::stamp(at, format)).font(k.ty.small).color(k.c.text_faint);
        marks = marks.child(if i + 1 < count { label.grow(1.0) } else { label });
    }
    row().w_full().gap(8.0).child(el().w(NAME)).child(marks)
}

pub(super) fn timeline(s: &State, k: &Kit, place: Place, details: &Details) -> El {
    let stays = &details.stays;
    let (Some(start), Some(end)) =
        (stays.iter().map(|x| x.from_ms).min(), stays.iter().map(|x| x.to_ms).max())
    else {
        return no_rows(k);
    };
    let track = ((place.width)(s) - 32.0 - NAME - 16.0).max(160.0);
    let whole = (end - start).max(1) as f32;
    let span = move |from: i64, to: i64| {
        let left = ((from - start).max(0) as f32 / whole * track).min(track);
        let width = ((to - from).max(0) as f32 / whole * track).clamp(2.0, (track - left).max(2.0));
        (left, width)
    };
    let bar = |left: f32, width: f32, color: Color| {
        el().pin(Some(left), Some(3.0), None, None).size(width, 12.0).radius(3.0).fill(color)
    };
    let range = |from: i64, to: i64| {
        format!("{} \u{2013} {}", util::stamp(from, "%H:%M:%S"), util::stamp(to, "%H:%M:%S"))
    };
    let mut body = col().w_full();
    let mut worn_track = el().w(track).h(18.0);
    let mut seen: Vec<&str> = Vec::new();
    for (i, worn) in details.avatars.iter().enumerate() {
        if worn.ended_at_ms <= start || worn.started_at_ms >= end {
            continue;
        }
        let at = seen.iter().position(|id| *id == worn.avatar_id).unwrap_or_else(|| {
            seen.push(&worn.avatar_id);
            seen.len() - 1
        });
        let (from, to) = (worn.started_at_ms.max(start), worn.ended_at_ms.min(end));
        let (left, width) = span(from, to);
        let name = if worn.name.is_empty() { worn.avatar_id.clone() } else { worn.name.clone() };
        let (id, title) = (worn.avatar_id.clone(), name.clone());
        worn_track = worn_track.child(
            bar(left, width, avatar_color(k, at))
                .key(format!("lane-avatar-{i}"))
                .role("button")
                .label(name.clone())
                .help(format!("{name}\n{}", range(from, to)))
                .on_press_tx(move |s: &mut State, tx| {
                    panel::open(s, tx, place, Kind::Avatar, &id, &title);
                }),
        );
    }
    if !seen.is_empty() {
        body = body.child(
            row()
                .w_full()
                .h(18.0)
                .gap(8.0)
                .child(
                    text(i18n::display("table.previous_instances.avatars"))
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .w(NAME),
                )
                .child(worn_track),
        );
    }
    for (at, lane) in model::lanes(stays).into_iter().enumerate() {
        let id = lane.first().map_or_else(String::new, |x: &Stay| x.user_id.clone());
        let logged = lane.first().map_or("", |x| x.name.as_str());
        let name = player_name(s, details, &id, logged);
        let color = if id == s.store.me() { k.c.text_base } else { k.c.icon_faint };
        let mut line = el().w(track).h(18.0);
        for (i, stay) in lane.iter().enumerate() {
            let (left, width) = span(stay.from_ms, stay.to_ms);
            let help = format!(
                "{name}\n{}\n{}",
                range(stay.from_ms, stay.to_ms),
                util::length(stay.to_ms - stay.from_ms)
            );
            line = line.child(
                bar(left, width, color).key(format!("stay-{at}-{i}")).label(help.clone()).help(help),
            );
        }
        let title = name.clone();
        let marker = mark(s, k, &id);
        body = body.child(
            row()
                .w_full()
                .h(18.0)
                .gap(8.0)
                .items_center()
                .child(
                    row()
                        .key(format!("lane-{at}"))
                        .role("button")
                        .label(name.clone())
                        .w(NAME)
                        .gap(4.0)
                        .items_center()
                        .on_press_tx(move |s: &mut State, tx| {
                            open_player(s, tx, place, &id, &title);
                        })
                        .child(marker)
                        .child(text(name).font(k.ty.small).color(k.c.text_base).truncate()),
                )
                .child(line),
        );
    }
    let start_day = details.visit.joined_ms();
    let span_label = format!("{} \u{2013} {}", clock(start, start_day), clock(end, start_day));
    col().gap(4.0).child(axis(k, start, end, track).label(span_label)).child(
        col()
            .key("visit-timeline")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(body),
    )
}
