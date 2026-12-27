//! The tables as two-line rows, where a phone or a portrait screen has no room for columns.

use std::rc::Rc;

use rune::{El, col, row, spacer, text};
use rune_kit::{Checkbox, Kit};
use serde_json::Value;

use super::{Tab, cells, logs, record, table};
use crate::entitydialog::Kind as Entity;
use crate::features::groups::host::{str_of, when};
use crate::features::groups::widgets::{picture, words};
use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};

const USER: f32 = 54.0;
const LOG: f32 = 72.0;

/// The members, bans, invites, requests or blocks.
pub fn users(s: &State, k: &Kit, rows: Rc<Vec<Value>>) -> El {
    let tab = s.features.groups.moderate.tab;
    let (count, ids, kit) = (rows.len(), rows.clone(), k.clone());
    inset(ui::rows(
        &format!("moderation-list-{}", tab.key()),
        count,
        USER,
        move |_: &State, at| record::user_id(&ids[at]).to_owned().into(),
        move |s: &State, at| table::more_on_last(s, tab, at, count, user(s, &kit, tab, &rows[at])),
    ))
}

/// The desk has a margin; a phone's rows go to the edge.
fn inset(list: El) -> El {
    if ui::phone() {
        return list;
    }
    col().w_full().h_full().px(8.0).child(list.grow(1.0).min_h(0.0))
}

fn user(s: &State, k: &Kit, tab: Tab, entry: &Value) -> El {
    let moderate = &s.features.groups.moderate;
    let (id, name) = (record::user_id(entry).to_owned(), record::label(entry));
    let day = i18n::moment::written_day(record::date(entry));
    let about = [day, record::detail(&moderate.profile, entry).replace('\n', " ")];
    let about: Vec<String> = about.into_iter().filter(|part| !part.is_empty()).collect();
    let pick = table::selectable(tab).then(|| {
        let user = id.clone();
        Checkbox::new(moderate.table().selected.contains(&id))
            .label(format!("{} {name}", i18n::display("common.actions.select")))
            .hide_label()
            .on_toggle(move |s: &mut State| cells::toggle(s, &user))
            .build(k)
            .key(format!("select-{id}"))
    });
    let shown = name.clone();
    let open = row()
        .key(format!("open-{id}"))
        .role("button")
        .label(name.clone())
        .grow(1.0)
        .w(0.0)
        .h_full()
        .gap(10.0)
        .items_center()
        .child(picture(s, k, record::picture(entry), 34.0, 17.0, &icons::USERS_ROUND))
        .child(words(k, &name, &about.join(" \u{b7} ")))
        .on_press_tx(move |s: &mut State, tx| cells::open_user(s, &id, &shown, tx));
    row()
        .w_full()
        .h(USER)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .children(pick)
        .child(open)
        .child(cells::actions_cell(s, k, entry))
}

/// The audit log: what was done and when, then who did it, then what changed.
pub fn log(k: &Kit, rows: Rc<Vec<Value>>) -> El {
    let (count, ids, kit) = (rows.len(), rows.clone(), k.clone());
    inset(ui::rows(
        "moderation-log-list",
        count,
        LOG,
        move |_: &State, at| format!("{at}-{}", str_of(&ids[at], "id")).into(),
        move |_: &State, at| event(&kit, &rows[at]),
    ))
}

fn event(k: &Kit, entry: &Value) -> El {
    let actor = logs::actor(entry);
    let id = str_of(entry, "actorId").to_owned();
    let target = str_of(entry, "targetId").to_owned();
    let about = str_of(entry, "description").replace('\n', " ");
    let changed = logs::data_lines(&entry["data"]).replace('\n', " \u{b7} ");
    let line = |words: String, color| text(words).font(k.ty.small).color(color).truncate().w_full();
    let head = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            text(logs::type_name(str_of(entry, "eventType")))
                .font(k.ty.ui_medium)
                .color(k.c.text_base)
                .truncate()
                .shrink()
                .min_w(0.0),
        )
        .child(spacer())
        .child(text(when(logs::created(entry))).font(k.ty.small).color(k.c.text_faint));
    // VRChat's own words mostly start with who did it.
    let about = if about.is_empty() { actor.clone() } else { about };
    let out = col()
        .w_full()
        .h(LOG)
        .px(8.0)
        .gap(2.0)
        .justify_center()
        .child(head)
        .child(line(about, k.c.text_muted))
        .children((!changed.is_empty()).then(|| line(changed, k.c.text_faint)));
    if target.starts_with("wrld_") {
        let world = crate::location::parse_location(&target).world_id;
        return out.role("button").label(target).on_press_tx(move |s: &mut State, tx| {
            let name = crate::features::now::info::world_name(s, &world, None);
            crate::shell::inspect(s, Entity::World, &world, &name, tx);
        });
    }
    if id.is_empty() {
        return out;
    }
    out.role("button").label(actor.clone()).on_press_tx(move |s: &mut State, tx| cells::open_user(s, &id, &actor, tx))
}
