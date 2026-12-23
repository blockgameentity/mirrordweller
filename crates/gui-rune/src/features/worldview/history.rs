//! My recorded visits to this world, newest first.

use rune::{El, col, row};
use rune_kit::Kit;

use super::load::{self, Visit};
use super::model::duration;
use super::widgets::{date_time, line, note, small};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::ui::Confirm;

/// The panel shows this many; the full table has the rest.
const SHOWN: usize = 100;

pub fn view(s: &State, k: &Kit) -> El {
    let wv = &s.features.worldview;
    let visits = &wv.personal.visits;
    let mut body = col().key("world-visits").w_full().gap(4.0);
    body = body.child(row().child(small(
        k,
        "world-full-history",
        i18n::display("dialog.world.actions.show_previous_instances"),
        |s, tx| {
            let wv = &s.features.worldview;
            let (id, name) = (wv.id.clone(), wv.world.as_ref().map(|w| w.name.clone()).unwrap_or_default());
            crate::features::invites::previous_instances(s, Kind::World, &id, &name, tx);
        },
    )));
    if visits.is_empty() {
        return body.child(note(k, &i18n::display("dialog.previous_instances.empty.no_instance_records")));
    }
    let cells = visits.iter().take(SHOWN).enumerate().map(|(at, visit)| entry(k, at, visit));
    body = body.child(crate::ui::flow::spread(s, 300.0, cells.collect()));
    if visits.len() > SHOWN {
        let rest = i18n::t("ui.worldview.more_visits", "{n} older visits are in the full history")
            .replace("{n}", &(visits.len() - SHOWN).to_string());
        body = body.child(note(k, &rest));
    }
    body
}

fn entry(k: &Kit, at: usize, visit: &Visit) -> El {
    let parsed = parse_location(&visit.location);
    let mut what = format!("#{}", parsed.instance_name);
    if !visit.group_name.is_empty() {
        what = format!("{what} · {}", visit.group_name);
    }
    if !parsed.region.is_empty() {
        what = format!("{} · {what}", parsed.region.to_uppercase());
    }
    let when = format!("{} · {}", date_time(&visit.created_at), duration(visit.time));
    let location = visit.location.clone();
    let gone = location.clone();
    col()
        .key(format!("visit-{at}"))
        .w_full()
        .py(4.0)
        .gap(2.0)
        .child(line(k, &when))
        .child(note(k, &what))
        .child(
            row()
                .gap(4.0)
                .child(small(k, format!("visit-copy-{at}"), i18n::display("common.actions.copy"), move |s, tx| {
                    super::actions::copy(s, tx, &location, "common.actions.copied");
                }))
                .child(small(k, format!("visit-delete-{at}"), i18n::display("common.actions.delete"), move |s, _| {
                    ask_delete(s, gone.clone());
                })),
        )
}

fn ask_delete(s: &mut State, location: String) {
    let confirm = Confirm::new(
        i18n::display("dialog.previous_instances_table.modal.delete_instance_record"),
        location.clone(),
        i18n::display("common.actions.delete"),
        move |s, _| {
            let gone = location.clone();
            s.backend.blocking(
                "game_log_instance_delete_by_location",
                move |host| host.local_data().game_log_instance_delete_by_location(gone),
                |s, result, _| match result {
                    Ok(_) => {
                        s.ui.toasts.success(i18n::display(
                            "dialog.previous_instances.success.instance_record_deleted",
                        ));
                        load::visits(s);
                    }
                    Err(error) => s.ui.toasts.error(error),
                },
            );
        },
    );
    s.ui.confirm = Some(confirm.danger());
}
