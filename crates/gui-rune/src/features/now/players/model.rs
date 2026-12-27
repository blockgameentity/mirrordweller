//! The roster and each player's row, ported from `playerListRows.ts` and
//! `playerListEnrichment.ts`.

use std::cmp::Ordering;

use serde_json::{Map, Value};
use vrcx_0_core::trust::compute_trust_level;

use crate::playerlist::{self, Scope};
use crate::searchpage::replace_bio_symbols;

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

    pub fn matches_normalized(&self, normalized_query: &str, scope: Scope) -> bool {
        let in_scope = match scope {
            Scope::All => true,
            Scope::Friend => self.friend,
            Scope::Favorite => self.favorite,
            Scope::Restricted => self.blocked || self.muted,
        };
        if !in_scope {
            return false;
        }
        if normalized_query.is_empty() {
            return true;
        }
        [self.name.as_str(), self.user_id.as_str(), self.note.as_str()]
            .iter()
            .any(|value| playerlist::normalized_search_text(value).contains(normalized_query))
    }
}

fn text_in<'a>(record: &'a Map<String, Value>, key: &str) -> &'a str {
    record.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn text(record: &Map<String, Value>, key: &str) -> String {
    text_in(record, key).to_owned()
}

fn strings_from(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// `computeUserPlatform`.
fn platform(record: &Map<String, Value>) -> String {
    let live = text_in(record, "platform");
    if !live.is_empty() && live != "offline" && live != "web" {
        live.to_owned()
    } else {
        text(record, "last_platform")
    }
}

const IMAGE_KEYS: [&str; 7] = [
    "userIcon",
    "iconUrl",
    "profilePicOverrideThumbnail",
    "profilePicOverride",
    "currentAvatarThumbnailImageUrl",
    "thumbnailUrl",
    "currentAvatarImageUrl",
];

/// `userImage`, best first.
fn image(record: &Map<String, Value>) -> String {
    IMAGE_KEYS
        .iter()
        .map(|key| text_in(record, key))
        .find(|url| !url.is_empty())
        .unwrap_or_default()
        .to_owned()
}

/// The friend record under the fetched profile; presence stays the friend's,
/// which the realtime feed keeps current.
#[allow(dead_code)]
pub fn merge(friend: Option<Map<String, Value>>, profile: Option<&Value>) -> Option<Map<String, Value>> {
    let profile = profile.and_then(Value::as_object);
    match (friend, profile) {
        (Some(friend), Some(profile)) => {
            let mut merged = friend.clone();
            merged.extend(profile.clone());
            for key in ["status", "statusDescription", "location"] {
                if !text_in(&friend, key).is_empty() {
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
    let tags = strings_from(record.get("tags"));
    let info = compute_trust_level(&tags, text_in(record, "developerType"));
    row.trust_class = info.trust_class().to_string();
    row.trust_sort = info.trust_sort_num();
    row.platform = platform(record);
    row.image = image(record);
    row.status = text(record, "status");
    row.status_text = replace_bio_symbols(text_in(record, "statusDescription"));
    row.languages = crate::trust::profile_language_rows_map(record);
    row.bio_links = strings_from(record.get("bioLinks"));
    row.bio_links.retain(|link| !link.is_empty());
    row.note = record
        .get("note")
        .and_then(Value::as_str)
        .filter(|note| !note.is_empty())
        .map_or_else(|| text(record, "memo"), str::to_owned);
    row.age_verified = text_in(record, "ageVerificationStatus") == "18+";
}

/// Fills a row directly from a friend and/or fetched profile without cloning either JSON map.
pub fn describe_from_sources(
    row: &mut Row,
    friend: Option<&crate::store::Friend>,
    profile: Option<&Map<String, Value>>,
    fallback_id: &str,
) {
    if friend.is_none() && profile.is_none() {
        return;
    }
    let get = |key: &str| -> Option<&Value> {
        profile
            .and_then(|p| p.get(key))
            .or_else(|| friend.and_then(|f| f.extra.get(key)))
    };
    let get_str = |key: &str| -> &str {
        match key {
            "status" => {
                if let Some(f) = friend {
                    if !f.status.is_empty() {
                        return f.status.as_str();
                    }
                    if let Some(p) = profile {
                        return text_in(p, "status");
                    }
                    return f.status.as_str();
                }
                profile.map_or("", |p| text_in(p, "status"))
            }
            "statusDescription" => {
                if let Some(f) = friend {
                    if !f.status_text.is_empty() {
                        return f.status_text.as_str();
                    }
                    if let Some(p) = profile {
                        return text_in(p, "statusDescription");
                    }
                    return f.status_text.as_str();
                }
                profile.map_or("", |p| text_in(p, "statusDescription"))
            }
            "iconUrl" => {
                if let Some(p) = profile {
                    if let Some(v) = p.get("iconUrl") {
                        return v.as_str().unwrap_or_default();
                    }
                }
                friend.map_or("", |f| f.icon_url.as_str())
            }
            _ => get(key).and_then(Value::as_str).unwrap_or_default(),
        }
    };

    let tags = strings_from(get("tags"));
    let info = compute_trust_level(&tags, get_str("developerType"));
    row.trust_class = info.trust_class().to_string();
    row.trust_sort = info.trust_sort_num();
    let live_platform = get_str("platform");
    row.platform = if !live_platform.is_empty() && live_platform != "offline" && live_platform != "web" {
        live_platform.to_owned()
    } else {
        get_str("last_platform").to_owned()
    };
    row.image = IMAGE_KEYS
        .iter()
        .map(|key| get_str(key))
        .find(|url| !url.is_empty())
        .unwrap_or_default()
        .to_owned();
    row.status = get_str("status").to_owned();
    row.status_text = replace_bio_symbols(get_str("statusDescription"));
    // Language tags come from the highest-priority map that defines them (matching merge).
    row.languages = match (profile, friend) {
        (Some(p), None) => crate::trust::profile_language_rows_map(p),
        (None, Some(f)) => crate::trust::profile_language_rows_map(&f.extra),
        (Some(p), Some(f)) => {
            if p.contains_key("$languages") || p.contains_key("languages") || p.contains_key("tags") {
                crate::trust::profile_language_rows_map(p)
            } else {
                crate::trust::profile_language_rows_map(&f.extra)
            }
        }
        (None, None) => Vec::new(),
    };
    row.bio_links = strings_from(get("bioLinks"));
    row.bio_links.retain(|link| !link.is_empty());
    let note = get_str("note");
    row.note = if note.is_empty() {
        get_str("memo").to_owned()
    } else {
        note.to_owned()
    };
    row.age_verified = get_str("ageVerificationStatus") == "18+";
    if row.name.is_empty() {
        let display = get_str("displayName");
        row.name = if display.is_empty() { fallback_id.to_owned() } else { display.to_owned() };
    }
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

pub use crate::i18n::duration::precise as elapsed;
