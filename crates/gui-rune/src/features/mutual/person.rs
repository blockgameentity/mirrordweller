//! The graph around one person: them in the middle, everyone you both know
//! around them, and who of those knows whom.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use vrcx_0_contracts::mutual_graph::MutualGraphSnapshotOutput;

use super::communities::{self, Options};
use super::model::{self, Scene};
use super::{load, Zoom};
use crate::mutual::{Graph, Layout, Link, Node};
use crate::state::State;

/// Fewer, larger circles than on the full graph.
const CIRCLES: Options = Options { resolution: 0.6, named_limit: 3, min_named: 3 };
const MIN_RADIUS: f32 = 9.0;
const CENTER_RADIUS: f32 = model::MAX_RADIUS * 1.3;

/// Someone on the profile's mutual list, or the profile's owner.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct PersonMutual {
    pub id: String,
    pub name: String,
    /// Empty when unknown.
    pub image_url: String,
}

#[derive(Debug, Default)]
pub(super) struct Built {
    /// The person is node 0.
    pub scene: Scene,
    pub at: Vec<[f32; 2]>,
    pub size: [f32; 2],
    /// Under half of the friend list has been looked up.
    pub needs_build: bool,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Person {
    pub center: PersonMutual,
    mutual: Vec<PersonMutual>,
    /// What the graph was built from.
    version: u64,
    generation: u64,
    pub built: Option<Arc<Built>>,
    /// Pictures by id, from what the profile passed in.
    pub images: Arc<HashMap<String, String>>,
    pub laying_out: bool,
    pub error: String,
    pub hovered: Option<usize>,
    pub settings_open: bool,
    pub zoom: Zoom,
    pub pane: [f32; 2],
}

/// Gets the graph around `center` ready for [`super::person_view`]. Cheap to
/// call again with the same people.
pub fn person_prepare(s: &mut State, center: PersonMutual, mutual: &[PersonMutual]) {
    let me = s.store.me().to_owned();
    let mut hasher = DefaultHasher::new();
    // A finished fetch changes the links.
    (&me, &center, mutual, s.features.mutual.progress.finished_run()).hash(&mut hasher);
    let version = hasher.finish();
    let person = &mut s.features.mutual.person;
    if person.version == version {
        return;
    }
    if person.center.id != center.id {
        person.built = None;
        person.hovered = None;
        person.zoom = Zoom::default();
    }
    person.version = version;
    person.center = center;
    person.mutual = mutual.to_vec();
    relayout(s);
}

/// Lays the current person's graph out again.
pub(super) fn relayout(s: &mut State) {
    let slice = &mut s.features.mutual;
    if slice.person.center.id.is_empty() {
        return;
    }
    slice.person.generation += 1;
    slice.person.laying_out = true;
    slice.person.error.clear();
    let generation = slice.person.generation;
    let center = slice.person.center.clone();
    let mut mutual = slice.person.mutual.clone();
    let mut seen = HashSet::from([center.id.clone()]);
    mutual.retain(|m| !m.id.is_empty() && seen.insert(m.id.clone()));
    slice.person.images = Arc::new(
        mutual
            .iter()
            .chain([&center])
            .filter(|m| !m.image_url.is_empty())
            .map(|m| (m.id.clone(), m.image_url.clone()))
            .collect(),
    );
    // The friend list names people as they are called today.
    for person in &mut mutual {
        if let Some(friend) = s.store.roster.friends.get(&person.id) {
            if !friend.name.is_empty() {
                person.name.clone_from(&friend.name);
            }
        }
    }
    let friends: Vec<String> = s.store.roster.friends.keys().cloned().collect();
    let known = slice.prefs_loaded.then(|| (slice.settings, slice.excluded.clone()));
    if !s.backend.is_online() {
        // Offline frames and tests have no store to read from another thread.
        let snapshot = slice.snapshot.clone();
        let (settings, excluded) = known.unwrap_or_default();
        let snapshot = snapshot.as_deref().cloned().unwrap_or_else(empty);
        let built = build(&snapshot, center, mutual, &friends, &settings, &excluded);
        slice.person.built = Some(Arc::new(built));
        slice.person.laying_out = false;
        return;
    }
    let owner = s.store.me().to_owned();
    s.backend.blocking(
        "mutual_person_graph",
        move |host| {
            let (settings, excluded) = known.unwrap_or_else(|| load::read_prefs(host));
            let snapshot = host.local_data().mutual_graph_snapshot_get(owner)?;
            Ok::<_, vrcx_0_application_core::Error>(build(
                &snapshot, center, mutual, &friends, &settings, &excluded,
            ))
        },
        move |s, result, tx| {
            let person = &mut s.features.mutual.person;
            if generation != person.generation {
                return;
            }
            person.laying_out = false;
            match result {
                Ok(built) => {
                    person.built = Some(Arc::new(built));
                    person.hovered = None;
                    person.zoom.0.fit(tx);
                }
                Err(error) => person.error = error,
            }
        },
    );
}

fn empty() -> MutualGraphSnapshotOutput {
    MutualGraphSnapshotOutput { friend_ids: Vec::new(), links: Vec::new(), meta: Vec::new() }
}

fn build(
    snapshot: &MutualGraphSnapshotOutput,
    center: PersonMutual,
    mutual: Vec<PersonMutual>,
    friends: &[String],
    settings: &Layout,
    excluded: &[String],
) -> Built {
    let covered = model::coverage(snapshot, friends.iter().map(String::as_str));
    let needs_build = covered.friends > 0 && covered.fetched * 2 < covered.friends;
    let all = model::build(snapshot, |_| None, excluded);
    let known: HashMap<&str, &Node> = all.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let among: HashSet<&str> = mutual.iter().map(|m| m.id.as_str()).collect();
    let links: Vec<&Link> = all
        .links
        .iter()
        .filter(|l| among.contains(l.source.as_str()) && among.contains(l.target.as_str()))
        .collect();
    let node = |person: &PersonMutual, degree: i64| {
        let seen = known.get(person.id.as_str());
        Node {
            id: person.id.clone(),
            label: if person.name.is_empty() { person.id.clone() } else { person.name.clone() },
            degree,
            opted_out: seen.is_some_and(|n| n.opted_out),
            last_fetched_at: seen.and_then(|n| n.last_fetched_at),
        }
    };
    let mut nodes = vec![node(&center, mutual.len() as i64)];
    for person in &mutual {
        let shared = links.iter().filter(|l| l.source == person.id || l.target == person.id);
        nodes.push(node(person, shared.count() as i64 + 1));
    }
    let spokes = mutual
        .iter()
        .map(|m| Link { source: center.id.clone(), target: m.id.clone() });
    let graph = Graph { links: spokes.chain(links.into_iter().cloned()).collect(), nodes };
    let mut scene = Scene::new(graph, settings);
    circles(&mut scene);
    for radius in &mut scene.radius {
        *radius = radius.max(MIN_RADIUS);
    }
    if let Some(first) = scene.radius.first_mut() {
        *first = CENTER_RADIUS;
    }
    let (mut at, size) = scene.positions(settings);
    // Pushing circles apart must not carry the person away from their friends.
    if at.len() > 1 {
        let count = (at.len() - 1) as f32;
        let sum = at[1..].iter().fold([0.0, 0.0], |a, p| [a[0] + p[0], a[1] + p[1]]);
        at[0] = [sum[0] / count, sum[1] / count];
        super::layout::separate(&mut at, &scene.radius, 3.0, 60);
    }
    Built { scene, at, size, needs_build }
}

/// Circles among the friends alone; the person links to all of them.
fn circles(scene: &mut Scene) {
    let nodes = &scene.graph.nodes;
    if nodes.len() < 2 {
        return;
    }
    let labels: Vec<&str> = nodes[1..].iter().map(|n| n.label.as_str()).collect();
    let degrees: Vec<i64> = nodes[1..].iter().map(|n| n.degree - 1).collect();
    let edges: Vec<(usize, usize)> = scene
        .edges
        .iter()
        .filter(|(a, b)| *a > 0 && *b > 0)
        .map(|(a, b)| (a - 1, b - 1))
        .collect();
    let (of, found) = communities::assign_with(&labels, &degrees, &edges, CIRCLES);
    scene.community_of = std::iter::once(found.len()).chain(of).collect();
    scene.communities = found;
}
