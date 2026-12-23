//! The month as a list by group, and what is on in other groups.

use rune::{El, ScrollSpec, col, row, spacer};
use rune_kit::{ButtonVariant, Kit, Switch};
use serde_json::Value;

use super::card::{self, Place};
use super::{load, model};
use crate::features::groups::widgets::{button, choices, header, icon_button, picture, search, select};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, icons};

/// The month's events whose group, title or description has the search text,
/// by group, groups sorted by name.
#[must_use]
pub fn groups(s: &State) -> Vec<(String, Vec<&Value>)> {
    let calendar = &s.features.groups.calendar;
    let needle = calendar.search.text.trim().to_lowercase();
    let mut all: Vec<(String, Vec<&Value>)> = Vec::new();
    for event in model::sorted(&calendar.events) {
        let id = model::group_id(event);
        let matches = needle.is_empty()
            || calendar.group_name(id).to_lowercase().contains(&needle)
            || model::title(event).to_lowercase().contains(&needle)
            || model::description(event).to_lowercase().contains(&needle);
        if !matches {
            continue;
        }
        match all.iter_mut().find(|(known, _)| known == id) {
            Some((_, rows)) => rows.push(event),
            None => all.push((id.to_owned(), vec![event])),
        }
    }
    all.sort_by_key(|(id, _)| calendar.group_name(id).to_lowercase());
    all
}

fn scroll(key: &str) -> El {
    col().key(key.to_owned()).w_full().h(0.0).grow(1.0).px(12.0).scroll(ScrollSpec::default())
}

pub fn list(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let calendar = &s.features.groups.calendar;
    let hint = i18n::display("dialog.group_calendar.search_placeholder");
    let box_ = search(k, "calendar-search", &calendar.search, &hint, |s: &mut State| {
        &mut s.features.groups.calendar.search
    })
    .max_w(320.0);
    let mut body = scroll("calendar-list");
    let groups = groups(s);
    for (id, events) in &groups {
        let name = calendar.group_name(id).to_owned();
        let open = !calendar.collapsed.contains(id);
        let flip = id.clone();
        let icon_url = calendar.profiles.get(id).and_then(|it| it["iconUrl"].as_str()).unwrap_or_default();
        let head = header(k, &format!("calendar-group-{id}"), &name, events.len(), open, move |s, _| {
            let collapsed = &mut s.features.groups.calendar.collapsed;
            if !collapsed.remove(&flip) {
                collapsed.insert(flip.clone());
            }
        });
        body = body.child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(picture(s, k, icon_url, 20.0, 5.0, &icons::USERS_ROUND))
                .child(head.grow(1.0).w(0.0)),
        );
        if open {
            for (key, rows) in model::series(events) {
                body = body.child(card::series(s, k, layer, &key, &rows, Place::Group));
            }
        }
    }
    if groups.is_empty() {
        let key = if calendar.search.text.trim().is_empty() {
            "dialog.group_calendar.search_no_this_month"
        } else {
            "dialog.group_calendar.search_no_matching"
        };
        body = body.child(ui::empty(k, &icons::CALENDAR, &i18n::display(key), "", None));
    }
    col()
        .w_full()
        .h_full()
        .gap(8.0)
        .child(row().w_full().px(20.0).child(box_))
        .child(body)
}

fn discover_bar(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let discover = &s.features.groups.calendar.discover;
    let scopes = [
        i18n::display("dialog.group_calendar.discover.live"),
        i18n::display("dialog.group_calendar.discover.upcoming"),
    ];
    let mut bar = row().key("discover-bar").w_full().px(20.0).gap(10.0).items_center().flex_wrap().child(
        choices(k, "discover-scope", scopes.into(), Some(usize::from(!discover.live)), |s, at, _| {
                s.features.groups.calendar.discover.live = at == 0;
                load::discover(s, false);
        }),
    );
    if !discover.live {
        let sorts = vec![
            i18n::display("dialog.group_calendar.discover.sort_start_time"),
            i18n::display("dialog.group_calendar.discover.sort_follows"),
        ];
        let current = usize::from(discover.by_follows);
        bar = bar.child(select(s, k, layer, ("discover-sort", &i18n::display("dialog.screenshot_metadata.sort")), sorts, current, |s, at, _| {
            s.features.groups.calendar.discover.by_follows = at == 1;
            load::discover(s, false);
        }));
    }
    let linked = i18n::display("dialog.group_calendar.discover.linked_instance_only");
    bar.child(
        Switch::new(discover.linked_only)
            .label(linked)
            .on_toggle(|s: &mut State| {
                let discover = &mut s.features.groups.calendar.discover;
                discover.linked_only = !discover.linked_only;
                load::discover(s, false);
            })
            .build(k),
    )
    .child(spacer())
    .child(icon_button(
        k,
        "discover-refresh",
        &icons::REFRESH_CW,
        &i18n::display("common.actions.refresh"),
        |s, _| load::discover(s, false),
    ))
}

pub fn discover(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let discover = &s.features.groups.calendar.discover;
    let mut body = scroll("discover-events");
    for (at, event) in discover.events.iter().enumerate() {
        let key = format!("found-{at}");
        body = body.child(card::series(s, k, layer, &key, &[event], Place::Discover));
    }
    if discover.events.is_empty() {
        match &discover.load {
            Load::Ready => {
                let title = i18n::display("dialog.group_calendar.no_events");
                body = body.child(ui::empty(k, &icons::CALENDAR, &title, "", None));
            }
            other => body = body.children(ui::loading(k, other, |s, _| load::discover(s, false))),
        }
    } else if !discover.cursor.is_empty() {
        let label = i18n::display("common.load_more");
        let more = button(k, "discover-more", &label, ButtonVariant::Neutral, |s, _| {
            load::discover(s, true);
        })
        .disabled(discover.load == Load::Loading);
        body = body.child(row().w_full().justify_center().py(8.0).child(more));
    }
    col().w_full().h_full().gap(8.0).child(discover_bar(s, k, layer)).child(body)
}
