//! The page: the filter bar, what needs an answer, then the rest by day.

use rune::{El, ScrollSpec, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, Kit, SegmentedControl, Spinner, TextInput};

use crate::features::invites::config;
use crate::i18n;
use crate::notifications::{self as rules, Fold};
use crate::state::State;
use crate::ui::{self, icons};

use super::model::{Note, SECTIONS, wants_answer};
use super::parts::clock;
use super::row::{item, line};
use super::{Quick, load, ops};

const STEP: usize = 50;

fn quick_match(note: Note, quick: Quick, now: i64) -> bool {
    match quick {
        Quick::All => true,
        Quick::Unread => note.unseen(now),
        Quick::Action => {
            rules::lifecycle_bucket(Some(&note.kind())) == rules::Bucket::Action
                && !note.expired(now)
        }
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
        .filter(|note| note.matches(&inbox.query.text))
        .collect()
}

/// Whether a row belongs to the first part.
pub(super) fn needs_answer(note: Note, me: &str, now: i64) -> bool {
    let kind = note.kind();
    (wants_answer(&kind) || kind == "group.queueReady")
        && note.sender_id() != me
        && !note.expired(now)
}

fn save(s: &mut State, key: &'static str, value: String) {
    config::save(s, key, value);
}

fn set_types(s: &mut State, types: Vec<String>) {
    let value = serde_json::Value::from(types.clone()).to_string();
    s.features.inbox.types = types;
    s.features.inbox.more = 0;
    save(s, "VRCX_notificationTableFilters", value);
}

fn set_quick(s: &mut State, quick: Quick) {
    s.features.inbox.quick = quick;
    s.features.inbox.more = 0;
    save(s, "VRCX_notificationQuickFilter", quick.key().to_owned());
}

fn filtered(s: &State) -> bool {
    let inbox = &s.features.inbox;
    !inbox.types.is_empty() || inbox.quick != Quick::All || !inbox.query.text.trim().is_empty()
}

fn clear(s: &mut State) {
    s.features.inbox.query = rune::TextEdit::default();
    set_quick(s, Quick::All);
    set_types(s, Vec::new());
}

fn bar(s: &State, k: &Kit, all: &[Note], now: i64) -> El {
    let inbox = &s.features.inbox;
    let count = |quick| all.iter().filter(|n| quick_match(**n, quick, now)).count();
    let labels = [
        i18n::display("view.notification.feed.all"),
        format!(
            "{} {}",
            i18n::display("side_panel.notification_center.group_action"),
            count(Quick::Action)
        ),
        format!("{} {}", i18n::display("view.notification.feed.unread"), count(Quick::Unread)),
    ];
    let quick = Quick::ALL.iter().position(|q| *q == inbox.quick);
    let mut types = i18n::t("ui.inbox.types", "Types");
    if !inbox.types.is_empty() {
        types = format!("{types} {}", inbox.types.len());
    }
    let mut top = vec![
        SegmentedControl::new(&labels, quick)
            .label(i18n::t("ui.inbox.show", "Show"))
            .fit()
            .on_pick(|s: &mut State, i, _tx| set_quick(s, Quick::ALL[i.min(2)]))
            .build(k)
            .key("quick"),
        ui::chip(k, "types", &types, inbox.types_open || !inbox.types.is_empty(), |s, _tx| {
            s.features.inbox.types_open = !s.features.inbox.types_open;
        }),
    ];
    let mut under = vec![
        TextInput::new(&inbox.query)
            .label(i18n::display("common.actions.search"))
            .placeholder(i18n::display("common.actions.search"))
            .leading_icon(&icons::SEARCH)
            .on_edit(|s: &mut State| &mut s.features.inbox.query)
            .build(k)
            .key("search")
            .grow(1.0),
    ];
    if filtered(s) {
        under.push(
            Button::new(i18n::display("common.actions.clear"))
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(clear)
                .build(k)
                .key("clear"),
        );
    }
    let views = [i18n::t("ui.inbox.list", "List"), i18n::t("ui.inbox.table", "Table")];
    under.push(
        SegmentedControl::new(&views, Some(usize::from(inbox.table)))
            .label(i18n::t("ui.inbox.view", "View"))
            .fit()
            .on_pick(|s: &mut State, i, _tx| {
                s.features.inbox.table = i == 1;
                save(s, "VRCX_notificationView", if i == 1 { "table" } else { "list" }.to_owned());
            })
            .build(k)
            .key("view"),
    );
    top.push(rune::spacer());
    let refresh = i18n::display("view.notification.refresh_tooltip");
    top.push(
        IconButton::new(&icons::REFRESH_CW)
            .label(refresh.clone())
            .help(refresh)
            .on_press(load::refresh)
            .build(k)
            .key("refresh"),
    );
    match inbox.progress {
        Some((done, total)) => {
            top.push(Spinner::new().build(k));
            top.push(text(format!("{done} / {total}")).font(k.ty.small).color(k.c.text_muted));
        }
        None => {
            let label = i18n::display("side_panel.notification_center.mark_all_read");
            top.push(
                IconButton::new(&icons::CHECK_CHECK)
                    .label(label.clone())
                    .help(label)
                    .disabled(ops::markable(s).is_empty())
                    .on_press(ops::mark_all)
                    .build(k)
                    .key("mark-all"),
            );
        }
    }
    col().w_full().child(ui::filter_bar(top).pb(6.0)).child(ui::filter_bar(under).key("filter-bar-under"))
}

/// The type chips, one line per section.
fn type_panel(s: &State, k: &Kit) -> El {
    let active = &s.features.inbox.types;
    let mut panel = col().key("type-panel").w_full().px(20.0).pb(12.0).gap(6.0);
    for (section, types) in SECTIONS {
        let chips: Vec<El> = types
            .iter()
            .map(|kind| {
                let kind: &'static str = kind;
                let on = active.iter().any(|it| it == kind);
                ui::chip(k, kind, &ops::type_label(kind), on, move |s, _tx| {
                    let mut types = s.features.inbox.types.clone();
                    match types.iter().position(|it| it == kind) {
                        Some(index) => {
                            types.remove(index);
                        }
                        None => types.push(kind.to_owned()),
                    }
                    set_types(s, types);
                })
            })
            .collect();
        let title = i18n::display(&format!("view.notification.feed.section.{section}"));
        panel = panel
            .child(text(title).font(k.ty.small_medium).color(k.c.text_faint))
            .child(row().w_full().gap(6.0).flex_wrap().children(chips));
    }
    panel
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
        for fold in folds {
            match fold {
                Fold::Single(note) => out.push(item(s, k, layer, note, now)),
                Fold::Group { run_key, items, .. } => {
                    let open = s.features.inbox.folds.is_open(&run_key);
                    out.push(fold_line(s, k, &run_key, &items, open, now));
                    if open {
                        out.extend(
                            items.into_iter().map(|note| item(s, k, layer, note, now).pl(24.0)),
                        );
                    }
                }
            }
        }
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
        all.iter().copied().filter(|n| quick_match(*n, inbox.quick, now)).collect();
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
            column = column.children(rows);
        }
        column = column.children(feed(s, k, layer, &rest[..rest.len().min(limit)], now));
        rest.len()
    };
    if older > limit {
        column = column.child(
            el().key("more-row").w_full().pt(8.0).center().child(
                Button::new(i18n::t("ui.inbox.show_more", "Show more"))
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut State| s.features.inbox.more += 1)
                    .build(k)
                    .key("more"),
            ),
        );
    }
    col().key("inbox-scroll").w_full().scroll(ScrollSpec::default()).child(column)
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
