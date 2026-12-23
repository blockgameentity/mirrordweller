//! Whose history can be asked for: everyone the app has a record of, not only
//! friends.

use std::collections::{HashMap, HashSet};

use vrcx_0_contracts::game_log_query::{GameLogQuery, GameLogQueryOutput};

use crate::backend::Host;
use crate::i18n;
use crate::state::State;

const LIMIT: usize = 500;

/// `(id, name)` of the people met in instances and in the friend log, the
/// latest name of each.
fn read(host: &Host, me: String) -> Result<Vec<(String, String)>, String> {
    let data = host.local_data();
    let say = |error: vrcx_0_application_core::Error| error.to_string();
    let joins = data
        .game_log_query(GameLogQuery::LookupRows {
            filters: vec!["OnPlayerJoined".to_owned()],
            vip_list: Vec::new(),
            max_entries: Some(200_000),
            max_rows: Some(200_000),
        })
        .map_err(say)?;
    let mut rows = match joins {
        GameLogQueryOutput::LookupRows(rows) => rows,
        _ => Vec::new(),
    };
    rows.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    let mut seen = HashSet::new();
    let mut known: Vec<(String, String)> = rows
        .into_iter()
        .filter_map(|row| Some((row.user_id?, row.display_name.unwrap_or_default())))
        .filter(|(id, _)| !id.is_empty() && seen.insert(id.clone()))
        .collect();
    for row in data.friend_log_current_list(me).map_err(say)? {
        if !row.user_id.is_empty() && seen.insert(row.user_id.clone()) {
            known.push((row.user_id, row.display_name));
        }
    }
    Ok(known)
}

/// Reads the list, when the picker opens.
pub(super) fn load(s: &mut State) {
    let me = s.store.me().to_owned();
    if me.is_empty() {
        return;
    }
    let account = me.clone();
    s.backend.blocking(
        "visited_known_users",
        move |host| read(host, me),
        move |s, result, _tx| {
            if s.store.me() != account {
                return;
            }
            match result {
                Ok(known) => s.features.worlds.visited.known = known,
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

/// Oneself, then by name those matching what was typed, at most [`LIMIT`].
pub(super) fn matching(s: &State) -> Vec<(String, String)> {
    let page = &s.features.worlds.visited;
    let query = page.people_query.text.trim().to_lowercase();
    let me = s.store.me();
    // Friends are current; the records fill in the rest.
    let mut names: HashMap<&str, &str> = page
        .known
        .iter()
        .map(|(id, name)| (id.as_str(), name.as_str()))
        .collect();
    for friend in s.store.roster.friends.values() {
        names.insert(&friend.id, &friend.name);
    }
    names.remove(me);
    let matches = |id: &str, name: &str| {
        query.is_empty() || name.to_lowercase().contains(&query) || id.to_lowercase().contains(&query)
    };
    let mut out: Vec<(&str, &str)> =
        names.into_iter().filter(|(id, name)| matches(id, name)).collect();
    out.sort_by_cached_key(|(id, name)| (name.to_lowercase(), (*id).to_owned()));
    let myself = i18n::display("view.instance_history.label.self");
    let own = (!me.is_empty() && matches(me, &myself)).then(|| (me.to_owned(), myself));
    own.into_iter()
        .chain(out.into_iter().map(|(id, name)| {
            let name = if name.is_empty() { id } else { name };
            (id.to_owned(), name.to_owned())
        }))
        .take(LIMIT)
        .collect()
}
