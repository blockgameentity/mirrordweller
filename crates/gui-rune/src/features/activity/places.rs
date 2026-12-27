//! Where the time went: worlds, instance types and avatars.

use rune::{col, el, row, text, El, Tx};
use rune_kit::Kit;
use vrcx_0_contracts::activity_page::{ActivityPageView, ActivityPageWorldRow};

use super::model::{spent, spent_width};
use super::{control, parts, stats};
use crate::entitydialog::Kind;
use crate::features::worldview::hover_card;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

/// As many as fit side by side in the narrowest card.
const GRID: usize = 7;
const RANKING: &str = "activity-world-ranking";
const AVATARS: &str = "activity-avatar-ranking";

fn visits(n: i64) -> String {
    let n = usize::try_from(n).unwrap_or(0);
    i18n::counted("view.activity.worlds.visit_count", "ui.activity.visits", n, "{count} visit", "{count} visits")
}

fn count(base: &str, n: i64) -> String {
    i18n::display_with(base, &[("count", &n.to_string())])
}

fn world_name(s: &State, row: &ActivityPageWorldRow) -> String {
    let known = s.features.activity.worlds.get(&row.world_id).map(|w| w.name.clone());
    known
        .filter(|name| !name.is_empty())
        .or_else(|| (!row.world_name.is_empty()).then(|| row.world_name.clone()))
        .unwrap_or_else(|| row.world_id.clone())
}

fn open(el: El, kind: Kind, id: &str, name: &str) -> El {
    let (id, name) = (id.to_owned(), name.to_owned());
    el.role("button")
        .label(name.clone())
        .on_press_tx(move |s: &mut State, tx: &mut Tx| {
            crate::shell::inspect(s, kind, &id, &name, tx);
        })
}

/// A numbered row of a ranking.
fn rank_row(k: &Kit, key: String, place: usize, lead: El, title: &str, under: String, value: String) -> El {
    let mut words = col()
        .grow(1.0)
        .w(0.0)
        .child(text(title.to_owned()).font(k.ty.ui).color(k.c.text_base).truncate());
    if !under.is_empty() {
        words = words.child(text(under).font(k.ty.small).color(k.c.text_muted).truncate());
    }
    row()
        .key(key)
        .w_full()
        .gap(8.0)
        .px(6.0)
        .py(4.0)
        .radius(6.0)
        .items_center()
        .hover_fill(k.c.hover)
        .child(text(place.to_string()).font(k.ty.small).color(k.c.text_faint).w(18.0))
        .child(lead)
        .child(words)
        .child(text(value).font(k.ty.ui_medium).color(k.c.text_base))
}

pub fn worlds(s: &State, k: &Kit, view: &ActivityPageView) -> Option<El> {
    let home = s
        .store
        .session
        .as_ref()
        .and_then(|session| session.user.get("homeLocation"));
    let home = crate::activity::home_world_id(home);
    let show_home = s.features.activity.prefs.show_home;
    let ranked: Vec<&ActivityPageWorldRow> = view
        .worlds
        .top
        .iter()
        .filter(|row| show_home || home.is_empty() || row.world_id != home)
        .collect();
    let lead = ranked.first()?;
    let toggle = (!home.is_empty()).then(|| {
        crate::ui::chip(
            k,
            "activity-show-home",
            &i18n::display("view.activity.worlds.show_home"),
            show_home,
            |s: &mut State, _tx| control::toggle_home(s),
        )
    });
    let info = |id: &str| s.features.activity.worlds.get(id);
    let image = |id: &str| info(id).map_or("", |w| w.image_url.as_str());
    let name = world_name(s, lead);
    let total = count("view.activity.worlds.total", view.worlds.distinct_count);
    let lead_row = col()
        .w_full()
        .gap(6.0)
        .child(parts::banner(s, k, image(&lead.world_id), 160.0, &icons::IMAGE))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    text(name.clone())
                        .font(rune::TextStyle::new(17.0, 600.0))
                        .color(k.c.text_base)
                        .grow(1.0)
                        .w(0.0)
                        .truncate(),
                )
                .child(text(spent(lead.minutes)).font(k.ty.body_medium).color(k.c.text_base)),
        )
        .child(parts::caption(k, visits(lead.visit_count)));
    let mut card = parts::card(
        k,
        "activity-worlds",
        &i18n::display("view.activity.section.top_worlds"),
    )
    .child(parts::counted(k, total, toggle))
    .child(hover_card(
        open(lead_row, Kind::World, &lead.world_id, &name),
        "activity-world-lead",
        &lead.world_id,
    ));
    let thumbs = ranked.iter().skip(1).take(GRID).map(|row| {
        let name = world_name(s, row);
        let thumb = el()
            .shrink()
            .child(parts::picture(s, k, image(&row.world_id), 34.0, 34.0, 6.0, &icons::IMAGE));
        let key = format!("activity-world-thumb-{}", row.world_id);
        hover_card(open(thumb, Kind::World, &row.world_id, &name), &key, &row.world_id)
    });
    if ranked.len() > 1 {
        card = card.child(row().w_full().gap(6.0).children(thumbs));
        let expanded = s.features.activity.expanded.contains(RANKING);
        card = card.child(parts::disclosure(
            k,
            RANKING,
            &i18n::display("view.activity.worlds.open_ranking"),
            expanded,
        ));
        if expanded {
            card = card.children(ranked.iter().enumerate().skip(1).map(|(i, row)| {
                let name = world_name(s, row);
                let picture =
                    parts::picture(s, k, image(&row.world_id), 30.0, 30.0, 6.0, &icons::IMAGE);
                let line = rank_row(
                    k,
                    format!("activity-world-{}", row.world_id),
                    i + 1,
                    picture,
                    &name,
                    visits(row.visit_count),
                    spent(row.minutes),
                );
                let key = format!("activity-world-{}", row.world_id);
                hover_card(open(line, Kind::World, &row.world_id, &name), &key, &row.world_id)
            }));
        }
    }
    Some(card)
}

pub fn access(k: &Kit, view: &ActivityPageView) -> Option<El> {
    let total: i64 = view.access_split.iter().map(|slice| slice.minutes).sum();
    let visible: Vec<_> = view
        .access_split
        .iter()
        .filter(|slice| stats::percent(slice.minutes, total) >= 1)
        .collect();
    let lead = visible.first()?;
    let label = |access: &str| i18n::display(&format!("view.activity.access.{access}"));
    let title = i18n::display("view.activity.section.instance_types");
    let rows = visible.iter().map(|slice| {
        let share = stats::percent(slice.minutes, total);
        row()
            .key(format!("activity-access-{}", slice.access))
            .w_full()
            .gap(8.0)
            .items_center()
            .child(text(label(&slice.access)).font(k.ty.small).color(k.c.text_base).w(84.0).truncate())
            .child(parts::long_bar(k, share as f64 / 100.0))
            .child(parts::at_end(text(format!("{share}%")).font(k.ty.small).color(k.c.text_base), 32.0))
            .child(parts::at_end(text(spent(slice.minutes)).font(k.ty.small).color(k.c.text_muted), spent_width()))
    });
    Some(
        parts::card(k, "activity-access", &title)
            .child(
                text(label(&lead.access))
                    .font(rune::TextStyle::new(22.0, 650.0))
                    .color(k.c.text_base),
            )
            .children(rows),
    )
}

/// All-time avatar use, which only the unbounded range has.
pub fn avatars(s: &State, k: &Kit) -> Option<El> {
    let slice = &s.features.activity;
    if slice.prefs.range != "all" || slice.window.is_some() {
        return None;
    }
    let lead = slice.avatars.first()?;
    let name = |name: &str| {
        if name.is_empty() {
            i18n::display("browse_history.unknown.avatar")
        } else {
            name.to_owned()
        }
    };
    // Time on an avatar is kept in milliseconds.
    let time = |ms: i64| spent(ms / 60_000);
    let picture = if lead.thumbnail_image_url.is_empty() {
        &lead.image_url
    } else {
        &lead.thumbnail_image_url
    };
    let lead_name = name(&lead.name);
    let lead_row = row()
        .key("activity-avatar-lead")
        .w_full()
        .gap(10.0)
        .items_center()
        .child(parts::picture(s, k, picture, 64.0, 48.0, 8.0, &icons::SHIRT))
        .child(
            text(lead_name.clone())
                .font(k.ty.body_medium)
                .color(k.c.text_base)
                .grow(1.0)
                .w(0.0)
                .truncate(),
        )
        .child(text(time(lead.time_spent)).font(k.ty.body_medium).color(k.c.text_base));
    let title = i18n::display("view.activity.section.avatars");
    let mut card = parts::card(k, "activity-avatars", &title)
        .child(parts::caption(k, i18n::display("view.activity.avatars.all_time")))
        .child(open(lead_row, Kind::Avatar, &lead.avatar_id, &lead_name));
    if slice.avatars.len() > 1 {
        let expanded = slice.expanded.contains(AVATARS);
        card = card.child(parts::disclosure(
            k,
            AVATARS,
            &i18n::display("view.activity.worlds.open_ranking"),
            expanded,
        ));
        if expanded {
            card = card.children(slice.avatars.iter().enumerate().skip(1).map(|(i, row)| {
                let title = name(&row.name);
                let thumb = parts::picture(
                    s,
                    k,
                    &row.thumbnail_image_url,
                    30.0,
                    30.0,
                    6.0,
                    &icons::SHIRT,
                );
                let line = rank_row(
                    k,
                    format!("activity-avatar-{}", row.avatar_id),
                    i + 1,
                    thumb,
                    &title,
                    String::new(),
                    time(row.time_spent),
                );
                open(line, Kind::Avatar, &row.avatar_id, &title)
            }));
        }
    }
    Some(card)
}
