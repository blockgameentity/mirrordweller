//! The list of visits, newest first, with who came and went inside each.

use rune::{El, GrowthSpec, ScrollSpec, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Kit, Spinner};

use super::super::model::{self, SESSION_KINDS};
use super::super::{control, time};
use super::{events, visit};
use vrcx_0_application_game::GameLogSessionDto;
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;
use crate::i18n;

/// Videos shown before "Show all".
const VIDEOS_SHOWN: usize = 6;

/// This few videos need no heading of their own.
const VIDEOS_PLAIN: usize = 3;

/// Height of a day heading; visit headings stick just under it.
const DAY: f32 = 28.0;

/// One line inside a visit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Event(usize),
    Member(usize, usize),
    VideoHead(usize),
    Video(usize),
    VideoMore(usize),
}

/// The lines inside a visit, given what is open in it.
pub fn lines(s: &State, at: usize) -> Vec<Entry> {
    let slice = &s.features.sessions;
    let mut out = Vec::new();
    let Some(session) = slice.sessions.get(at) else { return out };
    let key = model::session_key(session);
    // A visit recorded from another device has nothing inside it.
    if session.remote || !control::is_open(s, &key) {
        return out;
    }
    let me = s.store.me();
    // The heading already says when you came and went.
    let mine = |event| {
        !me.is_empty() && model::members(event).first().is_some_and(|who| who.user_id == me)
    };
    let mut videos = Vec::new();
    for (index, event) in session.events.iter().enumerate() {
        match event.type_.as_str() {
            "VideoPlay" => videos.push(index),
            "OnPlayerJoined" | "OnPlayerLeft" if mine(event) => {}
            "OnPlayerJoined" | "OnPlayerLeft" => out.push(Entry::Event(index)),
            "JoinGroup" | "LeftGroup" => {
                out.push(Entry::Event(index));
                if slice.open_groups.contains(&format!("{key}|{index}")) {
                    let members = model::members(event).len();
                    out.extend((0..members).map(|member| Entry::Member(index, member)));
                }
            }
            _ => {}
        }
    }
    if videos.len() <= VIDEOS_PLAIN {
        out.extend(videos.into_iter().map(Entry::Video));
    } else {
        out.push(Entry::VideoHead(videos.len()));
        if !slice.videos_hidden.contains(&key) {
            let all = slice.videos_all.contains(&key);
            let shown = if all { videos.len() } else { VIDEOS_SHOWN };
            out.extend(videos.iter().take(shown).map(|index| Entry::Video(*index)));
            if videos.len() > VIDEOS_SHOWN {
                out.push(Entry::VideoMore(videos.len()));
            }
        }
    }
    out
}

fn line(s: &State, k: &Kit, at: usize, entry: Entry) -> El {
    match entry {
        Entry::Event(index) => events::event(s, k, at, index),
        Entry::Member(index, member) => events::member(s, k, at, index, member),
        Entry::VideoHead(count) => events::video_head(s, k, at, count),
        Entry::Video(index) => events::video(s, k, at, index),
        Entry::VideoMore(count) => events::video_more(s, k, at, count),
    }
}

/// A visit: its headings, which stay in view while its lines scroll under
/// them, then the lines. One row of the list, as sticking works inside a row.
fn section(s: &State, k: &Kit, at: usize) -> El {
    let sessions = &s.features.sessions.sessions;
    let Some(session) = sessions.get(at) else { return el() };
    let day_of = |session: &GameLogSessionDto| time::day(model::millis(&session.created_at));
    let first = at.checked_sub(1).and_then(|i| sessions.get(i)).map(day_of) != Some(day_of(session));
    let key = model::session_key(session);
    let day = row()
        .key(format!("sessions-day-head-{key}"))
        .w_full()
        .h(DAY)
        .px(8.0)
        .items_center()
        .fill(k.c.page)
        .child(
            text(time::day_heading(model::millis(&session.created_at)))
                .font(k.ty.small_medium)
                .color(k.c.text_faint),
        );
    let head = col().key(format!("sessions-head-of-{key}")).w_full();
    // Later visits of a day bring the day's name along only once they are stuck.
    let head = if first {
        head.sticky_top(0.0).child(day)
    } else {
        head.sticky_top(DAY).child(day.mt(-DAY).stuck_reveal(1.0))
    };
    col()
        .key(format!("sessions-section-{key}"))
        .w_full()
        .pb(8.0)
        .child(head.child(col().w_full().fill(k.c.page).child(visit::build(s, k, at))))
        .children(lines(s, at).into_iter().map(|entry| line(s, k, at, entry)))
}

/// The last line: older visits, or that there are none.
fn foot(s: &State, k: &Kit) -> El {
    let line = row().key("sessions-foot").w_full().center().py(12.0).gap(8.0);
    if s.features.sessions.data == Load::Loading {
        return line.child(Spinner::new().build(k));
    }
    if control::has_more(s) {
        return line.child(
            Button::new(i18n::display("common.load_more"))
                .variant(ButtonVariant::Ghost)
                .on_press(control::load_more)
                .build(k)
                .key("sessions-load-more"),
        );
    }
    line.child(text(i18n::display("common.no_more")).font(k.ty.small).color(k.c.text_faint))
}

/// The pill that leads back up to the newest visit.
fn latest(k: &Kit) -> El {
    let pill = Button::new(i18n::display("view.game_log.sessions.latest"))
        .variant(ButtonVariant::Neutral)
        .icon(&icons::ARROW_UP)
        .on_press_tx(|s: &mut State, tx| {
            s.features.sessions.scrolled = false;
            tx.scroll_to_y("sessions-scroll", 0.0);
        })
        .build(k)
        .key("sessions-latest");
    row().key("sessions-latest-bar").w_full().center().pb(6.0).child(pill)
}

pub fn build(s: &State, k: &Kit) -> El {
    let visits = s.features.sessions.sessions.len();
    // The visits, then the foot.
    let count = visits + 1;
    let kit = k.clone();
    let rows = col()
        .key("sessions-rows")
        .w_full()
        .px(12.0)
        .focus_group().virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL).virtual_rows(
            count,
            240.0,
            |s: &State, index| {
                s.features
                    .sessions
                    .sessions
                    .get(index)
                    .map_or_else(|| "foot".to_owned(), model::session_key)
                    .into()
            },
            move |s: &State, index| {
                if index < s.features.sessions.sessions.len() {
                    section(s, &kit, index)
                } else {
                    foot(s, &kit)
                }
            },
        )
        .virtual_rows_version((s.features.sessions.revision, s.features.sessions.tick, s.store.closed.revision))
        .on_visible_rows(move |s: &mut State, range| {
            // Older visits are asked for as the end comes into view.
            let before = s.features.sessions.generation;
            if range.end + 1 >= count {
                control::load_more(s);
            }
            before != s.features.sessions.generation
        })
        .on_drawn_layout(|s: &mut State, rect| {
            let slice = &mut s.features.sessions;
            slice.scrolled = rect[1] < slice.scroll_top - 40.0;
        })
        .growth(GrowthSpec::default());
    col()
        .key("sessions-list")
        .w_full()
        .h_full()
        .min_h(0.0)
        .children(s.features.sessions.scrolled.then(|| latest(k)))
        .child(
            col()
                .key("sessions-scroll")
                .w_full()
                .grow(1.0)
                .h(0.0)
                .scroll(ScrollSpec::default())
                .on_layout(|s: &mut State, rect| s.features.sessions.scroll_top = rect[1])
                .child(rows),
        )
}

/// Whether `kind` can be filtered on inside a visit.
pub fn session_kind(kind: &str) -> Option<&'static str> {
    let kind = model::filter_kind(kind);
    SESSION_KINDS.into_iter().find(|it| *it == kind)
}
