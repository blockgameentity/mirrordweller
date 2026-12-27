//! Controls the rule editors share: text fields, checklists and the actions.

use rune::{El, TextEdit, col, row};
use rune_kit::{Checkbox, Kit, TextInput};
use serde_json::Value;

use super::frame::{field, line, select, switch, words};
use super::presence::{self, Fields, Presence};
use super::presence_model as model;
use super::presence_view::key;
use crate::state::State;
use crate::ui::icons;

/// Checklists longer than this can be searched.
const SEARCH_ABOVE: usize = 12;
const STATUS_LENGTH: usize = 32;

/// A text field of the editor; `changed` runs after each edit.
pub(super) fn input(
    k: &Kit,
    id: &str,
    label: &str,
    edit: &TextEdit,
    field: fn(&mut Fields) -> &mut TextEdit,
    changed: impl Fn(&mut State, String) + 'static,
) -> El {
    TextInput::new(edit)
        .label(label.to_owned())
        .width(None)
        .on_edit(move |s: &mut State| field(&mut s.features.tooldialogs.presence.fields))
        .on_change(move |s: &mut State, _tx| {
            let text = field(&mut s.features.tooldialogs.presence.fields).text.clone();
            changed(s, text);
        })
        .build(k)
        .key(id.to_owned())
}

/// The search above a long checklist.
pub(super) fn search_input(
    k: &Kit,
    id: &str,
    edit: &TextEdit,
    field: fn(&mut Fields) -> &mut TextEdit,
) -> El {
    let label = words("common.actions.search");
    TextInput::new(edit)
        .label(label.clone())
        .placeholder(label)
        .leading_icon(&icons::SEARCH)
        .width(None)
        .on_edit(move |s: &mut State| field(&mut s.features.tooldialogs.presence.fields))
        .build(k)
        .key(id.to_owned())
}

/// Checks in columns, as many as there is room for.
pub(super) fn check_grid(checks: impl IntoIterator<Item = El>) -> El {
    let cells = checks.into_iter().map(|check| check.w(136.0).h(28.0));
    row().w_full().flex_wrap().children(cells)
}

pub(super) fn check(
    k: &Kit,
    id: String,
    label: &str,
    on: bool,
    toggle: impl Fn(&mut State) + 'static,
) -> El {
    Checkbox::new(on).label(label.to_owned()).on_toggle(toggle).build(k).key(id).gap(8.0)
}

/// Picks any number of `choices` into the rule's list `list`.
pub(super) fn checklist(
    k: &Kit,
    data: &Presence,
    list: &'static str,
    choices: &[(String, String)],
    chosen: &[String],
) -> El {
    let mut out = col().w_full().gap(4.0);
    let searchable = choices.len() > SEARCH_ABOVE;
    let wanted = data.fields.list_search.text.trim().to_lowercase();
    if searchable {
        out = out.child(search_input(k, "presence-list-search", &data.fields.list_search, |f| {
            &mut f.list_search
        }));
    }
    let mut rows = col().w_full().gap(4.0);
    for (value, shown) in choices {
        if searchable && !shown.to_lowercase().contains(&wanted) {
            continue;
        }
        let pick = value.clone();
        rows = rows.child(check(
            k,
            format!("presence-{list}:{value}"),
            shown,
            chosen.contains(value),
            move |s| presence::change(s, |rule| model::toggle(rule, list, &pick)),
        ));
    }
    out.child(rows)
}

/// The status and status message a matching rule sets.
pub(super) fn actions(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    data: &Presence,
    rule: &Value,
    body: El,
) -> El {
    let mut items = vec![(String::new(), key("do_not_change"))];
    items.extend(model::STATUSES.iter().map(|(value, label)| ((*value).to_owned(), words(label))));
    let label = key("status");
    let current = model::status(rule).unwrap_or_default();
    let choice =
        select(s, k, layer, "presence-status", &label, 220.0, items, current, |s, value, _tx| {
            presence::change(s, |rule| {
                model::set_action(rule, "status", (!value.is_empty()).then_some(value));
            });
        });
    let description = model::description(rule);
    let on = description.is_some();
    let signature = key("signature");
    let mut body = body
        .child(field(k, &label, choice))
        .child(line(
            k,
            &signature,
            None,
            switch(k, "presence-signature", &signature, on, true, move |s, _tx| {
                let data = &mut s.features.tooldialogs.presence;
                data.fields.description = TextEdit::default();
                presence::change(s, |rule| {
                    model::set_action(rule, "statusDescription", (!on).then(String::new));
                });
            }),
        ));
    if on {
        let placeholder = words("view.settings.general.automation.status_description_placeholder");
        let length = data.fields.description.text.chars().count();
        body = body
            .child(input(
                k,
                "presence-description",
                &placeholder,
                &data.fields.description,
                |f| &mut f.description,
                |s, text| {
                    let short: String = text.chars().take(STATUS_LENGTH).collect();
                    if short != text {
                        s.features.tooldialogs.presence.fields.description =
                            TextEdit::new(short.clone());
                    }
                    presence::change(s, |rule| {
                        model::set_action(rule, "statusDescription", Some(short));
                    });
                },
            ))
            .child(row().w_full().child(rune::spacer()).child(
                rune::text(format!("{length}/{STATUS_LENGTH}")).font(k.ty.small).color(k.c.text_faint),
            ));
    }
    body
}
