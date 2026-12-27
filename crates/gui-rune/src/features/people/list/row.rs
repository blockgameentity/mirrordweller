//! One friend as the table shows it, and the search and order over them.

use std::cmp::Ordering;
use std::collections::HashMap;

use serde_json::{Map, Value};
use vrcx_0_core::trust::compute_trust_level;

use crate::quicksearch::remove_confusables;
use crate::searchpage::replace_bio_symbols;
use crate::store::{Friend, Presence};

/// What the database knows about a friend beside the roster.
#[derive(Debug, Clone, Default)]
pub struct Extras {
    pub memos: HashMap<String, String>,
    pub notes: HashMap<String, String>,
    pub bios: HashMap<String, (String, Vec<String>)>,
    pub stats: HashMap<String, Stats>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stats {
    pub joins: i64,
    pub time: i64,
    pub last_seen: String,
    pub mutual: i64,
    pub mutual_opted_out: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub name_lower: String,
    pub username: String,
    pub number: i64,
    pub icon: String,
    pub status: String,
    pub status_text: String,
    pub presence: Presence,
    pub trust: String,
    pub trust_sort: f64,
    /// The keys `resolveTrustColorKey` reads.
    pub trust_user: Value,
    pub languages: Vec<(String, String)>,
    pub bio: String,
    pub bio_links: Vec<String>,
    pub note: String,
    pub memo: String,
    pub stats: Stats,
    pub last_activity: String,
    pub last_login: String,
    pub date_joined: String,
}

fn string(record: &Map<String, Value>, key: &str) -> String {
    record.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn strings(record: &Map<String, Value>, key: &str) -> Vec<String> {
    record
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|entry| !entry.is_empty())
        .map(str::to_owned)
        .collect()
}

fn number(record: &Map<String, Value>) -> i64 {
    ["$friendNumber", "friendNumber"]
        .iter()
        .filter_map(|key| record.get(*key))
        .find_map(|v| v.as_i64().or_else(|| v.as_str().and_then(|t| t.parse().ok())))
        .unwrap_or(0)
}

fn languages(record: &Map<String, Value>, tags: &[String]) -> Vec<(String, String)> {
    let listed = crate::friends::language_rows_map(record);
    if !listed.is_empty() {
        return listed;
    }
    tags.iter()
        .filter_map(|tag| tag.strip_prefix("language_"))
        .map(|key| {
            let name = crate::trust::LANGUAGE_NAMES
                .iter()
                .find(|(code, _)| *code == key)
                .map_or_else(|| key.to_uppercase(), |(_, name)| (*name).to_owned());
            (key.to_owned(), name)
        })
        .collect()
}

impl Row {
    pub fn new(friend: &Friend, extras: &Extras) -> Self {
        let record = &friend.extra;
        let tags = strings(record, "tags");
        let info = compute_trust_level(&tags, &string(record, "developerType"));
        let explicit = [string(record, "$trustLevel"), string(record, "trustLevel")];
        let trust = explicit
            .into_iter()
            .find(|level| !level.is_empty())
            .unwrap_or_else(|| info.trust_level().to_owned());
        let (bio, bio_links) = extras.bios.get(&friend.id).cloned().unwrap_or_else(|| {
            (string(record, "bio"), strings(record, "bioLinks"))
        });
        let from = |map: &HashMap<String, String>, key: &str| {
            map.get(&friend.id).filter(|v| !v.is_empty()).cloned().unwrap_or_else(|| string(record, key))
        };
        Self {
            id: friend.id.clone(),
            name_lower: friend.name.to_lowercase(),
            name: friend.name.clone(),
            username: string(record, "username"),
            number: number(record),
            icon: friend.icon_url.clone(),
            status: friend.status.clone(),
            status_text: friend.status_text.trim().to_owned(),
            presence: friend.presence.clone(),
            trust: crate::trust::rank_name(&trust),
            trust_sort: info.trust_sort_num(),
            trust_user: serde_json::json!({
                "$isModerator": info.is_moderator,
                "$isTroll": info.is_troll,
                "$isProbableTroll": info.is_probable_troll,
                "$trustClass": info.trust_class(),
            }),
            languages: languages(record, &tags),
            bio,
            bio_links,
            note: from(&extras.notes, "note"),
            memo: from(&extras.memos, "memo"),
            stats: extras.stats.get(&friend.id).cloned().unwrap_or_default(),
            last_activity: string(record, "last_activity"),
            last_login: string(record, "last_login"),
            date_joined: string(record, "date_joined"),
        }
    }

    /// `userStatusSortRank`.
    pub fn status_rank(&self) -> u8 {
        if self.presence == Presence::Offline {
            return 5;
        }
        match self.status.as_str() {
            "join me" => 0,
            "active" => 1,
            "ask me" => 2,
            "busy" => 3,
            _ => 4,
        }
    }

    fn section(&self) -> &'static str {
        match self.presence {
            Presence::InGame(_) => "online",
            Presence::Website => "active",
            Presence::Offline => "offline",
        }
    }
}

/// The search fields, as `(id, label key)`.
pub const SCOPES: [(&str, &str); 7] = [
    ("displayName", "view.friend_list.search_filters.display_name"),
    ("username", "view.friend_list.search_filters.username"),
    ("rank", "view.friend_list.search_filters.rank"),
    ("status", "view.friend_list.search_filters.status"),
    ("note", "view.friend_list.search_filters.note"),
    ("memo", "view.friend_list.search_filters.memo"),
    ("bio", "view.friend_list.search_filters.bio"),
];

fn contains_ci(haystack: &str, needle_lower: &str) -> bool {
    if haystack.is_ascii() && needle_lower.is_ascii() {
        let h = haystack.as_bytes();
        let n = needle_lower.as_bytes();
        if n.is_empty() {
            return true;
        }
        if n.len() > h.len() {
            return false;
        }
        return h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n));
    }
    haystack.to_lowercase().contains(needle_lower)
}

/// Precomputed query state so filtering thousands of friends does not re-lowercase
/// the search query on every row.
pub struct PreparedQuery {
    empty: bool,
    lower: String,
    upper: String,
    cleaned: String,
    display_name: bool,
    username: bool,
    rank: bool,
    status: bool,
    note: bool,
    memo: bool,
    bio: bool,
}

impl PreparedQuery {
    #[must_use]
    pub fn new(query: &str, scopes: &[&str]) -> Self {
        let query = query.trim();
        if query.is_empty() {
            return Self {
                empty: true,
                lower: String::new(),
                upper: String::new(),
                cleaned: String::new(),
                display_name: false,
                username: false,
                rank: false,
                status: false,
                note: false,
                memo: false,
                bio: false,
            };
        }
        let on = |id: &str| if scopes.is_empty() { id != "username" } else { scopes.contains(&id) };
        let lower = query.to_lowercase();
        let cleaned: String = lower.split_whitespace().collect();
        let upper = query.to_uppercase();
        Self {
            empty: false,
            lower,
            upper,
            cleaned,
            display_name: on("displayName"),
            username: on("username"),
            rank: on("rank"),
            status: on("status"),
            note: on("note"),
            memo: on("memo"),
            bio: on("bio"),
        }
    }

    #[must_use]
    pub fn matches(&self, row: &Row) -> bool {
        if self.empty {
            return true;
        }
        let has = |text: &str| contains_ci(text, &self.lower);
        let name = || {
            let lowered = if !row.name_lower.is_empty() || row.name.is_empty() {
                std::borrow::Cow::Borrowed(row.name_lower.as_str())
            } else {
                std::borrow::Cow::Owned(row.name.to_lowercase())
            };
            let condensed: String = lowered.split_whitespace().collect();
            condensed.contains(&self.cleaned)
                || remove_confusables(&row.name).to_lowercase().contains(&self.cleaned)
        };
        (self.display_name && name())
            || (self.username && has(&row.username))
            || (self.rank && row.trust.to_uppercase().contains(&self.upper))
            || (self.status
                && (has(&row.status_text)
                    || has(&row.status)
                    || has(row.section())
                    || (self.lower.contains(' ')
                        && has(&format!("{} {} {}", row.status_text, row.status, row.section())))))
            || (self.note && has(&row.note))
            || (self.memo && has(&row.memo))
            || (self.bio
                && ((!row.bio.is_empty() && has(&replace_bio_symbols(&row.bio)))
                    || row.bio_links.iter().any(|l| has(l))))
    }
}

/// The columns whose header sorts.
pub const SORTABLE: [&str; 11] = [
    "friendNumber", "rank", "status", "language", "joinCount", "timeTogether", "lastSeen",
    "mutualFriends", "lastActivity", "lastLogin", "dateJoined",
];

fn row_name_lower(row: &Row) -> std::borrow::Cow<'_, str> {
    if !row.name_lower.is_empty() || row.name.is_empty() {
        std::borrow::Cow::Borrowed(row.name_lower.as_str())
    } else {
        std::borrow::Cow::Owned(row.name.to_lowercase())
    }
}

pub fn compare(a: &Row, b: &Row, column: &str) -> Ordering {
    let by_column = match column {
        "friendNumber" => a.number.cmp(&b.number),
        "rank" => a.trust_sort.total_cmp(&b.trust_sort),
        "status" => a.status_rank().cmp(&b.status_rank()).then(a.number.cmp(&b.number)),
        "language" => a.languages.iter().map(|l| &l.1).cmp(b.languages.iter().map(|l| &l.1)),
        "joinCount" => a.stats.joins.cmp(&b.stats.joins),
        "timeTogether" => a.stats.time.cmp(&b.stats.time),
        "lastSeen" => a.stats.last_seen.cmp(&b.stats.last_seen),
        "mutualFriends" => a.stats.mutual.cmp(&b.stats.mutual),
        "lastActivity" => a.last_activity.cmp(&b.last_activity),
        "lastLogin" => a.last_login.cmp(&b.last_login),
        "dateJoined" => a.date_joined.cmp(&b.date_joined),
        _ => Ordering::Equal,
    };
    by_column.then_with(|| (row_name_lower(a), &a.id).cmp(&(row_name_lower(b), &b.id)))
}
