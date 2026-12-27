//! The host's search: favourites, own and favourite worlds and avatars, groups,
//! and who has a matching note.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use vrcx_0_application::social::{
    QuickSearchQueryInput, QuickSearchQueryOutput, QuickSearchQueryStatus, QuickSearchResult,
};

use super::model::{Item, Section, Target};
use crate::entitydialog::Kind;
use crate::state::State;

/// Typing pauses this long before VRChat's lists are asked.
const DEBOUNCE: Duration = Duration::from_millis(220);

#[derive(Debug, Clone, Default)]
pub struct Remote {
    /// The text the latest request is for.
    pub asked: String,
    pub loading: bool,
    /// Why the answer is missing or incomplete.
    pub problem: String,
    pub groups: Vec<(Section, Vec<Item>)>,
    /// `(memo, note)` of friends the host matched on those.
    pub notes: HashMap<String, (String, String)>,
    /// The number of the newest request; an older one gives up.
    latest: Arc<AtomicU64>,
}

impl Remote {
    /// Drops the answer and any request still waiting.
    pub fn clear(&mut self) {
        self.latest.fetch_add(1, Ordering::SeqCst);
        *self = Remote { latest: Arc::clone(&self.latest), ..Remote::default() };
    }
}

fn items(rows: Vec<QuickSearchResult>, kind: Kind) -> Vec<Item> {
    rows.into_iter()
        .map(|row| {
            let mut item = Item::new(Target::Entity(kind, row.id), row.name).detail(row.subtitle);
            item.image = row.image_url;
            item
        })
        .collect()
}

/// `kept` tells a favorite from a world that this computer merely knows: they arrive together.
pub fn land(remote: &mut Remote, output: QuickSearchQueryOutput, kept: impl Fn(&str) -> bool) {
    let (favorites, known) = output.favorite_worlds.into_iter().partition(|world| kept(&world.id));
    remote.problem = match output.status {
        QuickSearchQueryStatus::Partial => output.detail,
        QuickSearchQueryStatus::Ready => String::new(),
    };
    remote.notes = output
        .friends
        .into_iter()
        .map(|row| (row.id, (row.memo, row.note)))
        .collect();
    remote.groups = vec![
        (Section::OwnAvatars, items(output.own_avatars, Kind::Avatar)),
        (Section::FavoriteAvatars, items(output.favorite_avatars, Kind::Avatar)),
        (Section::OwnWorlds, items(output.own_worlds, Kind::World)),
        (Section::FavoriteWorlds, items(favorites, Kind::World)),
        (Section::Worlds, items(known, Kind::World)),
        (Section::OwnGroups, items(output.own_groups, Kind::Group)),
        (Section::JoinedGroups, items(output.joined_groups, Kind::Group)),
    ];
}

/// Asks for what is in the box, once typing pauses.
pub fn ask(s: &mut State) {
    let query = s.features.command.query.text.trim().to_owned();
    let remote = &mut s.features.command.remote;
    if query == remote.asked {
        return;
    }
    if query.is_empty() {
        remote.clear();
        return;
    }
    remote.asked.clone_from(&query);
    remote.loading = true;
    let latest = Arc::clone(&remote.latest);
    let number = latest.fetch_add(1, Ordering::SeqCst) + 1;
    let guard = Arc::clone(&latest);
    s.backend.call(
        "app__quick_search_query",
        move |host| async move {
            tokio::time::sleep(DEBOUNCE).await;
            if guard.load(Ordering::SeqCst) != number {
                return Ok(None);
            }
            host.quick_search(QuickSearchQueryInput { query })
                .await
                .map(Some)
                .map_err(|error| error.to_string())
        },
        move |s, result, _tx| {
            let favorites = &s.store.favorites;
            let remote = &mut s.features.command.remote;
            if latest.load(Ordering::SeqCst) != number {
                return;
            }
            remote.loading = false;
            match result {
                Ok(Some(output)) => land(remote, output, |id| favorites.has_world(id)),
                Ok(None) => return,
                Err(error) => remote.problem = error,
            }
            super::refresh(s);
        },
    );
}
