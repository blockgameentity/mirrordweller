//! One event, or one series of events, as a row.

use chrono::{DateTime, Local, TimeDelta};
use rune::{El, col, el, row, text};
use rune_kit::{Kit, MenuItem};
use serde_json::Value;

use super::actions::{self, Ics};
use super::model::{self, Status};
use crate::entitydialog::Kind as Entity;
use crate::features::groups::widgets::{icon_button, item, menu, more, note, picture};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

/// Where the row is shown, which decides what it has to say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Under a day's heading: the group is named, the date is not.
    Day,
    /// Under a group's heading.
    Group,
    /// In the discovery list: group and date.
    Discover,
}

pub(super) fn status_line(k: &Kit, event: &Value, place: Place, now: DateTime<Local>) -> Option<El> {
    if model::cancelled(event) {
        return None;
    }
    let (label, color) = match model::status(event, now)? {
        Status::Live => (i18n::display("group_event_hover_card.live"), k.c.success.fg),
        Status::Ended => (i18n::display("group_event_hover_card.ended"), k.c.text_faint),
        Status::Upcoming => {
            let start = model::starts(event)?;
            if place == Place::Day && start - now > TimeDelta::hours(24) {
                return None;
            }
            let until = model::until(start, now);
            let label = i18n::display_with("group_event_hover_card.starts_in", &[("time", &until)]);
            (label, k.c.text_muted)
        }
    };
    Some(text(label).font(k.ty.small_medium).color(color))
}

/// The dates of a series; picking one shows it.
fn chips(s: &State, k: &Kit, key: &str, events: &[&Value], shown: usize, now: DateTime<Local>) -> El {
    let all = s.features.groups.calendar.expanded.contains(&format!("dates:{key}"));
    let limit = if all { events.len() } else { 7.max(shown + 1).min(events.len()) };
    let mut line = row().key(format!("dates-{key}")).w_full().gap(4.0).flex_wrap().items_center();
    for (at, event) in events.iter().take(limit).enumerate() {
        let Some(start) = model::starts(event) else {
            continue;
        };
        let mut label = start.format("%m-%d").to_string();
        if actions::is_following(s, event) {
            label.push_str(" \u{2605}");
        }
        let ended = model::status(event, now) == Some(Status::Ended);
        let series = key.to_owned();
        let chip = crate::ui::chip(k, &format!("date-{key}-{at}"), &label, at == shown, move |s, _| {
            s.features.groups.calendar.picked.insert(series.clone(), at);
        });
        line = line.child(if ended { chip.opacity(0.55) } else { chip });
    }
    if limit < events.len() {
        let name = format!("dates:{key}");
        let label = format!("+{}", events.len() - limit);
        line = line.child(
            crate::ui::chip(k, &format!("more-{key}"), &label, false, move |s, _| {
                s.features.groups.calendar.expanded.insert(name.clone());
            })
            .help(i18n::display("dialog.group_calendar.series.show_all_dates")),
        );
    }
    line
}

fn event_menu(s: &State, k: &Kit, layer: &mut Vec<El>, event: &Value, key: &str) -> El {
    let name = format!("event-{key}");
    let trigger = more(k, &name, &i18n::display("view.my_groups.row_actions"));
    let mut list = menu(s, &name, trigger);
    let copy = event.clone();
    list = list.item(item(&i18n::display("dialog.tools.action.copy_event_link"), move |s, tx| {
        actions::copy_link(s, &copy, tx);
    }));
    let entry = |label: &str, to: Ics| -> MenuItem {
        let event = event.clone();
        item(&i18n::display(label), move |s, _| actions::ics(s, &event, to))
    };
    list.item(entry("dialog.group_calendar.event_card.export_to_calendar", Ics::Open))
        .item(entry("dialog.group_calendar.event_card.download_ics", Ics::Save))
        .build(k, layer)
}

fn follow_button(s: &State, k: &Kit, event: &Value, key: &str) -> El {
    let on = actions::is_following(s, event);
    let label = if on {
        i18n::display("dialog.tools.label.unfollow_event")
    } else {
        i18n::display("dialog.tools.label.follow_event")
    };
    let target = event.clone();
    let button = icon_button(k, &format!("follow-{key}"), &icons::STAR, &label, move |s, _| {
        actions::follow(s, &target, !on);
    });
    if on { button.fill(k.c.bg_accent.alpha(0.25)).radius(6.0) } else { button }
}

/// The row of a series (one event is a series of one).
pub fn series(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    key: &str,
    events: &[&Value],
    place: Place,
) -> El {
    let calendar = &s.features.groups.calendar;
    let now = Local::now();
    let shown = calendar
        .picked
        .get(key)
        .copied()
        .filter(|at| *at < events.len())
        .unwrap_or_else(|| model::current(events, now));
    let Some(event) = events.get(shown).copied() else {
        return col();
    };
    let group_id = model::group_id(event).to_owned();
    let group = calendar.group_name(&group_id).to_owned();
    let cancelled = model::cancelled(event);
    let title = model::title(event);
    let mut heading = text(title.clone())
        .font(k.ty.ui_medium)
        .color(if cancelled { k.c.text_muted } else { k.c.text_base })
        .truncate();
    if cancelled {
        heading = heading.strike(0, title.len(), None);
    }
    let when = match model::weekly(events) {
        Some(first) => i18n::display_with(
            "dialog.group_calendar.series.weekly",
            &[
                ("weekday", &first.format("%A").to_string()),
                ("time", &model::clock(first, calendar.hour12)),
            ],
        ),
        None => model::range(event, events.len() > 1 || place == Place::Discover, calendar.hour12),
    };
    let mut facts = row().gap(8.0).items_center().flex_wrap();
    if place != Place::Group {
        facts = facts.child(text(group.clone()).font(k.ty.small).color(k.c.text_muted).truncate());
    }
    facts = facts
        .child(text(when).font(k.ty.small).color(k.c.text_muted))
        .children(status_line(k, event, place, now));

    let open = calendar.expanded.contains(model::id(event));
    let mut body = col().grow(1.0).w(0.0).gap(2.0).child(heading).child(facts);
    if events.len() > 1 {
        body = body.child(chips(s, k, key, events, shown, now));
    }
    if open {
        let about = actions::facts(event).join(" · ");
        if !about.is_empty() {
            body = body.child(note(k, &about));
        }
        let description = model::description(event);
        if !description.is_empty() {
            body = body.child(note(k, &description).color(k.c.text_base));
        }
    }

    let profile = calendar.profiles.get(&group_id);
    let cover = el().shrink().child(picture(s, k, actions::image(event, profile), 48.0, 8.0, &icons::CALENDAR));
    let cover = if cancelled { cover.opacity(0.45) } else { cover };
    let event_key = model::id(event).to_owned();
    let details = if open { &icons::CHEVRON_UP } else { &icons::CHEVRON_DOWN };
    let flip = event_key.clone();
    let toggle = icon_button(
        k,
        &format!("details-{event_key}"),
        details,
        &i18n::display("dialog.avatar.info.sections.details"),
        move |s, _| {
            let expanded = &mut s.features.groups.calendar.expanded;
            if !expanded.remove(&flip) {
                expanded.insert(flip.clone());
            }
        },
    );
    let (inspect_id, inspect_name) = (group_id, group);
    row()
        .key(format!("event-row-{key}"))
        .role("button")
        .label(title)
        .w_full()
        .px(8.0)
        .py(8.0)
        .gap(10.0)
        .items_start()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            if !inspect_id.is_empty() {
                crate::shell::inspect(s, Entity::Group, &inspect_id, &inspect_name, tx);
            }
        })
        .child(cover)
        .child(body)
        .child(follow_button(s, k, event, &event_key))
        .child(event_menu(s, k, layer, event, &event_key))
        .child(toggle)
}
