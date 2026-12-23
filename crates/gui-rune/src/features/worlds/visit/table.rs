//! Who was there, one line per person.

use rune::{El, Tx, col, el, row, text};
use rune_kit::Kit;

use super::super::util;
use super::{Details, Place, Player, panel};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};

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
pub(super) fn mark(s: &State, k: &Kit, id: &str) -> El {
    let picture = if s.store.favorites.is_friend_favorite(id) {
        Some(&icons::STAR)
    } else {
        s.store.roster.friends.contains_key(id).then_some(&icons::HEART)
    };
    let slot = el().size(14.0, 14.0);
    match picture {
        Some(picture) => slot.child(rune::icon(picture, 13.0).color(k.c.icon_faint)),
        None => slot,
    }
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
    util::stamp(at_ms, if same { "%H:%M:%S" } else { "%m-%d %H:%M" })
}

pub(super) fn players(k: &Kit, place: Place, details: &Details) -> El {
    if details.players.is_empty() {
        return no_rows(k);
    }
    let cell = |value: String, width: f32| {
        text(value).font(k.ty.small).color(k.c.text_faint).w(width).truncate()
    };
    let head = row()
        .w_full()
        .px(8.0)
        .gap(8.0)
        .child(cell(i18n::display("table.previous_instances.display_name"), 0.0).grow(1.0))
        .child(cell(i18n::display("dialog.world.info.visits"), 40.0))
        .child(cell(i18n::display("table.previous_instances.joined"), 62.0))
        .child(cell(i18n::display("table.previous_instances.left"), 62.0))
        .child(cell(i18n::display("table.previous_instances.time"), 62.0));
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
                .map_or_else(el, |(d, p)| line(s, &k, place, d, p, start))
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
    start: i64,
) -> El {
    let id = player.user_id.clone();
    let name = player_name(s, details, &id, &player.name);
    let cell = |value: String, width: f32| {
        text(value).font(k.ty.small).color(k.c.text_muted).w(width)
    };
    let visits = if player.visits > 0 { player.visits.to_string() } else { "-".to_owned() };
    let marker = mark(s, k, &id);
    let title = name.clone();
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
                .gap(6.0)
                .items_center()
                .child(marker)
                .child(text(name).font(k.ty.ui).color(k.c.text_base).truncate()),
        )
        .child(cell(visits, 40.0))
        .child(cell(clock(player.joined_ms, start), 62.0))
        .child(cell(clock(player.left_ms, start), 62.0))
        .child(cell(util::length(player.time), 62.0))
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
