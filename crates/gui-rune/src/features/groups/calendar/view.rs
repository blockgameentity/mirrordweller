//! The calendar's header and the view under it.

use chrono::Datelike;
use rune::{El, col, row, spacer, text};
use rune_kit::{Kit, Switch};

use super::{View, load, month, overview, timeline};
use crate::features::groups::widgets::{button, choices, icon_button};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, icons};

/// The filter bar's part that belongs to the calendar.
pub fn bar(s: &State, k: &Kit) -> Vec<El> {
    let calendar = &s.features.groups.calendar;
    let labels: Vec<String> = View::ALL.into_iter().map(|view| i18n::display(view.label_key())).collect();
    let current = View::ALL.iter().position(|view| *view == calendar.view);
    let mut out = vec![
        choices(k, "calendar-views", labels, current, |s, at, _| {
                if let Some(view) = View::ALL.get(at) {
                    load::set_view(s, *view);
                }
        }),
        spacer(),
    ];
    if calendar.view == View::Discover {
        return out;
    }
    out.push(
        Switch::new(calendar.featured)
            .label(i18n::display("dialog.group_calendar.featured_events"))
            .on_toggle(|s: &mut State| {
                let on = !s.features.groups.calendar.featured;
                load::set_featured(s, on);
            })
            .build(k),
    );
    out.push(icon_button(
        k,
        "calendar-refresh",
        &icons::REFRESH_CW,
        &i18n::display("common.actions.refresh"),
        |s, _| load::month(s),
    ));
    out
}

/// The month and the arrows around it.
fn month_nav(s: &State, k: &Kit) -> El {
    let shown = s.features.groups.calendar.month();
    let title = format!("{} {}", shown.year(), shown.format("%B"));
    let arrow = |key: &str, icon: &'static rune::Icon, label: &str, forward: bool| {
        icon_button(k, key, icon, &i18n::display(label), move |s, _| load::step_month(s, forward))
    };
    row()
        .w_full()
        .px(20.0)
        .gap(8.0)
        .items_center()
        .child(arrow("month-previous", &icons::CHEVRON_LEFT, "dialog.group_calendar.previous_month", false))
        .child(text(title).font(k.ty.ui_medium).color(k.c.text_base))
        .child(arrow("month-next", &icons::CHEVRON_RIGHT, "dialog.group_calendar.next_month", true))
        .child(button(
            k,
            "month-today",
            &i18n::display("dialog.group_calendar.today"),
            rune_kit::ButtonVariant::Neutral,
            |s, _| load::go_today(s),
        ))
}

pub fn content(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let calendar = &s.features.groups.calendar;
    if calendar.view == View::Discover {
        return overview::discover(s, k, layer);
    }
    let body = match (&calendar.load, calendar.events.is_empty()) {
        (Load::Ready, _) | (_, false) => match calendar.view {
            View::Month => month::view(s, k, layer),
            View::Timeline => {
                super::hover::overlay(s, k, layer);
                timeline::view(s, k)
            }
            View::List => overview::list(s, k, layer),
            View::Discover => col(),
        },
        (state, true) => ui::loading(k, state, |s, _| load::month(s)).unwrap_or_else(col),
    };
    let mut out = col().w_full().h_full().min_h(0.0).gap(10.0);
    if matches!(calendar.view, View::Month | View::List) {
        out = out.child(month_nav(s, k));
    }
    out.child(col().w_full().h(0.0).grow(1.0).child(body))
}
