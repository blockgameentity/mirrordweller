//! The date range of the two people lists: the shared picker, days only.

use rune::{El, Tx};
use rune_kit::{Button, ButtonVariant, Kit};

use crate::i18n;
use crate::state::State;
use crate::ui::date_range::{Options, Picker, Range, days_label, focus_calendar, panel, popover};
use crate::ui::icons;

/// One list's picker and the days it is narrowed to.
pub struct Bind {
    pub key: &'static str,
    pub chosen: fn(&State) -> (&str, &str),
    pub picker: fn(&State) -> &Picker,
    pub edit: fn(&mut State) -> &mut Picker,
    pub open: fn(&mut State),
    pub clear: fn(&mut State, &mut Tx),
    pub apply: fn(&mut State, Range, &mut Tx),
}

pub fn options(s: &State) -> Options {
    Options { week_starts_on: s.features.people.prefs.week_starts_on.unwrap_or(1), ..Options::default() }
}

pub fn button(s: &State, k: &Kit, layer: &mut Vec<El>, bind: Bind) -> El {
    let title = i18n::display("view.friend_log.date_range");
    let (from, to) = (bind.chosen)(s);
    let label = days_label(from, to);
    let variant = if label.is_some() { ButtonVariant::Neutral } else { ButtonVariant::Ghost };
    let (key, open) = (bind.key, bind.open);
    let trigger = Button::new(label.unwrap_or_else(|| title.clone()))
        .variant(variant)
        .icon(&icons::CALENDAR)
        .on_press_tx(move |s: &mut State, tx| {
            focus_calendar(tx, key);
            s.ui.toggle(key);
            open(s);
        })
        .build(k)
        .key(format!("{key}-button"));
    popover(s, k, layer, key, title, trigger, || {
        panel(k, key, (bind.picker)(s), options(s), bind.edit, bind.clear, bind.apply)
    })
}
