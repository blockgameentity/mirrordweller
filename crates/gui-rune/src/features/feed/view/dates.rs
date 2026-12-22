//! The date range: a small calendar in a popover.

use chrono::{Datelike, Local, Months, NaiveDate};
use rune::{El, col, row, spacer, text};
use rune_kit::{Button, ButtonVariant, IconButton, Kit, Popover};

use super::super::control;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

#[derive(Debug, Clone, Copy, Default)]
pub struct Calendar {
    /// The first day of the month on screen.
    month: NaiveDate,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
}

impl Calendar {
    fn new(from: &str, to: &str, today: NaiveDate) -> Self {
        let parse = |day: &str| NaiveDate::parse_from_str(day, "%Y-%m-%d").ok();
        let (from, to) = (parse(from), parse(to));
        let shown = from.or(to).unwrap_or(today);
        Self { month: shown.with_day(1).unwrap_or(shown), from, to }
    }

    /// The first press starts a range, the second ends it, a third starts over.
    fn pick(&mut self, day: NaiveDate) {
        match (self.from, self.to) {
            (Some(from), None) => {
                self.to = Some(day.max(from));
                self.from = Some(day.min(from));
            }
            _ => {
                self.from = Some(day);
                self.to = None;
            }
        }
    }
}

fn iso(day: Option<NaiveDate>) -> String {
    day.map(|day| day.format("%Y-%m-%d").to_string()).unwrap_or_default()
}

pub fn button(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let feed = &s.features.feed;
    let title = i18n::display("view.feed.date_range");
    let ranged = !feed.date_from.is_empty() || !feed.date_to.is_empty();
    let label = if ranged {
        let or_open = |day: &str| if day.is_empty() { "…".to_owned() } else { day.to_owned() };
        format!("{} – {}", or_open(&feed.date_from), or_open(&feed.date_to))
    } else {
        title.clone()
    };
    let trigger = Button::new(label)
        .variant(if ranged { ButtonVariant::Neutral } else { ButtonVariant::Ghost })
        .icon(&icons::CALENDAR)
        .on_press(|s: &mut State| {
            s.ui.toggle("feed-dates");
            let feed = &mut s.features.feed;
            let today = Local::now().date_naive();
            feed.calendar = Some(Calendar::new(&feed.date_from, &feed.date_to, today));
        })
        .build(k)
        .key("feed-dates-button");
    let Some(calendar) = feed.calendar.filter(|_| s.ui.is_open("feed-dates")) else {
        return trigger;
    };
    Popover::new("feed-dates")
        .label(title)
        .trigger(trigger)
        .open(true)
        .padding(12.0)
        .child(month(k, &calendar, feed.prefs.week_starts_on))
        .on_close(|s: &mut State| s.ui.open = None)
        .build(k, layer)
}

fn step(s: &mut State, forward: bool) {
    if let Some(calendar) = &mut s.features.feed.calendar {
        let one = Months::new(1);
        let next = if forward {
            calendar.month.checked_add_months(one)
        } else {
            calendar.month.checked_sub_months(one)
        };
        calendar.month = next.unwrap_or(calendar.month);
    }
}

fn month(k: &Kit, calendar: &Calendar, week_starts_on: u32) -> El {
    let today = Local::now().date_naive();
    let arrow = |icon, key: &str, label: &str, forward: bool| {
        IconButton::new(icon)
            .label(label.to_owned())
            .help(label.to_owned())
            .on_press(move |s: &mut State| step(s, forward))
            .build(k)
            .key(key.to_owned())
    };
    let head = row()
        .w_full()
        .items_center()
        .child(arrow(
            &icons::CHEVRON_LEFT,
            "feed-month-back",
            &i18n::t("ui.feed.previous_month", "Previous month"),
            false,
        ))
        .child(spacer())
        .child(
            text(calendar.month.format("%Y-%m").to_string())
                .font(k.ty.ui_medium)
                .color(k.c.text_base),
        )
        .child(spacer())
        .child(arrow(
            &icons::CHEVRON_RIGHT,
            "feed-month-next",
            &i18n::t("ui.feed.next_month", "Next month"),
            true,
        ));
    // Sunday is 0, as the stored preference counts it.
    let first = calendar.month.weekday().num_days_from_sunday();
    let lead = (first + 7 - week_starts_on % 7) % 7;
    let names = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];
    let mut grid = col().gap(2.0).child(row().children((0..7).map(|i| {
        let day = ((week_starts_on + i) % 7) as usize;
        col().w(32.0).items_center().child(text(names[day]).font(k.ty.small).color(k.c.text_faint))
    })));
    let days = calendar
        .month
        .checked_add_months(Months::new(1))
        .map_or(31, |next| (next - calendar.month).num_days() as u32);
    for week in 0..6 {
        let mut line = row();
        for weekday in 0..7 {
            let index = week * 7 + weekday;
            let date = (index >= lead && index - lead < days)
                .then(|| calendar.month.with_day(index - lead + 1))
                .flatten();
            line = line.child(match date {
                Some(date) => day_cell(k, calendar, date, date > today),
                None => rune::el().size(32.0, 28.0),
            });
        }
        grid = grid.child(line);
    }
    let range = format!(
        "{} – {}",
        if calendar.from.is_some() { iso(calendar.from) } else { "…".to_owned() },
        if calendar.to.is_some() { iso(calendar.to) } else { "…".to_owned() },
    );
    let foot = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(text(range).font(k.ty.small).color(k.c.text_muted))
        .child(spacer())
        .child(
            Button::new(i18n::display("common.actions.clear"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut State| {
                    s.ui.open = None;
                    control::set_dates(s, String::new(), String::new());
                })
                .build(k)
                .key("feed-dates-clear"),
        )
        .child(
            Button::new(i18n::display("common.actions.confirm"))
                .variant(ButtonVariant::Neutral)
                .on_press(|s: &mut State| {
                    s.ui.open = None;
                    if let Some(calendar) = s.features.feed.calendar {
                        control::set_dates(s, iso(calendar.from), iso(calendar.to));
                    }
                })
                .build(k)
                .key("feed-dates-apply"),
        );
    col().w(224.0).gap(8.0).child(head).child(grid).child(foot)
}

fn day_cell(k: &Kit, calendar: &Calendar, date: NaiveDate, future: bool) -> El {
    let end = calendar.from == Some(date) || calendar.to == Some(date);
    let inside = matches!((calendar.from, calendar.to), (Some(a), Some(b)) if a < date && date < b);
    let fill = if end {
        k.c.surface_raised
    } else if inside {
        k.c.hover
    } else {
        rune::Color::TRANSPARENT
    };
    let color = if future {
        k.c.text_faint
    } else if end {
        k.c.text_accent
    } else {
        k.c.text_base
    };
    let cell = col()
        .key(format!("feed-day-{date}"))
        .size(32.0, 28.0)
        .center()
        .radius(6.0)
        .fill(fill)
        .child(text(date.day().to_string()).font(k.ty.small).color(color));
    if future {
        return cell;
    }
    cell.role("button").label(date.to_string()).hover_fill(k.c.hover).on_press(
        move |s: &mut State| {
            if let Some(calendar) = &mut s.features.feed.calendar {
                calendar.pick(date);
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_presses_make_a_range_in_either_order() {
        let day = |d| NaiveDate::from_ymd_opt(2026, 3, d).unwrap_or_default();
        let mut calendar = Calendar::default();
        calendar.pick(day(9));
        calendar.pick(day(2));
        assert_eq!((calendar.from, calendar.to), (Some(day(2)), Some(day(9))));
        calendar.pick(day(5));
        assert_eq!((calendar.from, calendar.to), (Some(day(5)), None));
    }
}
