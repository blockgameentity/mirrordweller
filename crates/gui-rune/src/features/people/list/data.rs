//! Reading memos, notes, bios and history stats for the table.

use std::collections::HashMap;

use serde_json::{Value, json};
use vrcx_0_core::OwnerId;

use super::row::{Extras, Stats};
use crate::features::people::host::{input, text, value};
use crate::state::State;

pub fn load(s: &mut State) {
    let me = s.store.me().to_owned();
    if me.is_empty() {
        return;
    }
    let friends: Vec<(String, String)> =
        s.store.roster.friends.values().map(|f| (f.id.clone(), f.name.clone())).collect();
    // Nothing to read yet: `roster_changed` asks again when friends arrive.
    if friends.is_empty() {
        return;
    }
    s.features.people.list.detailed = friends.iter().map(|f| f.0.clone()).collect();
    let owner = me.clone();
    s.backend.blocking(
        "friend_list_details",
        move |host| -> Result<(Extras, Vec<String>), String> {
            let data = host.local_data();
            let id = || input::<OwnerId>(Value::String(owner.clone()));
            let mut extras = Extras::default();
            let mut failed = Vec::new();
            match data.memo_list_users().map_err(|e| e.to_string()) {
                Ok(rows) => extras.memos = rows.into_iter().map(|r| (r.user_id, r.memo)).collect(),
                Err(error) => failed.push(error),
            }
            match id().and_then(|id| data.memo_list_user_notes(id).map_err(|e| e.to_string())) {
                Ok(rows) => extras.notes = rows.into_iter().map(|r| (r.user_id, r.note)).collect(),
                Err(error) => failed.push(error),
            }
            match id().and_then(|id| data.profile_bio_list(id).map_err(|e| e.to_string())) {
                Ok(rows) => {
                    extras.bios = rows.into_iter().map(|r| (r.user_id, (r.bio, r.bio_links))).collect();
                }
                Err(error) => failed.push(error),
            }
            let query = json!({
                "kind": "allUserStats",
                "params": {
                    "userIds": friends.iter().map(|f| &f.0).collect::<Vec<_>>(),
                    "displayNames": friends.iter().map(|f| &f.1).collect::<Vec<_>>(),
                },
            });
            match input(query)
                .and_then(|query| data.game_log_query(query).map_err(|e| e.to_string()))
                .and_then(value)
            {
                Ok(rows) => extras.stats = aggregate(&rows, &friends),
                Err(error) => failed.push(error),
            }
            match data.mutual_graph_snapshot_get(owner.clone()).map_err(|e| e.to_string()).and_then(value) {
                Ok(snapshot) => add_mutual(&mut extras.stats, &snapshot, &friends),
                Err(error) => failed.push(error),
            }
            Ok((extras, failed))
        },
        move |s, result, _tx| {
            if s.store.me() != me {
                return;
            }
            match result {
                Ok((extras, failed)) => {
                    if let Some(error) = failed.first() {
                        s.ui.toasts.error(crate::i18n::t("ui.people.details_read_failed", "Some friend details could not be read: {error}").replace("{error}", &error.to_string()));
                    }
                    s.features.people.list.extras = extras;
                    super::rebuild(s);
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

/// The rows of a game-log answer, wherever the tagged output puts them.
fn rows_of(answer: &Value) -> Vec<&Value> {
    match answer {
        Value::Array(rows) => rows.iter().collect(),
        Value::Object(object) => object.values().flat_map(rows_of).collect(),
        _ => Vec::new(),
    }
}

/// `aggregateFriendUserStats`: rows without an id are matched by display name.
pub fn aggregate(answer: &Value, friends: &[(String, String)]) -> HashMap<String, Stats> {
    let rows = rows_of(answer);
    let mut by_name: HashMap<&str, &str> = friends
        .iter()
        .filter(|(id, name)| !id.is_empty() && !name.trim().is_empty())
        .map(|(id, name)| (name.trim(), id.as_str()))
        .collect();
    for row in &rows {
        let (name, id) = (text(row, "displayName").trim(), text(row, "userId").trim());
        if !name.is_empty() && !id.is_empty() {
            by_name.insert(name, id);
        }
    }
    let mut stats: HashMap<String, Stats> = HashMap::new();
    for row in &rows {
        let mut id = text(row, "userId").trim();
        if id.is_empty() {
            id = by_name.get(text(row, "displayName").trim()).copied().unwrap_or_default();
        }
        if id.is_empty() {
            continue;
        }
        let number = |key: &str| row.get(key).and_then(Value::as_i64).unwrap_or(0);
        let entry = stats.entry(id.to_owned()).or_default();
        entry.joins += number("joinCount");
        entry.time += number("timeSpent");
        if text(row, "lastSeen") > entry.last_seen.as_str() {
            entry.last_seen = text(row, "lastSeen").to_owned();
        }
    }
    stats
}

pub fn add_mutual(stats: &mut HashMap<String, Stats>, snapshot: &Value, friends: &[(String, String)]) {
    let list = |key: &str| snapshot.get(key).and_then(Value::as_array).into_iter().flatten();
    let mut links: HashMap<&str, i64> = HashMap::new();
    for link in list("links") {
        if !text(link, "mutualId").is_empty() {
            *links.entry(text(link, "friendId")).or_default() += 1;
        }
    }
    let meta: HashMap<&str, &Value> = list("meta").map(|row| (text(row, "friendId"), row)).collect();
    for (id, _) in friends {
        let meta = meta.get(id.as_str());
        let entry = stats.entry(id.clone()).or_default();
        entry.mutual = meta
            .and_then(|row| row.get("totalCount").and_then(Value::as_i64))
            .unwrap_or_else(|| links.get(id.as_str()).copied().unwrap_or(0));
        entry.mutual_opted_out =
            meta.and_then(|row| row.get("optedOut").and_then(Value::as_bool)) == Some(true);
    }
}
