//! Mutual friends with the people here: friends from the stored mutual graph,
//! strangers asked one at a time.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use super::load;
use crate::state::State;

#[derive(Debug, Clone, Default)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub image: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Node {
    pub fetched: bool,
    pub opted_out: bool,
    pub count: usize,
    pub mutuals: Vec<String>,
}

/// What the table's cell says about one player.
pub enum Cell {
    Idle,
    Loading,
    Unavailable,
    Ready(usize, Vec<Person>),
}

#[derive(Debug, Clone, Default)]
pub struct Scan {
    /// The column is on screen.
    pub shown: bool,
    pub completed: bool,
    /// Strangers still to ask, the one in flight first.
    pub queue: Vec<String>,
    pub total: usize,
    pub results: HashMap<String, Result<Vec<Person>, String>>,
    pub graph: HashMap<String, Node>,
    pub graph_loaded: bool,
    pub graph_running: bool,
    pub circles: super::circles::Circles,
    generation: u64,
}

impl Scan {
    pub fn running(&self) -> bool {
        !self.queue.is_empty()
    }
}

/// Players who are neither me nor a friend, so must be asked about.
pub fn strangers(s: &State) -> Vec<String> {
    let me = s.store.me();
    let mut seen = HashSet::new();
    s.features
        .now
        .players
        .players
        .iter()
        .map(|player| &player.user_id)
        .filter(|id| !id.is_empty() && *id != me && !s.store.roster.friends.contains_key(*id))
        .filter(|id| seen.insert((*id).clone()))
        .cloned()
        .collect()
}

pub fn pending(s: &State) -> Vec<String> {
    let results = &s.features.now.players.scan.results;
    strangers(s).into_iter().filter(|id| !results.contains_key(id)).collect()
}

pub fn can_start(s: &State) -> bool {
    let scan = &s.features.now.players.scan;
    !scan.running() && !scan.graph_running && (!scan.shown || !pending(s).is_empty())
}

/// Matched strangers, for the toolbar once a scan is done.
pub fn matched(s: &State) -> Option<usize> {
    let scan = &s.features.now.players.scan;
    (scan.completed && scan.shown).then(|| {
        strangers(s)
            .iter()
            .filter(|id| matches!(scan.results.get(*id), Some(Ok(list)) if !list.is_empty()))
            .count()
    })
}

/// Whether no friend's mutuals were ever fetched, so that there is no graph to
/// compare with. One new friend missing from it is not that.
pub fn needs_graph(s: &State) -> bool {
    let scan = &s.features.now.players.scan;
    scan.graph_loaded
        && !scan.graph_running
        && (scan.completed || scan.running())
        && !s.store.roster.friends.is_empty()
        && !s.store.roster.friends.keys().any(|id| scan.graph.get(id).is_some_and(|node| node.fetched))
}

pub fn cell(s: &State, user_id: &str) -> Cell {
    let scan = &s.features.now.players.scan;
    if s.store.roster.friends.contains_key(user_id) {
        return match scan.graph.get(user_id) {
            Some(node) if node.opted_out => Cell::Unavailable,
            Some(node) if node.fetched => Cell::Ready(
                node.count,
                node.mutuals
                    .iter()
                    .take(3)
                    .map(|id| match s.store.roster.friends.get(id) {
                        Some(f) => Person { id: id.clone(), name: f.name.clone(), image: f.icon_url.clone() },
                        None => Person { id: id.clone(), name: id.clone(), image: String::new() },
                    })
                    .collect(),
            ),
            _ => Cell::Idle,
        };
    }
    match scan.results.get(user_id) {
        Some(Ok(list)) => Cell::Ready(list.len(), list.iter().take(3).cloned().collect()),
        Some(Err(_)) => Cell::Unavailable,
        None if scan.queue.first().is_some_and(|id| id == user_id) => Cell::Loading,
        None => Cell::Idle,
    }
}

/// The count the mutual column sorts by.
pub fn count(s: &State, user_id: &str) -> Option<i64> {
    match cell(s, user_id) {
        Cell::Ready(count, _) => i64::try_from(count).ok(),
        _ => None,
    }
}

pub fn show(s: &mut State) {
    s.features.now.players.scan.shown = true;
    load_graph(s);
}

pub fn hide(s: &mut State) {
    s.features.now.players.scan.shown = false;
}

pub fn start(s: &mut State) {
    if !can_start(s) {
        return;
    }
    let queue = pending(s);
    show(s);
    let scan = &mut s.features.now.players.scan;
    if queue.is_empty() {
        scan.completed = true;
        return;
    }
    scan.total = queue.len();
    scan.queue = queue;
    scan.generation += 1;
    next(s);
}

pub fn stop(s: &mut State) {
    let scan = &mut s.features.now.players.scan;
    scan.queue.clear();
    scan.total = 0;
    scan.generation += 1;
}

/// Someone joined while the column shows: nothing is asked until the user asks.
pub fn refresh_strangers(s: &mut State) {
    if s.features.now.players.scan.shown && !s.features.now.players.scan.graph_loaded {
        load_graph(s);
    }
}

fn next(s: &mut State) {
    let scan = &s.features.now.players.scan;
    let generation = scan.generation;
    let Some(user_id) = scan.queue.first().cloned() else { return };
    let asked = user_id.clone();
    s.backend.call(
        "app__user_mutual_friends_list_get",
        move |host| load::mutual_friends(host, asked),
        move |s, result, _| {
            let scan = &mut s.features.now.players.scan;
            if scan.generation != generation {
                return;
            }
            let result = result.map(|rows| rows.iter().map(person).collect());
            scan.results.insert(user_id, result);
            scan.queue.remove(0);
            if scan.queue.is_empty() {
                scan.completed = true;
                scan.total = 0;
            } else {
                next(s);
            }
        },
    );
}

fn person(row: &HashMap<String, Value>) -> Person {
    let text = |key: &str| row.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
    let image = ["userIcon", "iconUrl", "profilePicOverrideThumbnail", "currentAvatarThumbnailImageUrl", "imageUrl"]
        .into_iter()
        .map(text)
        .find(|url| !url.is_empty())
        .unwrap_or_default();
    Person { id: text("id"), name: text("displayName"), image }
}

/// Friends the user hid from the mutual graph.
const EXCLUDED_KEY: &str = "VRCX_MutualGraphExcludedFriends";

fn load_graph(s: &mut State) {
    let me = s.store.me().to_owned();
    s.backend.blocking(
        "app__mutual_graph_snapshot_get",
        move |host| {
            let excluded = host.storage_get(EXCLUDED_KEY).and_then(|v| serde_json::from_str::<Value>(&v).ok());
            let snapshot = host.local_data().mutual_graph_snapshot_get(me);
            let excluded = crate::mutual::normalize_excluded(excluded.as_ref());
            snapshot.map(|snapshot| (snapshot, excluded)).map_err(|error| error.to_string())
        },
        |s, result, _| match result {
            Ok((snapshot, excluded)) => {
                let name_of = |id: &str| s.store.roster.friends.get(id).map(|f| f.name.clone());
                let circles = super::circles::Circles::new(&snapshot, name_of, &excluded);
                let mut graph: HashMap<String, Node> = HashMap::new();
                for link in snapshot.links {
                    graph.entry(link.friend_id).or_default().mutuals.push(link.mutual_id);
                }
                for meta in snapshot.meta {
                    let node = graph.entry(meta.friend_id).or_default();
                    node.fetched = !meta.last_fetched_at.is_empty();
                    node.opted_out = meta.opted_out;
                    node.count = meta.total_count.map_or(node.mutuals.len(), |n| n as usize);
                }
                let scan = &mut s.features.now.players.scan;
                scan.graph = graph;
                scan.circles = circles;
                scan.graph_loaded = true;
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// The friend circle to mark a player with: a friend's own, or the one most of
/// a stranger's mutual friends are in.
pub fn circle(s: &State, user_id: &str) -> Option<usize> {
    let scan = &s.features.now.players.scan;
    if s.store.roster.friends.contains_key(user_id) {
        return scan.circles.of(user_id);
    }
    let list = scan.results.get(user_id)?.as_ref().ok()?;
    scan.circles.dominant(list.iter().map(|person| person.id.as_str()))
}

/// The circles the room's matched strangers mostly come from.
pub fn room_circles(s: &State) -> Vec<usize> {
    let strangers = strangers(s);
    let dominant = strangers.iter().filter_map(|id| circle(s, id));
    s.features.now.players.scan.circles.summary(dominant)
}

pub fn graph_status(s: &mut State, payload: &Value) {
    let status = payload.get("status").and_then(Value::as_str).unwrap_or_default();
    let running = status == "running" || status == "cancelling";
    let was = std::mem::replace(&mut s.features.now.players.scan.graph_running, running);
    if was && !running && s.features.now.players.scan.shown {
        load_graph(s);
    }
}
