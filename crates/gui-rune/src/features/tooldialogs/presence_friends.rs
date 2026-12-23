//! The friend picker of a room rule: the chosen ones as chips, and every friend
//! in a searchable list.

use std::borrow::Cow;
use std::rc::Rc;

use rune::{El, col, el, row, text};
use rune_kit::{IconButton, Kit};
use serde_json::Value;

use super::export;
use super::export_model::Person;
use super::frame::{field, note, words};
use super::presence;
use super::presence_model as model;
use super::presence_parts as parts;
use crate::state::State;
use crate::ui::icons;

const ROW: f32 = 28.0;
const SHOWN: f32 = 6.0;

/// (id, shown) of every friend whose name holds `wanted`.
pub(super) fn matching(people: &[Person], wanted: &str) -> Vec<(String, String)> {
    let wanted = wanted.trim().to_lowercase();
    people
        .iter()
        .map(|person| {
            let name = if person.name.is_empty() { &person.id } else { &person.name };
            (person.id.clone(), name.clone())
        })
        .filter(|(_, name)| name.to_lowercase().contains(&wanted))
        .collect()
}

fn toggle(s: &mut State, id: &str) {
    presence::change(s, |rule| model::toggle(rule, "specificFriendIds", id));
}

fn chip(k: &Kit, id: &str, name: &str) -> El {
    let remove = format!("{} {name}", words("common.actions.remove"));
    let gone = id.to_owned();
    row()
        .gap(2.0)
        .items_center()
        .pl(8.0)
        .radius(6.0)
        .fill(k.c.surface_raised)
        .child(text(name.to_owned()).font(k.ty.small).color(k.c.text_base))
        .child(
            IconButton::new(&icons::X)
                .label(remove.clone())
                .help(remove)
                .on_press(move |s: &mut State| toggle(s, &gone))
                .build(k)
                .key(format!("friend-chip:{id}")),
        )
}

pub(super) fn picker(s: &State, k: &Kit, rule: &Value) -> El {
    let data = &s.features.tooldialogs.presence;
    let chosen = model::strings(rule, "specificFriendIds");
    let all = export::friends(s);
    let everyone = matching(&all, "");
    let named = |id: &str| {
        everyone
            .iter()
            .find(|(have, _)| have == id)
            .map_or_else(|| id.to_owned(), |(_, name)| name.clone())
    };
    let mut body = col().w_full().gap(6.0);
    if !chosen.is_empty() {
        body = body.child(
            row()
                .w_full()
                .gap(6.0)
                .flex_wrap()
                .children(chosen.iter().map(|id| chip(k, id, &named(id)))),
        );
    }
    let search = words("common.actions.search");
    body = body.child(parts::input(
        k,
        "presence-friend-search",
        &search,
        &data.fields.friend_search,
        |f| &mut f.friend_search,
        |_, _| {},
    ));
    let found = Rc::new(matching(&all, &data.fields.friend_search.text));
    if found.is_empty() {
        body = body.child(note(k, words("common.no_matching_records")));
    } else {
        let (keys, rows, kit) = (Rc::clone(&found), Rc::clone(&found), k.clone());
        let list = crate::ui::rows(
            "presence-friend-list",
            found.len(),
            ROW,
            move |_, index| {
                Cow::Owned(keys.get(index).map_or_else(String::new, |(id, _)| id.clone()))
            },
            move |_, index| {
                let Some((id, name)) = rows.get(index) else { return el() };
                let pick = id.clone();
                parts::check(
                    &kit,
                    format!("presence-friend:{id}"),
                    name,
                    chosen.contains(id),
                    move |s| toggle(s, &pick),
                )
                .h(ROW)
            },
        );
        let height = ROW * (found.len() as f32).min(SHOWN);
        body = body.child(el().w_full().h(height).shrink().child(list));
    }
    field(k, &words("common.affinity.friend"), body)
}
