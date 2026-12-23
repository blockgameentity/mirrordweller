//! "Recently viewed": the profiles, worlds, avatars and groups looked at.

use chrono::{Local, NaiveDate};
use rune::{TextEdit, Tx};
use vrcx_0_contracts::browse_history::{
    BrowseHistoryCursor, BrowseHistoryEntityKind, BrowseHistoryItemOutput,
};
use serde_json::json;

use super::dates::{Picker, Range, Span};
use super::util;
use crate::i18n;
use crate::state::{Route, State};
use crate::store::Load;
use crate::ui::Confirm;

mod view;

pub use view::{actions, page};

const PAGE: i64 = 120;

#[derive(Debug, Clone, Default)]
pub struct Recent {
    /// `None` shows every kind.
    pub kind: Option<BrowseHistoryEntityKind>,
    pub search: TextEdit,
    pub range: Range,
    pub picker: Picker,
    pub items: Vec<BrowseHistoryItemOutput>,
    pub cursor: Option<BrowseHistoryCursor>,
    pub load: Load,
    pub loading_more: bool,
    pub generation: u64,
}

impl Recent {
    pub fn filtered(&self) -> bool {
        !self.search.text.trim().is_empty() || !crate::instancehistory::is_empty(self.range)
    }

    fn query(&self, me: &str, cursor: Option<&BrowseHistoryCursor>) -> serde_json::Value {
        let (from, to) = self.range.iso();
        json!({
            "ownerUserId": me,
            "entityKind": self.kind,
            "search": self.search.text.trim(),
            "dateFrom": from,
            "dateTo": to,
            "cursor": cursor,
            "limit": PAGE,
        })
    }
}

/// A line of the list: a day heading or one entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    Day(Option<NaiveDate>),
    Item(usize),
}

/// Entries arrive newest first; a heading goes wherever the day changes.
pub fn lines(items: &[BrowseHistoryItemOutput]) -> Vec<Line> {
    let mut lines = Vec::with_capacity(items.len());
    let mut current = None;
    for (at, item) in items.iter().enumerate() {
        let day = util::day_of(util::ms(&item.last_viewed_at));
        if at == 0 || day != current {
            lines.push(Line::Day(day));
            current = day;
        }
        lines.push(Line::Item(at));
    }
    lines
}

pub fn day_label(day: Option<NaiveDate>) -> String {
    let today = Local::now().date_naive();
    match day {
        Some(day) if day == today => i18n::display("browse_history.date.today"),
        Some(day) if Some(day) == today.pred_opt() => {
            i18n::display("browse_history.date.yesterday")
        }
        Some(day) => day.format("%Y-%m-%d").to_string(),
        None => "\u{2014}".to_owned(),
    }
}

/// Asks for the first page again, keeping what is shown until it arrives.
pub fn load(s: &mut State) {
    let me = s.store.me().to_owned();
    let recent = &mut s.features.worlds.recent;
    if me.is_empty() {
        return;
    }
    recent.generation += 1;
    recent.load = Load::Loading;
    recent.cursor = None;
    recent.loading_more = false;
    let generation = recent.generation;
    let query = recent.query(&me, None);
    s.backend.blocking(
        "app__browse_history_query",
        move |host| {
            let input = serde_json::from_value(query).map_err(|error| error.to_string())?;
            host.local_data().browse_history_query(input).map_err(|error| error.to_string())
        },
        move |s, result, _tx| {
            let recent = &mut s.features.worlds.recent;
            if recent.generation != generation {
                return;
            }
            match result {
                Ok(page) => {
                    recent.items = page.items;
                    recent.cursor = page.next_cursor;
                    recent.load = Load::Ready;
                }
                Err(error) => {
                    recent.items.clear();
                    recent.load = Load::Failed(error);
                }
            }
        },
    );
}

/// A panel was recorded while the list is up. It is read again only when it does
/// not already show that entry as it now is, so reopening one moves nothing.
pub fn noticed(
    s: &mut State,
    kind: BrowseHistoryEntityKind,
    id: &str,
    title: &str,
    image_url: &str,
) {
    if s.visible_route() != Route::BrowseHistory {
        return;
    }
    let listed = s.features.worlds.recent.items.iter().any(|it| {
        it.entity_kind == kind
            && it.entity_id == id
            && it.title == title
            && (image_url.is_empty() || it.image_url == image_url)
    });
    if !listed {
        load(s);
    }
}

pub fn load_more(s: &mut State) {
    let me = s.store.me().to_owned();
    let recent = &mut s.features.worlds.recent;
    if recent.loading_more || me.is_empty() {
        return;
    }
    let Some(cursor) = recent.cursor.clone() else { return };
    recent.loading_more = true;
    let generation = recent.generation;
    let query = recent.query(&me, Some(&cursor));
    s.backend.blocking(
        "app__browse_history_query",
        move |host| {
            let input = serde_json::from_value(query).map_err(|error| error.to_string())?;
            host.local_data().browse_history_query(input).map_err(|error| error.to_string())
        },
        move |s, result, _tx| {
            let recent = &mut s.features.worlds.recent;
            if recent.generation != generation {
                return;
            }
            recent.loading_more = false;
            match result {
                Ok(page) => {
                    recent.items.extend(page.items);
                    recent.cursor = page.next_cursor;
                }
                Err(_) => {
                    // Stop asking; refresh starts over.
                    recent.cursor = None;
                    s.ui.toasts.error(i18n::display("browse_history.load_error"));
                }
            }
        },
    );
}

pub fn set_kind(s: &mut State, kind: Option<BrowseHistoryEntityKind>) {
    s.features.worlds.recent.kind = kind;
    s.features.worlds.recent.items.clear();
    load(s);
}

pub fn set_range(s: &mut State, range: Range, _tx: &mut Tx) {
    s.features.worlds.recent.range = range;
    load(s);
}

pub fn remove(s: &mut State, kind: BrowseHistoryEntityKind, id: String) {
    let me = s.store.me().to_owned();
    if me.is_empty() {
        return;
    }
    let (owner, entity) = (me, id.clone());
    s.backend.blocking(
        "app__browse_history_delete",
        move |host| {
            let owner =
                serde_json::from_value(json!(owner)).map_err(|error| error.to_string())?;
            host.local_data()
                .browse_history_delete(owner, kind, entity)
                .map_err(|error| error.to_string())
        },
        move |s, result, _tx| match result {
            Ok(_) => s
                .features
                .worlds
                .recent
                .items
                .retain(|item| item.entity_kind != kind || item.entity_id != id),
            Err(_) => s.ui.toasts.error(i18n::display("browse_history.remove_failed")),
        },
    );
}

/// Asks, then forgets the kind on screen.
pub fn ask_clear(s: &mut State) {
    s.ui.open = None;
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("browse_history.confirmation.title"),
            i18n::display("browse_history.confirmation.description"),
            i18n::display("common.actions.clear"),
            |s: &mut State, _tx: &mut Tx| clear(s),
        )
        .danger(),
    );
}

fn clear(s: &mut State) {
    let me = s.store.me().to_owned();
    let kind = s.features.worlds.recent.kind;
    if me.is_empty() {
        return;
    }
    s.backend.blocking(
        "app__browse_history_clear",
        move |host| {
            let owner = serde_json::from_value(json!(me)).map_err(|error| error.to_string())?;
            host.local_data()
                .browse_history_clear(owner, kind)
                .map_err(|error| error.to_string())
        },
        |s, result, _tx| match result {
            Ok(_) => load(s),
            Err(_) => s.ui.toasts.error(i18n::display("browse_history.clear_failed")),
        },
    );
}
