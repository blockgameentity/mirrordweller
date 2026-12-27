//! The month grid and the events of the selected day.

use chrono::{Datelike, Days, NaiveDate};
use rune::{El, ScrollSpec, col, el, row, text};
use rune_kit::Kit;
use serde_json::Value;

use super::card::{self, Place};
use super::{actions, load, model, today};
use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};

const DOTS: usize = 3;

/// The days of the grid, in whole weeks starting on `week_start` (0 is Sunday).
#[must_use]
pub fn grid(month: NaiveDate, week_start: u32) -> Vec<NaiveDate> {
    let lead = (month.weekday().num_days_from_sunday() + 7 - week_start % 7) % 7;
    let Some(first) = month.checked_sub_days(Days::new(u64::from(lead))) else {
        return Vec::new();
    };
    let mut days: Vec<NaiveDate> = first.iter_days().take(42).collect();
    while days.len() > 7 && days[days.len() - 7].month() != month.month() {
        days.truncate(days.len() - 7);
    }
    days
}

fn count_label(events: usize, followed: usize) -> String {
    let mut label = i18n::display_with(
        "dialog.group_calendar.events_count_short",
        &[("count", &events.to_string())],
    );
    if followed > 0 {
        let more = i18n::display_with(
            "dialog.group_calendar.following_count_short",
            &[("count", &followed.to_string())],
        );
        label = format!("{label}, {more}");
    }
    label
}

fn dots(k: &Kit, followed: &[bool]) -> El {
    let mut line = row().h(8.0).gap(3.0).items_center().justify_center();
    for on in followed.iter().take(DOTS) {
        let color = if *on { k.c.icon_accent } else { k.c.icon_faint };
        line = line.child(el().size(5.0, 5.0).radius(3.0).fill(color));
    }
    if followed.len() > DOTS {
        let rest = format!("+{}", followed.len() - DOTS);
        line = line.child(text(rest).font(k.ty.small).color(k.c.text_faint));
    }
    line
}

fn day_cell(s: &State, k: &Kit, day: NaiveDate) -> El {
    let calendar = &s.features.groups.calendar;
    // Followed events come first so their dots are never cut off.
    let mut followed: Vec<bool> = model::on_day(&calendar.events, day)
        .iter()
        .map(|event| actions::is_following(s, event))
        .collect();
    followed.sort_by_key(|on| !on);
    let inside = day.month() == calendar.selected.month();
    let chosen = day == calendar.selected;
    let color = if inside { k.c.text_base } else { k.c.text_faint };
    let mut number = text(day.day().to_string()).font(k.ty.ui).color(color);
    if day == today() {
        number = number.color(k.c.text_accent);
    }
    let label = format!(
        "{}, {}",
        i18n::dates::full_no_year(day),
        count_label(followed.len(), followed.iter().filter(|on| **on).count())
    );
    let mut cell = col()
        .key(format!("day-{day}"))
        .role("button")
        .label(label)
        .grow(1.0)
        .w(0.0)
        .h(40.0)
        .gap(2.0)
        .items_center()
        .justify_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .checked(chosen)
        .on_press_tx(move |s: &mut State, _| load::show_month(s, day))
        .child(number)
        .child(dots(k, &followed));
    if chosen {
        cell = cell.fill(k.c.surface_raised);
    }
    cell
}

fn weeks(s: &State, k: &Kit) -> El {
    let calendar = &s.features.groups.calendar;
    let days = grid(calendar.month(), calendar.week_start);
    let mut head = row().w_full().gap(2.0);
    for day in days.iter().take(7) {
        let name = text(crate::ui::date_range::weekday_names()[day.weekday().num_days_from_sunday() as usize].clone()).font(k.ty.small).color(k.c.text_faint);
        head = head.child(row().grow(1.0).w(0.0).justify_center().child(name));
    }
    // Alone on its line it takes all of it.
    let alone = crate::shell::page_width(s) < 280.0 + 16.0 + 360.0 + 24.0;
    let mut body = col().key("month-grid").gap(2.0).child(head);
    body = if alone { body.w_full() } else { body.w(280.0) };
    for (at, week) in days.chunks(7).enumerate() {
        let cells = week.iter().map(|day| day_cell(s, k, *day));
        body = body.child(row().key(format!("week-{at}")).w_full().gap(2.0).children(cells));
    }
    body
}

fn day_events(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let calendar = &s.features.groups.calendar;
    let day = calendar.selected;
    let events: Vec<&Value> = model::on_day(&calendar.events, day);
    let followed = events.iter().filter(|event| actions::is_following(s, event)).count();
    let head = row()
        .w_full()
        .px(8.0)
        .gap(10.0)
        .items_center()
        .child(text(i18n::dates::capital(&i18n::dates::full_no_year(day))).font(k.ty.ui_medium).color(k.c.text_base))
        .child(text(count_label(events.len(), followed)).font(k.ty.small).color(k.c.text_muted));
    let mut list = col().key("day-events").w_full();
    for event in &events {
        list = list.child(card::series(s, k, layer, model::id(event), &[event], Place::Day));
    }
    if events.is_empty() {
        let title = i18n::display("dialog.group_calendar.no_events");
        list = list.child(ui::empty(k, &icons::CALENDAR, &title, "", None));
    }
    col().grow(1.0).min_w(360.0).gap(8.0).child(head).child(list)
}

/// The day sits beside the grid, or under it where there is no room.
pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let body = row()
        .w_full()
        .px(12.0)
        .pb(12.0)
        .gap(16.0)
        .items_start()
        .flex_wrap()
        .child(weeks(s, k))
        .child(day_events(s, k, layer));
    col().key("month-view").w_full().h_full().scroll(ScrollSpec::default()).child(body)
}
