//! The calendar's header and the view under it.

use rune::{El, col, row, spacer, text};
use rune_kit::{Kit, Switch};

use super::{View, load, month, overview, timeline};
use crate::features::groups::widgets::{button, choices, icon_button};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, icons};

/// Below this the bar's two sets of chips stand under each other.
pub const TWO_LINES: f32 = 700.0;

/// The filter bar's part that belongs to the calendar.
pub fn bar(s: &State, k: &Kit) -> Vec<El> {
    let calendar = &s.features.groups.calendar;
    let labels: Vec<String> = View::ALL.into_iter().map(|view| i18n::display(view.label_key())).collect();
    let current = View::ALL.iter().position(|view| *view == calendar.view);
    let views =
        choices(k, "calendar-views", labels, current, |s, at, _| {
                if let Some(view) = View::ALL.get(at) {
                    load::set_view(s, *view);
                }
        });
    // Without room for one line, the switch ends the first of two.
    let two = crate::shell::page_width(s) < TWO_LINES;
    let views = if two { views.w_full() } else { views };
    if calendar.view == View::Discover {
        return vec![views];
    }
    let featured =
        Switch::new(calendar.featured)
            .label(i18n::display("dialog.group_calendar.featured_events"))
            .on_toggle(|s: &mut State| {
                let on = !s.features.groups.calendar.featured;
                load::set_featured(s, on);
            })
            .build(k);
    if two {
        vec![spacer(), featured, views]
    } else {
        vec![views, spacer(), featured]
    }
}

/// The month and the arrows around it.
fn month_nav(s: &State, k: &Kit) -> El {
    let calendar = &s.features.groups.calendar;
    let shown = calendar.month();
    let search = (calendar.view == View::List).then(|| {
        let field = ui::search_box(overview::search_field(s, k), 260.0);
        // On a phone it gets a line of its own rather than the end of this one.
        if ui::phone() { field.min_w(200.0) } else { field }
    });
    let title = i18n::dates::month(shown);
    let arrow = |key: &str, icon: &'static rune::Icon, label: &str, forward: bool| {
        icon_button(k, key, icon, &i18n::display(label), move |s, _| load::step_month(s, forward))
    };
    row()
        .key("month-nav")
        .w_full()
        .px(crate::ui::edge())
        .gap(8.0)
        .items_center()
        .flex_wrap()
        .child(button(
            k,
            "month-today",
            &i18n::display("dialog.group_calendar.today"),
            rune_kit::ButtonVariant::Neutral,
            |s, _| load::go_today(s),
        ))
        .child(arrow("month-previous", &icons::CHEVRON_LEFT, "dialog.group_calendar.previous_month", false))
        .child(arrow("month-next", &icons::CHEVRON_RIGHT, "dialog.group_calendar.next_month", true))
        .child(text(title).font(k.ty.ui_medium).color(k.c.text_base))
        .child(spacer())
        .children(search)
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
    out.child(col().key("calendar-body").w_full().h(0.0).grow(1.0).child(body))
}
