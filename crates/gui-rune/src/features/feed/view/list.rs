//! The sentence list: entries grouped by day, the newest first.

use std::rc::Rc;

use rune::{El, GrowthSpec, col, el, row, spacer, text};
use rune_kit::{IconButtonVariant, Button, ButtonVariant, IconButton, Kit, Spinner};

use crate::ui::ScrollList as _;
use super::super::control;
use super::super::details;
use super::super::names;
use super::super::row::Row;
use super::super::stream::Stream;
use super::super::time;
use super::sentence::{self, Part};
use super::{detail, marks, menus};
use crate::features::worldview::hover_card;
use crate::location::parse_location;
use crate::state::State;
use crate::store::Load;
use crate::ui::flow;
use crate::ui::icons;
use crate::{i18n, shell, ui};

#[derive(Debug, Clone, Copy)]
enum Entry {
    /// The heading of the day that the row at this index opens.
    Day(usize),
    Row(usize),
    Foot,
}

/// What the list shows in place of rows, when it has none to show.
pub fn blank(s: &State, k: &Kit, stream: &Stream) -> Option<El> {
    if control::waits_for_favorites(s, None) {
        return Some(match &s.store.favorites.load {
            Load::Failed(error) => ui::empty(
                k,
                &icons::CIRCLE_ALERT,
                &i18n::display("view.feed.error.feed_query_failed"),
                error,
                None,
            ),
            _ => ui::empty(
                k,
                &icons::STAR,
                &i18n::display("view.feed.label.favorites_are_still_hydrating"),
                "",
                Some(Spinner::new().build(k)),
            ),
        });
    }
    if !stream.rows.is_empty() {
        return None;
    }
    match &stream.load {
        Load::Ready => {}
        Load::Failed(error) => {
            let retry = Button::new(i18n::display("common.action.retry"))
                .variant(ButtonVariant::Neutral)
                .on_press(control::reload)
                .build(k)
                .key("feed-retry");
            return Some(ui::empty(
                k,
                &icons::CIRCLE_ALERT,
                &i18n::display("view.feed.error.feed_query_failed"),
                error,
                Some(retry),
            ));
        }
        Load::Idle | Load::Loading => return ui::loading(k, &Load::Loading, |_, _| {}),
    }
    let filtered = stream.query.is_search()
        || stream.query.favorites_only
        || !s.features.feed.prefs.kinds.is_empty();
    if filtered {
        let clear = Button::new(i18n::display("empty_state.clear_search_and_filters"))
            .variant(ButtonVariant::Neutral)
            .on_press(control::clear_filters)
            .build(k)
            .key("feed-clear-filters");
        return Some(ui::empty(
            k,
            &icons::SEARCH,
            &i18n::display("view.feed.empty.no_feed_rows_match_the_current_filters"),
            "",
            Some(clear),
        ));
    }
    Some(ui::empty(
        k,
        &icons::RSS,
        &i18n::display("empty_state.feed_title"),
        &i18n::display("empty_state.feed_description"),
        None,
    ))
}

/// The pill that leads back up to what has arrived since.
pub fn latest_pill(k: &Kit, stream: &Stream, column: Option<String>, list_key: String) -> Option<El> {
    if stream.at_top || (stream.new_count == 0 && !stream.dropped_latest) {
        return None;
    }
    let label = if stream.new_count == 0 {
        i18n::display("view.feed.columns.latest")
    } else {
        i18n::display_with(
            "table.label.new_items_count",
            &[("count", &stream.new_count.to_string())],
        )
    };
    let pill = Button::new(label)
        .variant(ButtonVariant::Neutral)
        .icon(&icons::ARROW_UP)
        .on_press_tx(move |s: &mut State, tx| {
            control::to_latest(s, column.as_deref());
            tx.scroll_to_y(list_key.clone(), 0.0);
        })
        .build(k)
        .key("feed-latest");
    Some(row().key("feed-latest-bar").w_full().center().pb(6.0).child(pill))
}

/// The narrowest an entry gets before there are fewer beside each other.
const ROW_MIN: f32 = 720.0;

type FeedLayout = (Rc<Vec<Entry>>, Rc<Vec<flow::Line>>);
/// The layout drawn last, and the revision, rows and columns it was made for.
type CachedLayout = Option<((u64, usize, usize), FeedLayout)>;

fn layout_cached(stream: &Stream, columns: usize) -> FeedLayout {
    thread_local! {
        static CACHE: std::cell::RefCell<CachedLayout> =
            const { std::cell::RefCell::new(None) };
    }
    let key = (stream.revision, stream.rows.len(), columns);
    CACHE.with_borrow_mut(|slot| {
        if let Some((cached_key, (entries, lines))) = slot {
            if *cached_key == key {
                return (Rc::clone(entries), Rc::clone(lines));
            }
        }
        let mut entries = Vec::with_capacity(stream.rows.len() + 8);
        let mut day = String::new();
        for (index, item) in stream.rows.iter().enumerate() {
            let key = time::day_key(item.at_ms);
            if key != day {
                day = key;
                entries.push(Entry::Day(index));
            }
            entries.push(Entry::Row(index));
        }
        entries.push(Entry::Foot);
        let lines = Rc::new(flow::lines(entries.len(), columns, |at| !matches!(entries[at], Entry::Row(_))));
        let entries = Rc::new(entries);
        *slot = Some((key, (Rc::clone(&entries), Rc::clone(&lines))));
        (entries, lines)
    })
}

pub fn build(s: &State, k: &Kit) -> El {
    let stream = &s.features.feed.main;
    if let Some(blank) = blank(s, k, stream) {
        return blank;
    }
    let columns = flow::across(crate::shell::page_width(s).min(1800.0) - 24.0, ROW_MIN).min(3);
    let (entries, lines) = layout_cached(stream, columns);
    let count = lines.len();
    let height = row_height(s);
    let (keys, built) = (entries.clone(), entries);
    let (key_lines, built_lines) = (lines.clone(), lines);
    let kit = k.clone();
    let rows = col()
        .key("feed-rows")
        .w_full()
        .px(12.0)
        .focus_group().virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL).virtual_rows(
            count,
            height,
            move |s: &State, index| {
                let rows = &s.features.feed.main.rows;
                match key_lines.get(index).and_then(|line| keys.get(line.from)) {
                    Some(Entry::Row(at)) => rows.get(*at).map_or_else(|| "gone".into(), Row::id),
                    Some(Entry::Day(at)) => {
                        format!("day-{}", rows.get(*at).map_or(0, |row| row.at_ms))
                    }
                    _ => "foot".to_owned(),
                }
                .into()
            },
            ui::roomed(move |s: &State, index| {
                let rows = &s.features.feed.main.rows;
                let Some(line) = built_lines.get(index) else { return el() };
                flow::line(*line, columns, |index| match built.get(index) {
                    Some(Entry::Row(at)) => {
                        rows.get(*at).map_or_else(el, |item| entry(s, &kit, item))
                    }
                    Some(Entry::Day(at)) => rows.get(*at).map_or_else(el, |item| {
                        text(time::day_heading(item.at_ms))
                            .font(kit.ty.small_medium)
                            .color(kit.c.text_faint)
                            .px(8.0)
                            .pt(14.0)
                            .pb(4.0)
                    }),
                    _ => foot(s, &kit),
                })
            }),
        )
        .virtual_rows_version((crate::i18n::moment::style(), ui::measure::room().map(f32::to_bits), stream.revision, s.features.feed.tick, s.store.closed.revision))
        .on_visible_rows(move |s: &mut State, range| {
            // Headings count too; the control only needs how near the end is.
            control::seen(s, None, &range, count)
        })
        .growth(GrowthSpec::default());
    col()
        .key("feed-list-page")
        .w_full()
        .h_full()
        .min_h(0.0)
        .children(latest_pill(k, stream, None, "feed-scroll".to_owned()))
        .child(
            col()
                .key("feed-scroll")
                .w_full()
                .grow(1.0)
                .h(0.0)
                .scroll_list("feed-scroll")
                .child(rows),
        )
}

/// The last line of a list: more to come, or how many there are.
pub fn foot(s: &State, k: &Kit) -> El {
    let stream = &s.features.feed.main;
    let limits = control::limits(s);
    let line = row().key("feed-foot").w_full().center().py(10.0).gap(8.0);
    // The list asks for older rows by itself as this comes near.
    if stream.loading_older || stream.wants_older(limits).is_some() {
        return line.child(Spinner::new().build(k));
    }
    let count = i18n::t_count("ui.list.entries", "{count} entries", stream.rows.len());
    line.child(text(count).font(k.ty.small).color(k.c.text_faint))
}

fn part(s: &State, k: &Kit, item: &Row, index: usize, part: &Part, person: &str) -> El {
    let words = |value: &str, color| text(value.to_owned()).font(k.ty.ui).color(color);
    let link = |value: &str, key: &str| {
        words(value, k.c.text_base)
            .key(format!("feed-{key}-{}-{index}", item.id()))
            .font(k.ty.ui_medium)
            .role("button")
            .label(value.to_owned())
            .hover_fill(k.c.hover)
            .radius(4.0)
            .truncate()
    };
    match part {
        Part::Words(value) if value.starts_with('“') => {
            words(value, k.c.text_muted).truncate().shrink()
        }
        Part::Words(value) => words(value, k.c.text_muted),
        Part::Instance(value) => {
            words(value, k.c.text_faint).font(k.ty.small).truncate().shrink()
        }
        Part::Person => {
            let (id, name) = (item.user_id.clone(), person.to_owned());
            let user = item.user_id.clone();
            let press = link(person, "person").max_w(260.0).on_press_tx(move |s: &mut State, tx| {
                super::super::actions::open_person(s, &id, &name, tx);
            });
            shell::person_hover(press, format!("feed-person-{}-{index}", item.id()), &user)
        }
        Part::Place(value) => {
            let location = item.shown_location().to_owned();
            let key = format!("{}-{index}", item.id());
            let world = if marks::restricted(s, &location) {
                String::new()
            } else {
                parse_location(&location).world_id
            };
            let name = value.clone();
            let (before, after) =
                (marks::before(s, k, &location, &key), marks::after(s, k, &location, &key));
            let press = link(value, "place").shrink().on_press_tx(move |s: &mut State, tx| {
                super::super::actions::open_world(s, &location, &name, tx);
            });
            row()
                .gap(4.0)
                .items_center()
                .min_w(0.0)
                .shrink()
                .children(before)
                .child(hover_card(press, &format!("feed-place-{key}"), &world))
                .children(after)
        }
        Part::Avatar(value) => {
            let item = item.clone();
            link(value, "avatar").shrink().on_press_tx(move |s: &mut State, tx| {
                super::super::avatar::open(s, &item, false, tx);
            })
        }
        Part::Status(status) => row()
            .gap(4.0)
            .items_center()
            .child(el().size(8.0, 8.0).radius(4.0).fill(sentence::status_color(status)))
            .child(words(&sentence::status_name(status), k.c.text_base))
            .children(s.features.feed.prefs.compact_rows.then(el)),
    }
}

/// The person's picture, or their initial when they are no longer a friend.
pub fn face(s: &State, k: &Kit, user_id: &str, name: &str, size: f32) -> El {
    match s.store.roster.friends.get(user_id) {
        Some(friend) => ui::avatar(s, k, friend, size),
        None => col()
            .size(size, size)
            .radius(size / 2.0)
            .center()
            .fill(k.c.surface_raised)
            .child(
                text(name.chars().next().map(String::from).unwrap_or_default())
                    .font(k.ty.small)
                    .color(k.c.text_muted),
            ),
    }
}

fn row_height(s: &State) -> f32 {
    if ui::phone() {
        56.0
    } else if s.features.feed.prefs.compact_rows {
        36.0
    } else {
        44.0
    }
}

/// One entry: the sentence, its time, and its details when open.
fn entry(s: &State, k: &Kit, item: &Row) -> El {
    let id = item.id();
    let name = names::of(s, item);
    let parts = sentence::parts(s, item);
    let phone = ui::phone();
    let compact = s.features.feed.prefs.compact_rows && !phone;
    let open = s.features.feed.expanded.contains(&id);
    let mut line = row()
        .key(format!("feed-row-{id}"))
        .label(sentence::spoken(&parts, &name))
        .w_full()
        .h(row_height(s))
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .child(face(s, k, &item.user_id, &name, if compact { 24.0 } else { 30.0 }));
    if s.features.feed.fresh.contains(&id) {
        line = line.fill(k.c.surface_raised);
    }
    let when = (time::clock(item.at_ms), time::full(item.at_ms));
    let words = if phone {
        super::columns::two_lines(s, k, item, "list", false, when.clone())
    } else {
        let parts = parts.iter().enumerate().map(|(index, value)| part(s, k, item, index, value, &name));
        row().gap(4.0).items_center().grow(1.0).w(0.0).min_w(0.0).children(parts)
    };
    line = line.child(words);
    if item.can_expand() {
        line = line.child(crate::ui::motion::chevron(open, 14.0, k.c.icon_faint));
        let row_id = id.clone();
        line = line.role("button").on_press(move |s: &mut State| details::toggle(s, &row_id));
    } else {
        // Its place stays, so that the times line up.
        line = line.child(el().w(14.0));
    }
    let menu_row = id.clone();
    let more_row = id.clone();
    let line = line
        .children((!phone).then(|| {
            text(when.0).key(format!("feed-time-{id}")).font(k.ty.small).color(k.c.text_faint).help(when.1)
        }))
        .child(
            IconButton::new(&icons::ELLIPSIS)
                .variant(IconButtonVariant::GhostMuted)
                .label(i18n::display("accessibility.more"))
                .on_press_tx(move |s: &mut State, tx| menus::open_here(s, None, &more_row, tx))
                .build(k)
                .key(format!("feed-more-{id}")),
        )
        .on_secondary_press(move |s: &mut State, at, _| menus::open_at(s, None, &menu_row, at));
    col()
        .key(format!("feed-entry-{id}"))
        .w_full()
        .child(line)
        .children((open && item.can_expand()).then(|| detail::build(s, k, item)))
        .child(spacer().h(0.0))
}
