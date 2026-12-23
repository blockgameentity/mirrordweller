//! The page: the filter bar, what needs an answer, then the rest by day.

use rune::{El, ScrollPos, ScrollSpec, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Kit};

use crate::i18n;
use crate::notifications::{self as rules, Fold};
use crate::state::State;
use crate::ui::flow;
use crate::ui::{self, icons};

use super::bar::{bar, clear, filtered, type_panel};
use super::model::{Note, wants_answer};
use super::parts::clock;
use super::row::{item, line};
use super::{Quick, load, ops};

pub(super) const STEP: usize = 50;
/// How far down the list counts as scrolled away from the top.
pub(super) const SCROLLED: f32 = 8.0;

pub(super) fn quick_match(note: Note, quick: Quick, me: &str, now: i64) -> bool {
    match quick {
        Quick::All => true,
        Quick::Unread => note.unseen(now),
        Quick::Action => needs_answer(note, me, now),
    }
}

/// Rows passing the type filter and the search, before the quick filter.
pub(super) fn typed(s: &State) -> Vec<Note<'_>> {
    let inbox = &s.features.inbox;
    inbox
        .rows
        .iter()
        .map(Note)
        .filter(|note| inbox.types.is_empty() || inbox.types.contains(&note.kind()))
        .filter(|note| note.matches(&inbox.query.text) && !inbox.held.contains(&note.id()))
        .collect()
}

/// Whether a row waits for the user: the first part of the list and the "Needs
/// Action" filter both go by this.
pub(super) fn needs_answer(note: Note, me: &str, now: i64) -> bool {
    let kind = note.kind();
    (wants_answer(&kind) || kind == "group.queueReady")
        && note.sender_id() != me
        && !note.expired(now)
}

fn heading(k: &Kit, key: String, title: String) -> El {
    el().key(key).w_full().px(8.0).pt(12.0).pb(4.0).child(
        text(title).font(k.ty.small_medium).color(k.c.text_faint),
    )
}

fn day_title(millis: i64, now: i64) -> String {
    let day = clock(millis, "%Y-%m-%d");
    if day == clock(now, "%Y-%m-%d") {
        i18n::display("view.notification.feed.today")
    } else if day == clock(now - 86_400_000, "%Y-%m-%d") {
        i18n::display("view.notification.feed.yesterday")
    } else {
        clock(millis, "%-d %B %Y")
    }
}

/// The one line standing for a run of notifications of the same kind.
fn fold_line(s: &State, k: &Kit, run: &str, items: &[Note], open: bool, now: i64) -> El {
    let first = items[0];
    let name = first.sender_name();
    let people = items.iter().any(|note| note.sender_name() != name);
    let key = if people {
        "view.notification.feed.group.from_people"
    } else {
        "view.notification.feed.group.from_actor"
    };
    let count = items.len().to_string();
    let title = i18n::display_with(key, &[("name", &name), ("count", &count)]);
    let toggle = i18n::display(if open {
        "view.notification.feed.group.collapse"
    } else {
        "view.notification.feed.group.expand"
    });
    let unread = items.iter().any(|note| note.unseen(now));
    let fill = if items.iter().any(|n| s.features.inbox.new_here.contains(&n.id())) {
        k.c.hover
    } else {
        rune::Color::TRANSPARENT
    };
    let run = run.to_owned();
    let dot = el().size(8.0, 8.0).radius(4.0);
    row()
        .key(format!("fold-{run}"))
        .role("button")
        .label(title.clone())
        .w_full()
        .h(44.0)
        .px(8.0)
        .gap(10.0)
        .items_center()
        .radius(8.0)
        .fill(fill)
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| s.features.inbox.folds.toggle(&run))
        .child(if unread { dot.fill(k.c.text_base) } else { dot })
        .child(text(title).font(k.ty.ui_medium).color(k.c.text_base).truncate())
        .child(text(ops::type_label(&first.kind())).font(k.ty.small).color(k.c.text_faint))
        .child(el().grow(1.0))
        .child(text(clock(first.millis(), "%H:%M")).font(k.ty.small).color(k.c.text_faint))
        .child(text(toggle).font(k.ty.small).color(k.c.text_muted))
}

/// The narrowest a notification gets before there are fewer beside each other.
const CARD: f32 = 520.0;

/// Notifications in columns where the window has the room, newest along the top.
/// Each column stacks on its own, so a long one leaves no hole beside it.
fn beside(s: &State, cards: Vec<El>) -> Vec<El> {
    let columns = flow::across(crate::shell::page_width(s) - 24.0, CARD);
    if columns < 2 {
        return cards;
    }
    let mut sides: Vec<Vec<El>> = (0..columns).map(|_| Vec::new()).collect();
    for (at, card) in cards.into_iter().enumerate() {
        sides[at % columns].push(card);
    }
    let side = |cards: Vec<El>| col().grow(1.0).w(0.0).min_w(0.0).gap(8.0).children(cards);
    vec![row().w_full().gap(8.0).items_start().children(sides.into_iter().map(side))]
}

fn feed(s: &State, k: &Kit, layer: &mut Vec<El>, rest: &[Note], now: i64) -> Vec<El> {
    let mut out = Vec::new();
    let mut start = 0;
    while start < rest.len() {
        let day = clock(rest[start].millis(), "%Y-%m-%d");
        let end = start
            + rest[start..].iter().take_while(|n| clock(n.millis(), "%Y-%m-%d") == day).count();
        out.push(heading(k, format!("day-{day}"), day_title(rest[start].millis(), now)));
        let folds = rules::fold_notifications(
            &rest[start..end],
            |note| note.str("groupKey"),
            |note| note.id(),
            |_| false,
        );
        let mut cards = Vec::new();
        for fold in folds {
            match fold {
                Fold::Single(note) => cards.push(item(s, k, layer, note, now)),
                Fold::Group { run_key, items, .. } => {
                    let open = s.features.inbox.folds.is_open(&run_key);
                    cards.push(fold_line(s, k, &run_key, &items, open, now));
                    if open {
                        cards.extend(
                            items.into_iter().map(|note| item(s, k, layer, note, now).pl(24.0)),
                        );
                    }
                }
            }
        }
        out.extend(beside(s, cards));
        start = end;
    }
    out
}

fn nothing(s: &State, k: &Kit) -> El {
    let have = !s.features.inbox.rows.is_empty();
    if s.features.inbox.quick == Quick::Action && have {
        return ui::empty(
            k,
            &icons::CHECK_CHECK,
            &i18n::display("view.notification.feed.action_all_done"),
            &i18n::display("view.notification.feed.action_all_done_description"),
            None,
        );
    }
    let (title, detail) = if have {
        ("common.no_matching_entries", "empty_state.notifications_filter_description")
    } else {
        ("empty_state.notifications_title", "empty_state.notifications_description")
    };
    let action = (have && filtered(s)).then(|| {
        Button::new(i18n::display("empty_state.clear_search_and_filters"))
            .variant(ButtonVariant::Neutral)
            .on_press(clear)
            .build(k)
            .key("clear-all")
    });
    let picture = if have { &icons::SEARCH } else { &icons::BELL };
    ui::empty(k, picture, &i18n::display(title), &i18n::display(detail), action)
}

fn list(s: &State, k: &Kit, layer: &mut Vec<El>, all: &[Note], now: i64) -> El {
    let inbox = &s.features.inbox;
    let shown: Vec<Note> =
        all.iter().copied().filter(|n| quick_match(*n, inbox.quick, s.store.me(), now)).collect();
    if shown.is_empty() {
        return nothing(s, k);
    }
    let limit = STEP * (inbox.more + 1);
    let mut column = col().key("inbox-list").w_full().px(12.0).pb(20.0).gap(2.0);
    let older = if inbox.table {
        let lines: Vec<El> =
            shown.iter().take(limit).map(|note| line(s, k, layer, *note, now)).collect();
        column = column.children(lines);
        shown.len()
    } else {
        let me = s.store.me();
        let (answers, rest): (Vec<Note>, Vec<Note>) =
            shown.iter().copied().partition(|n| needs_answer(*n, me, now));
        if !answers.is_empty() {
            column = column.child(heading(
                k,
                "answers".into(),
                format!("{} ({})", i18n::t("ui.inbox.needs_answer", "Needs an answer"), answers.len()),
            ));
            let rows: Vec<El> =
                answers.iter().map(|note| item(s, k, layer, *note, now)).collect();
            column = column.children(beside(s, rows));
        }
        column = column.children(feed(s, k, layer, &rest[..rest.len().min(limit)], now));
        rest.len()
    };
    if older > limit {
        column = column.child(
            el().key("more-row").w_full().pt(8.0).center().child(
                Button::new(i18n::display("dialog.group.posts.expand"))
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut State| s.features.inbox.more += 1)
                    .build(k)
                    .key("more"),
            ),
        );
    }
    let at = inbox.scroll.0.clone();
    let now_at = inbox.scroll.0.clone();
    // Back at the top by hand, the rows held back come in.
    let column = column.on_layout_tx(move |s: &mut State, _, tx| {
        if s.features.inbox.held.is_empty() || now_at.get() > SCROLLED {
            tx.live_only();
        } else {
            s.features.inbox.held.clear();
        }
    });
    col()
        .key("inbox-scroll")
        .w_full()
        .scroll(ScrollSpec::default())
        .on_scroll_offset(move |position: ScrollPos| {
            at.set(position.offset[1]);
        })
        .child(column)
}

pub(super) fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let now = load::now();
    let inbox = &s.features.inbox;
    let all = typed(s);
    let waiting = if inbox.rows.is_empty() && !inbox.user.is_empty() {
        ui::loading(k, &inbox.load, |s, _tx| load::refresh(s))
    } else {
        None
    };
    let body = waiting.unwrap_or_else(|| list(s, k, layer, &all, now));
    let top = col()
        .key("inbox-top")
        .w_full()
        .child(bar(s, k, &all, now))
        .children(inbox.types_open.then(|| type_panel(s, k)));
    ui::page("inbox", Some(top), body)
}
