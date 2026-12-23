//! What just happened, as a narrow column beside another page.

use std::rc::Rc;

use rune::{El, GrowthSpec, ScrollSpec, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use super::super::prefs::{self, Prefs};
use super::super::row::Row;
use super::super::{actions, control, names, time};
use super::sentence::{self, Part};
use super::{list, now_ms};
use crate::state::{Route, State};
use crate::store::Load;
use crate::{i18n, shell};

const HEIGHT: f32 = 48.0;
/// The Timeline has the rest.
const SHOWN: usize = 120;

pub fn build(s: &State, k: &Kit) -> El {
    let stream = &s.features.feed.main;
    let count = stream.rows.len().min(SHOWN);
    let head = row()
        .w_full()
        .h(40.0)
        .pl(16.0)
        .pr(8.0)
        .items_center()
        .child(text(i18n::t("ui.feed.latest", "Latest activity")).font(k.ty.ui_medium).color(k.c.text_base))
        .child(spacer())
        .child(
            Button::new(i18n::t("ui.feed.see_all", "See all"))
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press_tx(|s: &mut State, tx| shell::go(s, Route::Feed, tx))
                .build(k)
                .key("latest-all"),
        );
    let column = col().key("latest").w_full().h_full().min_h(0.0).child(head);
    if let Some(blank) = list::blank(s, k, stream) {
        return column.child(blank.grow(1.0).min_h(0.0));
    }
    let kit = Rc::new(k.clone());
    let rows = col()
        .key("latest-rows")
        .w_full()
        .px(8.0)
        .focus_group()
        .virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL).virtual_rows(
            count,
            HEIGHT,
            |s: &State, at| s.features.feed.main.rows.get(at).map_or_else(|| "gone".into(), Row::id).into(),
            move |s: &State, at| s.features.feed.main.rows.get(at).map_or_else(el, |item| entry(s, &kit, item)),
        )
        .virtual_rows_version((stream.revision, s.features.feed.tick, s.store.closed.revision))
        .growth(GrowthSpec::default());
    column.child(
        col().key("latest-scroll").w_full().grow(1.0).h(0.0).scroll(ScrollSpec::default()).child(rows),
    )
}

/// Who, when and what they did. Pressing it opens them.
fn entry(s: &State, k: &Kit, item: &Row) -> El {
    let id = item.id();
    let name = names::of(s, item);
    let parts = sentence::parts(s, item);
    let said = parts
        .iter()
        .filter_map(|part| match part {
            Part::Person => None,
            Part::Words(it) | Part::Place(it) | Part::Instance(it) | Part::Avatar(it) => Some(it.clone()),
            Part::Status(it) => Some(sentence::status_name(it)),
        })
        .collect::<Vec<_>>()
        .join(" ");
    let status = parts.iter().rev().find_map(|part| match part {
        Part::Status(it) => Some(sentence::status_color(it)),
        _ => None,
    });
    let (user, title) = (item.user_id.clone(), name.clone());
    let when = time::beside(item.at_ms, now_ms(), &s.features.feed.prefs).0;
    let line = row()
        .role("button")
        .label(sentence::spoken(&parts, &name))
        .w_full()
        .h(HEIGHT)
        .px(8.0)
        .gap(10.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| actions::open_person(s, &user, &title, tx))
        .child(list::face(s, k, &item.user_id, &name, 32.0))
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(text(name).font(k.ty.ui_medium).color(k.c.text_base).truncate().grow(1.0).w(0.0))
                        .child(text(when).font(k.ty.small).color(k.c.text_faint)),
                )
                .child(
                    row()
                        .w_full()
                        .gap(5.0)
                        .items_center()
                        .children(status.map(|color| el().size(7.0, 7.0).radius(3.5).fill(color)))
                        .child(text(said.trim().to_owned()).font(k.ty.small).color(k.c.text_muted).truncate().grow(1.0).w(0.0)),
                ),
        );
    let line = if s.features.feed.fresh.contains(&id) { line.fill(k.c.surface_raised) } else { line };
    shell::person_hover(line, format!("latest-{id}"), &item.user_id)
}

/// For the column beside another page: the newest entries, unless they are here.
pub fn want(s: &mut State, _tx: &mut rune::Tx) {
    let me = s.store.me().to_owned();
    let main = &s.features.feed.main;
    if me.is_empty() || (main.query.user_id == me && !matches!(main.load, Load::Idle | Load::Failed(_))) {
        return;
    }
    s.backend.blocking(
        "feed_settings",
        |host| Ok::<_, String>(prefs::read(host)),
        |s, result: Result<Prefs, String>, _tx| {
            // The Timeline read them first, and may have been narrowed since.
            if s.features.feed.load == Load::Idle {
                if let Ok(prefs) = result {
                    s.features.feed.prefs = prefs;
                }
            }
            control::restart_main(s);
        },
    );
}
