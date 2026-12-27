//! Friends, and where each of them is.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Map, Value};

use super::Load;

static NEXT_ROSTER_REV: AtomicU64 = AtomicU64::new(1);

fn next_roster_rev() -> u64 {
    NEXT_ROSTER_REV.fetch_add(1, Ordering::Relaxed)
}

/// Where someone is, as far as VRChat says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Place {
    /// A location tag that can be opened or joined.
    Instance(String),
    Private,
    Traveling,
    #[default]
    Unknown,
}

/// Whether someone is in the game, on the website or gone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Presence {
    InGame(Place),
    /// On the website or in the mobile app, not in a world.
    Website,
    #[default]
    Offline,
}

/// One friend.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Friend {
    pub id: String,
    pub name: String,
    /// `join me`, `active`, `ask me` or `busy`.
    pub status: String,
    pub status_text: String,
    pub icon_url: String,
    pub platform: String,
    pub presence: Presence,
    /// The runtime's presence revision; an older patch never wins.
    pub rev: u64,
    /// Signed out moments ago and not yet counted as gone (`pendingOffline`): still
    /// where they were, drawn blinking and in nobody's company.
    pub leaving: bool,
    /// The instance a friend between two is on the way to, empty where it is not told.
    pub heading: String,
    pub online_since: Option<i64>,
    /// The rest of VRChat's user object, shared: rows copy friends as they are drawn.
    pub extra: Arc<Map<String, Value>>,
}

impl Friend {
    /// Decodes a `FriendRecord` and its `PresenceEntry`.
    #[must_use]
    pub fn from_values(id: &str, record: &Value, presence: Option<&Value>) -> Self {
        let text = |key: &str| {
            record.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
        };
        let name = [text("displayName"), text("username"), id.to_owned()]
            .into_iter()
            .find(|name| !name.is_empty())
            .unwrap_or_default();
        let view = presence.and_then(|entry| entry.get("view"));
        Self {
            id: id.to_owned(),
            name,
            status: text("status"),
            // VRChat keeps "<3" as "≺3".
            status_text: crate::searchpage::replace_bio_symbols(&text("statusDescription")),
            icon_url: text("iconUrl"),
            platform: view
                .and_then(|view| view.get("platform"))
                .and_then(Value::as_str)
                .map_or_else(|| text("lastPlatform"), str::to_owned),
            presence: view.map(presence_of).unwrap_or_default(),
            rev: presence
                .and_then(|entry| entry.get("rev"))
                .and_then(Value::as_u64)
                .unwrap_or_default(),
            leaving: view.and_then(|view| view.get("kind")).and_then(Value::as_str) == Some("pendingOffline"),
            heading: view
                .and_then(|view| view.pointer("/place/travelingTo/tag"))
                .and_then(Value::as_str)
                .filter(|tag| crate::location::is_real_instance(tag))
                .unwrap_or_default()
                .to_owned(),
            online_since: view.and_then(|view| view.get("onlineSinceMs")).and_then(Value::as_i64),
            extra: Arc::new(rest_of(record)),
        }
    }

    /// The instance this friend can be joined in.
    #[must_use]
    pub fn instance(&self) -> Option<&str> {
        match &self.presence {
            Presence::InGame(Place::Instance(tag)) if !self.leaving => Some(tag),
            _ => None,
        }
    }

    /// Whether this friend is in the game or on the website.
    #[must_use]
    pub fn online(&self) -> bool {
        self.presence != Presence::Offline
    }
}

/// Everything but the lists of friends in the signed-in user's own object, which
/// are longer than the rest together.
fn rest_of(record: &Value) -> Map<String, Value> {
    let kept = |key: &str| !super::reduce::BUCKETS.contains(&key);
    let fields = record.as_object().into_iter().flatten();
    fields.filter(|(key, _)| kept(key)).map(|(key, value)| (key.clone(), value.clone())).collect()
}

/// Decodes a `PresenceView`. A friend who is leaving keeps their place.
fn presence_of(view: &Value) -> Presence {
    match view.get("kind").and_then(Value::as_str) {
        Some("online" | "pendingOffline") => Presence::InGame(place_of(view)),
        Some("active") => Presence::Website,
        _ => Presence::Offline,
    }
}

fn place_of(view: &Value) -> Place {
    let tag = view
        .pointer("/place/location/tag")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if crate::location::is_real_instance(tag) {
        return Place::Instance(tag.to_owned());
    }
    match tag {
        "private" => Place::Private,
        "traveling" => Place::Traveling,
        _ => Place::Unknown,
    }
}

/// Every friend, by id.
#[derive(Debug, Clone)]
pub struct Roster {
    pub load: Load,
    pub friends: HashMap<String, Friend>,
    /// The baseline applied last, as `(run id, revision)`.
    pub baseline: (u64, u64),
    /// The connection the live updates come from. Its number only grows, and the
    /// friends' presence revisions start over with it.
    pub generation: u64,
    /// Globally unique monotonic revision bumped whenever `friends` changes.
    pub revision: u64,
}

impl Default for Roster {
    fn default() -> Self {
        Self {
            load: Load::default(),
            friends: HashMap::new(),
            baseline: (0, 0),
            generation: 0,
            revision: next_roster_rev(),
        }
    }
}

impl Roster {
    /// Marks the roster modified so view caches invalidate in O(1).
    pub fn touch(&mut self) {
        self.revision = next_roster_rev();
    }

    /// Whether the friends are here to be counted, or found to be missing. Until then a
    /// number would say that there are none.
    #[must_use]
    pub fn known(&self) -> bool {
        !self.friends.is_empty() || matches!(self.load, Load::Ready | Load::Failed(_))
    }

    /// Friends in the game or on the website.
    #[must_use]
    pub fn online_count(&self) -> usize {
        self.friends.values().filter(|friend| friend.online()).count()
    }

    /// Every friend, by name.
    #[must_use]
    pub fn by_name(&self) -> Vec<&Friend> {
        let mut friends: Vec<&Friend> = self.friends.values().collect();
        friends.sort_by_cached_key(|friend| (friend.name.to_lowercase(), friend.id.clone()));
        friends
    }

    /// The instances friends are in, the busiest first, with who is there.
    #[must_use]
    pub fn by_instance(&self) -> Vec<(&str, Vec<&Friend>)> {
        let mut places: Vec<(&str, Vec<&Friend>)> = Vec::new();
        let mut by_tag: HashMap<&str, usize> = HashMap::new();
        for friend in self.by_name() {
            let Some(tag) = friend.instance() else { continue };
            if let Some(&idx) = by_tag.get(tag) {
                places[idx].1.push(friend);
            } else {
                by_tag.insert(tag, places.len());
                places.push((tag, vec![friend]));
            }
        }
        places.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(b.0)));
        places
    }

    /// An empty roster for another account, deaf to what is still under way for this one.
    #[must_use]
    pub fn emptied(&self) -> Self {
        Self { generation: self.generation, ..Self::default() }
    }

    /// Whether updates of connection `generation` still count.
    pub fn hears(&mut self, generation: u64) -> bool {
        if generation > self.generation {
            self.generation = generation;
            self.friends.values_mut().for_each(|friend| friend.rev = 0);
        }
        generation == self.generation
    }

    /// Takes a whole list, but not the older word on friends an update already moved.
    pub fn replace(&mut self, baseline: (u64, u64), mut friends: HashMap<String, Friend>) {
        if baseline.0 == self.baseline.0 {
            for (id, friend) in &mut friends {
                if self.friends.get(id).is_some_and(|known| known.rev > friend.rev) {
                    friend.clone_from(&self.friends[id]);
                }
            }
        }
        self.friends = friends;
        self.baseline = baseline;
        self.load = Load::Ready;
        self.touch();
    }

    /// Takes one patch, unless a newer one already landed.
    pub fn patch(&mut self, friend: Friend) {
        if self.friends.get(&friend.id).is_some_and(|current| current.rev > friend.rev) {
            return;
        }
        self.friends.insert(friend.id.clone(), friend);
        self.touch();
    }
}
