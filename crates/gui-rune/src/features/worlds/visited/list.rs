//! The list of visits.

use std::borrow::Cow;
use std::rc::Rc;

use rune::{El, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit};

use super::super::util;
use super::super::visit;
use super::model::{self, Line, Sort, Visit};
use super::{ask_delete, clear_filters, show};
use crate::i18n;
use crate::location::{display_location, parse_location, resolve_region};
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, icons};

const HEIGHT: f32 = 40.0;
/// From this width the room stands in a column of its own, else under the name.
const COLUMNS: f32 = 640.0;
const ROOM: f32 = 220.0;

pub fn world_name(s: &State, visit: &Visit) -> String {
    if !visit.world_name.is_empty() {
        return visit.world_name.clone();
    }
    let id = parse_location(&visit.location).world_id;
    s.features
        .worlds
        .visited
        .day
        .worlds
        .get(&id)
        .cloned()
        .unwrap_or_else(|| i18n::display("dashboard.widget.unknown_world"))
}

/// A row's two parts: the world, and which room of it (access, group, region,
/// number).
fn parts(s: &State, visit: &Visit) -> (String, String) {
    let parsed = parse_location(&visit.location);
    if parsed.is_offline || parsed.is_private || parsed.is_traveling {
        let name = display_location(&visit.location, "", "");
        return (name, String::new());
    }
    let number = match parsed.instance_name.as_str() {
        "" => String::new(),
        number => format!("#{number}"),
    };
    // The group's name goes last: in a narrow list it is what gets cut.
    let room = [
        crate::accesstype::name(&parsed.access_type_name),
        resolve_region(&parsed).to_uppercase(),
        number,
        visit.group_name.clone(),
    ]
    .into_iter()
        .filter(|part| !part.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" \u{b7} ");
    (world_name(s, visit), room)
}

/// The indexes on screen, in order.
pub fn order(s: &State) -> Vec<usize> {
    let page = &s.features.worlds.visited;
    if page.day_mode {
        return page.day.selected.map_or_else(Vec::new, |day| model::of_day(&page.rows, day));
    }
    model::shown(&page.rows, &page.search.text, page.range, page.sort, page.ascending)
}

fn capped(count: usize) -> String {
    if count >= 10_000 {
        "9999+".to_owned()
    } else {
        count.to_string()
    }
}

/// The list, `width` wide.
pub fn build(s: &State, k: &Kit, width: f32) -> El {
    let columns = width >= COLUMNS;
    let page = &s.features.worlds.visited;
    let load = if page.day_mode { &page.day.load } else { &page.load };
    let retry = |s: &mut State, _tx: &mut rune::Tx| super::host::load(s);
    // The day chart already says it is loading.
    if page.day_mode && *load == Load::Loading {
        return col().h_full();
    }
    if let Some(state) = ui::loading(k, load, retry) {
        return col().h_full().child(state);
    }
    let order = order(s);
    let total = if page.day_mode { order.len() } else { page.rows.len() };
    let filtered = !page.day_mode
        && (!page.search.text.trim().is_empty() || page.user_chose_range());
    let count = if order.len() == total {
        i18n::display("dialog.previous_instances.label.recorded_instance_visits_count")
            .replace("{count}", &capped(total))
    } else {
        format!(
            "{}/{} {}",
            capped(order.len()),
            capped(total),
            i18n::display("dialog.previous_instances.label.recorded_instance_visits")
        )
    };
    let clear = || {
        Button::new(i18n::display("common.actions.clear"))
            .variant(ButtonVariant::Neutral)
            .on_press(clear_filters)
            .build(k)
            .key("visited-clear")
    };
    let mut head = row()
        .w_full()
        .h(28.0)
        .px(20.0)
        .gap(8.0)
        .items_center()
        .child(text(count).font(k.ty.small).color(k.c.text_muted))
        .child(spacer());
    if filtered && !order.is_empty() {
        head = head.child(clear());
    }
    if order.is_empty() {
        let detail = if filtered {
            i18n::display("empty_state.search_no_results")
        } else {
            i18n::t("ui.worlds.visited_empty", "Instances you visit are recorded here.")
        };
        let empty = ui::empty(
            k,
            &icons::HISTORY,
            &i18n::display("dialog.previous_instances.empty.no_instance_records"),
            &detail,
            filtered.then(clear),
        );
        return col().h_full().min_h(0.0).child(head).child(empty.grow(1.0).min_h(0.0));
    }
    let grouped = !page.day_mode && page.sort == Sort::Date;
    let (lines, dated) = model::lines(&page.rows, &order, grouped);
    let dated = dated && !page.day_mode;
    let version = (
        (
            page.generation,
            page.rows.len(),
            page.day_mode,
            page.day.selected,
            page.search.text.as_str(),
            page.range.from,
            page.range.to,
            page.sort as u8,
            page.ascending,
        ),
        (
            columns,
            dated,
            s.features.worlds.prefs.hour12,
            page.details.as_ref().map(|d| (d.visit.location.as_str(), d.visit.created_at.as_str())),
            page.day.worlds.len(),
            page.load == Load::Loading,
            s.dark,
            s.theme_color.as_str(),
        ),
    );
    let lines = Rc::new(lines);
    let keys = Rc::clone(&lines);
    let heads = Rc::clone(&lines);
    let list = ui::flow_versioned(
        s,
        "visited-list",
        560.0,
        lines.len(),
        HEIGHT,
        version,
        move |at| !matches!(heads.get(at), Some(Line::Visit(_))),
        move |s, at| {
            Cow::Owned(match keys.get(at) {
                Some(Line::Visit(i)) => s.features.worlds.visited.rows.get(*i).map_or_else(
                    || format!("visit-gone-{at}"),
                    |v| format!("visit-{}-{}", v.location, v.created_at),
                ),
                _ => format!("visit-head-{at}"),
            })
        },
        move |s, at| {
            let k = ui::kit(s);
            match lines.get(at) {
                Some(Line::Head(label)) => row()
                    .w_full()
                    .h(HEIGHT)
                    .px(12.0)
                    .items_end()
                    .pb(6.0)
                    .child(text(label.clone()).font(k.ty.small_medium).color(k.c.text_faint)),
                Some(Line::Visit(i)) => match s.features.worlds.visited.rows.get(*i) {
                    Some(visit) => line(s, &k, visit, dated, columns),
                    None => el(),
                },
                None => el(),
            }
        },
    );
    col().h_full().min_h(0.0).child(head).child(list.grow(1.0).min_h(0.0))
}

fn line(s: &State, k: &Kit, visit: &Visit, dated: bool, columns: bool) -> El {
    let page = &s.features.worlds.visited;
    let selected = page.details.as_ref().is_some_and(|d| d.visit.same(visit));
    let hour12 = s.features.worlds.prefs.hour12;
    let joined = visit.joined_ms();
    let time = |value: String, width: f32| {
        text(value).font(k.ty.small).color(k.c.text_muted).w(width)
    };
    let (name, room) = parts(s, visit);
    let open = visit.clone();
    let mut press = row()
        .key(format!("visit-open-{}-{}", visit.location, visit.created_at))
        .role("button")
        .label(format!("{name} {room}"))
        .grow(1.0)
        .w(0.0)
        .h(36.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| show(s, open.clone()));
    if selected {
        press = press.fill(k.c.surface_raised);
    }
    if dated {
        press = press.child(time(util::stamp(joined, "%m-%d"), 38.0));
    }
    let title = text(name).font(k.ty.ui).color(k.c.text_base).truncate();
    let room = (!room.is_empty())
        .then(|| text(room).font(k.ty.small).color(k.c.text_muted).truncate());
    let mut press =
        press.child(time(util::clock(joined, hour12), if hour12 { 58.0 } else { 38.0 }));
    press = if columns {
        press
            .child(title.grow(1.0).w(0.0))
            .child(col().w(ROOM).children(room))
    } else {
        press.child(col().grow(1.0).w(0.0).child(title).children(room))
    };
    // The column is kept when there is no duration, so the others line up.
    let spent = (visit.time > 0).then(|| {
        text(util::length(visit.time)).font(k.ty.small).color(k.c.text_muted)
    });
    let press = press.child(row().w(56.0).justify_end().children(spent));
    let launch = i18n::display("dialog.instance.action.launch_instance");
    let delete = i18n::display("common.actions.delete");
    let (location, gone) = (visit.location.clone(), visit.clone());
    let id = format!("{}-{}", visit.location, visit.created_at);
    let mut line = row().w_full().h(HEIGHT).gap(2.0).items_center().child(press);
    if crate::location::is_real_instance(&visit.location) {
        let more = i18n::display("dialog.previous_instances.action.more_actions");
        let room = visit.location.clone();
        line = line.child(
            IconButton::new(&icons::LOG_IN)
                .variant(IconButtonVariant::GhostMuted)
                .label(launch.clone())
                .help(launch)
                .on_press_tx(move |s: &mut State, tx| {
                    crate::features::invites::launch(s, &location, tx);
                })
                .build(k)
                .key(format!("visit-launch-{id}")),
        );
        line = line.child(
            IconButton::new(&icons::ELLIPSIS)
                .variant(IconButtonVariant::GhostMuted)
                .label(more.clone())
                .help(more)
                .on_press_tx(move |s: &mut State, tx| visit::actions::open_menu(s, tx, &room))
                .build(k)
                .key(format!("visit-more-{id}")),
        );
    }
    line.child(
        IconButton::new(&icons::TRASH2)
            .variant(IconButtonVariant::GhostMuted)
            .label(delete.clone())
            .help(delete)
            .disabled(visit.location.is_empty() || page.load == Load::Loading)
            .on_press(move |s: &mut State| ask_delete(s, gone.clone()))
            .build(k)
            .key(format!("visit-delete-{id}")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_keeps_the_world_and_the_room_apart() {
        let visit = |location: &str| Visit {
            location: location.to_owned(),
            world_name: "Avatar Testing Chamber".to_owned(),
            ..Visit::default()
        };
        let s = State::default();
        let (name, room) =
            parts(&s, &visit("wrld_a:123~private(usr_a)~canRequestInvite~region(jp)"));
        assert_eq!(name, "Avatar Testing Chamber");
        assert_eq!(room, "Invite+ \u{b7} JP \u{b7} #123");
        assert_eq!(parts(&s, &visit("private")).1, "");
    }
}
