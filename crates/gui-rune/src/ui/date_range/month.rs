//! One month with its two arrows.

use chrono::{Datelike, Local, Months, NaiveDate};
use rune::{Color, El, Tx, col, el, row, spacer, text};
use rune_kit::{IconButton, IconButtonVariant, Kit};

use crate::i18n;
use crate::state::State;
use crate::ui::icons;

/// How one day of the grid is drawn.
#[derive(Debug, Clone, Copy, Default)]
pub struct Day {
    pub chosen: bool,
    pub inside: bool,
    /// Something happened on it.
    pub dot: bool,
    /// The keyboard is on it.
    pub cursor: bool,
}

pub fn month_of(day: NaiveDate) -> NaiveDate {
    day.with_day(1).unwrap_or(day)
}

pub fn step_month(month: NaiveDate, forward: bool) -> NaiveDate {
    let one = Months::new(1);
    let next = if forward { month.checked_add_months(one) } else { month.checked_sub_months(one) };
    next.unwrap_or(month)
}

/// `id` keeps two grids apart. Days after today cannot be pressed.
pub fn month_grid(
    k: &Kit,
    id: &str,
    month: NaiveDate,
    week_starts_on: u32,
    day: impl Fn(NaiveDate) -> Day,
    step: impl Fn(&mut State, bool) + Clone + 'static,
    pick: impl Fn(&mut State, NaiveDate, &mut Tx) + Clone + 'static,
) -> El {
    let today = Local::now().date_naive();
    let arrow = |picture, name: &str, label: String, forward: bool| {
        let step = step.clone();
        IconButton::new(picture)
            .variant(IconButtonVariant::GhostMuted)
            .label(label.clone())
            .help(label)
            .on_press(move |s: &mut State| step(s, forward))
            .build(k)
            .key(format!("{id}-{name}"))
    };
    let previous = i18n::display("dialog.group_calendar.previous_month");
    let next = i18n::display("dialog.group_calendar.next_month");
    let head = row()
        .w_full()
        .items_center()
        .child(arrow(&icons::CHEVRON_LEFT, "month-back", previous, false))
        .child(spacer())
        .child(text(month.format("%Y-%m").to_string()).font(k.ty.ui_medium).color(k.c.text_base))
        .child(spacer())
        .child(arrow(&icons::CHEVRON_RIGHT, "month-next", next, true));
    let first = month.weekday().num_days_from_sunday();
    let lead = (first + 7 - week_starts_on % 7) % 7;
    let names = crate::ui::date_range::weekday_names();
    let mut body = col().gap(2.0).child(row().children((0..7).map(|i| {
        let name = &names[((week_starts_on + i) % 7) as usize];
        col().w(32.0).items_center().child(text(name.clone()).font(k.ty.small).color(k.c.text_faint))
    })));
    let days = (step_month(month, true) - month).num_days().max(28) as u32;
    for week in 0..6 {
        let mut line = row();
        for weekday in 0..7 {
            let index = week * 7 + weekday;
            let date = (index >= lead && index - lead < days)
                .then(|| month.with_day(index - lead + 1))
                .flatten();
            let Some(date) = date else {
                line = line.child(el().size(32.0, 30.0));
                continue;
            };
            let look = day(date);
            let fill = match (look.chosen, look.inside) {
                (true, _) => k.c.bg_accent,
                (_, true) => k.c.hover,
                _ => Color::TRANSPARENT,
            };
            let color = if date > today {
                k.c.text_faint
            } else if look.chosen {
                k.c.bg_deep
            } else {
                k.c.text_base
            };
            let mut cell = col()
                .key(format!("{id}-day-{date}"))
                .size(32.0, 30.0)
                .center()
                .radius(6.0)
                .fill(fill)
                .child(text(date.day().to_string()).font(k.ty.small).color(color))
                .child(el().size(4.0, 4.0).radius(2.0).fill(if look.dot && look.chosen {
                    k.c.bg_deep
                } else if look.dot {
                    k.c.icon_accent
                } else {
                    Color::TRANSPARENT
                }));
            if look.cursor {
                cell = cell.border(1.0, if look.chosen { k.c.text_base } else { k.c.text_accent });
            }
            if date <= today {
                let pick = pick.clone();
                cell = cell
                    .role("button")
                    .label(date.to_string())
                    .hover_fill(if look.chosen { fill } else { k.c.hover })
                    .on_press_tx(move |s: &mut State, tx| pick(s, date, tx));
            }
            line = line.child(cell);
        }
        body = body.child(line);
    }
    col().w(224.0).gap(8.0).child(head).child(body)
}
