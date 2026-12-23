//! A stretch of days, picked on a small calendar in a popover.

use chrono::{Datelike, Local, Months, NaiveDate};
use rune::{col, row, spacer, text, El};
use rune_kit::{Button, ButtonVariant, IconButton, Kit, Popover};

use super::{control, model};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Overview,
    Journey,
}

impl Target {
    fn key(self) -> &'static str {
        match self {
            Self::Overview => "activity-dates",
            Self::Journey => "activity-journey-dates",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Picker {
    /// The first day of the month on screen.
    pub month: NaiveDate,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
}

impl Picker {
    pub fn new(range: Option<(NaiveDate, NaiveDate)>, today: NaiveDate) -> Self {
        let shown = range.map_or(today, |(from, _)| from);
        Self {
            month: shown.with_day(1).unwrap_or(shown),
            from: range.map(|r| r.0),
            to: range.map(|r| r.1),
        }
    }

    /// The first press starts a range, the second ends it, a third starts over.
    pub fn pick(&mut self, day: NaiveDate) {
        match (self.from, self.to) {
            (Some(from), None) => {
                self.from = Some(day.min(from));
                self.to = Some(day.max(from));
            }
            _ => {
                self.from = Some(day);
                self.to = None;
            }
        }
    }

    /// One picked day is a range of one day.
    pub fn range(&self) -> Option<(NaiveDate, NaiveDate)> {
        let from = self.from?;
        Some((from, self.to.unwrap_or(from)))
    }

    fn step(&mut self, forward: bool) {
        let one = Months::new(1);
        let next = if forward {
            self.month.checked_add_months(one)
        } else {
            self.month.checked_sub_months(one)
        };
        self.month = next.unwrap_or(self.month);
    }
}

fn date_text(day: NaiveDate, iso: bool) -> String {
    let format = if iso { "%Y-%m-%d" } else { "%-d %b %Y" };
    day.format(format).to_string()
}

fn apply(s: &mut State, target: Target, range: Option<(NaiveDate, NaiveDate)>) {
    s.ui.open = None;
    s.features.activity.picker = None;
    match target {
        Target::Overview => control::set_custom(s, range),
        Target::Journey => control::set_journey_range(s, range),
    }
}

pub fn button(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    target: Target,
    current: Option<(NaiveDate, NaiveDate)>,
    placeholder: String,
) -> El {
    let prefs = &s.features.activity.prefs;
    let label = match current {
        Some((from, to)) if from == to => date_text(from, prefs.iso_dates),
        Some((from, to)) => {
            format!("{} – {}", date_text(from, prefs.iso_dates), date_text(to, prefs.iso_dates))
        }
        None => placeholder.clone(),
    };
    let key = target.key();
    let trigger = Button::new(label)
        .variant(if current.is_some() { ButtonVariant::Neutral } else { ButtonVariant::Ghost })
        .icon(&icons::CALENDAR)
        .on_press(move |s: &mut State| {
            s.ui.toggle(key);
            s.features.activity.picker = Some(Picker::new(current, Local::now().date_naive()));
        })
        .build(k)
        .key(format!("{key}-button"));
    let Some(picker) = s.features.activity.picker.filter(|_| s.ui.is_open(key)) else {
        return trigger;
    };
    Popover::new(key)
        .label(placeholder)
        .trigger(trigger)
        .open(true)
        .padding(12.0)
        .child(month(k, &picker, target, prefs.week_start))
        .on_close(|s: &mut State| s.ui.open = None)
        .build(k, layer)
}

fn month(k: &Kit, picker: &Picker, target: Target, week_start: u8) -> El {
    let today = Local::now().date_naive();
    let arrow = |icon, key: &'static str, label: String, forward: bool| {
        IconButton::new(icon)
            .label(label.clone())
            .help(label)
            .on_press(move |s: &mut State| {
                if let Some(picker) = &mut s.features.activity.picker {
                    picker.step(forward);
                }
            })
            .build(k)
            .key(key)
    };
    let head = row()
        .w_full()
        .items_center()
        .child(arrow(
            &icons::CHEVRON_LEFT,
            "activity-month-back",
            i18n::display("dialog.group_calendar.previous_month"),
            false,
        ))
        .child(spacer())
        .child(
            text(picker.month.format("%Y-%m").to_string())
                .font(k.ty.ui_medium)
                .color(k.c.text_base),
        )
        .child(spacer())
        .child(arrow(
            &icons::CHEVRON_RIGHT,
            "activity-month-next",
            i18n::display("dialog.group_calendar.next_month"),
            true,
        ));
    let start = u32::from(week_start % 7);
    // Sunday is 0, as the stored preference counts it.
    let lead = (picker.month.weekday().num_days_from_sunday() + 7 - start) % 7;
    let mut grid = col().gap(2.0).child(row().children((0..7).map(|i| {
        let day = model::weekday_name(((start + i) % 7) as usize);
        col().w(34.0).items_center().child(text(day).font(k.ty.small).color(k.c.text_faint))
    })));
    let days = picker
        .month
        .checked_add_months(Months::new(1))
        .map_or(31, |next| (next - picker.month).num_days() as u32);
    for week in 0..6 {
        let mut line = row();
        for weekday in 0..7 {
            let index = week * 7 + weekday;
            let date = (index >= lead && index - lead < days)
                .then(|| picker.month.with_day(index - lead + 1))
                .flatten();
            line = line.child(match date {
                Some(date) => day_cell(k, picker, date, date > today),
                None => rune::el().size(34.0, 28.0),
            });
        }
        grid = grid.child(line);
    }
    let chosen = picker.range().map_or_else(
        || {
            let start = i18n::display("view.game_log.label.start");
            format!("{start} – {}", i18n::display("view.game_log.label.end"))
        },
        |(from, to)| format!("{} – {}", from.format("%m-%d"), to.format("%m-%d")),
    );
    let ready = picker.range().is_some();
    let foot = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(text(chosen).font(k.ty.small).color(k.c.text_muted))
        .child(spacer())
        .child(
            Button::new(i18n::display("common.actions.clear"))
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut State| apply(s, target, None))
                .build(k)
                .key("activity-dates-clear"),
        )
        .child(
            Button::new(i18n::display("common.actions.confirm"))
                .variant(ButtonVariant::Neutral)
                .disabled(!ready)
                .on_press(move |s: &mut State| {
                    let range = s.features.activity.picker.and_then(|p| p.range());
                    apply(s, target, range);
                })
                .build(k)
                .key("activity-dates-apply"),
        );
    col().w(238.0).gap(8.0).child(head).child(grid).child(foot)
}

fn day_cell(k: &Kit, picker: &Picker, date: NaiveDate, future: bool) -> El {
    let end = picker.from == Some(date) || picker.to == Some(date);
    let inside = matches!((picker.from, picker.to), (Some(a), Some(b)) if a < date && date < b);
    let fill = if end {
        k.c.surface_raised
    } else if inside {
        k.c.hover
    } else {
        rune::Color::TRANSPARENT
    };
    let color = if future { k.c.text_faint } else { k.c.text_base };
    let cell = col()
        .key(format!("activity-day-{date}"))
        .size(34.0, 28.0)
        .center()
        .radius(6.0)
        .fill(fill)
        .border(1.0, if end { k.c.text_accent } else { rune::Color::TRANSPARENT })
        .child(text(date.day().to_string()).font(k.ty.small).color(color));
    if future {
        return cell;
    }
    cell.role("button")
        .label(date.format("%Y-%m-%d").to_string())
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| {
            if let Some(picker) = &mut s.features.activity.picker {
                picker.pick(date);
            }
        })
}
