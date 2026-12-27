//! The button that opens a date range.

use rune::{El, Tx};
use rune_kit::{Button, ButtonVariant, Kit};

use crate::state::State;
use crate::ui::{self, icons};

/// Says the days that are chosen. Without any a phone shows the calendar alone,
/// because the search box beside it needs the room.
pub fn trigger(
    k: &Kit,
    key: &str,
    title: &str,
    chosen: Option<String>,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let key = format!("{key}-button");
    if chosen.is_none() && ui::phone() {
        return ui::icon_button(k, key, &icons::CALENDAR, title, false, press);
    }
    Button::new(chosen.unwrap_or_else(|| title.to_owned()))
        .variant(ButtonVariant::Neutral)
        .icon(&icons::CALENDAR)
        .on_press_tx(press)
        .build(k)
        .key(key)
}
