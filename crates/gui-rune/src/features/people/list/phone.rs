//! The friends as two-line rows, where a phone has no room for the table.

use rune::{El, col, el, row, spacer, text};
use rune_kit::Kit;

use super::cells::{self, Cells};
use super::row::Row;
use super::{page, toggle_selected};
use crate::features::people::colour::name_colour;
use crate::features::people::host;
use crate::i18n::display;
use crate::state::State;
use crate::store::Presence;
use crate::ui;

const HEIGHT: f32 = 54.0;

pub fn list(s: &State, k: &Kit) -> El {
    let cells = Cells::new(k);
    ui::rows(
        "friend-table",
        s.features.people.list.shown.len(),
        HEIGHT,
        |s: &State, at| s.features.people.list.row(at).map_or_else(String::new, |row| row.id.clone()).into(),
        move |s: &State, at| s.features.people.list.row(at).map_or_else(el, |friend| line(s, &cells, friend)),
    )
}

fn line(s: &State, cells: &Cells, friend: &Row) -> El {
    let k = &cells.k;
    let list = &s.features.people.list;
    let prefs = &s.features.people.prefs;
    let name = if prefs.random_colours {
        ui::contrast::on_page(name_colour(&friend.id, s.dark, &prefs.colour_style), k)
    } else {
        k.c.text_base
    };
    let hex = crate::trust::trust_color_for(Some(&friend.trust_user), prefs.trust_colors.as_ref());
    let rank = ui::contrast::hex_on_page(&hex, k).unwrap_or(k.c.text_muted);
    let favorite = s.store.favorites.is_friend_favorite(&friend.id);
    let quiet = |words: String| text(words).font(k.ty.small).color(k.c.text_muted);
    let head = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(text(friend.name.clone()).font(k.ty.ui_medium).color(name).truncate().shrink().min_w(0.0))
        .children(ui::favorite_mark(k, favorite))
        .child(spacer())
        .child(text(friend.trust.clone()).font(k.ty.small).color(rank));
    let online = friend.presence != Presence::Offline;
    let about = row()
        .w_full()
        .h(18.0)
        .gap(6.0)
        .items_center()
        .children(online.then(|| el().size(8.0, 8.0).radius(4.0).fill(ui::status_color(&friend.status))))
        .child(quiet(about(friend)).truncate().shrink().min_w(0.0))
        .child(spacer())
        .children(sorted_by(s, friend).map(quiet))
        .children(
            (!friend.languages.is_empty())
                .then(|| ui::language_flags(k, friend.languages.iter().map(|(code, _)| code))),
        );
    let (id, menu_id, bulk) = (friend.id.clone(), friend.id.clone(), list.bulk);
    row()
        .role("button")
        .label(friend.name.clone())
        .w_full()
        .h(HEIGHT)
        .px(4.0)
        .gap(10.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        // While picking people, a tap anywhere on the row picks.
        .on_press_tx(move |s: &mut State, tx| {
            if bulk { toggle_selected(s, &id) } else { page::open_friend(s, &id, tx) }
        })
        .on_secondary_press(move |s: &mut State, press, _| {
            s.features.people.list.menu = Some((menu_id.clone(), press));
        })
        .children(bulk.then(|| cells.check(s, friend)))
        .child(cells.face(s, friend, 34.0))
        .child(col().grow(1.0).w(0.0).gap(1.0).child(head).child(about))
}

/// What they say of themselves, else how they are. Who is gone may still have words up.
fn about(friend: &Row) -> String {
    let words = &friend.status_text;
    match (friend.presence == Presence::Offline, words.is_empty()) {
        (true, true) => display("location.offline"),
        (true, false) => format!("{words} \u{b7} {}", display("location.offline")),
        (false, true) => ui::status_name(&friend.status),
        (false, false) => words.clone(),
    }
}

/// The figure the list is in the order of, when the row does not say it already.
fn sorted_by(s: &State, friend: &Row) -> Option<String> {
    let (column, _) = s.features.people.list.grid.table.sort()?;
    let stats = &friend.stats;
    let count = |n: i64| if n > 0 { n.to_string() } else { String::new() };
    let words = match column {
        "joinCount" => count(stats.joins),
        "timeTogether" => cells::duration(stats.time),
        "lastSeen" => host::when(&stats.last_seen),
        "mutualFriends" => count(stats.mutual),
        "lastActivity" => host::when(&friend.last_activity),
        "lastLogin" => host::when(&friend.last_login),
        "dateJoined" => crate::i18n::moment::written_day(&friend.date_joined),
        _ => String::new(),
    };
    (!words.is_empty()).then_some(words)
}
