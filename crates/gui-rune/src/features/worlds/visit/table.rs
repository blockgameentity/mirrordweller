//! Who was there, one line per person.

use rune::{El, Tx, col, el, row, text};
use rune_kit::Kit;

use super::super::util;
use super::{Details, Place, Player, panel};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::{self, table_layout::kit};

pub(super) fn no_rows(k: &Kit) -> El {
    col().center().child(
        text(i18n::display(
            "dialog.previous_instances.empty.no_player_detail_rows_for_this_instance",
        ))
        .font(k.ty.ui)
        .color(k.c.text_muted)
        .wrap(),
    )
}

/// A favourite's star or a friend's heart.
/// How wide the friend or favourite sign before a name is, and the gap after it.
const MARK: (f32, f32) = (14.0, 6.0);

pub(super) fn mark(s: &State, k: &Kit, id: &str) -> El {
    el().size(MARK.0, MARK.0).center().children(ui::Affinity::of(s, id).map(|it| it.mark(k, 12.0)))
}

pub(super) fn player_name(s: &State, details: &Details, id: &str, logged: &str) -> String {
    let name = if (logged.is_empty() || logged == id) && !id.is_empty() {
        details.name_of(s, id)
    } else {
        logged.to_owned()
    };
    if name.is_empty() { "-".to_owned() } else { name }
}

/// The time alone on the day the visit started, with the date on any other.
pub(super) fn clock(at_ms: i64, start_ms: i64) -> String {
    let same = util::day_of(at_ms) == util::day_of(start_ms);
    util::written(at_ms, if same { crate::i18n::moment::clock_seconds } else { crate::i18n::moment::recent })
}

/// Whether only names, arrivals and lengths fit; the timeline has the rest.
fn narrow(s: &State, place: Place) -> bool {
    ui::phone() || (place.width)(s) < 420.0
}

/// How often somebody came into the room during this visit.
fn visits_label() -> String {
    i18n::t("ui.worlds.visits", "Visits")
}

/// How wide the columns after the name are: what their heads and their times need. The
/// times carry a date when the visit went past midnight.
#[derive(Clone, Copy)]
struct Widths {
    visits: f32,
    joined: f32,
    left: f32,
    time: f32,
}

impl Widths {
    fn new(details: &Details, wide: bool) -> Self {
        let joined_ms = details.visit.joined_ms();
        let start = util::day_of(joined_ms);
        // A twelve-hour clock is longer.
        let sample = util::written(joined_ms, crate::i18n::moment::clock_seconds);
        let clock = (kit::units(&sample) as f32 * 6.4 + 4.0).max(62.0);
        let stamp = |at: fn(&Player) -> i64, label: &str| {
            let dated = details.players.iter().any(|player| {
                let day = util::day_of(at(player));
                day.is_some() && day != start
            });
            let clock = if dated { kit::date_width(clock, 4.0) } else { clock };
            if wide { kit::width_for(clock, [label], 6.4, 4.0) } else { clock }
        };
        Self {
            visits: (kit::units(&visits_label()) as f32 * 6.4 + 4.0).max(40.0),
            joined: stamp(|player| player.joined_ms, "table.previous_instances.joined"),
            left: stamp(|player| player.left_ms, "table.previous_instances.left"),
            time: kit::width_for(62.0, ["table.previous_instances.time"], 6.4, 4.0),
        }
    }
}

pub(super) fn players(s: &State, k: &Kit, place: Place, details: &Details) -> El {
    if details.players.is_empty() {
        return no_rows(k);
    }
    let cell = |value: String, width: f32| {
        text(value).font(k.ty.small).color(k.c.text_faint).w(width).truncate()
    };
    let wide = !narrow(s, place);
    let widths = Widths::new(details, wide);
    let head = row()
        .w_full()
        .px(16.0)
        .gap(8.0)
        .child(cell(i18n::display("table.previous_instances.display_name"), 0.0).pl(MARK.0 + MARK.1).grow(1.0))
        .children(wide.then(|| cell(visits_label(), widths.visits)))
        .child(cell(i18n::display("table.previous_instances.joined"), widths.joined))
        .children(wide.then(|| cell(i18n::display("table.previous_instances.left"), widths.left)))
        .child(cell(i18n::display("table.previous_instances.time"), widths.time));
    let start = details.visit.joined_ms();
    let rows = ui::rows(
        "visit-players",
        details.players.len(),
        30.0,
        move |s, at| {
            (place.get)(s)
                .and_then(|d| d.players.get(at))
                .map_or_else(String::new, |p| format!("{}-{at}", p.user_id))
                .into()
        },
        move |s, at| {
            let k = ui::kit(s);
            let details = (place.get)(s);
            details
                .and_then(|d| d.players.get(at).map(|p| (d, p)))
                .map_or_else(el, |(d, p)| line(s, &k, place, d, p, (start, widths)))
        },
    );
    col().gap(4.0).child(head).child(rows.grow(1.0).min_h(0.0))
}

fn line(
    s: &State,
    k: &Kit,
    place: Place,
    details: &Details,
    player: &Player,
    (start, widths): (i64, Widths),
) -> El {
    let id = player.user_id.clone();
    let name = player_name(s, details, &id, &player.name);
    let cell = |value: String, width: f32| {
        text(value).font(k.ty.small).color(k.c.text_muted).w(width)
    };
    let visits = if player.visits > 0 { player.visits.to_string() } else { "-".to_owned() };
    let marker = mark(s, k, &id);
    let title = name.clone();
    let wide = !narrow(s, place);
    row()
        .role("button")
        .label(name.clone())
        .w_full()
        .h(30.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| open_player(s, tx, place, &id, &title))
        .child(
            row()
                .grow(1.0)
                .w(0.0)
                .gap(MARK.1)
                .items_center()
                .child(marker)
                .child(text(name).font(k.ty.ui).color(k.c.text_base).truncate()),
        )
        .children(wide.then(|| cell(visits, widths.visits)))
        .child(cell(clock(player.joined_ms, start), widths.joined))
        .children(wide.then(|| cell(clock(player.left_ms, start), widths.left)))
        .child(cell(util::length(player.time), widths.time))
}

/// Opens a player's profile. Old log lines have a name only, so the person is
/// looked up by it: among friends, then on VRChat.
pub(super) fn open_player(s: &mut State, tx: &mut Tx, place: Place, id: &str, name: &str) {
    if !id.is_empty() {
        panel::open(s, tx, place, Kind::User, id, name);
        return;
    }
    let friend = s.store.roster.friends.values().find(|f| f.name == name).map(|f| f.id.clone());
    if let Some(id) = friend {
        panel::open(s, tx, place, Kind::User, &id, name);
        return;
    }
    super::actions::find_user(s, place, name.to_owned());
}
