//! From the cached snapshot to a drawn graph: nodes, links, circles and places.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use vrcx_0_contracts::mutual_graph::MutualGraphSnapshotOutput;

use super::communities::{self, Community};
use super::layout;
use crate::mutual::{Graph, Layout, Link, Node, EMPTY_USER_ID};

pub const MAX_RADIUS: f32 = 15.0;
const MIN_RADIUS: f32 = 4.0;

/// What was fetched, and when.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Coverage {
    pub friends: usize,
    pub fetched: usize,
    pub unavailable: usize,
    pub last_fetched_ms: Option<i64>,
}

fn valid(id: &str) -> Option<&str> {
    let id = id.trim();
    (!id.is_empty() && id != EMPTY_USER_ID).then_some(id)
}

/// Everyone the snapshot names, except those the user hid. Best connected first.
pub fn build(
    snapshot: &MutualGraphSnapshotOutput,
    name_of: impl Fn(&str) -> Option<String>,
    excluded: &[String],
) -> Graph {
    let excluded: BTreeSet<&str> = excluded.iter().map(String::as_str).collect();
    let meta: HashMap<&str, _> =
        snapshot.meta.iter().map(|row| (row.friend_id.as_str(), row)).collect();
    let mut nodes: BTreeMap<String, Node> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    let mut add = |id: &str| -> Option<String> {
        let id = valid(id).filter(|id| !excluded.contains(id))?;
        if !nodes.contains_key(id) {
            let row = meta.get(id);
            let node = Node {
                id: id.to_owned(),
                label: name_of(id).unwrap_or_else(|| id.to_owned()),
                degree: 0,
                opted_out: row.is_some_and(|row| row.opted_out),
                last_fetched_at: row.and_then(|row| crate::iso::parse_millis(&row.last_fetched_at)),
            };
            order.push(id.to_owned());
            nodes.insert(id.to_owned(), node);
        }
        Some(id.to_owned())
    };
    for id in &snapshot.friend_ids {
        add(id);
    }
    let mut pairs: BTreeSet<(String, String)> = BTreeSet::new();
    for link in &snapshot.links {
        let (Some(a), Some(b)) = (add(&link.friend_id), add(&link.mutual_id)) else {
            continue;
        };
        if a != b {
            pairs.insert(if a < b { (a, b) } else { (b, a) });
        }
    }
    for (a, b) in &pairs {
        for id in [a, b] {
            if let Some(node) = nodes.get_mut(id) {
                node.degree += 1;
            }
        }
    }
    let mut list: Vec<Node> = order.iter().filter_map(|id| nodes.remove(id)).collect();
    list.sort_by_key(|node| std::cmp::Reverse(node.degree));
    let links = pairs.into_iter().map(|(source, target)| Link { source, target }).collect();
    Graph { nodes: list, links }
}

/// How much of the friend list has been looked up.
pub fn coverage<'a>(
    snapshot: &MutualGraphSnapshotOutput,
    friends: impl Iterator<Item = &'a str>,
) -> Coverage {
    let meta: HashMap<&str, _> =
        snapshot.meta.iter().map(|row| (row.friend_id.as_str(), row)).collect();
    let mut out = Coverage::default();
    for id in friends.filter_map(valid) {
        out.friends += 1;
        let Some(row) = meta.get(id) else {
            continue;
        };
        if row.opted_out {
            out.unavailable += 1;
        }
        if row.last_fetched_at.is_empty() {
            continue;
        }
        out.fetched += 1;
        let at = crate::iso::parse_millis(&row.last_fetched_at);
        out.last_fetched_ms = out.last_fetched_ms.max(at);
    }
    out
}

/// A graph ready to draw.
#[derive(Debug, Clone, Default)]
pub struct Scene {
    pub graph: Graph,
    pub index: HashMap<String, usize>,
    /// Links as node numbers.
    pub edges: Vec<(usize, usize)>,
    pub neighbors: Vec<Vec<usize>>,
    pub community_of: Vec<usize>,
    pub communities: Vec<Community>,
    /// Places from the force layout, before the circles are pushed apart.
    pub placed: Vec<[f32; 2]>,
    pub radius: Vec<f32>,
}

impl Scene {
    /// Gives the person `id`, drawn with a bare id until now, their name.
    pub fn name(&mut self, id: &str, name: &str) {
        if let Some(&at) = self.index.get(id) {
            name.clone_into(&mut self.graph.nodes[at].label);
        }
        for circle in self.communities.iter_mut().filter(|circle| circle.label == id) {
            name.clone_into(&mut circle.label);
        }
    }

    /// Circles and places. Slow for big graphs: call it off the UI thread.
    pub fn new(graph: Graph, settings: &Layout) -> Self {
        let index: HashMap<String, usize> =
            graph.nodes.iter().enumerate().map(|(i, n)| (n.id.clone(), i)).collect();
        let edges: Vec<(usize, usize)> = graph
            .links
            .iter()
            .filter_map(|l| Some((*index.get(&l.source)?, *index.get(&l.target)?)))
            .collect();
        let labels: Vec<&str> = graph.nodes.iter().map(|n| n.label.as_str()).collect();
        let degrees: Vec<i64> = graph.nodes.iter().map(|n| n.degree).collect();
        let (community_of, communities) = communities::assign(&labels, &degrees, &edges);
        let most = degrees.iter().copied().max().unwrap_or(0).max(1) as f32;
        let radius: Vec<f32> = degrees
            .iter()
            .map(|d| MIN_RADIUS + *d as f32 / most * (MAX_RADIUS - MIN_RADIUS))
            .collect();
        let mut neighbors = vec![Vec::new(); graph.nodes.len()];
        for &(a, b) in &edges {
            neighbors[a].push(b);
            neighbors[b].push(a);
        }
        let placed = layout::run(
            graph.nodes.len(),
            &edges,
            layout::Settings {
                iterations: settings.layout_iterations as f32,
                spacing: settings.layout_spacing as f32,
            },
        );
        Self { graph, index, edges, neighbors, community_of, communities, placed, radius }
    }

    /// Places in drawing points: scaled to a canvas that grows with the graph
    /// and the spacing, circles pushed apart and nothing overlapping.
    pub fn positions(&self, settings: &Layout) -> (Vec<[f32; 2]>, [f32; 2]) {
        let n = self.graph.nodes.len();
        if n == 0 {
            return (Vec::new(), [1.0, 1.0]);
        }
        let mut at = self.placed.clone();
        push_apart(&mut at, &self.community_of, settings.community_separation as f32);
        let spacing = ((settings.layout_spacing as f32 - 8.0) / 232.0).clamp(0.0, 1.0);
        let side = ((n as f32).sqrt() * 52.0 * (0.8 + 0.9 * spacing)).max(420.0);
        let (low, high) = bounds(&at);
        let extent = (high[0] - low[0]).max(high[1] - low[1]).max(1.0);
        let factor = side / extent;
        for p in &mut at {
            *p = [(p[0] - low[0]) * factor, (p[1] - low[1]) * factor];
        }
        layout::separate(&mut at, &self.radius, 3.0, 60);
        let (low, high) = bounds(&at);
        let pad = MAX_RADIUS * 2.0;
        for p in &mut at {
            *p = [p[0] - low[0] + pad, p[1] - low[1] + pad];
        }
        (at, [high[0] - low[0] + 2.0 * pad, high[1] - low[1] + 2.0 * pad])
    }
}

fn bounds(at: &[[f32; 2]]) -> ([f32; 2], [f32; 2]) {
    let mut low = [f32::MAX; 2];
    let mut high = [f32::MIN; 2];
    for p in at {
        for axis in 0..2 {
            low[axis] = low[axis].min(p[axis]);
            high[axis] = high[axis].max(p[axis]);
        }
    }
    (low, high)
}

/// Moves each circle away from the middle of the whole graph.
fn push_apart(at: &mut [[f32; 2]], community_of: &[usize], separation: f32) {
    if separation <= 0.0 || at.is_empty() {
        return;
    }
    let mut centers: BTreeMap<usize, ([f32; 2], f32)> = BTreeMap::new();
    let mut middle = [0.0, 0.0];
    for (p, c) in at.iter().zip(community_of) {
        let entry = centers.entry(*c).or_default();
        entry.0 = [entry.0[0] + p[0], entry.0[1] + p[1]];
        entry.1 += 1.0;
        middle = [middle[0] + p[0], middle[1] + p[1]];
    }
    middle = [middle[0] / at.len() as f32, middle[1] / at.len() as f32];
    let (low, high) = bounds(at);
    let reach = (high[0] - low[0]).max(high[1] - low[1]) * 0.12;
    for (p, c) in at.iter_mut().zip(community_of) {
        let (sum, count) = centers[c];
        let d = [sum[0] / count - middle[0], sum[1] / count - middle[1]];
        let length = d[0].hypot(d[1]).max(0.001);
        p[0] += d[0] / length * separation * reach;
        p[1] += d[1] / length * separation * reach;
    }
}
