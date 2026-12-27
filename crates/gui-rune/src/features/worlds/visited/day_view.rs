//! Day mode: stepping through days and the chart of one.

use std::collections::HashSet;

use rune::{Color, El, ScrollSpec, col, el, row, spacer, text};
use rune_kit::{
    Button, ButtonVariant, IconButton, IconButtonVariant, Kit, Popover, Slider, Spinner, Switch,
};

use super::super::{dates, util};
use super::day::{self, Bar};
use super::model::Visit;
use super::{host, set_day};
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;

const NAME: f32 = 150.0;
const TIME: f32 = 70.0;

pub fn controls(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let day = &s.features.worlds.visited.day;
    let selected = day.selected;
    let earlier = selected.and_then(|at| day.days.iter().copied().find(|d| *d < at));
    let later = selected.and_then(|at| day.days.iter().copied().rev().find(|d| *d > at));
    let step = |picture, name: &str, key: &str, to: Option<chrono::NaiveDate>| {
        let label = i18n::display(key);
        IconButton::new(picture)
            .variant(IconButtonVariant::GhostMuted)
            .label(label.clone())
            .help(label)
            .disabled(to.is_none())
            .on_press(move |s: &mut State| {
                if let Some(to) = to {
                    set_day(s, to);
                }
            })
            .build(k)
            .key(format!("visited-{name}"))
    };
    let label = selected.map_or_else(
        || i18n::display("view.instance_history.label.date_range"),
        |day| {
            let words = if crate::ui::phone() { i18n::dates::short_day(day) } else { i18n::dates::full(day) };
            i18n::dates::capital(&words)
        },
    );
    let trigger = Button::new(label)
        .icon(&icons::CALENDAR)
        .variant(ButtonVariant::Neutral)
        .disabled(day.load == Load::Loading)
        .on_press(|s: &mut State| s.ui.toggle("visited-day"))
        .build(k)
        .key("visited-day-button");
    let date = if s.ui.is_open("visited-day") {
        let days: HashSet<chrono::NaiveDate> = day.days.iter().copied().collect();
        let month = dates::grid(
            k,
            "visited-day",
            day.month,
            s.features.worlds.prefs.week_starts_on,
            move |date| dates::Day {
                chosen: selected == Some(date),
                inside: false,
                dot: days.contains(&date),
                cursor: false,
            },
            |s: &mut State, forward| {
                let day = &mut s.features.worlds.visited.day;
                day.month = dates::shift(day.month, forward);
            },
            |s: &mut State, date, _tx| set_day(s, date),
        );
        Popover::new("visited-day")
            .label(i18n::display("view.instance_history.label.date_range"))
            .trigger(trigger)
            .open(true)
            .padding(12.0)
            .child(month)
            .on_close(|s: &mut State| s.ui.open = None)
            .build(k, layer)
    } else {
        trigger
    };
    // The arrows stand on either side of what they change.
    row()
        .key("visited-day-steps")
        .gap(2.0)
        .items_center()
        .child(step(&icons::CHEVRON_LEFT, "day-back", "view.charts.instance_activity.previous_day", earlier))
        .child(date)
        .child(step(&icons::CHEVRON_RIGHT, "day-next", "view.charts.instance_activity.next_day", later))
}

fn settings(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let set = s.features.worlds.visited.day.settings;
    let title = i18n::display("view.charts.instance_activity.settings.header");
    let trigger = IconButton::new(&icons::SETTINGS)
        .variant(IconButtonVariant::GhostMuted)
        .label(title.clone())
        .help(title.clone())
        .on_press(|s: &mut State| s.ui.toggle("visited-chart"))
        .build(k)
        .key("visited-chart-button");
    if !s.ui.is_open("visited-chart") {
        return trigger;
    }
    let width = Slider::new("visited-bar-width", set.bar_width)
        .range(1.0..=50.0)
        .step(1.0)
        .width(140.0)
        .label(i18n::display("view.charts.instance_activity.settings.bar_width"))
        .on_change(host::set_bar_width)
        .build(&crate::ui::bright_knobs(k));
    let switch = |key: &'static str, label: &str, on: bool| {
        Switch::new(on)
            .label(i18n::display(label))
            .on_toggle(move |s: &mut State| host::set_switch(s, key, !on))
            .build(k)
            .key(key)
    };
    let body = col()
        .w(260.0)
        .gap(10.0)
        .child(width)
        .child(switch(
            day::SOLO_KEY,
            "view.charts.instance_activity.settings.show_solo_instance",
            set.solo,
        ))
        .child(switch(
            day::NO_FRIEND_KEY,
            "view.charts.instance_activity.settings.show_no_friend_instance",
            set.no_friend,
        ));
    Popover::new("visited-chart")
        .label(title)
        .trigger(trigger)
        .open(true)
        .padding(12.0)
        .child(body)
        .on_close(|s: &mut State| s.ui.open = None)
        .build(k, layer)
}

/// The visit a bar stands for: the same place, arrived closest to then.
fn visit_of(rows: &[Visit], location: &str, joined_ms: i64) -> Option<Visit> {
    rows.iter()
        .filter(|row| row.location == location)
        .min_by_key(|row| (row.left_ms() - row.time - joined_ms).abs())
        .cloned()
}

fn online_time(bars: &[Bar]) -> i64 {
    bars.iter().map(|bar| bar.shown_ms).sum()
}

pub fn chart(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let page = &s.features.worlds.visited;
    let day = &page.day;
    let target = page.target(s.store.me());
    let all = day
        .selected
        .map_or_else(Vec::new, |date| day::bars(&day.rows, date, &target, &day.worlds));
    let total = online_time(&all);
    let collapsed = day.settings.collapsed;
    let toggle = i18n::display(if collapsed {
        "view.instance_history.day.expand_chart"
    } else {
        "view.instance_history.day.collapse_chart"
    });
    let head = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            text(i18n::display("view.charts.instance_activity.online_time"))
                .font(k.ty.ui)
                .color(k.c.text_muted),
        )
        .child(text(util::length(total)).font(k.ty.ui_medium).color(k.c.text_base))
        .child(spacer())
        .child(settings(s, k, layer))
        .child(
            IconButton::new(if collapsed { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_UP })
                .variant(IconButtonVariant::GhostMuted)
                .label(toggle.clone())
                .help(toggle)
                .on_press(move |s: &mut State| {
                    host::set_switch(s, day::COLLAPSED_KEY, !collapsed);
                })
                .build(k)
                .key("visited-collapse"),
        );
    let mut body = col().w_full().px(crate::ui::edge()).pb(8.0).gap(4.0).child(head);
    let failed = match &day.days_load {
        Load::Failed(error) => Some(error.clone()),
        _ => match &day.load {
            Load::Failed(error) => Some(error.clone()),
            _ => None,
        },
    };
    if let Some(error) = failed {
        return body.child(text(error).font(k.ty.ui).color(k.c.danger.fg).wrap());
    }
    if collapsed {
        return body;
    }
    if day.load == Load::Loading || day.days_load == Load::Loading {
        return body.child(col().w_full().h(96.0).center().child(Spinner::new().build(k)));
    }
    let Some(date) = day.selected else { return body.child(nothing(k)) };
    let friends: HashSet<String> = s
        .store
        .roster
        .friends
        .keys()
        .filter(|id| **id != target)
        .cloned()
        .chain(
            s.store
                .roster
                .friends
                .keys()
                .filter(|id| s.store.favorites.is_friend_favorite(id))
                .cloned(),
        )
        .collect();
    let bars = day::visible(all, &day.rows, &target, &friends, day.settings);
    if bars.is_empty() {
        return body.child(nothing(k));
    }
    let track = (page.width - 40.0 - NAME - TIME - 16.0).max(120.0);
    let (from, to, tick) = day::axis(&bars, date);
    let span = (to - from).max(1) as f32;
    let at = |ms: i64| ((ms - from) as f32 / span * track).clamp(0.0, track);
    let mut axis = el().w(track).h(16.0);
    let room = if crate::i18n::moment::hour12() { 68.0 } else { 44.0 };
    let mut free = 0.0;
    let mut mark = from;
    while mark <= to {
        // The last label would run off the end, so it sits back from it.
        let left = at(mark).min(track - 40.0);
        // Hours that would run into the one before are left out.
        if left >= free {
            free = left + room;
            axis = axis.child(
                text(util::clock(mark))
                    .font(k.ty.small)
                    .color(k.c.text_faint)
                    .pin(Some(left), Some(0.0), None, None),
            );
        }
        mark += tick;
    }
    let thick = (day.settings.bar_width / 50.0 * 20.0).clamp(2.0, 20.0);
    let height = thick.max(18.0) + 4.0;
    let selected = page.details.as_ref().map(|d| d.visit.clone());
    let mut list = col().w_full();
    for (i, bar) in bars.iter().enumerate() {
        let parsed = parse_location(&bar.location);
        let name = if bar.world_name.is_empty() {
            i18n::display("dashboard.widget.unknown_world")
        } else {
            bar.world_name.clone()
        };
        let help = format!(
            "{name}\n#{} {}\n{} \u{2013} {}\n{}: {}",
            parsed.instance_name,
            crate::accesstype::name(&parsed.access_type_name),
            util::clock_seconds(bar.joined_ms),
            util::clock_seconds(bar.left_ms),
            i18n::display("view.charts.instance_activity.online_time"),
            util::length(bar.shown_ms)
        );
        let visit = visit_of(&page.rows, &bar.location, bar.joined_ms);
        let on = visit.is_some() && selected.as_ref().is_some_and(|sel| {
            visit.as_ref().is_some_and(|v| v.same(sel))
        });
        let width = (bar.shown_ms as f32 / span * track).max(2.0);
        let mut line = row()
            .key(format!("activity-{i}"))
            .role("button")
            .label(name.clone())
            .help(help)
            .w_full()
            .h(height)
            .gap(8.0)
            .items_center()
            .hover_fill(k.c.hover)
            .child(text(name).font(k.ty.small).color(k.c.text_base).w(NAME).truncate())
            .child(
                el().w(track).h(thick).child(
                    el()
                        .key(format!("activity-bar-{i}"))
                        .pin(Some(at(bar.from_ms)), Some(0.0), None, None)
                        .size(width, thick)
                        .radius(3.0)
                        .fill(if on { k.c.icon_accent } else { k.c.icon_faint })
                        .border(1.0, Color::TRANSPARENT),
                ),
            )
            .child(text(util::length(bar.shown_ms)).font(k.ty.small).color(k.c.text_muted).w(TIME));
        if let Some(visit) = visit {
            line = line.on_press(move |s: &mut State| super::show(s, visit.clone()));
        }
        list = list.child(line);
    }
    // A busy day takes up to two fifths of the window; what is left fades out at the edge.
    let most = (crate::shell::window_height(s) * 0.4).clamp(180.0, 480.0);
    let shown = (bars.len() as f32 * height).min(most);
    body = body
        .child(row().gap(8.0).child(el().w(NAME)).child(axis))
        .child(col().key("activity-chart").w_full().h(shown).scroll(ScrollSpec::default()).scroll_edge_fade(24.0).child(list));
    body
}

fn nothing(k: &Kit) -> El {
    text(i18n::display("view.charts.empty.no_instance_activity_on_this_day"))
        .font(k.ty.ui)
        .color(k.c.text_muted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_picks_the_visit_that_started_closest_to_it() {
        let visit = |at: &str, time: i64| Visit {
            location: "wrld_a:1".to_owned(),
            created_at: at.to_owned(),
            last_ts: util::ms(at),
            time,
            ..Visit::default()
        };
        let rows = [visit("2026-03-05T10:00:00Z", 60_000), visit("2026-03-05T12:00:00Z", 60_000)];
        let joined = util::ms("2026-03-05T11:58:00Z");
        assert_eq!(visit_of(&rows, "wrld_a:1", joined), Some(rows[1].clone()));
        assert_eq!(visit_of(&rows, "wrld_b:1", joined), None);
        assert_eq!(super::super::model::days(&rows).len(), 1);
    }
}
