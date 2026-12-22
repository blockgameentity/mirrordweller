//! The roster and each player's row, ported from `playerListRows.ts` and
//! `playerListEnrichment.ts`.

use std::cmp::Ordering;

use serde_json::{Map, Value};
use vrcx_0_core::trust::compute_trust_level;

use crate::playerlist::{self, Scope};

/// What the host knows of the instance.
#[derive(Debug, Clone, Default)]
pub struct Context {
    pub created_at: String,
    pub world_id: String,
    pub world_name: String,
    pub group_name: String,
    pub facts_known: bool,
    pub player_count: i64,
}

/// One player as the game log saw them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Source {
    pub user_id: String,
    pub name: String,
    pub joined_ms: i64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Moderation {
    pub block: bool,
    pub mute: bool,
}

/// `buildPlayerSourceRows`: one row per person, and me first once I was seen.
pub fn source_rows(players: &[Source], me: &str, my_name: &str, facts_known: bool, started_ms: i64) -> Vec<Source> {
    let mine = my_name.to_lowercase();
    let mut seen = std::collections::HashSet::new();
    let mut rows = Vec::new();
    let mut observed = false;
    for player in players {
        let name = player.name.to_lowercase();
        let is_me = facts_known
            && !mine.is_empty()
            && !me.is_empty()
            && (player.user_id == me || (player.user_id.is_empty() && name == mine));
        if is_me {
            observed = true;
            continue;
        }
        let key = if player.user_id.is_empty() { format!("display:{name}") } else { player.user_id.clone() };
        if seen.insert(key) {
            rows.push(player.clone());
        }
    }
    if observed {
        rows.insert(0, Source { user_id: me.to_owned(), name: my_name.to_owned(), joined_ms: started_ms });
    }
    rows
}

#[derive(Debug, Clone, Default)]
pub struct Row {
    /// The table's id: user and name, as the web keyed rows.
    pub key: String,
    pub user_id: String,
    pub name: String,
    pub image: String,
    /// `x-tag-…`, empty without a profile.
    pub trust_class: String,
    pub trust_sort: f64,
    /// `standalonewindows`, `android`, `ios` or whatever VRChat said.
    pub platform: String,
    pub languages: Vec<(String, String)>,
    pub bio_links: Vec<String>,
    pub note: String,
    pub status: String,
    pub status_text: String,
    pub is_me: bool,
    pub friend: bool,
    pub favorite: bool,
    pub blocked: bool,
    pub muted: bool,
    pub age_verified: bool,
    pub joined_ms: i64,
}

impl Row {
    pub fn timer_ms(&self, now_ms: i64) -> i64 {
        if self.joined_ms > 0 { (now_ms - self.joined_ms).max(0) } else { 0 }
    }

    pub fn platform_label(&self) -> String {
        match self.platform.to_lowercase().as_str() {
            "standalonewindows" | "pc" | "windows" => "PC".to_owned(),
            "android" | "quest" => "Android".to_owned(),
            "ios" => "iOS".to_owned(),
            other => other.to_owned(),
        }
    }

    pub fn matches(&self, query: &str, scope: Scope) -> bool {
        let row = playerlist::Row {
            user_id: self.user_id.clone(),
            display_name: self.name.clone(),
            note: self.note.clone(),
            is_friend: self.friend,
            is_favorite: self.favorite,
            is_blocked: self.blocked,
            is_muted: self.muted,
            ..playerlist::Row::default()
        };
        !playerlist::filter_rows(std::slice::from_ref(&row), query, scope).is_empty()
    }

    pub fn filter_row(&self) -> playerlist::Row {
        playerlist::Row {
            is_friend: self.friend,
            is_favorite: self.favorite,
            is_blocked: self.blocked,
            is_muted: self.muted,
            ..playerlist::Row::default()
        }
    }
}

fn text(record: &Map<String, Value>, key: &str) -> String {
    record.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn strings(record: &Map<String, Value>, key: &str) -> Vec<String> {
    record
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// `computeUserPlatform`.
fn platform(record: &Map<String, Value>) -> String {
    let live = text(record, "platform");
    if !live.is_empty() && live != "offline" && live != "web" {
        live
    } else {
        text(record, "last_platform")
    }
}

/// `userImage`, best first.
fn image(record: &Map<String, Value>) -> String {
    [
        "userIcon",
        "iconUrl",
        "profilePicOverrideThumbnail",
        "profilePicOverride",
        "currentAvatarThumbnailImageUrl",
        "thumbnailUrl",
        "currentAvatarImageUrl",
    ]
    .iter()
    .map(|key| text(record, key))
    .find(|url| !url.is_empty())
    .unwrap_or_default()
}

/// The friend record under the fetched profile; presence stays the friend's,
/// which the realtime feed keeps current.
pub fn merge(friend: Option<Map<String, Value>>, profile: Option<&Value>) -> Option<Map<String, Value>> {
    let profile = profile.and_then(Value::as_object);
    match (friend, profile) {
        (Some(friend), Some(profile)) => {
            let mut merged = friend.clone();
            merged.extend(profile.clone());
            for key in ["status", "statusDescription", "location"] {
                if !text(&friend, key).is_empty() {
                    merged.insert(key.to_owned(), friend[key].clone());
                }
            }
            Some(merged)
        }
        (Some(friend), None) => Some(friend),
        (None, profile) => profile.cloned(),
    }
}

/// Fills a row from what is known of the person.
pub fn describe(row: &mut Row, record: &Map<String, Value>) {
    let tags = strings(record, "tags");
    let info = compute_trust_level(&tags, &text(record, "developerType"));
    row.trust_class = info.trust_class().to_string();
    row.trust_sort = info.trust_sort_num();
    row.platform = platform(record);
    row.image = image(record);
    row.status = text(record, "status");
    row.status_text = text(record, "statusDescription");
    row.languages = crate::trust::profile_language_rows(Some(&Value::Object(record.clone())));
    row.bio_links = strings(record, "bioLinks");
    row.bio_links.retain(|link| !link.is_empty());
    row.note = record
        .get("note")
        .and_then(Value::as_str)
        .filter(|note| !note.is_empty())
        .map_or_else(|| text(record, "memo"), str::to_owned);
    row.age_verified = text(record, "ageVerificationStatus") == "18+";
}

/// `b` after `a` in the given direction; a missing value is always last.
fn optional<T: PartialOrd>(a: Option<T>, b: Option<T>, descending: bool) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => {
            let order = a.partial_cmp(&b).unwrap_or(Ordering::Equal);
            if descending { order.reverse() } else { order }
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// Sorts by a column; `extra` gives the value of the mutual and role columns.
pub fn sort(rows: &mut [Row], column: &str, descending: bool, now_ms: i64, extra: impl Fn(&Row) -> Option<i64>) {
    rows.sort_by(|a, b| match column {
        "timer" => optional(Some(a.timer_ms(now_ms)), Some(b.timer_ms(now_ms)), descending),
        "displayName" => optional(Some(a.name.to_lowercase()), Some(b.name.to_lowercase()), descending),
        "rank" => optional(Some(a.trust_sort), Some(b.trust_sort), descending),
        "platform" => optional(Some(a.platform_label()), Some(b.platform_label()), descending),
        "mutualFriends" | "groupRoles" => optional(extra(a), extra(b), descending),
        _ => Ordering::Equal,
    });
}

/// `timeToText`'s short form, down to seconds.
pub fn elapsed(ms: i64) -> String {
    let seconds = ms / 1000;
    let (days, hours, minutes, seconds) =
        (seconds / 86_400, seconds % 86_400 / 3600, seconds % 3600 / 60, seconds % 60);
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else if minutes > 0 {
        format!("{minutes}m {seconds}s")
    } else {
        format!("{seconds}s")
    }
}
