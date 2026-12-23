//! The events tab and the overview's summary of them.

use chrono::Utc;
use rune::{El, col, row, text};
use rune_kit::{ButtonVariant, Kit, Menu, Spinner};
use serde_json::Value;

use super::events::{can_manage, delete, follow, following, ics, is_following, reload, Ics};
use super::model::{date, first, str_of};
use super::widgets::{button, caption, note, problem, scroller};
use super::{Tab, event_form, events_model as model, head, load, menu};
use crate::i18n;
use crate::state::State;
use crate::store::Load;

fn actions(s: &State, k: &Kit, layer: &mut Vec<El>, event: &Value) -> El {
    let event_id = model::id(event).to_owned();
    let key = format!("event-menu-{event_id}");
    let group = model::group_id(event);
    let group = if group.is_empty() { s.features.groupview.id.clone() } else { group.to_owned() };
    let link = format!("https://vrchat.com/home/group/{group}/calendar/{event_id}");
    let following = is_following(s, event);
    let label = if following {
        i18n::display("dialog.tools.label.unfollow_event")
    } else {
        i18n::display("dialog.tools.label.follow_event")
    };
    let (follow_id, owner) = (event_id.clone(), group);
    let follow_button = button(k, &format!("event-follow-{event_id}"), &label, ButtonVariant::Ghost, move |s, _| {
        follow(s, follow_id.clone(), owner.clone(), !following);
    });
    let (export, download) = (event.clone(), event.clone());
    let trigger_key = key.clone();
    let trigger = button(k, &format!("{key}-button"), &i18n::display("accessibility.more"), ButtonVariant::Ghost, move |s, _| {
        s.ui.toggle(&trigger_key);
    });
    let mut list = Menu::new(key.clone())
        .trigger(trigger)
        .open(s.ui.is_open(&key))
        .on_close(|s: &mut State| s.ui.open = None)
        .item(menu::item(&i18n::display("dialog.tools.action.copy_event_link"), move |s, tx| {
            super::actions::copy(s, tx, &link);
        }))
        .item(menu::item(&i18n::display("dialog.group_calendar.event_card.export_to_calendar"), move |s, _| {
            ics(s, &export, Ics::Open);
        }))
        .item(menu::item(&i18n::display("dialog.group_calendar.event_card.download_ics"), move |s, _| {
            ics(s, &download, Ics::Save);
        }));
    if can_manage(s) {
        let edit = event.clone();
        let title = str_of(event, "title").to_owned();
        list = list
            .separator()
            .item(menu::item(&i18n::display("dialog.group_event_edit.edit_header"), move |s, _| {
                event_form::open(s, Some(&edit));
            }))
            .item(menu::item(&i18n::display("dialog.group_event_edit.delete"), move |s, _| {
                delete(s, event_id.clone(), title.clone());
            })
            .danger(true));
    }
    row().w_full().gap(4.0).items_center().child(follow_button).child(list.build(k, layer))
}

fn title_of(event: &Value) -> String {
    let title = str_of(event, "title").trim();
    if title.is_empty() {
        i18n::display("dialog.group_calendar.event_card.untitled_event")
    } else {
        title.to_owned()
    }
}

fn state_line(event: &Value) -> Option<String> {
    if model::cancelled(str_of(event, "title")) {
        return None;
    }
    Some(match model::status(event, Utc::now())? {
        model::Status::Live => i18n::display("dialog.group_calendar.discover.live"),
        model::Status::Upcoming => i18n::display("dialog.group_calendar.discover.upcoming"),
        model::Status::Ended => i18n::display("group_event_hover_card.ended"),
    })
}

/// One series: the chosen date, the other dates, and its actions.
fn entry(s: &State, k: &Kit, layer: &mut Vec<El>, series: &[&Value]) -> El {
    let key = series.first().map(|event| model::id(event).to_owned()).unwrap_or_default();
    let picked = s.features.groupview.events.picked.get(&key);
    let at = picked
        .and_then(|picked| series.iter().position(|event| model::id(event) == picked))
        .unwrap_or_else(|| model::current(series, Utc::now()));
    let Some(&event) = series.get(at) else {
        return col();
    };
    let when = match model::weekly(series) {
        Some(weekday) => i18n::display_with(
            "dialog.group_calendar.series.weekly",
            &[("weekday", &weekday), ("time", &model::range(event, false))],
        ),
        None => model::range(event, true),
    };
    let status = state_line(event);
    let when = status.map_or(when.clone(), |status| format!("{when} · {status}"));
    let mut title = title_of(event);
    if is_following(s, event) {
        title = format!("★ {title}");
    }
    let image = first(event, &["imageUrl", "thumbnailImageUrl"]);
    let group = &s.features.groupview.profile;
    let image = if image.is_empty() { first(group, &["bannerUrl", "iconUrl"]) } else { image };
    let mut words = col()
        .grow(1.0)
        .w(0.0)
        .gap(2.0)
        .child(text(title.clone()).font(k.ty.ui_medium).color(k.c.text_base).wrap())
        .child(note(k, &when));
    let description = str_of(event, "description");
    if !description.is_empty() {
        words = words.child(super::widgets::expandable(s, k, &format!("event:{key}"), description, 2, Vec::new()));
    }
    words = words.child(note(k, &details(event)));
    let mut body = col().key(format!("event-{key}")).w_full().py(8.0).gap(4.0).child(
        row().w_full().gap(8.0).items_start()
            .child(head::zoomable(s, k, &format!("event-image-{key}"), image, &title, 88.0, 50.0))
            .child(words),
    );
    if series.len() > 1 {
        let mut dates = row().w_full().gap(4.0).flex_wrap();
        let all = s.features.groupview.expanded.contains(&format!("dates:{key}"));
        let visible = if all { series.len() } else { series.len().min(7.max(at + 1)) };
        for (index, other) in series.iter().enumerate().take(visible) {
            let (series_key, other_id) = (key.clone(), model::id(other).to_owned());
            let mut label = model::day(other);
            if is_following(s, other) {
                label = format!("★ {label}");
            }
            dates = dates.child(crate::ui::chip(k, &format!("date-{key}-{index}"), &label, index == at, move |s, _| {
                s.features.groupview.events.picked.insert(series_key.clone(), other_id.clone());
            }));
        }
        if visible < series.len() {
            let name = format!("dates:{key}");
            let label = format!("+{}", series.len() - visible);
            dates = dates.child(button(k, &format!("dates-more-{key}"), &label, ButtonVariant::Ghost, move |s, _| {
                super::widgets::toggle(s, &name);
            }));
        }
        body = body.child(dates);
    }
    body.child(actions(s, k, layer, event))
}

/// What React's hover card added: category, access, interest and reach.
fn details(event: &Value) -> String {
    let mut parts = Vec::new();
    let category = str_of(event, "category");
    if !category.is_empty() {
        parts.push(i18n::display(&format!("dialog.group_event_edit.categories.{category}")));
    }
    let access = str_of(event, "accessType");
    if !access.is_empty() {
        parts.push(i18n::display(&format!("dialog.group_event_edit.access_{access}")));
    }
    if let Some(count) = event["interestedUserCount"].as_u64() {
        parts.push(i18n::t("ui.groupview.interested", "{count} interested").replace("{count}", &count.to_string()));
    }
    let platforms = super::model::strings(&event["platforms"]);
    parts.extend(platforms.iter().map(|it| i18n::display(&format!("dialog.group_event_edit.platform_values.{it}"))));
    parts.extend(super::model::strings(&event["languages"]));
    let created = str_of(event, "createdAt");
    if !created.is_empty() {
        parts.push(format!("{} {}", i18n::display("dialog.group.posts.created_at"), date(created)));
    }
    parts.join(" · ")
}

pub fn has_summary(s: &State) -> bool {
    let events = &s.features.groupview.events;
    !events.rows.is_empty() || !matches!(events.load, Load::Ready | Load::Idle)
}

/// Up to three events, on the overview.
pub fn summary(s: &State, k: &Kit) -> El {
    let events = &s.features.groupview.events;
    if events.rows.is_empty() {
        return match &events.load {
            Load::Loading => Spinner::new().build(k),
            Load::Failed(error) => problem(k, error),
            _ => note(k, &i18n::display("dialog.group.overview.no_recent_events")),
        };
    }
    let (upcoming, past) = model::split(&events.rows, Utc::now());
    let mut body = col().w_full().gap(2.0);
    for event in upcoming.into_iter().chain(past).take(3) {
        let id = model::id(event).to_owned();
        let (when, title) = (model::range(event, true), title_of(event));
        let open = row()
            .key(format!("event-summary-{id}"))
            .role("button")
            .label(format!("{title}, {when}"))
            .h(28.0)
            // Its words line up with the heading; the room around them shows under the pointer.
            .px(8.0)
            .mx(-8.0)
            .gap(12.0)
            .items_center()
            .radius(8.0)
            .hover_fill(k.c.hover)
            .on_press_tx(|s: &mut State, tx| load::show(s, Tab::Events, tx))
            .child(text(title).font(k.ty.small_medium).color(k.c.text_base).grow(1.0).w(0.0).truncate())
            .child(text(when).font(k.ty.small).color(k.c.text_muted));
        body = body.child(open);
    }
    body
}

fn section(s: &State, k: &Kit, layer: &mut Vec<El>, title: &str, series: Vec<Vec<&Value>>, empty: &str) -> El {
    let body = col().w_full().gap(4.0).child(caption(k, title));
    if series.is_empty() {
        return body.child(note(k, empty));
    }
    let cells = series.iter().map(|events| entry(s, k, layer, events)).collect();
    body.child(crate::ui::flow::spread(s, 420.0, cells))
}

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>, pad: f32) -> El {
    let events = &s.features.groupview.events;
    let count = i18n::display_with(
        "dialog.group_calendar.events_count_short",
        &[("count", &events.rows.len().to_string())],
    );
    let mut bar = row().w_full().gap(6.0).items_center().child(note(k, &count).grow(1.0).w(0.0));
    if can_manage(s) {
        bar = bar.child(button(k, "event-create", &i18n::display("dialog.group.actions.create_event"), ButtonVariant::Neutral, |s, _| {
            event_form::open(s, None);
        }));
    }
    bar = bar.child(button(k, "event-refresh", &i18n::display("common.actions.refresh"), ButtonVariant::Ghost, |s, _| {
        reload(s);
        following(s);
    }));
    let mut body = col().gap(12.0).child(bar);
    if let Load::Failed(error) = &events.load {
        body = body.child(problem(k, error));
    }
    if events.rows.is_empty() {
        body = match events.load {
            Load::Loading => body.child(Spinner::new().build(k)),
            Load::Ready => body.child(note(k, &i18n::display("dialog.group.events.no_events"))),
            _ => body,
        };
    } else {
        let (upcoming, past) = model::split(&events.rows, Utc::now());
        let past: Vec<Vec<&Value>> = past.into_iter().map(|event| vec![event]).collect();
        body = body
            .child(section(s, k, layer, &i18n::display("dialog.group.info.upcoming_events"), model::series(&upcoming), &i18n::display("dialog.group.events.no_upcoming_events")))
            .child(section(s, k, layer, &i18n::display("dialog.group.info.past_events"), past, &i18n::display("dialog.group.events.no_past_events")));
    }
    scroller("group-events", pad, body)
}
