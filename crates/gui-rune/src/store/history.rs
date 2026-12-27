//! "Recently viewed", written as React's `dialogService` writes it: opening a
//! person, world, group or avatar counts a visit, and the details that arrive
//! later only give the entry its name and picture.

use serde_json::Value;
use vrcx_0_contracts::browse_history::{BrowseHistoryEntityKind, BrowseHistoryRecordInput};
use vrcx_0_core::OwnerId;

use crate::entitydialog::Kind;
use crate::state::State;

/// The backend's name for a counted visit, and for the details that follow.
pub const VISIT: &str = "app__browse_history_record";
pub const DETAILS: &str = "app__browse_history_enrich";

/// A panel opened. Going back to an earlier one is not an opening.
pub fn visit(s: &mut State, kind: Kind, id: &str, title: &str) {
    let title = match title.trim() {
        "" => default_title(kind),
        it if it == entity_id(kind, id) => default_title(kind),
        it => it,
    };
    record(s, kind, id, title.to_owned(), String::new(), true);
}

/// What VRChat said about an open panel. `entity` is its JSON.
pub fn details(s: &mut State, kind: Kind, id: &str, name: &str, entity: &Value) {
    let name = name.trim();
    if !name.is_empty() {
        crate::features::command::opened(s, kind, entity_id(kind, id), name, picture(kind, entity));
        record(s, kind, id, name.to_owned(), picture(kind, entity).to_owned(), false);
    }
}

fn default_title(kind: Kind) -> &'static str {
    match kind {
        Kind::User => "User",
        Kind::World => "World",
        Kind::Avatar => "Avatar",
        Kind::Group => "Group",
    }
}

/// A world is remembered, not the instance of it that was opened.
fn entity_id(kind: Kind, id: &str) -> &str {
    let id = id.trim();
    match kind {
        Kind::World => id.split_once(':').map_or(id, |(world, _)| world),
        _ => id,
    }
}

fn picture(kind: Kind, entity: &Value) -> &str {
    let keys: &[&str] = match kind {
        Kind::User => &["iconUrl"],
        Kind::World | Kind::Avatar => &["thumbnailImageUrl", "imageUrl"],
        Kind::Group => &["iconUrl", "bannerUrl"],
    };
    keys.iter()
        .filter_map(|key| entity.get(key)?.as_str())
        .map(str::trim)
        .find(|it| !it.is_empty())
        .unwrap_or_default()
}

fn record(s: &mut State, kind: Kind, id: &str, title: String, image_url: String, visit: bool) {
    let me = s.store.me().to_owned();
    let entity_id = entity_id(kind, id).to_owned();
    // The database leaves out my own profile as well.
    if me.is_empty() || entity_id.is_empty() {
        return;
    }
    let entity_kind = match kind {
        Kind::User => BrowseHistoryEntityKind::User,
        Kind::World => BrowseHistoryEntityKind::World,
        Kind::Avatar => BrowseHistoryEntityKind::Avatar,
        Kind::Group => BrowseHistoryEntityKind::Group,
    };
    if entity_kind == BrowseHistoryEntityKind::User && entity_id == me {
        return;
    }
    let shown = (entity_id.clone(), title.clone(), image_url.clone());
    s.backend.blocking(
        if visit { VISIT } else { DETAILS },
        move |host| {
            host.local_data().browse_history_record(BrowseHistoryRecordInput {
                owner_user_id: OwnerId::new(me),
                entity_kind,
                entity_id,
                title,
                image_url,
                record_visit: visit,
            })
        },
        move |s, result: Result<(), String>, _| match result {
            Ok(()) => {
                let (id, title, image) = shown;
                crate::features::worlds::history_recorded(s, entity_kind, &id, &title, &image);
            }
            Err(error) => eprintln!("Failed to record browse history: {error}"),
        },
    );
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
