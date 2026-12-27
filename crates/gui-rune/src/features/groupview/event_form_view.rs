//! The event editor.

use chrono::Utc;
use rune::{El, TextEdit, col, row};
use rune_kit::{Kit, SegmentedControl};

use super::event_model::{self as model, Fault, Form};
use super::model::{role_name, roles, str_of};
use super::widgets::{area, button, check, checks, flip, footer, form, group, hinted, input, languages, locked, note, problem, scrolling, select};
use super::{editor, event_form, events, image_field};
use crate::i18n;
use crate::state::State;

fn edited(s: &mut State) -> &mut Form {
    &mut s.features.groupview.forms.event
}

fn key(name: &str) -> String {
    i18n::display(&format!("dialog.group_event_edit.{name}"))
}

fn options(values: &[&str], prefix: &str) -> Vec<(String, String)> {
    values.iter().map(|value| ((*value).to_owned(), key(&format!("{prefix}.{value}")))).collect()
}

fn counted(k: &Kit, label: &str, edit: &TextEdit, max: usize) -> String {
    let _ = k;
    format!("{} ({}/{max})", label, edit.text.chars().count())
}

fn timing(k: &Kit, event: &Form, faults: &[Fault]) -> El {
    let format = i18n::t("ui.groupview.date_format", "YYYY-MM-DD HH:MM");
    let mut starts = input(k, "event-starts", &format!("{} ({format})", key("starts_at")), &event.starts, |s| &mut edited(s).starts);
    if faults.contains(&Fault::StartInPast) {
        starts = hinted(starts, problem(k, &key("start_in_past")));
    }
    let mut ends = input(k, "event-ends", &format!("{} ({format})", key("ends_at")), &event.ends, |s| &mut edited(s).ends);
    if faults.contains(&Fault::DateRange) {
        ends = hinted(ends, problem(k, &key("invalid_date_range")));
    }
    if faults.contains(&Fault::Dates) {
        ends = hinted(ends, problem(k, &i18n::t("ui.groupview.bad_date", "Enter both dates as shown")));
    }
    col().w_full().gap(12.0).child(starts).child(ends)
}

fn repeat(s: &State, k: &Kit, layer: &mut Vec<El>, event: &Form) -> El {
    let repeats: Vec<&str> = model::REPEATS
        .into_iter()
        // VRChat cannot turn a series back into a single event.
        .filter(|value| *value != "none" || !event.had_recurrence)
        .collect();
    let mut body = col().w_full().gap(12.0).child(select(
        s, k, layer, "event-repeat", &key("repeat"), &event.repeat,
        options(&repeats, "repeat_values"),
        |s, value, _| edited(s).repeat = value.to_owned(),
    ));
    if event.repeat == "none" {
        return body;
    }
    body = body.child(input(k, "event-interval", &key("repeat_every"), &event.interval, |s| &mut edited(s).interval));
    if event.repeat == "weekly" {
        body = body.child(select(
            s, k, layer, "event-pattern", &key("weekly_pattern"), &event.pattern,
            options(&model::PATTERNS, "weekly_pattern_values"),
            |s, value, _| edited(s).pattern = value.to_owned(),
        ));
        if event.pattern == "custom" {
            let mut days = row().w_full().gap(4.0).flex_wrap();
            for (day, name) in model::WEEKDAYS {
                let on = event.days.iter().any(|picked| picked == day);
                let label = i18n::display(&format!("common.days.{name}"));
                days = days.child(crate::ui::chip(k, &format!("event-day-{day}"), &label, on, move |s, _| {
                    flip(&mut edited(s).days, day);
                }));
            }
            body = body.child(days);
        }
    }
    body = body.child(select(
        s, k, layer, "event-repeat-end", &key("ends"), &event.repeat_end,
        options(&model::ENDS, "ends_values"),
        |s, value, _| edited(s).repeat_end = value.to_owned(),
    ));
    match event.repeat_end.as_str() {
        "afterOccurrences" => body.child(input(k, "event-count", &key("occurrence_count"), &event.count, |s| &mut edited(s).count)),
        "afterDate" => body.child(input(k, "event-end-date", &key("end_date"), &event.end_date, |s| &mut edited(s).end_date)),
        _ => body,
    }
}

fn audience(s: &State, k: &Kit, layer: &mut Vec<El>, event: &Form) -> El {
    let profile = &s.features.groupview.profile;
    let labels = [key("access_group"), key("access_public")];
    // A private group's events stay inside it.
    let access = if str_of(profile, "privacy") == "private" {
        note(k, &key("access_group"))
    } else {
        SegmentedControl::new(&labels, Some(usize::from(event.public)))
            .label(key("access_type"))
            .on_pick(|s: &mut State, at, _| edited(s).public = at == 1)
            .fit()
            .build(k)
            .key("event-access")
    };
    let mut body = col()
        .w_full()
        .gap(12.0)
        .child(group(k, &key("access_type"), access))
        .child(select(
            s, k, layer, "event-category", &key("category"), &event.category,
            options(&model::CATEGORIES, "categories"),
            |s, value, _| edited(s).category = value.to_owned(),
        ))
        .child(hinted(
            input(k, "event-tags", &key("tags"), &event.tags, |s| &mut edited(s).tags),
            note(k, &key("tags_help")),
        ))
        .child(languages(
            s, k, layer, "event-language", &i18n::display("dialog.user.label.languages"),
            &event.languages, model::LANGUAGE_LIMIT, |s, act| act(&mut edited(s).languages),
        ));
    let mut platforms = row().w_full().pt(2.0).gap(16.0).flex_wrap();
    for platform in model::PLATFORMS {
        let on = event.platforms.iter().any(|picked| picked == platform);
        let label = key(&format!("platform_values.{platform}"));
        platforms = platforms.child(check(k, &format!("event-platform-{platform}"), &label, on, true, move |s| {
            flip(&mut edited(s).platforms, platform);
        }));
    }
    body = body.child(group(k, &key("platforms"), platforms));
    if !roles(profile).is_empty() {
        let mut list = Vec::new();
        for role in roles(profile) {
            let id = str_of(role, "id").to_owned();
            if id.is_empty() {
                continue;
            }
            let on = event.role_ids.contains(&id);
            list.push(check(k, &format!("event-role-{id}"), &role_name(str_of(role, "name")), on, true, move |s| {
                flip(&mut edited(s).role_ids, &id);
            }));
        }
        let list = hinted(note(k, &key("roles_help")), checks(list));
        body = body.child(group(k, &i18n::display("dialog.group.info.roles"), list));
    }
    body
}

pub fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let gv = &s.features.groupview;
    if !events::can_manage(s) {
        return;
    }
    let event = &gv.forms.event;
    let faults = event.faults(Utc::now());
    let editing = !event.event_id.is_empty();
    let mut body = form("group-event-form")
        .child(input(k, "event-title", &counted(k, &key("title"), &event.title, model::TITLE_MAX), &event.title, |s| &mut edited(s).title))
        .child(area(k, "event-description", &counted(k, &key("description"), &event.description, model::DESCRIPTION_MAX), &event.description, 4, |s| &mut edited(s).description))
        .child(timing(k, event, &faults));
    if !event.series_occurrence {
        body = body.child(repeat(s, k, layer, event));
    }
    body = body.child(audience(s, k, layer, event));
    for (name, label, edit, on) in [
        ("event-host-minutes", "host_early_join", &event.host_minutes, (|s| &mut edited(s).host_minutes) as super::widgets::Edit),
        ("event-guest-minutes", "guest_early_join", &event.guest_minutes, |s| &mut edited(s).guest_minutes),
        ("event-close-minutes", "close_after_end", &event.close_minutes, |s| &mut edited(s).close_minutes),
    ] {
        // VRChat only takes these when the event is made.
        let label = key(label);
        body = body.child(if editing { locked(k, name, &label, edit) } else { input(k, name, &label, edit, on) });
    }
    if faults.contains(&Fault::Minutes) {
        body = body.child(problem(k, &i18n::t("ui.groupview.bad_minutes", "Minutes must be a whole number from 0 to 60")));
    }
    if !editing {
        body = body.child(check(k, "event-notify", &i18n::t("ui.groupview.notify_members", "Notify the group's members"), event.notify, true, |s| {
            let form = edited(s);
            form.notify = !form.notify;
        }));
    }
    // The pictures can be a hundred, so they come last.
    body = body.child(image_field::view(s, k));
    let delete = editing.then(|| {
        button(k, "event-delete", &key("delete"), rune_kit::ButtonVariant::Danger, |s, _| {
            let form = &s.features.groupview.forms.event;
            let (id, title) = (form.event_id.clone(), form.title.text.clone());
            events::delete(s, id, title);
        })
    });
    let action = if editing { i18n::display("common.actions.save") } else { key("create_header") };
    let enabled = !gv.forms.saving && faults.is_empty();
    let body = form("group-event-dialog-body")
        .child(scrolling("group-event", body))
        .child(footer(k, &action, enabled, delete, |s, _| event_form::submit(s)));
    let title = key(if editing { "edit_header" } else { "create_header" });
    editor::shell(k, layer, "group-event-dialog", &title, str_of(&gv.profile, "name"), 560.0, body);
}
