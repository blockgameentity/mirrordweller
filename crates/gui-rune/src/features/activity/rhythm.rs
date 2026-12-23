//! When in the day: a strip of hours, and the week as a heatmap.

use rune::{col, el, row, spacer, text, Color, El};
use rune_kit::Kit;

use super::model::{hour_label, hours_unit, weekday_name};
use super::{parts, stats};
use crate::i18n;
use crate::state::State;

const HEATMAP: &str = "activity-heatmap";

/// Strength of the accent for a share of the busiest, in five steps.
fn step(value: f64, peak: f64) -> usize {
    if value <= 0.0 || peak <= 0.0 {
        return 0;
    }
    ((value / peak * 5.0).floor() as usize).min(4) + 1
}

fn tint(k: &Kit, step: usize) -> Color {
    if step == 0 {
        return k.c.surface_raised;
    }
    Color { a: 0.2 * step as f32, ..k.c.icon_accent }
}

fn strip(s: &State, k: &Kit, buckets: &[f64]) -> El {
    let totals = stats::hour_totals(buckets);
    let peak = totals.iter().copied().fold(0.0, f64::max);
    let all: f64 = totals.iter().sum();
    let hour12 = s.features.activity.prefs.hour12;
    let bars = row().w_full().h(48.0).gap(2.0).items_end().children(totals.iter().enumerate().map(
        |(hour, value)| {
            let share = if all > 0.0 { (value / all * 100.0).round() } else { 0.0 };
            let words = format!(
                "{} · {share:.0}% · {}",
                hour_label(hour, hour12),
                hours_unit(value.round() as i64)
            );
            let tall = if peak > 0.0 { (value / peak) as f32 * 48.0 } else { 0.0 };
            col()
                .key(format!("activity-hour-{hour}"))
                .grow(1.0)
                .w(0.0)
                .h(48.0)
                .justify_end()
                .label(words.clone())
                .help(words)
                .hover_fill(k.c.hover)
                .child(el().w_full().h(tall.max(2.0)).radius(2.0).fill(tint(k, step(*value, peak))))
        },
    ));
    let mark = |hour: usize| {
        text(hour_label(hour, hour12)).font(k.ty.small).color(k.c.text_faint)
    };
    col()
        .w_full()
        .gap(4.0)
        .child(bars)
        .child(
            row()
                .w_full()
                .child(mark(0))
                .child(spacer())
                .child(mark(6))
                .child(spacer())
                .child(mark(12))
                .child(spacer())
                .child(mark(18))
                .child(spacer())
                .child(mark(23)),
        )
}

/// Seven days of 24 cells. A busier hour draws a larger and stronger square.
fn heatmap(s: &State, k: &Kit, buckets: &[f64]) -> El {
    let prefs = &s.features.activity.prefs;
    let ranks = stats::normalized(buckets);
    let unit = i18n::display("view.activity.unit.minutes");
    let rows = (0..7).map(|index| {
        let day = (usize::from(prefs.week_start) + index) % 7;
        let name = weekday_name(day);
        let cells = (0..24).map(|hour| {
            let slot = day * 24 + hour;
            let minutes = buckets.get(slot).copied().unwrap_or(0.0);
            let level = step(ranks.get(slot).copied().unwrap_or(0.0), 1.0);
            let side = if level == 0 { 3.0 } else { 4.0 + 2.0 * level as f32 };
            let words = format!(
                "{name} {} · {} {unit}",
                hour_label(hour, prefs.hour12),
                minutes.round()
            );
            el().key(format!("activity-heat-{slot}"))
                .grow(1.0)
                .w(0.0)
                .h(16.0)
                .center()
                .label(words.clone())
                .help(words)
                .hover_fill(k.c.hover)
                .child(el().size(side, side).radius(2.0).fill(tint(k, level)))
        });
        row()
            .w_full()
            .items_center()
            .child(text(name.clone()).font(k.ty.small).color(k.c.text_muted).w(34.0))
            .children(cells)
    });
    let marks = row().w_full().pl(34.0).children((0..4).map(|quarter| {
        text(hour_label(quarter * 6, prefs.hour12))
            .font(k.ty.small)
            .color(k.c.text_faint)
            .grow(1.0)
            .w(0.0)
    }));
    let grid = col().key("activity-heatmap-grid").w_full().gap(2.0).children(rows).child(marks);
    let Some(peak) = stats::peak_hour(buckets) else { return grid };
    let peak = hour_label(peak, prefs.hour12);
    grid.label(i18n::display_with("view.activity.chart.heatmap_summary", &[("peak", &peak)]))
}

pub fn card(s: &State, k: &Kit) -> Option<El> {
    let buckets = &s.features.activity.heatmap;
    let peak = stats::peak_hour(buckets)?;
    let prefs = &s.features.activity.prefs;
    let late = stats::late_night_percent(buckets);
    let title = i18n::display("view.activity.section.when_you_play");
    let mut card = parts::card(k, "activity-rhythm", &title, None).child(
        text(hour_label(peak, prefs.hour12))
            .font(rune::TextStyle::new(28.0, 650.0))
            .color(k.c.text_base),
    );
    if late > 0 {
        card = card.child(parts::caption(
            k,
            i18n::display_with(
                "view.activity.rhythm.late_night_share",
                &[("percent", &late.to_string())],
            ),
        ));
    }
    let open = s.features.activity.expanded.contains(HEATMAP);
    card = card.child(strip(s, k, buckets)).child(parts::disclosure(
        k,
        HEATMAP,
        &i18n::display("view.activity.rhythm.open_heatmap"),
        open,
    ));
    if open {
        card = card.child(heatmap(s, k, buckets));
    }
    Some(card)
}
