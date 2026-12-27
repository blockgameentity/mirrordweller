//! The calendar date range picker every page shares: typed or pressed days,
//! optional times, an optional limit and optional presets.
//!
//! A page keeps a [`Picker`] in its state, fills it when the popover opens and
//! reads a [`Range`] back from [`panel`].

mod model;
mod month;
mod panel;
mod trigger;
#[cfg(test)]
mod tests;

pub use model::{Options, Picker, Range, day_text, days_label, local_ms, parse_day};
pub use month::{Day, month_grid, month_of, step_month};
pub use panel::{focus_calendar, panel, popover};
pub use trigger::trigger;

/// Short weekday names for a calendar's column heads, Sunday first.
#[must_use]
pub fn weekday_names() -> [String; 7] {
    use crate::i18n::t;
    [
        t("ui.dates.sun", "Sun"),
        t("ui.dates.mon", "Mon"),
        t("ui.dates.tue", "Tue"),
        t("ui.dates.wed", "Wed"),
        t("ui.dates.thu", "Thu"),
        t("ui.dates.fri", "Fri"),
        t("ui.dates.sat", "Sat"),
    ]
}
