//! The visit date range: the shared picker with times, at most a week.

use rune::{El, Tx};
use rune_kit::{Button, ButtonVariant, Kit};

use super::super::{control, time};
use crate::gamelog::SESSION_DATE_RANGE_MAX_DAYS;
use crate::i18n;
use crate::state::State;
use crate::ui::date_range::{Options, Picker, Range, focus_calendar, panel, popover};
use crate::ui::icons;

/// React offers minutes in steps of this.
const MINUTE_STEP: u32 = 15;

fn options(s: &State) -> Options {
    Options {
        step: Some(MINUTE_STEP),
        max_days: Some(SESSION_DATE_RANGE_MAX_DAYS as u64),
        presets: false,
        week_starts_on: s.features.sessions.prefs.week_starts_on,
    }
}

fn shown_day(value: &str, end: bool) -> String {
    time::parse_stored(value, end)
        .map_or_else(|| "…".to_owned(), |(day, _)| day.format("%m-%d").to_string())
}

pub fn button(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let prefs = &s.features.sessions.prefs;
    let ranged = !prefs.date_from.is_empty() || !prefs.date_to.is_empty();
    let label = if ranged {
        format!("{} – {}", shown_day(&prefs.date_from, false), shown_day(&prefs.date_to, true))
    } else {
        i18n::t("ui.sessions.dates", "Dates")
    };
    let trigger = Button::new(label)
        .variant(if ranged { ButtonVariant::Neutral } else { ButtonVariant::Ghost })
        .icon(&icons::CALENDAR)
        .on_press_tx(|s: &mut State, tx| {
            focus_calendar(tx, "sessions-dates");
            s.ui.toggle("sessions-dates");
            let options = options(s);
            let slice = &mut s.features.sessions;
            let at = |value: &str, end| {
                time::parse_stored(value, end).map(|(day, at)| day.and_time(at))
            };
            let range =
                Range { from: at(&slice.prefs.date_from, false), to: at(&slice.prefs.date_to, true) };
            slice.picker = Picker::new(range, options);
        })
        .build(k)
        .key("sessions-dates-button");
    let title = i18n::display("view.game_log.label.session_date_range");
    popover(s, k, layer, "sessions-dates", title, trigger, || {
        panel(
            k,
            "sessions-dates",
            &s.features.sessions.picker,
            options(s),
            |s| &mut s.features.sessions.picker,
            |s, _tx| control::set_dates(s, String::new(), String::new()),
            apply,
        )
    })
}

fn apply(s: &mut State, range: Range, _tx: &mut Tx) {
    let stored = |at: Option<chrono::NaiveDateTime>| {
        at.map(|at| time::iso(at.date(), at.time())).unwrap_or_default()
    };
    control::set_dates(s, stored(range.from), stored(range.to));
}
