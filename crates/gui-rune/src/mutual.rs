//! Mutual-friends graph filtering and layout settings, ported 1:1 from
//! `src/lib/mutual-friends/mutualFriendsFilters.ts` and
//! `src/lib/mutual-friends/mutualFriendsSettings.ts`.

use serde_json::Value;

/// `MUTUAL_GRAPH_MIN_DEGREE_LIMITS`.
pub const MIN_DEGREE_LIMITS: (i64, i64) = (0, 20);
/// `MUTUAL_GRAPH_EMPTY_USER_ID`.
pub const EMPTY_USER_ID: &str = "usr_00000000-0000-0000-0000-000000000000";
/// `MUTUAL_GRAPH_AUTO_FETCH_PARAM`.
pub const AUTO_FETCH_PARAM: &str = "fetch";

/// `MUTUAL_GRAPH_DEFAULT_VIEW_FILTERS`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Filters {
    pub search_query: String,
    pub min_degree: i64,
    pub focused_community: Option<usize>,
}

/// A node in the graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub degree: i64,
    pub opted_out: bool,
    /// `None` for a node that was never fetched.
    pub last_fetched_at: Option<i64>,
}

/// A link between two nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub source: String,
    pub target: String,
}

/// The graph.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
}

/// `MutualFriendsIsolatedCounts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Isolated {
    pub no_connections: usize,
    pub unavailable: usize,
}

/// `isMutualFriendNodeUnavailable`.
#[must_use]
pub fn is_unavailable(node: &Node) -> bool {
    node.opted_out || node.last_fetched_at.is_none()
}

fn keep_links_between(links: &[Link], kept: &std::collections::BTreeSet<String>) -> Vec<Link> {
    links
        .iter()
        .filter(|link| kept.contains(&link.source) && kept.contains(&link.target))
        .cloned()
        .collect()
}

/// `applyMutualFriendsViewFilters`: community, then min degree, then search with
/// a one-hop neighbourhood expansion.
#[must_use]
pub fn apply_filters(
    base: &Graph,
    filters: &Filters,
    community_of: impl Fn(&str) -> Option<usize>,
) -> Graph {
    let mut nodes = base.nodes.clone();

    if let Some(focused) = filters.focused_community {
        nodes.retain(|node| community_of(&node.id) == Some(focused));
    }
    if filters.min_degree > 0 {
        nodes.retain(|node| node.degree >= filters.min_degree);
    }

    let mut kept: std::collections::BTreeSet<String> =
        nodes.iter().map(|node| node.id.clone()).collect();
    let mut links = keep_links_between(&base.links, &kept);

    let query = filters.search_query.trim().to_lowercase();
    if query.is_empty() {
        return Graph { nodes, links };
    }

    let matched: std::collections::BTreeSet<String> = nodes
        .iter()
        .filter(|node| {
            node.label.to_lowercase().contains(&query) || node.id.to_lowercase().contains(&query)
        })
        .map(|node| node.id.clone())
        .collect();
    if matched.is_empty() {
        return Graph {
            nodes: Vec::new(),
            links: Vec::new(),
        };
    }

    let mut neighbourhood = matched;
    for link in &links {
        if neighbourhood.contains(&link.source) || neighbourhood.contains(&link.target) {
            neighbourhood.insert(link.source.clone());
            neighbourhood.insert(link.target.clone());
        }
    }

    nodes.retain(|node| neighbourhood.contains(&node.id));
    kept = neighbourhood;
    links = keep_links_between(&links, &kept);
    Graph { nodes, links }
}

/// `countIsolatedMutualFriendNodes`.
#[must_use]
pub fn count_isolated(graph: &Graph) -> Isolated {
    let mut isolated = Isolated::default();
    for node in &graph.nodes {
        if node.degree != 0 {
            continue;
        }
        if is_unavailable(node) {
            isolated.unavailable += 1;
        } else {
            isolated.no_connections += 1;
        }
    }
    isolated
}

/// `countUnknownMutualFriendNodes`.
#[must_use]
pub fn count_unavailable(graph: &Graph) -> usize {
    graph.nodes.iter().filter(|node| is_unavailable(node)).count()
}

/// `MUTUAL_GRAPH_LAYOUT_LIMITS`.
pub const LAYOUT_LIMITS: [(&str, f64, f64); 4] = [
    ("layoutIterations", 300.0, 1500.0),
    ("layoutSpacing", 8.0, 240.0),
    ("edgeCurvature", 0.0, 0.2),
    ("communitySeparation", 0.0, 3.0),
];

/// `MUTUAL_GRAPH_LAYOUT_DEFAULTS`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub layout_iterations: f64,
    pub layout_spacing: f64,
    pub edge_curvature: f64,
    pub community_separation: f64,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            layout_iterations: 800.0,
            layout_spacing: 60.0,
            edge_curvature: 0.1,
            community_separation: 0.5,
        }
    }
}

impl Layout {
    /// Reads one field by its setting key.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<f64> {
        match key {
            "layoutIterations" => Some(self.layout_iterations),
            "layoutSpacing" => Some(self.layout_spacing),
            "edgeCurvature" => Some(self.edge_curvature),
            "communitySeparation" => Some(self.community_separation),
            _ => None,
        }
    }

    /// Writes one clamped field.
    pub fn set(&mut self, key: &str, value: f64) {
        let Some((_, min, max)) = LAYOUT_LIMITS.iter().find(|(name, _, _)| *name == key) else {
            return;
        };
        let fallback = self.get(key).unwrap_or(0.0);
        let clamped = clamp_number(Some(value), *min, *max, fallback);
        match key {
            "layoutIterations" => self.layout_iterations = clamped,
            "layoutSpacing" => self.layout_spacing = clamped,
            "edgeCurvature" => self.edge_curvature = clamped,
            "communitySeparation" => self.community_separation = clamped,
            _ => {}
        }
    }
}

/// `clampMutualGraphNumber`: `Number(value)`, then clamp, else the fallback.
#[must_use]
pub fn clamp_number(value: Option<f64>, min: f64, max: f64, fallback: f64) -> f64 {
    match value {
        Some(parsed) if parsed.is_finite() => parsed.clamp(min, max),
        _ => fallback,
    }
}

/// `normalizeMutualFriendId`: trimmed text; other JSON values stringify.
#[must_use]
pub fn normalize_friend_id(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.trim().to_owned(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string().trim().to_owned(),
    }
}

/// `isValidMutualFriendId`.
#[must_use]
pub fn is_valid_friend_id(value: Option<&Value>) -> bool {
    let id = normalize_friend_id(value);
    !id.is_empty() && id != EMPTY_USER_ID
}

/// `normalizeExcludedMutualFriendIds`.
#[must_use]
pub fn normalize_excluded(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|item| normalize_friend_id(Some(item)))
                .filter(|id| !id.is_empty() && id != EMPTY_USER_ID)
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "mutual_tests.rs"]
mod tests;
