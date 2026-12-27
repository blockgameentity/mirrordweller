//! My recorded visits to this world, newest first.

use rune::{El, col, row, text};
use rune_kit::Kit;

use super::load::{self, Visit};
use super::model::duration;
use super::widgets::{date_time, note, small};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::ui::{Confirm, icon_button, icons};

/// Visits drawn at a time.
const STEP: usize = 50;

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
    let shown = STEP * (wv.visits_more + 1);
    let cells = visits.iter().take(shown).enumerate().map(|(at, visit)| entry(k, at, visit));
    body = body.child(crate::ui::flow::spread(s, 300.0, cells.collect()));
    body.children((visits.len() > shown).then(|| {
        crate::ui::more(k, "world-visits-more", shown, None, |s, _| s.features.worldview.visits_more += 1)
    }))
}

fn entry(k: &Kit, at: usize, visit: &Visit) -> El {
    let parsed = parse_location(&visit.location);
    let mut what = format!("#{}", parsed.instance_name);
    if !visit.group_name.is_empty() {
        what = format!("{what} · {}", visit.group_name);
    }
    let when = format!("{} · {}", date_time(&visit.created_at), duration(visit.time));
    let location = visit.location.clone();
    let (gone, asked) = (location.clone(), format!("{what} · {when}"));
    let (copy, delete) = (i18n::display("common.actions.copy"), i18n::display("common.actions.delete"));
    let words = col()
        .grow(1.0)
        .w(0.0)
        .gap(2.0)
        .child(text(when).font(k.ty.ui).color(k.c.text_base).truncate())
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .children(crate::ui::location_flag(k, &visit.location))
                .child(text(what).font(k.ty.small).color(k.c.text_muted).truncate().shrink().min_w(0.0)),
        );
    row()
        .key(format!("visit-{at}"))
        .w_full()
        .py(6.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
        .child(words)
        .child(icon_button(k, format!("visit-copy-{at}"), &icons::COPY, &copy, false, move |s, tx| {
            super::actions::copy(s, tx, &location, "common.actions.copied");
        }))
        .child(icon_button(k, format!("visit-delete-{at}"), &icons::TRASH2, &delete, false, move |s, _| {
            ask_delete(s, gone.clone(), asked.clone());
        }))
}

fn ask_delete(s: &mut State, location: String, which: String) {
    let confirm = Confirm::new(
        i18n::display("dialog.previous_instances_table.modal.delete_instance_record"),
        which,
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
