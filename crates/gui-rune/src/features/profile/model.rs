//! What the profile remembers, and how to read VRChat's user object.

use std::collections::HashMap;

use rune::TextEdit;
use serde_json::Value;

use super::activity::Activity;
use super::dialogs::Modal;
use super::lists::{Lists, Tab};
use super::prefs::Prefs;
use super::tab_history::History;
use std::time::Instant;

use crate::store::{Load, Shelf};

#[derive(Debug, Clone, Default)]
pub struct Slice {
    /// The person loaded here.
    pub id: String,
    /// Bumped on every load, so a late answer is dropped.
    pub generation: u64,
    pub load: Load,
    /// VRChat's user object with the profile endpoint's fields laid over it.
    pub user: Value,
    /// The appearance endpoint's answer, kept in case it arrives first.
    pub(super) appearance: Value,
    pub(super) friend_status: Value,
    pub(super) represented: Value,
    pub(super) represented_load: Load,
    pub(super) memo: String,
    pub(super) stats: Stats,
    pub(super) mods: Mods,
    /// Item records of the equipped decorations, by template id.
    pub(super) decorations: HashMap<String, Value>,
    /// Who else is in the instance, from its own record.
    pub(super) instance: Value,
    pub(super) instance_location: String,
    /// The home world asked about, and its name once known.
    pub(super) home_world: String,
    pub(super) home_name: String,
    /// The open submenu of the "More" menu.
    pub(super) submenu: Option<&'static str>,
    pub(super) prefs: Prefs,
    /// Pictures held here and drawn without a download, by URL.
    pub(super) local: HashMap<String, rune::Image>,
    pub(super) tab: Tab,
    pub(super) lists: Lists,
    /// Your groups in the order the game lists them.
    pub(super) group_order: Vec<String>,
    pub(super) history: History,
    pub(super) activity: Activity,
    pub(super) feed: Feed,
    pub(super) modal: Option<Modal>,
    /// The friend-list revision the live parts were last asked for at.
    pub(super) seen_rev: u64,
    /// How wide the tab line was laid out last.
    pub(super) strip_width: f32,
    /// What the profile picture is, when it is an avatar's.
    pub(super) avatar_info: Value,
    /// One change to the account at a time.
    pub(super) busy: bool,
    pub(super) json_search: TextEdit,
    pub(super) json_page: usize,
    /// Your VRC credit balance, on your own profile.
    pub(super) credits: Option<i64>,
    /// When this was asked for, and the people shown before.
    pub(super) read: Option<Instant>,
    pub kept: Shelf<Slice>,
}

/// What this machine remembers about the person.
#[derive(Debug, Clone, Default)]
pub struct Stats {
    pub time_spent_ms: i64,
    pub join_count: i64,
    pub last_seen: String,
    /// `(name, date)` from the game log and from the friend log.
    pub game_names: Vec<(String, String)>,
    pub friend_names: Vec<(String, String)>,
    pub friended_at: String,
    /// `(type, date)`, newest first.
    pub relationship: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mods {
    pub block: bool,
    pub mute: bool,
    pub interact_off: bool,
    pub mute_chat: bool,
    pub hide_avatar: bool,
    pub show_avatar: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Feed {
    pub open: bool,
    pub load: Load,
    pub rows: Vec<Value>,
}

/// A text field of a JSON object, or empty.
#[must_use]
pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default().trim()
}

/// The first of `keys` that holds text.
#[must_use]
pub fn first<'a>(value: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter().map(|key| text(value, key)).find(|found| !found.is_empty()).unwrap_or_default()
}

#[must_use]
pub fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

#[must_use]
pub fn number(value: &Value, key: &str) -> i64 {
    value.get(key).and_then(Value::as_i64).unwrap_or(0)
}

#[must_use]
pub fn array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// Lays `over`'s fields on top of `base`, both objects.
pub fn merge(base: &mut Value, over: &Value) {
    let Some(over) = over.as_object() else { return };
    if !base.is_object() {
        *base = Value::Object(serde_json::Map::new());
    }
    if let Some(base) = base.as_object_mut() {
        for (key, value) in over {
            base.insert(key.clone(), value.clone());
        }
    }
}

/// The picture VRChat shows for someone.
#[must_use]
pub fn picture(user: &Value) -> &str {
    first(
        user,
        &[
            "userIcon",
            "iconUrl",
            "profilePicOverrideThumbnail",
            "profilePicOverride",
            "currentAvatarThumbnailImageUrl",
            "currentAvatarImageUrl",
            "thumbnailUrl",
        ],
    )
}

/// The wide picture behind the name, or empty for a colour or none.
#[must_use]
pub fn banner(user: &Value) -> &str {
    let found = match text(user, "bannerType") {
        "color" => "",
        "avatarBanner" => first(user, &["bannerUrl", "currentAvatarImageUrl"]),
        _ => first(user, &["bannerUrl", "bannerCustomUrl"]),
    };
    if found.is_empty() && text(user, "bannerType") != "color" {
        first(user, &["profilePicOverride", "currentAvatarImageUrl"])
    } else {
        found
    }
}

/// VRChat's trust rank, from the tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trust {
    /// The key of `trust::TRUST_COLORS`.
    pub rank: &'static str,
    pub moderator: bool,
    pub troll: bool,
    pub probable_troll: bool,
}

impl Trust {
    #[must_use]
    pub fn of(user: &Value) -> Self {
        let tags: Vec<&str> = array(user, "tags").iter().filter_map(Value::as_str).collect();
        let has = |tag: &str| tags.contains(&tag);
        let developer = text(user, "developerType");
        let moderator = has("admin_moderator") || (!developer.is_empty() && developer != "none");
        let troll = has("system_troll");
        let rank = [
            ("system_trust_veteran", "veteran"),
            ("system_trust_trusted", "trusted"),
            ("system_trust_known", "known"),
            ("system_trust_basic", "basic"),
        ]
        .iter()
        .find(|(tag, _)| has(tag))
        .map_or("untrusted", |(_, rank)| rank);
        Self { rank, moderator, troll, probable_troll: !troll && has("system_probable_troll") }
    }

    /// The colour key: a moderator or a nuisance outranks the trust level.
    #[must_use]
    pub fn colour_key(self) -> &'static str {
        if self.moderator {
            "vip"
        } else if self.troll || self.probable_troll {
            "troll"
        } else {
            self.rank
        }
    }
}

/// Names this person went by, newest first, without the current one.
#[must_use]
pub fn previous_names(current: &str, sources: &[&[(String, String)]]) -> Vec<(String, String)> {
    let mut names: Vec<(String, String)> = Vec::new();
    for (name, at) in sources.iter().flat_map(|source| source.iter()) {
        if name.is_empty() || name == current {
            continue;
        }
        match names.iter_mut().find(|(known, _)| known == name) {
            Some(known) if *at > known.1 => known.1.clone_from(at),
            Some(_) => {}
            None => names.push((name.clone(), at.clone())),
        }
    }
    names.sort_by(|a, b| b.1.cmp(&a.1));
    names
}

pub use crate::i18n::duration::text as duration;

/// An ISO timestamp as `2025-03-04 12:30` in local time.
#[must_use]
pub fn date_time(iso: &str) -> String {
    stamp(iso, "%Y-%m-%d %H:%M")
}

#[must_use]
pub fn date(iso: &str) -> String {
    stamp(iso, "%Y-%m-%d")
}

fn stamp(iso: &str, format: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(iso.trim()).map_or_else(
        |_| iso.to_owned(),
        |time| time.with_timezone(&chrono::Local).format(format).to_string(),
    )
}
