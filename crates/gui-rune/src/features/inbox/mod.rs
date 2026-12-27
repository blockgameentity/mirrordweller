//! The inbox: what needs an answer, then everything else by day.

mod actions;
mod bar;
mod demo;
mod emojis;
mod load;
mod model;
mod ops;
mod ops_answers;
mod parts;
mod row;
mod row_actions;
mod store;
mod view;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use rune::{El, TextEdit, Tx};
use rune_kit::{Dialog, Kit};
use serde_json::Value;

use super::Feature;
use crate::backend::events::Event;
use crate::features::gallery::sprite::Sheet;
use crate::state::{Route, State};
use crate::store::Load;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Quick {
    #[default]
    All,
    Action,
    Unread,
}

impl Quick {
    const ALL: [Self; 3] = [Self::All, Self::Action, Self::Unread];

    fn key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Action => "action",
            Self::Unread => "unread",
        }
    }
}

/// A scroll position shared with the scroll handler, which cannot change state.
#[derive(Clone)]
struct Offset(rune::Live<f32>);

impl Default for Offset {
    fn default() -> Self {
        Self(rune::Live::new(0.0))
    }
}

impl std::fmt::Debug for Offset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Offset").field(&self.0.get()).finish()
    }
}

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    /// Whose notifications `rows` are.
    user: String,
    rows: Vec<Value>,
    load: Load,
    generation: u64,
    query: TextEdit,
    quick: Quick,
    types: Vec<String>,
    types_open: bool,
    table: bool,
    /// Whether announcements may be translated.
    translation: bool,
    /// How many of the older rows are drawn.
    more: usize,
    /// Group lines that are open.
    folds: crate::notifications::Expanded,
    /// Rows showing their whole text.
    expanded: HashSet<String>,
    /// Rows with an action on its way.
    pending: HashSet<String>,
    /// Rows VRChat refused to mark as read.
    failed: HashSet<String>,
    /// Done and total while everything is being marked as read.
    progress: Option<(usize, usize)>,
    /// Rows that arrived unread while the window was open.
    new_here: HashSet<String>,
    /// Rows that arrived while the list was scrolled down, not drawn yet.
    held: HashSet<String>,
    /// How far down the list is scrolled.
    scroll: Offset,
    /// Translated rows showing their original text.
    original: HashSet<String>,
    /// Picture by sender, for senders who are not friends.
    pictures: HashMap<String, String>,
    /// How the emoji among the pictures move, by the same key.
    sheets: HashMap<String, Sheet>,
    /// Title and address of the picture being looked at, and how it moves.
    preview: Option<(String, String, Option<Sheet>)>,
}

pub static FEATURE: Feature =
    Feature { page, opened, on_event, overlays, ..Feature::named("inbox") };

pub use demo::{demo, demo_busy, demo_picture};

/// Marks everything read, as the bell's button does.
pub fn mark_all_seen(s: &mut State) {
    ops::mark_all(s);
}

/// Reads the list again after something outside the inbox changed it.
pub(crate) fn reload(s: &mut State) {
    load::load(s);
}

fn page(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Option<El> {
    (route == Route::Notification).then(|| view::page(s, k, layer))
}

fn opened(s: &mut State, route: Route, _tx: &mut Tx) {
    if route != Route::Notification {
        return;
    }
    // No event may have arrived since signing in.
    if s.signed_in && s.features.inbox.user.is_empty() {
        s.features.inbox.user = s.store.me().to_owned();
        load::preferences(s);
    }
    load::refresh(s);
}

fn on_event(s: &mut State, event: &Event, _tx: &mut Tx) {
    let me = if s.signed_in { s.store.me().to_owned() } else { String::new() };
    if me != s.features.inbox.user {
        let generation = s.features.inbox.generation + 1;
        s.features.inbox = Slice { user: me, generation, ..Slice::default() };
        s.notification_unseen = 0;
        load::preferences(s);
        load::load(s);
    }
    let payload = &event.payload;
    match event.name.as_str() {
        "realtimeNotificationProjection" => load::projection(s, payload),
        "realtimeInstanceClosedProjection" => {
            store::upsert(&mut s.features.inbox.rows, payload["notification"].clone(), None);
            load::recount(s);
        }
        "realtimeEntryCorrection" if payload["stream"] == "notification" => {
            let id = payload["id"].as_str().unwrap_or("").trim();
            store::patch(&mut s.features.inbox.rows, id, &payload["fields"]);
        }
        _ => {}
    }
}

fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some((title, url, sheet)) = s.features.inbox.preview.clone() else { return };
    let picture = match s.ui.images.get(&s.backend, &url, 512.0) {
        Some(pixels) if sheet.is_some() => {
            let moving = sheet.map(|sheet| crate::features::gallery::sprite::view(&pixels, sheet, 280.0));
            rune::el().w_full().h(320.0).center().children(moving)
        }
        Some(pixels) => rune::el().w_full().h(320.0).pixels_fit(&pixels, rune::SurfaceFit::Fit),
        None => rune::el()
            .w_full()
            .h(320.0)
            .center()
            .child(rune::icon(&crate::ui::icons::IMAGE, 32.0).color(k.c.icon_faint)),
    };
    Dialog::new("inbox-picture", title)
        .open(true)
        .width(512.0)
        .fit()
        .child(crate::features::invites::dialog_body(picture))
        .on_close(|s: &mut State| s.features.inbox.preview = None)
        .build(k, layer);
}
