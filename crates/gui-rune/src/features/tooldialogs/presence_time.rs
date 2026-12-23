//! The editor of a schedule rule.

use rune::{El, col, row};
use rune_kit::Kit;
use serde_json::Value;

use super::frame::{field, line, note, switch, warning, words};
use super::presence::{self, Fields, Presence};
use super::presence_model as model;
use super::presence_parts as parts;
use super::presence_view::key;
use crate::state::State;

pub(super) fn editor(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    body: El,
    data: &Presence,
    rule: &Value,
) -> El {
    let time = |k: &Kit, name: &'static str, field_of: fn(&mut Fields) -> &mut rune::TextEdit| {
        let label = key(name);
        let edit = if name == "start" { &data.fields.start } else { &data.fields.end };
        let input = parts::input(k, &format!("presence-{name}"), &label, edit, field_of, move |s, text| {
            // Half a time is not saved; the warning below says so.
            if let Some(time) = model::clock(&text) {
                presence::change(s, |rule| {
                    model::set_window(rule, |window| window[name] = time.into());
                });
            }
        });
        field(k, &label, input).grow(1.0).w(0.0)
    };
    let mut body = body.child(
        row()
            .w_full()
            .gap(8.0)
            .child(time(k, "start", |f| &mut f.start))
            .child(time(k, "end", |f| &mut f.end)),
    );
    let bad = [&data.fields.start, &data.fields.end]
        .iter()
        .any(|edit| model::clock(&edit.text).is_none());
    if bad {
        body = body.child(warning(k, "HH:MM, 00:00–23:59"));
    } else if model::time_of(rule, "start") == model::time_of(rule, "end") {
        body = body.child(note(k, key("same_start_end_hint")));
    }

    let chosen = model::days(rule);
    let mut days = row().w_full().gap(20.0).flex_wrap();
    for (index, label) in model::DAYS.iter().enumerate() {
        let day = index as i64 + 1;
        days = days.child(parts::check(
            k,
            format!("presence-day:{day}"),
            &words(label),
            chosen.contains(&day),
            move |s| presence::change(s, |rule| model::toggle_day(rule, day)),
        ));
    }
    let mut when = col().w_full().gap(4.0).child(days);
    if chosen.is_empty() {
        when = when.child(note(k, key("run_every_day_hint")));
    }
    body = body.child(field(k, &key("days"), when));

    let in_game = model::only_in_game(rule);
    let restore = rule["restorePreviousState"] != false;
    let game = key("only_when_game_running");
    let previous = key("restore_previous_status");
    body = body
        .child(line(
            k,
            &game,
            Some(&key("only_when_game_running_description")),
            switch(k, "presence-game", &game, in_game, true, move |s, _tx| {
                presence::change(s, |rule| model::set_only_in_game(rule, !in_game));
            }),
        ))
        .child(line(
            k,
            &previous,
            Some(&key("restore_previous_status_description")),
            switch(k, "presence-restore", &previous, restore, true, move |s, _tx| {
                presence::change(s, |rule| rule["restorePreviousState"] = (!restore).into());
            }),
        ));
    parts::actions(s, k, layer, data, rule, body)
}
