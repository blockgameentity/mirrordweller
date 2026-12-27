//! The last few things opened from the panel, per account, in the file the
//! previous interface kept: `quick-search-history.json` in the app cache.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::quicksearch::{HistoryEntry, promote};
use crate::state::State;

const FILE: &str = "quick-search-history.json";
const VERSION: u64 = 1;
/// The bundle identifier the cache directory is named after.
const APP: &str = "com.vrcx-0.app";

fn cache_dir() -> Option<PathBuf> {
    let var = |name: &str| {
        std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from)
    };
    let base = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|home| home.join("Library/Caches"))
    } else {
        var("XDG_CACHE_HOME")
            .filter(|path| path.is_absolute())
            .or_else(|| var("HOME").map(|home| home.join(".cache")))
    };
    base.map(|base| base.join(APP))
}

/// `JSON.stringify([endpoint, userId])`, or `None` while signed out.
pub fn account_key(s: &State) -> Option<String> {
    let session = s.store.session.as_ref()?;
    let user = session.user_id.trim();
    if user.is_empty() {
        return None;
    }
    serde_json::to_string(&[session.endpoint.trim(), user]).ok()
}

/// A missing or unreadable file is an empty history.
fn read(path: &Path) -> Value {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .filter(|file| file["version"] == VERSION && file["accounts"].is_object())
        .unwrap_or_else(|| json!({ "version": VERSION, "accounts": {} }))
}

fn entries(file: &Value, account: &str) -> Vec<HistoryEntry> {
    let rows = file["accounts"][account].as_array();
    rows.into_iter()
        .flatten()
        .filter_map(|row| {
            HistoryEntry::parse(
                row["id"].as_str()?,
                row["type"].as_str(),
                row["name"].as_str()?,
                row["imageUrl"].as_str(),
            )
        })
        .take(crate::quicksearch::HISTORY_LIMIT)
        .collect()
}

/// Puts `entry` first in the account's list and writes the file.
fn record_in(path: &Path, account: &str, entry: HistoryEntry) -> Result<(), String> {
    let mut file = read(path);
    let list: Vec<Value> = promote(&entries(&file, account), entry)
        .into_iter()
        .map(|it| {
            json!({ "id": it.id, "type": it.kind.key(), "name": it.name, "imageUrl": it.image_url })
        })
        .collect();
    file["accounts"][account] = Value::Array(list);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    }
    std::fs::write(path, file.to_string()).map_err(|error| error.to_string())
}

pub fn load(s: &State) {
    let Some(account) = account_key(s) else { return };
    let asked = account.clone();
    s.backend.blocking(
        "quick_search_history_read",
        move |_| {
            let file = cache_dir().map(|dir| read(&dir.join(FILE)));
            Ok::<_, String>(file.map(|file| entries(&file, &asked)).unwrap_or_default())
        },
        move |s, result, _tx| {
            if account_key(s).as_deref() != Some(account.as_str()) {
                return;
            }
            if let Ok(history) = result {
                s.features.command.history = history;
                super::refresh(s);
            }
        },
    );
}

pub fn record(s: &mut State, entry: HistoryEntry) {
    let Some(account) = account_key(s) else { return };
    let history = promote(&s.features.command.history, entry.clone());
    s.features.command.history = history;
    s.backend.blocking(
        "quick_search_history_write",
        move |_| match cache_dir() {
            Some(dir) => record_in(&dir.join(FILE), &account, entry),
            None => Ok(()),
        },
        |_, result, _| {
            if let Err(error) = result {
                tracing::warn!(%error, "could not save the quick search history");
            }
        },
    );
}

/// The same for something opened outside the panel, unless the user keeps no history of
/// what they view. The panel reads the file each time it opens.
pub fn seen(s: &State, entry: HistoryEntry) {
    let Some(account) = account_key(s) else { return };
    s.backend.blocking(
        "quick_search_history_seen",
        move |host| {
            let kept = host.local_data().browse_history_retention_days_get();
            if kept.map_err(|error| error.to_string())? < 0 {
                return Ok(());
            }
            cache_dir().map_or(Ok(()), |dir| record_in(&dir.join(FILE), &account, entry))
        },
        |_, result: Result<(), String>, _| {
            if let Err(error) = result {
                tracing::warn!(%error, "could not save the quick search history");
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quicksearch::EntityType;

    #[test]
    fn the_file_keeps_other_accounts_and_moves_a_repeat_to_the_front() {
        let folder = tempfile::tempdir().expect("temp dir");
        let path = folder.path().join("deep").join(FILE);
        let entry = |id: &str| HistoryEntry {
            id: id.into(),
            kind: EntityType::World,
            name: id.to_uppercase(),
            image_url: String::new(),
        };
        record_in(&path, "one", entry("a")).expect("written");
        record_in(&path, "two", entry("x")).expect("written");
        record_in(&path, "one", entry("b")).expect("written");
        record_in(&path, "one", entry("a")).expect("written");
        let file = read(&path);
        let ids = |account: &str| {
            entries(&file, account).into_iter().map(|it| it.id).collect::<Vec<_>>()
        };
        assert_eq!(ids("one"), ["a", "b"]);
        assert_eq!(ids("two"), ["x"]);
        assert_eq!(file["accounts"]["one"][0]["type"], "world");
    }
}
