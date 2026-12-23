//! The feed's date range: the shared picker, days only.

use rune::{El, Tx};
use rune_kit::{Button, ButtonVariant, Kit};

use super::super::control;
use crate::i18n;
use crate::state::State;
use crate::ui::date_range::{Options, Picker, Range, days_label, focus_calendar, panel, popover};
use crate::ui::icons;

fn options(s: &State) -> Options {
    Options { week_starts_on: s.features.feed.prefs.week_starts_on, ..Options::default() }
}

pub fn button(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let feed = &s.features.feed;
    let title = i18n::display("view.feed.date_range");
    let label = days_label(&feed.date_from, &feed.date_to);
    let variant = if label.is_some() { ButtonVariant::Neutral } else { ButtonVariant::Ghost };
    let trigger = Button::new(label.unwrap_or_else(|| title.clone()))
        .variant(variant)
        .icon(&icons::CALENDAR)
        .on_press_tx(|s: &mut State, tx| {
            focus_calendar(tx, "feed-dates");
            s.ui.toggle("feed-dates");
            let options = options(s);
            let feed = &mut s.features.feed;
            feed.picker = Picker::for_days(&feed.date_from, &feed.date_to, options);
        })
        .build(k)
        .key("feed-dates-button");
    popover(s, k, layer, "feed-dates", title, trigger, || {
        panel(
            k,
            "feed-dates",
            &s.features.feed.picker,
            options(s),
            |s| &mut s.features.feed.picker,
            |s, _tx| control::set_dates(s, String::new(), String::new()),
            apply,
        )
    })
}

fn apply(s: &mut State, range: Range, _tx: &mut Tx) {
    let (from, to) = range.days();
    control::set_dates(s, from, to);
}
