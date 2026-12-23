//! Friend circles: Louvain modularity, in a fixed order so the same graph
//! always gets the same circles.

use std::collections::BTreeMap;

use rune::Color;

use crate::ui::kit::rgb;

/// The circles the legend names and colours.
pub const NAMED_LIMIT: usize = 6;

const DARK: [u32; 9] =
    [0x7c8cf8, 0x5ec98d, 0xe8b45c, 0xef7a83, 0x5fb6e0, 0xb085e8, 0x4ec9c0, 0xf0925e, 0xe984c4];
const LIGHT: [u32; 9] =
    [0x4f5fd9, 0x2f9e63, 0xc08321, 0xd2545f, 0x2f8fc4, 0x8a5cd0, 0x1f9a92, 0xcf6b32, 0xc85aa0];

/// The colour of a circle; circles that are not named are neutral.
pub(crate) fn circle_color(community: usize, named: bool, dark: bool) -> Color {
    if !named {
        return rgb(if dark { 0x6b7280 } else { 0xa1a8b3 });
    }
    let palette = if dark { DARK } else { LIGHT };
    rgb(palette[community % palette.len()])
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Community {
    pub size: usize,
    /// The best connected member names the circle.
    pub label: String,
    pub named: bool,
}

/// Neighbours with weights; a self loop holds a merged community's inner edges.
type Weighted = Vec<BTreeMap<usize, f64>>;

/// One pass of moving nodes to the neighbouring community that gains the most.
fn settle(graph: &Weighted, resolution: f64) -> (Vec<usize>, bool) {
    let n = graph.len();
    let degree: Vec<f64> = (0..n)
        .map(|i| graph[i].iter().map(|(j, w)| if *j == i { 2.0 * w } else { *w }).sum())
        .collect();
    let total: f64 = degree.iter().sum();
    let mut of: Vec<usize> = (0..n).collect();
    let mut sum = degree.clone();
    let mut moved_any = false;
    if total <= 0.0 {
        return (of, false);
    }
    for _ in 0..50 {
        let mut moved = false;
        for i in 0..n {
            let home = of[i];
            let mut links: BTreeMap<usize, f64> = BTreeMap::new();
            for (j, w) in &graph[i] {
                if *j != i {
                    *links.entry(of[*j]).or_default() += w;
                }
            }
            sum[home] -= degree[i];
            let gain = |c: usize, w: f64| w - resolution * sum[c] * degree[i] / total;
            let mut best = (home, gain(home, links.get(&home).copied().unwrap_or(0.0)));
            for (c, w) in &links {
                let score = gain(*c, *w);
                if score > best.1 + 1e-9 {
                    best = (*c, score);
                }
            }
            sum[best.0] += degree[i];
            if best.0 != home {
                of[i] = best.0;
                moved = true;
                moved_any = true;
            }
        }
        if !moved {
            break;
        }
    }
    (of, moved_any)
}

/// A community number per node. Unlinked nodes each keep their own.
#[cfg(test)]
pub fn louvain(n: usize, edges: &[(usize, usize)]) -> Vec<usize> {
    louvain_at(n, edges, 1.0)
}

/// [`louvain`] favouring larger circles as `resolution` drops below one.
fn louvain_at(n: usize, edges: &[(usize, usize)], resolution: f64) -> Vec<usize> {
    let mut graph: Weighted = vec![BTreeMap::new(); n];
    for &(a, b) in edges {
        if a != b {
            graph[a].insert(b, 1.0);
            graph[b].insert(a, 1.0);
        }
    }
    let mut of: Vec<usize> = (0..n).collect();
    loop {
        let (moves, moved) = settle(&graph, resolution);
        if !moved {
            return of;
        }
        // Number the communities that remain and merge each into one node.
        let mut numbers: BTreeMap<usize, usize> = BTreeMap::new();
        for c in &moves {
            let next = numbers.len();
            numbers.entry(*c).or_insert(next);
        }
        let mut merged: Weighted = vec![BTreeMap::new(); numbers.len()];
        for (i, row) in graph.iter().enumerate() {
            let a = numbers[&moves[i]];
            for (j, w) in row {
                let b = numbers[&moves[*j]];
                // Each inner edge is seen from both ends; a self loop once.
                let w = if a == b && i != *j { w / 2.0 } else { *w };
                *merged[a].entry(b).or_default() += w;
            }
        }
        for c in &mut of {
            *c = numbers[&moves[*c]];
        }
        let shrunk = merged.len() < graph.len();
        graph = merged;
        if !shrunk {
            return of;
        }
    }
}

/// How circles are found and which of them are named.
#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub resolution: f64,
    pub named_limit: usize,
    pub min_named: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self { resolution: 1.0, named_limit: NAMED_LIMIT, min_named: 2 }
    }
}

/// Orders the communities by size and names the big ones. `labels` and
/// `degrees` are per node. Returns each node's circle and the circles.
pub fn assign(
    labels: &[&str],
    degrees: &[i64],
    edges: &[(usize, usize)],
) -> (Vec<usize>, Vec<Community>) {
    assign_with(labels, degrees, edges, Options::default())
}

/// [`assign`] with other rules.
pub fn assign_with(
    labels: &[&str],
    degrees: &[i64],
    edges: &[(usize, usize)],
    options: Options,
) -> (Vec<usize>, Vec<Community>) {
    let raw = louvain_at(labels.len(), edges, options.resolution);
    let mut members: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (node, c) in raw.iter().enumerate() {
        members.entry(*c).or_default().push(node);
    }
    let mut ranked: Vec<Vec<usize>> = members.into_values().collect();
    ranked.sort_by(|a, b| b.len().cmp(&a.len()).then(a[0].cmp(&b[0])));
    let mut of = vec![0; labels.len()];
    let communities = ranked
        .iter()
        .enumerate()
        .map(|(index, nodes)| {
            let mut anchor = nodes[0];
            for &node in nodes {
                of[node] = index;
                if degrees[node] > degrees[anchor] {
                    anchor = node;
                }
            }
            Community {
                size: nodes.len(),
                label: labels[anchor].to_owned(),
                named: index < options.named_limit && nodes.len() >= options.min_named,
            }
        })
        .collect();
    (of, communities)
}
