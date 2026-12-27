//! The popover body: typed days, the month, presets and the two buttons.

use chrono::{Local, NaiveDate};
use rune::{El, TextEdit, Tx, col, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Kit, Popover, TextInput};

use super::model::{Fault, Options, Picker, Range, parse_day};
use super::month::{Day, month_grid, step_month};
use crate::i18n;
use crate::state::State;

const PRESETS: [(u64, &str, &str); 3] = [
    (1, "ui.dates.today", "Today"),
    (7, "ui.dates.last_7", "7 days"),
    (30, "ui.dates.last_30", "30 days"),
];

/// `trigger`, with the popover `key` over it while it is the open one.
pub fn popover(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    key: &'static str,
    title: String,
    trigger: El,
    body: impl FnOnce() -> El,
) -> El {
    if !s.ui.is_open(key) {
        return trigger;
    }
    Popover::new(key)
        .label(title)
        .trigger(trigger)
        .open(true)
        .padding(12.0)
        .child(body())
        .on_close(|s: &mut State| s.ui.open = None)
        .build(k, layer)
}

/// Call when the trigger opens the popover `id`, so the arrow keys work at once.
pub fn focus_calendar(tx: &mut Tx, id: &str) {
    tx.focus_when_shown(format!("{id}-grid"), false);
}

type Edit = fn(&mut State) -> &mut Picker;

/// `edit` reaches the picker in the state; `clear` and `apply` run once the
/// popover has closed.
#[allow(clippy::too_many_arguments)]
pub fn panel(
    k: &Kit,
    id: &'static str,
    picker: &Picker,
    options: Options,
    edit: Edit,
    clear: fn(&mut State, &mut Tx),
    apply: fn(&mut State, Range, &mut Tx),
) -> El {
    let timed = options.step.is_some();
    let range = picker.range(options);
    let from = field(k, id, picker, "from", options, edit);
    let to = field(k, id, picker, "to", options, edit);
    let typed = if timed {
        col().w_full().gap(6.0).child(from).child(to)
    } else {
        row().w_full().gap(6.0).child(from.grow(1.0).w(0.0)).child(to.grow(1.0).w(0.0))
    };
    let mut body = col().w(224.0).gap(8.0).child(typed).child(calendar(k, id, picker, options, edit));
    if options.presets {
        body = body.child(presets(k, id, options, edit));
    }
    if let Err(fault) = range {
        let words = match fault {
            Fault::Day => i18n::t("ui.dates.bad_day", "Write dates as YYYY-MM-DD."),
            Fault::Time => i18n::t("ui.dates.bad_time", "Write times as HH:MM, such as 18:30."),
            Fault::TooLong => i18n::t("ui.dates.too_long", "Maximum range in days: {count}")
                .replace("{count}", &options.max_days.unwrap_or_default().to_string()),
        };
        body = body.child(text(words).font(crate::ui::small_print(k)).color(k.c.danger.icon).w_full().wrap());
    }
    let foot = row()
        .w_full()
        .gap(6.0)
        .child(spacer())
        .child(
            Button::new(i18n::display("common.actions.clear"))
                .variant(ButtonVariant::Neutral)
                .on_press_tx(move |s: &mut State, tx| {
                    s.ui.open = None;
                    clear(s, tx);
                })
                .build(k)
                .key(format!("{id}-clear")),
        )
        .child(
            Button::new(i18n::display("common.actions.confirm"))
                .variant(ButtonVariant::Neutral)
                .disabled(range.is_err())
                .on_press_tx(move |s: &mut State, tx| {
                    if let Ok(range) = edit(s).range(options) {
                        s.ui.open = None;
                        apply(s, range, tx);
                    }
                })
                .build(k)
                .key(format!("{id}-apply")),
        );
    body.child(foot)
}

fn calendar(k: &Kit, id: &'static str, picker: &Picker, options: Options, edit: Edit) -> El {
    let (from, to) = (parse_day(&picker.from.text), parse_day(&picker.to.text));
    let cursor = picker.cursor;
    let max = options.max_days;
    month_grid(
        k,
        id,
        picker.month,
        options.week_starts_on,
        move |date: NaiveDate| Day {
            chosen: from == Some(date) || to == Some(date),
            inside: matches!((from, to), (Some(a), Some(b)) if a < date && date < b),
            dot: false,
            cursor: cursor == Some(date),
        },
        move |s: &mut State, forward| {
            let picker = edit(s);
            picker.month = step_month(picker.month, forward);
            picker.cursor = None;
        },
        move |s: &mut State, date, _tx| {
            let picker = edit(s);
            picker.cursor = None;
            picker.pick(date, max);
        },
    )
    .key(format!("{id}-grid"))
    .focusable(true)
    .label(i18n::t("ui.dates.calendar", "Calendar: arrows move, Enter picks"))
    .on_key(move |s: &mut State, event, _tx| {
        let today = Local::now().date_naive();
        let picker = edit(s);
        let days = match &event.key {
            rune::Key::Left => -1,
            rune::Key::Right => 1,
            rune::Key::Up => -7,
            rune::Key::Down => 7,
            rune::Key::Enter => return press(picker, max),
            rune::Key::Text(text) if text == " " => return press(picker, max),
            _ => return false,
        };
        picker.move_cursor(days, today);
        true
    })
}

fn press(picker: &mut Picker, max_days: Option<u64>) -> bool {
    let Some(day) = picker.cursor else { return false };
    picker.pick(day, max_days);
    true
}

/// One end: its day and, with times, its time beside it.
fn field(k: &Kit, id: &'static str, picker: &Picker, end: &'static str, options: Options, edit: Edit) -> El {
    let last = end == "to";
    let label = if last {
        i18n::t("ui.dates.to", "To")
    } else {
        i18n::t("ui.dates.from", "From")
    };
    let pick_day: fn(&mut Picker) -> &mut TextEdit =
        if last { |it| &mut it.to } else { |it| &mut it.from };
    let pick_time: fn(&mut Picker) -> &mut TextEdit =
        if last { |it| &mut it.to_time } else { |it| &mut it.from_time };
    let day = TextInput::new(if last { &picker.to } else { &picker.from })
        .label(label.clone())
        .placeholder(label.clone())
        .width(None)
        .on_edit(move |s: &mut State| -> &mut TextEdit { pick_day(edit(s)) })
        .on_change(move |s: &mut State, _tx| edit(s).follow(last))
        .build(k)
        .key(format!("{id}-{end}-day"));
    let mut line = row().w_full().gap(6.0).items_center().child(day.grow(1.0).w(0.0));
    if let Some(step) = options.step {
        let example = match (last, step) {
            (false, _) => "00:00".to_owned(),
            (true, step) => format!("23:{:02}", 60_u32.saturating_sub(step.max(1))),
        };
        let time = TextInput::new(if last { &picker.to_time } else { &picker.from_time })
            .label(format!("{label} HH:MM"))
            .placeholder(example)
            .width(Some(72.0))
            .on_edit(move |s: &mut State| -> &mut TextEdit { pick_time(edit(s)) })
            .build(k)
            .key(format!("{id}-{end}-time"));
        line = line.child(time);
    }
    line
}

fn presets(k: &Kit, id: &'static str, options: Options, edit: Edit) -> El {
    // A preset longer than the limit is not offered.
    let fits = |days: u64| options.max_days.is_none_or(|max| days - 1 <= max);
    row().w_full().gap(4.0).children(PRESETS.into_iter().filter(|(days, ..)| fits(*days)).map(
        |(days, key, english)| {
            Button::new(i18n::t(key, english))
                .variant(ButtonVariant::Neutral)
                .on_press(move |s: &mut State| edit(s).preset(days, Local::now().date_naive()))
                .build(k)
                .key(format!("{id}-preset-{days}"))
        },
    ))
}
