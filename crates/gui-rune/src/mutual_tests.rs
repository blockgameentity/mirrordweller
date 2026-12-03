//! Tests moved out of `mutual.rs` so both files stay inside the
//! 400-line cap.

use super::*;


use serde_json::json;

fn node(id: &str, label: &str, degree: i64) -> Node {
    Node {
        id: id.to_owned(),
        label: label.to_owned(),
        degree,
        opted_out: false,
        last_fetched_at: Some(1),
    }
}

fn link(a: &str, b: &str) -> Link {
    Link {
        source: a.to_owned(),
        target: b.to_owned(),
    }
}

fn graph() -> Graph {
    Graph {
        nodes: vec![
            node("a", "Ada", 2),
            node("b", "Bo", 1),
            node("c", "Cy", 0),
        ],
        links: vec![link("a", "b"), link("b", "c")],
    }
}

fn ids(graph: &Graph) -> Vec<String> {
    graph.nodes.iter().map(|n| n.id.clone()).collect()
}

#[test]
fn no_filters_keep_the_whole_graph() {
    let filtered = apply_filters(&graph(), &Filters::default(), |_| Some(0));
    assert_eq!(filtered, graph());
    // Whitespace-only searches are no search at all.
    let filters = Filters {
        search_query: "   ".into(),
        ..Filters::default()
    };
    assert_eq!(apply_filters(&graph(), &filters, |_| Some(0)), graph());
}

#[test]
fn a_focused_community_keeps_only_its_nodes() {
    let filters = Filters {
        focused_community: Some(1),
        ..Filters::default()
    };
    let filtered = apply_filters(&graph(), &filters, |id| {
        if id == "b" {
            Some(1)
        } else {
            Some(0)
        }
    });
    assert_eq!(ids(&filtered), vec!["b"]);
    // Every link to a dropped node goes too.
    assert!(filtered.links.is_empty());
    // A node with no community never matches.
    let filtered = apply_filters(&graph(), &filters, |_| None);
    assert!(filtered.nodes.is_empty());
}

#[test]
fn min_degree_drops_low_degree_nodes_and_their_links() {
    let filters = Filters {
        min_degree: 2,
        ..Filters::default()
    };
    let filtered = apply_filters(&graph(), &filters, |_| Some(0));
    assert_eq!(ids(&filtered), vec!["a"]);
    assert!(filtered.links.is_empty());
    // Zero is the same as no filter.
    let filters = Filters {
        min_degree: 0,
        ..Filters::default()
    };
    assert_eq!(apply_filters(&graph(), &filters, |_| Some(0)), graph());
}

#[test]
fn a_search_expands_one_hop() {
    let filters = Filters {
        search_query: "ada".into(),
        ..Filters::default()
    };
    let filtered = apply_filters(&graph(), &filters, |_| Some(0));
    // The reference implementation grows one `Set` while it walks the link
    // list, so a hop added early makes the next link reachable too: Ada
    // matches, Bo joins via a-b, then Cy joins via b-c. Reproducing that is
    // the point of this port, so the whole triangle survives.
    assert_eq!(ids(&filtered), vec!["a", "b", "c"]);
    assert_eq!(filtered.links, graph().links);
}

#[test]
fn a_search_matches_ids_and_is_case_insensitive() {
    let filters = Filters {
        search_query: "  B  ".into(),
        ..Filters::default()
    };
    let filtered = apply_filters(&graph(), &filters, |_| Some(0));
    // "b" matches the id, so Bo and both her neighbours stay.
    assert_eq!(ids(&filtered), vec!["a", "b", "c"]);

    let by_label = Filters {
        search_query: "CY".into(),
        ..Filters::default()
    };
    assert_eq!(ids(&apply_filters(&graph(), &by_label, |_| Some(0))), vec!["b", "c"]);
}

#[test]
fn a_search_with_no_match_empties_the_graph() {
    let filters = Filters {
        search_query: "zzz".into(),
        ..Filters::default()
    };
    let filtered = apply_filters(&graph(), &filters, |_| Some(0));
    assert!(filtered.nodes.is_empty());
    assert!(filtered.links.is_empty());
}

#[test]
fn the_neighbourhood_expands_from_the_already_filtered_nodes() {
    // Min degree 1 removes Cy first, so Bo's search cannot reach her.
    let filters = Filters {
        min_degree: 1,
        search_query: "bo".into(),
        ..Filters::default()
    };
    let filtered = apply_filters(&graph(), &filters, |_| Some(0));
    assert_eq!(ids(&filtered), vec!["a", "b"]);
}

#[test]
fn isolated_and_unavailable_counts() {
    let mut opted_out = node("d", "Dee", 0);
    opted_out.opted_out = true;
    let mut never_fetched = node("e", "Eve", 0);
    never_fetched.last_fetched_at = None;
    let with_isolated = Graph {
        nodes: vec![
            node("a", "Ada", 2),
            node("c", "Cy", 0),
            opted_out,
            never_fetched,
        ],
        links: Vec::new(),
    };
    assert_eq!(
        count_isolated(&with_isolated),
        Isolated {
            no_connections: 1,
            unavailable: 2
        }
    );
    assert_eq!(count_unavailable(&with_isolated), 2);
    assert_eq!(count_isolated(&Graph::default()), Isolated::default());
    assert_eq!(count_unavailable(&Graph::default()), 0);
    // A node with connections is never isolated, however unavailable.
    let mut connected_opted_out = node("f", "Fay", 1);
    connected_opted_out.opted_out = true;
    let graph = Graph {
        nodes: vec![connected_opted_out],
        links: Vec::new(),
    };
    assert_eq!(count_isolated(&graph), Isolated::default());
    assert_eq!(count_unavailable(&graph), 1);
}

#[test]
fn the_layout_defaults_and_limits_are_the_web_values() {
    let layout = Layout::default();
    assert_eq!(layout.layout_iterations, 800.0);
    assert_eq!(layout.layout_spacing, 60.0);
    assert_eq!(layout.edge_curvature, 0.1);
    assert_eq!(layout.community_separation, 0.5);
    assert_eq!(LAYOUT_LIMITS[0], ("layoutIterations", 300.0, 1500.0));
    assert_eq!(LAYOUT_LIMITS[2], ("edgeCurvature", 0.0, 0.2));
    assert_eq!(layout.get("nope"), None);
}

#[test]
fn clamping_falls_back_on_non_numbers() {
    assert_eq!(clamp_number(Some(1000.0), 0.0, 20.0, 5.0), 20.0);
    assert_eq!(clamp_number(Some(-5.0), 0.0, 20.0, 5.0), 0.0);
    assert_eq!(clamp_number(Some(7.0), 0.0, 20.0, 5.0), 7.0);
    assert_eq!(clamp_number(None, 0.0, 20.0, 5.0), 5.0);
    assert_eq!(clamp_number(Some(f64::NAN), 0.0, 20.0, 5.0), 5.0);
    assert_eq!(clamp_number(Some(f64::INFINITY), 0.0, 20.0, 5.0), 5.0);
}

#[test]
fn setting_a_layout_field_clamps_it() {
    let mut layout = Layout::default();
    layout.set("layoutIterations", 5000.0);
    assert_eq!(layout.layout_iterations, 1500.0);
    layout.set("edgeCurvature", -1.0);
    assert_eq!(layout.edge_curvature, 0.0);
    layout.set("communitySeparation", f64::NAN);
    // The current value is the fallback, so NaN leaves it unchanged.
    assert_eq!(layout.community_separation, 0.5);
    // An unknown key changes nothing.
    let before = layout;
    layout.set("nope", 1.0);
    assert_eq!(layout, before);
}

#[test]
fn friend_ids_normalise_and_validate() {
    assert_eq!(normalize_friend_id(Some(&json!(" usr_1 "))), "usr_1");
    assert_eq!(normalize_friend_id(Some(&json!(42))), "42");
    assert_eq!(normalize_friend_id(Some(&json!(null))), "");
    assert_eq!(normalize_friend_id(None), "");
    assert!(is_valid_friend_id(Some(&json!("usr_1"))));
    assert!(!is_valid_friend_id(Some(&json!(""))));
    assert!(!is_valid_friend_id(Some(&json!("   "))));
    assert!(!is_valid_friend_id(None));
    // The sentinel id is never valid.
    assert!(!is_valid_friend_id(Some(&json!(EMPTY_USER_ID))));
    assert!(!is_valid_friend_id(Some(&json!(format!("  {EMPTY_USER_ID}  ")))));
}

#[test]
fn excluded_ids_drop_invalid_entries() {
    let value = json!(["usr_1", "", "  ", EMPTY_USER_ID, 42, null]);
    assert_eq!(
        normalize_excluded(Some(&value)),
        vec!["usr_1".to_owned(), "42".to_owned()]
    );
    assert!(normalize_excluded(Some(&json!("usr_1"))).is_empty());
    assert!(normalize_excluded(None).is_empty());
    assert!(normalize_excluded(Some(&json!([]))).is_empty());
}
