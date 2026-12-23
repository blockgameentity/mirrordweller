//! Total time: the headline, a few facts and the bars by day or week.

use rune::{col, el, row, spacer, text, El, Tx};
use rune_kit::Kit;
use vrcx_0_contracts::activity_page::{ActivityPageView, ActivitySeriesBucket, ActivitySeriesPoint};

use super::model::{hours, hours_unit, short_date};
use super::{control, parts};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

const PLOT: f32 = 150.0;

fn previous(k: &Kit, view: &ActivityPageView) -> El {
    let days = view.range_days.to_string();
    if !view.previous.has_data {
        return parts::caption(k, i18n::display_with("view.activity.previous.none", &[("days", &days)]));
    }
    let (now, before) = (view.summary.total_minutes, view.previous.total_minutes);
    let (mark, word) = match now.cmp(&before) {
        std::cmp::Ordering::Greater => (&icons::ARROW_UP, "view.activity.previous.more"),
        std::cmp::Ordering::Less => (&icons::ARROW_DOWN, "view.activity.previous.less"),
        std::cmp::Ordering::Equal => (&icons::ARROW_UP_DOWN, "view.activity.previous.same"),
    };
    let summary = i18n::display_with(
        "view.activity.previous.summary",
        &[
            ("days", &days),
            ("hours", &hours_unit(before)),
            ("activeDays", &view.previous.active_days.to_string()),
        ],
    );
    row()
        .gap(4.0)
        .items_center()
        .label(i18n::display(word))
        .help(i18n::display(word))
        .child(rune::icon(mark, 13.0).color(k.c.icon_muted))
        .child(text(summary).font(k.ty.small).color(k.c.text_muted))
}

fn fact(k: &Kit, value: String, label: String) -> El {
    col()
        .gap(2.0)
        .child(text(value).font(rune::TextStyle::new(17.0, 600.0)).color(k.c.text_base))
        .child(text(label).font(k.ty.small).color(k.c.text_muted))
}

/// The next round number of hours above `minutes`, in minutes.
pub fn ceiling(minutes: i64) -> i64 {
    let hours = (minutes.max(1) + 59) / 60;
    let step = [1, 2, 4, 6, 8, 10, 12, 16, 20, 24, 30, 40, 50, 60, 80, 100, 120, 160]
        .into_iter()
        .find(|step| *step >= hours)
        .unwrap_or_else(|| (hours + 49) / 50 * 50);
    step * 60
}

fn point_text(point: &ActivitySeriesPoint, iso: bool) -> String {
    let start = short_date(&point.start_date, iso);
    let range = if point.start_date == point.end_date {
        start
    } else {
        format!("{start}–{}", short_date(&point.end_date, iso))
    };
    format!("{range} · {}", hours_unit(point.minutes))
}

/// The chart in a sentence, for who cannot see it.
fn series_summary(points: &[ActivitySeriesPoint], label: &str, iso: bool) -> String {
    let (Some(first), Some(last)) = (points.first(), points.last()) else { return label.to_owned() };
    let mut peak = first;
    for point in points {
        if point.minutes > peak.minutes {
            peak = point;
        }
    }
    let span = if peak.start_date == peak.end_date {
        short_date(&peak.start_date, iso)
    } else {
        format!("{}–{}", short_date(&peak.start_date, iso), short_date(&peak.end_date, iso))
    };
    i18n::display_with(
        "view.activity.chart.series_summary",
        &[
            ("label", label),
            ("from", &short_date(&first.start_date, iso)),
            ("to", &short_date(&last.end_date, iso)),
            ("total", &hours_unit(points.iter().map(|p| p.minutes).sum())),
            ("peak", &span),
            ("peakHours", &hours_unit(peak.minutes)),
        ],
    )
}

fn chart(s: &State, k: &Kit, view: &ActivityPageView, title: &str) -> El {
    let iso = s.features.activity.prefs.iso_dates;
    let points = &view.series.points;
    let most = points.iter().map(|p| p.minutes).max().unwrap_or(0);
    let top = ceiling(most);
    let unit = i18n::display("view.activity.unit.hours");
    let tick = |minutes: i64| {
        let value = minutes as f64 / 60.0;
        let shown = if value.fract() == 0.0 { format!("{value:.0}") } else { format!("{value:.1}") };
        text(format!("{shown}{unit}")).font(k.ty.small).color(k.c.text_faint)
    };
    let axis = col()
        .w(36.0)
        .h(PLOT + 14.0)
        .justify_between()
        .items_end()
        .child(tick(top))
        .child(tick(top / 2))
        .child(tick(0));
    let line = |y: f32| el().absolute(0.0, y).w_full().h(1.0).fill(k.c.border_muted);
    let gap = if points.len() > 60 { 1.0 } else { 3.0 };
    let bars = row().w_full().h(PLOT).gap(gap).items_end().children(points.iter().map(|point| {
        let tall = (point.minutes as f32 / top as f32 * PLOT).clamp(0.0, PLOT);
        let words = point_text(point, iso);
        let (from, to) = (point.start_date.clone(), point.end_date.clone());
        let mut column = col()
            .key(format!("activity-bar-{}", point.start_date))
            .grow(1.0)
            .w(0.0)
            .h(PLOT)
            .justify_end()
            .items_center()
            .label(words.clone())
            .help(words)
            .hover_fill(k.c.hover);
        if point.minutes > 0 {
            column = column
                .role("button")
                .on_press_tx(move |s: &mut State, _tx: &mut Tx| control::open_days(s, &from, &to))
                .child(el().w_full().max_w(18.0).h(tall.max(2.0)).radius(2.0).fill(k.c.icon_accent));
        } else {
            column = column.child(el().w_full().max_w(18.0).h(1.0).fill(k.c.border_strong));
        }
        column
    }));
    let plot = col()
        .grow(1.0)
        .w(0.0)
        .pt(7.0)
        .child(line(7.0))
        .child(line(7.0 + PLOT / 2.0))
        .child(line(7.0 + PLOT))
        .child(bars);
    let label = |point: Option<&ActivitySeriesPoint>| {
        let words = point.map_or_else(String::new, |p| short_date(&p.start_date, iso));
        text(words).font(k.ty.small).color(k.c.text_faint)
    };
    let mut dates = row().w_full().pl(44.0).child(label(points.first())).child(spacer());
    if points.len() > 4 {
        dates = dates.child(label(points.get(points.len() / 2))).child(spacer());
    }
    if points.len() > 1 {
        dates = dates.child(label(points.last()));
    }
    col()
        .key("activity-series")
        .label(series_summary(points, title, iso))
        .w_full()
        .gap(4.0)
        .child(row().w_full().gap(8.0).items_start().child(axis).child(plot))
        .child(dates)
}

pub fn card(s: &State, k: &Kit, view: &ActivityPageView) -> El {
    let summary = &view.summary;
    let per_day = if summary.window_days > 0 {
        (summary.total_minutes as f64 / summary.window_days as f64).round() as i64
    } else {
        0
    };
    let mut facts = row()
        .gap(24.0)
        .flex_wrap()
        .child(fact(k, hours_unit(per_day), i18n::display("view.activity.hero.per_day")))
        .child(fact(
            k,
            summary.session_count.to_string(),
            i18n::display("view.activity.hero.sessions"),
        ));
    if summary.longest_session_minutes > 0 {
        facts = facts.child(fact(
            k,
            hours_unit(summary.longest_session_minutes),
            i18n::display("view.activity.hero.longest"),
        ));
    }
    let unit = i18n::display("view.activity.unit.hours");
    let mut total = col()
        .gap(4.0)
        .child(parts::headline(k, &hours(summary.total_minutes), &unit));
    if view.range_days > 0 {
        total = total.child(previous(k, view));
    }
    let head = row()
        .w_full()
        .gap(24.0)
        .flex_wrap()
        .items_end()
        .justify_between()
        .child(total)
        .child(facts);
    let by = if view.series.bucket == ActivitySeriesBucket::Week {
        "view.activity.section.weekly_time"
    } else {
        "view.activity.section.daily_time"
    };
    let mut card = parts::card(k, "activity-time", &i18n::display("view.activity.stat.total_time"), None)
        .child(head);
    if !view.series.points.is_empty() {
        card = card
            .child(text(i18n::display(by)).font(k.ty.small).color(k.c.text_muted))
            .child(chart(s, k, view, &i18n::display(by)));
    }
    card
}
