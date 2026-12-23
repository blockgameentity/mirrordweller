//! Who the time was spent with.

use rune::{col, row, text, El, Tx};
use rune_kit::{Kit, SegmentedControl, Spinner};
use vrcx_0_contracts::activity_page::{
    ActivityCompanionOrder, ActivityPageCompanionRow, ActivityPageFadingRow, ActivityPageView,
};

use super::model::{date_text, duration, hours_unit, local_day, parse_date};
use super::{control, parts};
use crate::activity::CompanionOrder;
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;

const FADING: &str = "activity-fading";
const FADING_ROWS: usize = 5;
const FADING_DROP_PERCENT: i64 = 40;
const MUTUAL_FACES: usize = 3;
const MUTUAL_NAMES: usize = 2;

fn name_of<'a>(name: &'a str, id: &'a str) -> &'a str {
    if name.is_empty() {
        id
    } else {
        name
    }
}

fn open(el: El, id: &str, name: &str) -> El {
    let (id, name) = (id.to_owned(), name.to_owned());
    el.role("button")
        .label(name.clone())
        .hover_fill(rune::Color { a: 0.06, r: 0.5, g: 0.5, b: 0.5 })
        .on_press_tx(move |s: &mut State, tx: &mut Tx| {
            crate::shell::inspect(s, Kind::User, &id, &name, tx);
        })
}

/// Resting on a person shows the shared card.
fn hover(el: El, key: String, id: &str) -> El {
    if id.is_empty() {
        el.key(key)
    } else {
        crate::shell::person_hover(el, key, id)
    }
}

fn co_days(n: i64) -> String {
    i18n::plural("economy.duration.day", usize::try_from(n).unwrap_or(0))
}

/// One ranked person; `emphasis` says which number the order is by.
fn line(
    s: &State,
    k: &Kit,
    person: &ActivityPageCompanionRow,
    share: f64,
    order: CompanionOrder,
    under: Option<El>,
) -> El {
    let name = name_of(&person.display_name, &person.user_id);
    let days = order == CompanionOrder::Days;
    let number = |words: String, on: bool| {
        text(words)
            .font(if on { k.ty.ui_medium } else { k.ty.small })
            .color(if on { k.c.text_base } else { k.c.text_muted })
            .w(52.0)
    };
    let who = col()
        .grow(1.0)
        .w(0.0)
        .child(text(name.to_owned()).font(k.ty.ui).color(k.c.text_base).truncate())
        .children(under);
    let row = row()
        .w_full()
        .px(6.0)
        .py(4.0)
        .gap(8.0)
        .radius(6.0)
        .items_center()
        .child(parts::face(s, k, &person.user_id, 28.0))
        .child(who)
        .child(parts::bar(k, 36.0, share))
        .child(number(co_days(person.co_days), days))
        .child(number(hours_unit(person.minutes), !days));
    let key = format!("activity-person-{}-{name}", person.user_id);
    hover(open(row, &person.user_id, name), key, &person.user_id)
}

fn fading(s: &State, k: &Kit, rows: &[ActivityPageFadingRow]) -> Vec<El> {
    let visible: Vec<_> =
        rows.iter().filter(|row| row.drop_percent >= FADING_DROP_PERCENT).take(FADING_ROWS).collect();
    if visible.is_empty() {
        return Vec::new();
    }
    let expanded = s.features.activity.expanded.contains(FADING);
    let title = i18n::display("view.activity.people.fading_title");
    let mut out = vec![parts::disclosure(k, FADING, &title, expanded)];
    if !expanded {
        return out;
    }
    out.push(parts::caption(k, i18n::display("view.activity.people.fading_caveat")));
    let iso = s.features.activity.prefs.iso_dates;
    for person in visible {
        let name = name_of(&person.display_name, &person.user_id);
        let seen = crate::iso::parse_millis(&person.last_seen_together)
            .map(local_day)
            .and_then(|day| parse_date(&day))
            .map_or_else(|| "—".to_owned(), |day| date_text(day, iso));
        let row = row()
            .w_full()
            .px(6.0)
            .py(5.0)
            .gap(8.0)
            .radius(6.0)
            .items_center()
            .child(
                text(name.to_owned()).font(k.ty.ui).color(k.c.text_base).grow(1.0).w(0.0).truncate(),
            )
            .child(
                text(i18n::display_with("view.activity.people.fading_last_seen", &[("date", &seen)]))
                    .font(k.ty.small)
                    .color(k.c.text_muted),
            );
        let key = format!("activity-fading-{}-{name}", person.user_id);
        out.push(hover(open(row, &person.user_id, name), key, &person.user_id));
    }
    out
}

pub fn companions(s: &State, k: &Kit, view: &ActivityPageView) -> Option<El> {
    let people = &view.people;
    let lead = people.companions.first()?;
    let order = s.features.activity.prefs.order;
    let labels = [
        i18n::display("view.activity.people.order_minutes"),
        i18n::display("view.activity.people.order_days"),
    ];
    let title = i18n::display("view.activity.section.companions");
    let toggle = SegmentedControl::new(&labels, Some(usize::from(order == CompanionOrder::Days)))
        .label(title.clone())
        .fit()
        .on_pick(|s: &mut State, i, _tx: &mut Tx| {
            let order = if i == 1 { CompanionOrder::Days } else { CompanionOrder::Minutes };
            control::set_order(s, order);
        })
        .build(k)
        .key("activity-order");
    let total = i18n::display_with(
        "view.activity.people.encountered_total",
        &[("count", &people.encountered_count.to_string())],
    );
    let mut card = parts::card(k, "activity-companions", &title, Some(toggle))
        .child(parts::caption(k, total));
    let ranked_by = match people.order {
        ActivityCompanionOrder::Minutes => CompanionOrder::Minutes,
        ActivityCompanionOrder::Days => CompanionOrder::Days,
    };
    // The list on screen is still in the old order.
    if ranked_by != order {
        return Some(card.child(rune::el().w_full().h(80.0).center().child(Spinner::new().build(k))));
    }
    let value = |p: &ActivityPageCompanionRow| {
        if order == CompanionOrder::Days {
            p.co_days
        } else {
            p.minutes
        }
    };
    let name = name_of(&lead.display_name, &lead.user_id);
    let lead_row = row()
        .w_full()
        .px(6.0)
        .py(6.0)
        .gap(12.0)
        .radius(8.0)
        .items_center()
        .child(parts::face(s, k, &lead.user_id, 56.0))
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .gap(4.0)
                .child(
                    text(name.to_owned())
                        .font(rune::TextStyle::new(17.0, 600.0))
                        .color(k.c.text_base)
                        .truncate(),
                )
                .child(parts::caption(
                    k,
                    format!("{} · {}", co_days(lead.co_days), duration(lead.minutes * 60_000)),
                )),
        );
    let key = "activity-companion-lead".to_owned();
    card = card.child(hover(open(lead_row, &lead.user_id, name), key, &lead.user_id));
    let most = value(lead).max(1) as f64;
    card = card.children(
        people
            .companions
            .iter()
            .skip(1)
            .map(|person| line(s, k, person, value(person) as f64 / most, order, None)),
    );
    Some(card.children(fading(s, k, &people.fading)))
}

/// The friends a stranger shares with the user.
fn mutuals(s: &State, k: &Kit, id: &str) -> Option<El> {
    let list = s.features.activity.mutuals.get(id).filter(|list| !list.is_empty())?;
    let mut names = list
        .iter()
        .take(MUTUAL_NAMES)
        .map(|m| m.name.as_str())
        .collect::<Vec<_>>()
        .join(&i18n::display("user_hover_card.name_separator"));
    if list.len() > MUTUAL_NAMES {
        names = format!("{names} +{}", list.len() - MUTUAL_NAMES);
    }
    let words = i18n::display_with(
        "user_hover_card.mutual_friends",
        &[("count", &list.len().to_string())],
    );
    let faces = list.iter().take(MUTUAL_FACES).map(|m| {
        parts::picture(s, k, &m.image_url, 14.0, 14.0, 7.0, &crate::ui::icons::USER)
    });
    Some(
        row()
            .w_full()
            .gap(4.0)
            .items_center()
            .label(words)
            .child(row().gap(1.0).children(faces))
            .child(text(names).font(k.ty.small).color(k.c.text_muted).grow(1.0).w(0.0).truncate()),
    )
}

pub fn strangers(s: &State, k: &Kit, view: &ActivityPageView) -> Option<El> {
    let rows = &view.people.strangers;
    let most = rows.first()?.co_days.max(1) as f64;
    let title = i18n::display("view.activity.section.strangers");
    let card = parts::card(k, "activity-strangers", &title, None)
        .child(parts::caption(k, i18n::display("view.activity.people.strangers_caption")));
    Some(card.children(rows.iter().map(|person| {
        let share = person.co_days as f64 / most;
        line(s, k, person, share, CompanionOrder::Days, mutuals(s, k, &person.user_id))
    })))
}
