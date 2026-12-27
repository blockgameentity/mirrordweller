//! A stretch of days for the overview or the journey: the shared picker, days only.

use chrono::{Local, NaiveDate};
use rune::{El, Tx};
use rune_kit::{Button, ButtonVariant, Kit};

use super::control;
use crate::i18n;
use crate::state::State;
use crate::ui::date_range::{self, Options, Picker, day_text, focus_calendar, panel, popover};
use crate::ui::icons;

type Days = (NaiveDate, NaiveDate);
type Clear = fn(&mut State, &mut Tx);
type Apply = fn(&mut State, date_range::Range, &mut Tx);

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

    fn set(self, s: &mut State, days: Option<Days>) {
        match self {
            Self::Overview => control::set_custom(s, days),
            Self::Journey => control::set_journey_range(s, days),
        }
    }
}

fn options(s: &State, target: Target) -> Options {
    Options {
        week_starts_on: u32::from(s.features.activity.prefs.week_start),
        // The overview has its named ranges beside the button.
        presets: target == Target::Journey,
        ..Options::default()
    }
}

/// Both ends of what was chosen: without an end it runs until `today`, and
/// without a start it is the one day.
pub fn closed(range: date_range::Range, today: NaiveDate) -> Option<Days> {
    let (from, to) = (range.from.map(|at| at.date()), range.to.map(|at| at.date()));
    let to = to.or_else(|| from.map(|from| from.max(today)))?;
    Some((from.unwrap_or(to), to))
}

fn apply(s: &mut State, target: Target, range: date_range::Range) {
    target.set(s, closed(range, Local::now().date_naive()));
}

pub fn button(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    target: Target,
    current: Option<Days>,
    placeholder: String,
) -> El {
    // A named range says which days it stands for.
    let shown = current.or_else(|| match target {
        Target::Overview => control::range_dates(s),
        Target::Journey => None,
    });
    let label = match shown {
        Some((from, to)) if from == to => i18n::moment::day(from),
        Some((from, to)) => {
            format!("{} – {}", i18n::moment::day(from), i18n::moment::day(to))
        }
        None => placeholder.clone(),
    };
    let key = target.key();
    let trigger = Button::new(label)
        .variant(ButtonVariant::Neutral)
        .icon(&icons::CALENDAR)
        .on_press_tx(move |s: &mut State, tx| {
            focus_calendar(tx, key);
            s.ui.toggle(key);
            let (from, to) = current.unzip();
            s.features.activity.picker =
                Picker::for_days(&day_text(from), &day_text(to), options(s, target));
        })
        .build(k)
        .key(format!("{key}-button"));
    let (clear, done): (Clear, Apply) = match target {
        Target::Overview => (
            |s, _tx| Target::Overview.set(s, None),
            |s, range, _tx| apply(s, Target::Overview, range),
        ),
        Target::Journey => (
            |s, _tx| Target::Journey.set(s, None),
            |s, range, _tx| apply(s, Target::Journey, range),
        ),
    };
    popover(s, k, layer, key, placeholder, trigger, || {
        let picker = &s.features.activity.picker;
        panel(k, key, picker, options(s, target), |s| &mut s.features.activity.picker, clear, done)
    })
}
