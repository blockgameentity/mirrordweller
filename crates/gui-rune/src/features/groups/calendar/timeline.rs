//! The month on one time line that scrolls on across its days, a lane for each
//! group.

use chrono::{DateTime, Datelike, Days, Local, Months, NaiveDate, Timelike};
use rune::{El, ScrollSpec, Tx, col, el, icon, row, spacer, text};
use rune_kit::{ButtonVariant, Kit};
use serde_json::Value;

use super::{actions, hover, load, model};
use crate::entitydialog::Kind as Entity;
use crate::features::groups::widgets::{button, icon_button, picture};
use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};

const LANE: f32 = 30.0;
const LABEL: f32 = 40.0;
const HEAD: f32 = 20.0;

/// A group's line: every event it has this month.
pub struct Line<'a> {
    pub group: String,
    pub followed: bool,
    pub events: Vec<&'a Value>,
}

/// Groups with a followed event first, then by first start and name.
#[must_use]
pub fn lines(s: &State) -> Vec<Line<'_>> {
    let calendar = &s.features.groups.calendar;
    let mut lines: Vec<Line> = Vec::new();
    for event in model::sorted(&calendar.events) {
        let group = model::group_id(event);
        if group.is_empty() || model::id(event).is_empty() || model::starts(event).is_none() {
            continue;
        }
        let followed = actions::is_following(s, event);
        match lines.iter_mut().find(|line| line.group == group) {
            Some(line) => {
                line.followed |= followed;
                line.events.push(event);
            }
            None => lines.push(Line { group: group.to_owned(), followed, events: vec![event] }),
        }
    }
    lines.sort_by_key(|line| {
        (
            !line.followed,
            line.events.first().and_then(|event| model::starts(event)),
            calendar.group_name(&line.group).to_lowercase(),
        )
    });
    lines
}

/// Where an event lies on `day`, in hours from midnight.
#[must_use]
pub fn span(day: NaiveDate, start: DateTime<Local>, end: DateTime<Local>) -> Option<(f32, f32)> {
    if start.date_naive() > day || end.date_naive() < day {
        return None;
    }
    let hours = |at: DateTime<Local>| at.hour() as f32 + at.minute() as f32 / 60.0;
    let from = if start.date_naive() < day { 0.0 } else { hours(start) };
    let to = if end.date_naive() > day { 24.0 } else { hours(end) };
    // An end at midnight does not reach into the next day.
    if to <= 0.0 && start.date_naive() < day {
        return None;
    }
    Some((from, to.max(from)))
}

/// The hour the axis starts at: just before the first event of the day, so that
/// evening events are on screen without scrolling.
#[must_use]
pub fn first_hour(day: NaiveDate, lines: &[Line]) -> u32 {
    let starts = lines.iter().flat_map(|line| &line.events).filter_map(|event| {
        span(day, model::starts(event)?, model::ends(event)?).map(|(from, _)| from as u32)
    });
    starts.min().map_or(0, |from| from.saturating_sub(1).min(16))
}

/// The first lane free from `from`, taking it until `to`.
fn lane(taken: &mut Vec<f32>, from: f32, to: f32) -> usize {
    let at = taken.iter().position(|end| *end <= from).unwrap_or_else(|| {
        taken.push(0.0);
        taken.len() - 1
    });
    taken[at] = to;
    at
}

fn color(k: &Kit, group: &str) -> rune::Color {
    let palette = [k.c.icon_accent, k.c.success.icon, k.c.warning.icon, k.c.danger.icon, k.c.icon_faint];
    let hash = group.bytes().fold(0u32, |hash, byte| hash.wrapping_mul(31).wrapping_add(u32::from(byte)));
    palette[hash as usize % palette.len()]
}

/// Where an event lies, in hours from the start of `month`, cut to the month.
#[must_use]
pub fn place(month: NaiveDate, start: DateTime<Local>, end: DateTime<Local>) -> Option<(f32, f32)> {
    let hours = |at: DateTime<Local>| {
        let days = (at.date_naive() - month).num_days() as f32;
        days * 24.0 + at.hour() as f32 + at.minute() as f32 / 60.0
    };
    let total = days_in(month) as f32 * 24.0;
    let (from, to) = (hours(start).max(0.0), hours(end).min(total));
    (from < total && to >= from && hours(end) >= 0.0).then_some((from, to))
}

fn days_in(month: NaiveDate) -> u32 {
    let next = month.checked_add_months(Months::new(1));
    next.map_or(31, |next| (next - month).num_days() as u32)
}

/// The day at the left edge of the scrolled line.
fn shown_day(s: &State) -> NaiveDate {
    let calendar = &s.features.groups.calendar;
    let day = (calendar.scroll_x + 1.0) / (24.0 * calendar.hour_width);
    let month = calendar.month();
    let day = (day.max(0.0) as u64).min(u64::from(days_in(month) - 1));
    month.checked_add_days(Days::new(day)).unwrap_or(month)
}

fn key(s: &State) -> String {
    format!("timeline-hours-{}", s.features.groups.calendar.month().format("%Y-%m"))
}

/// Scrolls so that `day` starts at the left, just before its first event.
fn go(s: &mut State, day: NaiveDate, tx: &mut Tx) {
    load::show_month(s, day);
    let first = first_hour(day, &lines(s));
    let calendar = &s.features.groups.calendar;
    let hours = (day - calendar.month()).num_days() as f32 * 24.0 + first as f32;
    let x = hours * calendar.hour_width;
    tx.scroll_to_x(key(s), x);
}

fn bar(s: &State, k: &Kit, line: &Line, event: &Value, at: (f32, f32, f32)) -> El {
    let calendar = &s.features.groups.calendar;
    let (x, y, width) = at;
    let title = model::title(event);
    let name = calendar.group_name(&line.group).to_owned();
    let mut label = title.clone();
    if actions::is_following(s, event) {
        label = format!("\u{2605} {label}");
    }
    let (group, id) = (line.group.clone(), model::id(event).to_owned());
    let hue = color(k, &line.group);
    // The name stays in sight while the start of a long event is scrolled away.
    let hidden = (calendar.scroll_x - x).clamp(0.0, (width - 72.0).max(0.0));
    let bar = row()
        .key(format!("bar-{id}"))
        .role("button")
        .label(title)
        .absolute(x, y)
        .size(width, LANE - 4.0)
        .pl(6.0 + hidden)
        .pr(6.0)
        .items_center()
        .radius(5.0)
        .clip_rounded(5.0)
        .fill(hue.alpha(0.28))
        .hover_fill(hue.alpha(0.42))
        .on_hover_change(move |s: &mut State, over, _| hover::change(s, &id, over))
        .on_press_tx(move |s: &mut State, tx| crate::shell::inspect(s, Entity::Group, &group, &name, tx))
        .child(text(label).font(k.ty.small).color(k.c.text_base).grow(1.0).w(0.0).truncate());
    if model::status(event, Local::now()) == Some(model::Status::Ended) { bar.opacity(0.5) } else { bar }
}

/// A group's lane: its bars, and the way to one when none is on screen.
fn track(s: &State, k: &Kit, line: &Line) -> (El, f32) {
    let calendar = &s.features.groups.calendar;
    let (month, hour) = (calendar.month(), calendar.hour_width);
    let (left, right) = (calendar.scroll_x, calendar.scroll_x + calendar.port.1);
    let (mut taken, mut bars, mut seen) = (Vec::new(), Vec::new(), calendar.port.1 <= 0.0);
    for event in &line.events {
        let (Some(start), Some(end)) = (model::starts(event), model::ends(event)) else {
            continue;
        };
        let Some((from, to)) = place(month, start, end) else {
            continue;
        };
        // Short events still get a bar that can be read and pressed.
        let to = to.max(from + 56.0 / hour);
        seen |= to * hour > left && from * hour < right;
        let y = lane(&mut taken, from, to) as f32 * LANE + 2.0;
        bars.push(bar(s, k, line, event, (from * hour, y, (to - from) * hour - 2.0)));
    }
    let height = taken.len().max(1) as f32 * LANE;
    let width = days_in(month) as f32 * 24.0 * hour;
    let mut track = el().key(format!("track-{}", line.group)).size(width, height).children(bars);
    // The next one to the right of what is on screen, else the last.
    let next = line
        .events
        .iter()
        .find(|event| {
            model::starts(event)
                .and_then(|at| place(month, at, at))
                .is_some_and(|(from, _)| from * hour >= left)
        })
        .or_else(|| line.events.last());
    if let Some((next, date)) = next.and_then(|next| Some((next, model::date(next)?))).filter(|_| !seen) {
        let label = i18n::display_with(
            "dialog.group_calendar.timeline.jump_to_event",
            &[("title", &model::title(next))],
        );
        let later = model::starts(next).is_some_and(|at| place(month, at, at).is_some_and(|(from, _)| from * hour >= left));
        let arrow = icon(if later { &icons::ARROW_RIGHT } else { &icons::ARROW_LEFT }, 13.0).color(k.c.icon_faint);
        let words = format!("{} \u{b7} {}", model::title(next), i18n::dates::short_day(date));
        track = track.child(
            row()
                .key(format!("jump-{}", line.group))
                .role("button")
                .label(label.clone())
                .help(label)
                .absolute(left + 4.0, 2.0)
                .h(LANE - 4.0)
                .max_w((calendar.port.1 - 8.0).clamp(80.0, 360.0))
                .px(6.0)
                .gap(6.0)
                .items_center()
                .radius(5.0)
                .hover_fill(k.c.hover)
                .on_press_tx(move |s: &mut State, tx| go(s, date, tx))
                .child(arrow)
                .child(text(words).font(k.ty.small).color(k.c.text_muted).truncate()),
        );
    }
    (track, height)
}

fn step(s: &mut State, forward: bool, tx: &mut Tx) {
    let day = shown_day(s);
    let next = if forward { day.checked_add_days(Days::new(1)) } else { day.checked_sub_days(Days::new(1)) };
    if let Some(next) = next.filter(|next| next.month() == day.month()) {
        go(s, next, tx);
    }
}

fn zoom(s: &mut State, by: f32, tx: &mut Tx) {
    let calendar = &mut s.features.groups.calendar;
    let width = (calendar.hour_width * by).clamp(24.0, 160.0);
    // The same moment stays at the left edge.
    calendar.scroll_x *= width / calendar.hour_width;
    calendar.hour_width = width;
    let x = calendar.scroll_x;
    tx.scroll_to_x(key(s), x);
}

fn nav(s: &State, k: &Kit) -> El {
    let day = shown_day(s);
    let arrow = |id: &str, icon: &'static rune::Icon, label: &str, forward: bool| {
        icon_button(k, id, icon, &i18n::display(label), move |s, tx| step(s, forward, tx))
    };
    let shown = if crate::ui::phone() { i18n::dates::short_day(day) } else { i18n::dates::full(day) };
    row()
        .w_full()
        .px(crate::ui::edge())
        .gap(8.0)
        .items_center()
        .child(button(k, "timeline-today", &i18n::display("dialog.group_calendar.today"), ButtonVariant::Neutral, |s, tx| {
            load::go_today(s);
            let today = s.features.groups.calendar.selected;
            go(s, today, tx);
        }))
        .child(arrow("timeline-previous", &icons::CHEVRON_LEFT, "dialog.group_calendar.timeline.previous_day", false))
        .child(arrow("timeline-next", &icons::CHEVRON_RIGHT, "dialog.group_calendar.timeline.next_day", true))
        .child(text(i18n::dates::capital(&shown)).font(k.ty.ui_medium).color(k.c.text_base).truncate())
        .child(spacer())
        .child(icon_button(k, "zoom-out", &icons::ZOOM_OUT, &i18n::display("dialog.group_calendar.timeline.zoom_out"), |s, tx| {
            zoom(s, 0.8, tx);
        }))
        .child(icon_button(k, "zoom-in", &icons::ZOOM_IN, &i18n::display("dialog.group_calendar.timeline.zoom_in"), |s, tx| {
            zoom(s, 1.25, tx);
        }))
}

/// The days and hours over the lanes; it stays on top while they scroll.
fn head(s: &State, k: &Kit) -> El {
    let calendar = &s.features.groups.calendar;
    let (month, hour) = (calendar.month(), calendar.hour_width);
    let every = if hour < 34.0 { 3 } else { 1 };
    let days = days_in(month);
    let mut head = el().size(days as f32 * 24.0 * hour, HEAD).fill(k.c.bg_base).sticky_top(0.0);
    // Only the hours near the screen are worth building.
    let width = if calendar.port.1 > 0.0 { calendar.port.1 } else { 2000.0 };
    let first = ((calendar.scroll_x - width) / hour).max(0.0) as u32;
    let last = (((calendar.scroll_x + 2.0 * width) / hour) as u32 + 1).min(days * 24);
    // The name of a day is wider than an hour that is drawn small.
    let crowded = |at: u32| at % 24 == 1 && hour < 60.0;
    for at in (first..last).filter(|at| at % every == 0 && !crowded(*at)) {
        let of_day = at % 24;
        let label = match (of_day, i18n::moment::hour12()) {
            (0, _) => month
                .checked_add_days(Days::new(u64::from(at / 24)))
                .map_or_else(String::new, |day| format!("{} {}", i18n::dates::weekday_short(day), day.day())),
            (_, false) => format!("{of_day:02}:00"),
            (12, true) => "12 PM".to_owned(),
            (_, true) => format!("{} {}", of_day % 12, if of_day < 12 { "AM" } else { "PM" }),
        };
        let mark = text(label).font(k.ty.small);
        let mark = if of_day == 0 { mark.color(k.c.text_base) } else { mark.color(k.c.text_faint) };
        head = head.child(mark.absolute(at as f32 * hour, 0.0));
    }
    head
}

pub fn view(s: &State, k: &Kit) -> El {
    let calendar = &s.features.groups.calendar;
    let lines = lines(s);
    let body = if lines.is_empty() {
        ui::empty(k, &icons::CALENDAR, &i18n::display("dialog.group_calendar.no_events"), "", None)
    } else {
        let mut labels = col().w(LABEL).shrink().pt(HEAD);
        let mut tracks = col()
            .key("timeline-tracks")
            .child(head(s, k))
            .on_layout(|s: &mut State, rect: [f32; 4]| {
                let calendar = &mut s.features.groups.calendar;
                calendar.scroll_x = (calendar.port.0 - rect[0]).max(0.0);
            });
        for line in &lines {
            let (track, height) = track(s, k, line);
            let name = calendar.group_name(&line.group).to_owned();
            let url = calendar.profiles.get(&line.group).and_then(|it| it["iconUrl"].as_str());
            labels = labels.child(
                row()
                    .key(format!("label-{}", line.group))
                    .label(name.clone())
                    .help(name)
                    .w(LABEL)
                    .h(height)
                    // Beside the first of its lanes.
                    .pt((LANE - 24.0) / 2.0)
                    .items_start()
                    .justify_center()
                    .child(picture(s, k, url.unwrap_or_default(), 24.0, 6.0, &icons::BOXES)),
            );
            tracks = tracks.child(track);
        }
        let selected = calendar.selected;
        let hours = col()
            .key(key(s))
            .grow(1.0)
            .w(0.0)
            .scroll_x()
            .on_layout(|s: &mut State, rect: [f32; 4]| {
                s.features.groups.calendar.port = (rect[0], rect[2]);
            })
            .on_mount(move |s: &mut State, tx| go(s, selected, tx))
            .child(tracks);
        col()
            .key("timeline")
            .w_full()
            .h(0.0)
            .grow(1.0)
            .px(12.0)
            .scroll(ScrollSpec::default())
            .child(row().w_full().items_start().child(labels).child(hours))
    };
    col().w_full().h_full().gap(8.0).child(nav(s, k)).child(body)
}
