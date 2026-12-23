//! Friend circles for the mutual column, worked out by the mutual graph's own
//! code so a circle has the same name and colour on both pages.

use std::collections::{BTreeMap, HashMap};

use rune::Color;
use vrcx_0_contracts::mutual_graph::MutualGraphSnapshotOutput;

use crate::features::mutual::{communities, model};

/// A summary names circles shared by this many strangers, and at most two.
const ROOM_MIN_MEMBERS: usize = 2;
const ROOM_LIMIT: usize = 2;

#[derive(Debug, Clone, Default)]
pub struct Circles {
    /// Friend id to circle number, for named circles only.
    of: HashMap<String, usize>,
    labels: BTreeMap<usize, String>,
}

impl Circles {
    pub fn new(
        snapshot: &MutualGraphSnapshotOutput,
        name_of: impl Fn(&str) -> Option<String>,
        excluded: &[String],
    ) -> Self {
        let graph = model::build(snapshot, name_of, excluded);
        let index: HashMap<&str, usize> =
            graph.nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
        let edges: Vec<(usize, usize)> = graph
            .links
            .iter()
            .filter_map(|l| Some((*index.get(l.source.as_str())?, *index.get(l.target.as_str())?)))
            .collect();
        let names: Vec<&str> = graph.nodes.iter().map(|n| n.label.as_str()).collect();
        let degrees: Vec<i64> = graph.nodes.iter().map(|n| n.degree).collect();
        let (community_of, communities) = communities::assign(&names, &degrees, &edges);
        let mut out = Self::default();
        for (node, circle) in graph.nodes.iter().zip(community_of) {
            if let Some(found) = communities.get(circle).filter(|c| c.named) {
                out.of.insert(node.id.clone(), circle);
                out.labels.insert(circle, found.label.clone());
            }
        }
        out
    }

    pub fn of(&self, id: &str) -> Option<usize> {
        self.of.get(id).copied()
    }

    /// The circle most of these friends belong to; the larger circle on a tie.
    pub fn dominant<'a>(&self, ids: impl Iterator<Item = &'a str>) -> Option<usize> {
        let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
        for circle in ids.filter_map(|id| self.of(id)) {
            *counts.entry(circle).or_default() += 1;
        }
        counts.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0))).map(|(c, _)| c)
    }

    /// The circles worth naming for a room of strangers.
    pub fn summary(&self, dominant: impl Iterator<Item = usize>) -> Vec<usize> {
        let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
        for circle in dominant {
            *counts.entry(circle).or_default() += 1;
        }
        let mut found: Vec<(usize, usize)> =
            counts.into_iter().filter(|(_, n)| *n >= ROOM_MIN_MEMBERS).collect();
        found.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        found.into_iter().take(ROOM_LIMIT).map(|(circle, _)| circle).collect()
    }

    pub fn label(&self, circle: usize) -> &str {
        self.labels.get(&circle).map_or("", String::as_str)
    }
}

/// Only named circles are kept here, so none of them is the neutral one.
pub fn colour(circle: usize, dark: bool) -> Color {
    communities::circle_color(circle, true, dark)
}
