//! The virtualized rows and grid under a page's header.

use std::borrow::Cow;
use std::rc::Rc;

use rune::{col, el, row, text, El, GrowthSpec, ScrollSpec};

use super::cards;
use super::items::Item;
use crate::favorites::{Density, Kind};
use crate::i18n;
use crate::state::State;
use crate::ui::flow;

pub const GAP: f32 = 10.0;
const PAD: f32 = 8.0;
/// The narrowest a row gets before there are fewer beside each other.
const ROW_MIN: f32 = 420.0;

/// One virtual row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// A heading over friends who are in the same state.
    Heading(u8, usize),
    /// The rows from the first index up to the second, side by side.
    Entries(usize, usize),
    /// The cards from the first index up to the second.
    Cards(usize, usize),
}

/// Cards across, and how wide each is, for a list `width` points wide.
#[must_use]
pub fn columns(width: f32, items: usize) -> (usize, f32) {
    let room = (width - PAD * 2.0).max(cards::CARD_MIN);
    let count = (((room + GAP) / (cards::CARD_MIN + GAP)) as usize).min(items).max(1);
    let card = (room - GAP * (count - 1) as f32) / count as f32;
    (count, card.min(cards::CARD_MAX))
}

#[must_use]
pub fn lines(items: &[Item], headed: bool, grid: Option<usize>, beside: usize) -> Vec<Line> {
    if let Some(across) = grid {
        return (0..items.len())
            .step_by(across.max(1))
            .map(|at| Line::Cards(at, (at + across).min(items.len())))
            .collect();
    }
    let mut lines = Vec::with_capacity(items.len() + 4);
    for (at, item) in items.iter().enumerate() {
        let opens = headed && (at == 0 || items[at - 1].rank != item.rank);
        if opens {
            let count = items.iter().filter(|other| other.rank == item.rank).count();
            lines.push(Line::Heading(item.rank, count));
        }
        match lines.last_mut() {
            Some(Line::Entries(from, to)) if !opens && at - *from < beside => *to = at + 1,
            _ => lines.push(Line::Entries(at, at + 1)),
        }
    }
    lines
}

fn heading(s: &State, rank: u8, count: usize) -> El {
    let k = crate::ui::kit(s);
    let words = match rank {
        0 => i18n::t("ui.favorites.joinable", "Can be joined"),
        1 => i18n::t("ui.favorites.in_game", "In game"),
        2 => i18n::t("ui.favorites.website", "On the website"),
        _ => i18n::display("dialog.user.status.offline"),
    };
    row().w_full().h(28.0).px(8.0).items_end().pb(4.0).child(
        text(format!("{words} \u{b7} {count}")).font(k.ty.small_medium).color(k.c.text_faint),
    )
}

/// Gives the closure the signature `virtual_rows` wants.
fn keyed_by(
    name: impl Fn(usize) -> String + 'static,
) -> impl for<'a> Fn(&'a State, usize) -> Cow<'a, str> + 'static {
    move |_, at| Cow::Owned(name(at))
}

/// The scrolling list of `items`, as cards when `grid` says so.
pub fn view(
    s: &State,
    kind: Kind,
    items: Vec<Item>,
    searching: bool,
    headed: bool,
    width: f32,
) -> El {
    let compact = s.features.favorites.prefs.density[kind as usize] == Density::Compact;
    // Friends are always rows; standard ones are taller.
    let dense = kind == Kind::Friend || compact;
    let (across, card_width) = columns(width, items.len());
    let beside = flow::across(width - PAD * 2.0, ROW_MIN);
    let lines = Rc::new(lines(&items, headed, (!dense).then_some(across), beside));
    let items = Rc::new(items);
    let noted = items.iter().any(|it| it.unavailable || !cards::notes(s, kind, it, searching).is_empty());
    let height = match (dense, kind) {
        (true, Kind::Friend) if !compact => 72.0,
        (true, _) => 58.0,
        (false, _) => cards::card_height(card_width, noted) + GAP,
    };
    let items_fp = {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut h = DefaultHasher::new();
        items.len().hash(&mut h);
        for it in items.iter() {
            it.key.hash(&mut h);
            it.title.hash(&mut h);
            it.subtitle.hash(&mut h);
            it.image.hash(&mut h);
            it.rank.hash(&mut h);
            it.loading.hash(&mut h);
            it.unavailable.hash(&mut h);
            it.deleted.hash(&mut h);
            it.private.hash(&mut h);
            it.group_label.hash(&mut h);
        }
        h.finish()
    };
    let selected_fp = {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let sel = &s.features.favorites.pages[kind as usize].selected;
        let mut xor = 0_u64;
        for key in sel {
            let mut h = DefaultHasher::new();
            key.hash(&mut h);
            xor ^= h.finish();
        }
        (sel.len(), xor)
    };
    let current_avatar = if kind == Kind::Avatar {
        super::menus::current_avatar(s)
    } else {
        String::new()
    };
    let version = (
        (
            kind as u8,
            compact,
            across,
            beside,
            card_width.to_bits(),
            noted,
            searching,
            headed,
            items_fp,
        ),
        (
            selected_fp,
            current_avatar,
            s.store.favorites.revision,
            s.store.roster.revision,
            s.features.now.info.revision,
            s.ui.images.revision(),
            s.dark,
            s.theme_color.as_str(),
        ),
    );
    let (keys, keyed, count) = (Rc::clone(&lines), Rc::clone(&items), lines.len());
    let key_of = keyed_by(move |at: usize| {
        match keys.get(at) {
            Some(Line::Heading(rank, _)) => format!("heading-{rank}"),
            Some(Line::Entries(from, _)) => format!("line-{}", keyed[*from].key),
            Some(Line::Cards(from, _)) => format!("cards-{}", keyed[*from].key),
            None => format!("gone-{at}"),
        }
    });
    let build = move |s: &State, at: usize| match lines.get(at) {
        Some(Line::Heading(rank, count)) => heading(s, *rank, *count),
        Some(Line::Entries(from, to)) => {
            let line = flow::Line { from: *from, to: *to, whole: false };
            flow::line(line, beside, |at| cards::line(s, kind, &items[at], searching))
        },
        Some(Line::Cards(from, to)) => row()
            .w_full()
            .pb(GAP)
            .gap(GAP)
            .items_start()
            .children(
                items[*from..*to]
                    .iter()
                    .map(|item| cards::card(s, kind, item, searching, card_width, noted)),
            ),
        None => el(),
    };
    col()
        .key(format!("favorite-scroll-{}", kind.key()))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(
            col()
                .key("favorite-items")
                .w_full()
                .px(PAD)
                .pb(16.0)
                .growth(GrowthSpec::default())
                .focus_group()
                .virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL)
                .virtual_rows(count, height, key_of, build)
                .virtual_rows_version(version),
        )
}
