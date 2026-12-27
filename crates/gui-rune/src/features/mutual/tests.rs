use std::time::Instant;

use serde_json::json;

use super::canvas::{bend, labelled, shorten};
use super::communities::louvain;
use super::{demo, fetch, layout, load, model, settings};
use crate::mutual::Layout;

fn ids(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("usr_{i:04}")).collect()
}

#[test]
fn two_cliques_joined_once_are_two_circles() {
    let mut edges = Vec::new();
    for group in [0, 5] {
        for a in group..group + 5 {
            for b in a + 1..group + 5 {
                edges.push((a, b));
            }
        }
    }
    edges.push((4, 5));
    let of = louvain(11, &edges);
    assert!((0..5).all(|i| of[i] == of[0]));
    assert!((5..10).all(|i| of[i] == of[5]));
    assert_ne!(of[0], of[5]);
    assert_ne!(of[10], of[0]);
    assert_ne!(of[10], of[5]);
}

#[test]
fn the_graph_merges_mirrored_links_and_drops_hidden_people() {
    let ids = ids(4);
    let mut snapshot = demo::snapshot(&ids);
    snapshot.links.clear();
    for (a, b) in [(0, 1), (1, 0), (0, 0), (0, 2), (2, 3)] {
        snapshot.links.push(vrcx_0_contracts::mutual_graph::MutualGraphLinkOutput {
            friend_id: ids[a].clone(),
            mutual_id: ids[b].clone(),
        });
    }
    let graph = model::build(&snapshot, |_| None, &[ids[3].clone()]);
    assert_eq!(graph.nodes.len(), 3);
    assert_eq!(graph.links.len(), 2);
    assert_eq!(graph.nodes[0].id, ids[0]);
    assert_eq!(graph.nodes[0].degree, 2);
    let covered = model::coverage(&snapshot, ids.iter().map(String::as_str));
    assert_eq!(covered.friends, 4);
    assert_eq!(covered.fetched, 4);
}

#[test]
fn three_hundred_people_are_placed_apart_and_the_same_way_twice() {
    let ids = ids(300);
    let snapshot = demo::snapshot(&ids);
    let settings = Layout::default();
    let began = Instant::now();
    let scene = model::Scene::new(model::build(&snapshot, |_| None, &[]), &settings);
    let (at, size) = scene.positions(&settings);
    eprintln!(
        "layout of {} nodes, {} links: {:?}, canvas {size:?}",
        at.len(),
        scene.edges.len(),
        began.elapsed()
    );
    assert!(at.iter().all(|p| p[0].is_finite() && p[1].is_finite()));
    assert!(at.iter().all(|p| p[0] >= 0.0 && p[1] >= 0.0 && p[0] <= size[0] && p[1] <= size[1]));
    let crowded = (0..at.len())
        .flat_map(|a| (a + 1..at.len()).map(move |b| (a, b)))
        .filter(|&(a, b)| {
            (at[a][0] - at[b][0]).hypot(at[a][1] - at[b][1])
                < (scene.radius[a] + scene.radius[b]) * 0.8
        })
        .count();
    assert!(crowded < 3, "{crowded} pairs overlap");
    let again = layout::run(
        scene.graph.nodes.len(),
        &scene.edges,
        layout::Settings { iterations: 800.0, spacing: 60.0 },
    );
    assert_eq!(again, scene.placed);
}

#[test]
fn filters_hide_and_labels_do_not_pile_up() {
    let mut s = crate::state::State::default();
    crate::demo::fill(&mut s);
    let all = s.features.mutual.shown.iter().filter(|x| **x).count();
    assert_eq!(all, 300);
    s.features.mutual.filters.min_degree = 5;
    load::refilter(&mut s);
    let some = s.features.mutual.shown.iter().filter(|x| **x).count();
    assert!(some > 0 && some < all);
    s.features.mutual.filters = Default::default();
    s.features.mutual.filters.search_query = "no such person".to_owned();
    load::refilter(&mut s);
    assert!(!s.features.mutual.shown.iter().any(|x| *x));
    s.features.mutual.filters = Default::default();
    load::refilter(&mut s);
    let near = vec![false; 300];
    let far = labelled(&s.features.mutual, 0.3, None, &near).len();
    let close = labelled(&s.features.mutual, 2.0, None, &near).len();
    assert!(far < close, "{far} labels far out, {close} close in");
    assert!(!settings::options(&s, "miru").is_empty());
}

#[test]
fn a_filtered_graph_is_shown_close_up() {
    let mut s = crate::state::State::default();
    crate::demo::fill(&mut s);
    assert_eq!(load::shown_area(&s.features.mutual), None, "everyone: the whole graph");
    s.features.mutual.filters.focused_community = Some(0);
    load::refilter(&mut s);
    let slice = &s.features.mutual;
    let [x, y, width, height] = load::shown_area(slice).expect("a circle has an area");
    assert!(width * height < slice.size[0] * slice.size[1]);
    for (at, _) in slice.at.iter().zip(slice.shown.iter()).filter(|(_, shown)| **shown) {
        assert!(at[0] > x && at[0] < x + width && at[1] > y && at[1] < y + height);
    }
    s.features.mutual.filters.search_query = "no such person".to_owned();
    load::refilter(&mut s);
    assert_eq!(load::shown_area(&s.features.mutual), None);
}

#[test]
fn only_newer_fetch_events_of_this_account_count() {
    let mut s = crate::state::State::default();
    crate::demo::fill(&mut s);
    let me = s.store.me().to_owned();
    let event = |revision: u64, status: &str, done: u64, owner: &str| {
        json!({"runId": 1, "revision": revision, "status": status, "ownerUserId": owner,
               "processedFriends": done, "totalFriends": 10})
    };
    fetch::status(&mut s, &event(2, "running", 4, &me));
    fetch::status(&mut s, &event(1, "running", 1, &me));
    fetch::status(&mut s, &event(3, "running", 9, "usr_other"));
    assert!(s.features.mutual.progress.running());
    assert_eq!(s.features.mutual.progress.processed, 4);
    assert!((s.features.mutual.progress.fraction() - 0.4).abs() < 1e-6);
    fetch::status(&mut s, &event(4, "completed", 10, &me));
    assert!(!s.features.mutual.progress.running());
}

#[test]
fn curves_and_names() {
    assert_eq!(bend([0.0, 0.0], [10.0, 0.0], 0.0, 6).len(), 2);
    let arc = bend([0.0, 0.0], [10.0, 0.0], 0.1, 4);
    assert_eq!(arc.len(), 5);
    assert_eq!((arc[0], arc[4]), ([0.0, 0.0], [10.0, 0.0]));
    assert!(arc[2][1] > 0.0);
    assert_eq!(shorten("abcdefghijklmnopqrstuvwxyz").chars().count(), 20);
}

/// Prints what a frame costs with three hundred people: run with
/// `--nocapture` to read it. The bound is loose enough for a debug build.
#[test]
fn frames_with_three_hundred_people_stay_cheap() {
    let mut s = crate::state::State::default();
    crate::demo::fill(&mut s);
    let size = (1280.0, 800.0);
    let env = rune::Env::new(true, 1.0);
    let mut window = rune::Runtime::new(s, crate::view, size, env);
    window.frame(0.0);
    window.update(|s, tx| crate::shell::go(s, crate::Route::ChartsMutual, tx));
    window.frame(0.0);
    window.frame(1.0);
    let time = |window: &mut rune::Runtime<_>, change: &dyn Fn(&mut crate::state::State, &mut rune::Tx)| {
        let began = Instant::now();
        for step in 0..10 {
            window.update(|s, tx| change(s, tx));
            window.frame(2.0 + f64::from(step));
        }
        began.elapsed() / 10
    };
    let pan = time(&mut window, &|s, tx| {
        s.features.mutual.zoom.0.zoom_by(1.01, tx);
    });
    let hover = time(&mut window, &|s, _| {
        let next = if s.features.mutual.hovered.is_none() { Some(0) } else { None };
        s.features.mutual.hovered = next.map(|i: usize| s.features.mutual.scene.graph.nodes[i].id.clone());
    });
    eprintln!("frame with 300 nodes: zoom {pan:?}, hover change {hover:?}");
    assert!(pan.as_millis() < 250, "zoom frame {pan:?}");
    assert!(hover.as_millis() < 250, "hover frame {hover:?}");
}

#[test]
fn a_room_scan_holds_the_graph_fetch_back() {
    let mut s = crate::state::State::default();
    crate::demo::fill(&mut s);
    let scan = &mut s.features.now.players.scan;
    scan.queue = vec!["usr_stranger".to_owned()];
    fetch::start(&mut s);
    assert!(!s.features.mutual.progress.running());
    let told = crate::i18n::display("mutual_graph_hint.room_scan_running");
    assert!(format!("{:?}", s.ui.toasts).contains(&told));
    fetch::refresh_one(&mut s, "usr_one".to_owned());
    assert!(s.features.mutual.refreshing.is_none());
    s.features.now.players.scan.queue.clear();
    fetch::refresh_one(&mut s, "usr_one".to_owned());
    assert_eq!(s.features.mutual.refreshing.as_deref(), Some("usr_one"));
    fetch::start(&mut s);
    assert!(s.features.mutual.progress.running());
}

#[test]
fn a_person_graph_joins_them_to_every_mutual() {
    use super::{person_prepare, person_view, PersonMutual};
    let mut s = crate::state::State::default();
    crate::demo::fill(&mut s);
    let mutual: Vec<PersonMutual> = s.features.mutual.scene.graph.nodes[..12]
        .iter()
        .map(|n| PersonMutual { id: n.id.clone(), name: n.label.clone(), ..Default::default() })
        .collect();
    let them = PersonMutual { id: "usr_them".to_owned(), name: "Them".to_owned(), ..Default::default() };
    person_prepare(&mut s, them.clone(), &mutual);
    let built = s.features.mutual.person.built.clone().unwrap_or_default();
    assert_eq!(built.scene.graph.nodes.len(), 13);
    assert_eq!(built.scene.graph.nodes[0].id, "usr_them");
    assert_eq!(built.scene.neighbors[0].len(), 12);
    assert!(built.scene.communities.iter().filter(|c| c.named).count() <= 3);
    assert!(built.at.iter().all(|p| p[0].is_finite() && p[1].is_finite()));
    person_prepare(&mut s, them, &mutual);
    let again = s.features.mutual.person.built.clone().unwrap_or_default();
    assert!(std::sync::Arc::ptr_eq(&built, &again));
    let kit = crate::ui::kit(&s);
    let _ = person_view(&s, &kit, "usr_them", 320.0);
}

#[test]
fn a_name_that_would_cover_another_is_left_out() {
    use super::{person_labels, person_prepare, PersonMutual};
    let mut s = crate::state::State::default();
    let person = |id: &str| PersonMutual { id: id.to_owned(), ..Default::default() };
    let mutual = [person("usr_a"), person("usr_b"), person("usr_c")];
    person_prepare(&mut s, person("usr_them"), &mutual);
    let built = s.features.mutual.person.built.clone().unwrap_or_default();
    let scene = &built.scene;
    let apart = [[0.0, 0.0], [500.0, 0.0], [500.0, 2.0], [0.0, 500.0]];
    let written = |at: &[[f32; 2]], hovered| {
        let mut names = person_labels::written(scene, at, 1.0, hovered);
        names.sort_unstable();
        names
    };
    assert_eq!(written(&apart, None), [0, 1, 3]);
    // Everyone is linked to the person in the middle.
    assert_eq!(written(&apart, Some(0)), [0, 1, 3]);
    // Whoever the pointer is on and their neighbours are written regardless.
    assert_eq!(written(&apart, Some(2)), [0, 2]);
    let heaped = [[0.0; 2]; 4];
    assert_eq!(written(&heaped, None), [0]);
    assert_eq!(written(&heaped, Some(2)), [0, 2]);
}

#[test]
fn a_crowded_person_graph_has_no_covered_names() {
    use super::person_labels;
    let mut s = crate::state::State::default();
    crate::demo::fill(&mut s);
    super::demo_dock(&mut s, 150);
    let built = s.features.mutual.person.built.clone().unwrap_or_default();
    let scale = 276.0 / built.size[0].max(built.size[1]);
    let names = person_labels::written(&built.scene, &built.at, scale, None);
    assert!(names.contains(&0) && names.len() > 5 && names.len() < 151, "{}", names.len());
    for (n, &a) in names.iter().enumerate() {
        let a = person_labels::area(&built.scene, &built.at, scale, a);
        for &b in &names[n + 1..] {
            let b = person_labels::area(&built.scene, &built.at, scale, b);
            let covered = a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
            assert!(!covered, "{a:?} {b:?}");
        }
    }
}

#[test]
fn a_name_found_later_replaces_the_bare_id() {
    let ids = ids(3);
    let graph = model::build(&demo::snapshot(&ids), |_| None, &[]);
    let mut scene = model::Scene::new(graph, &Layout::default());
    let label = |scene: &model::Scene| scene.graph.nodes[scene.index[&ids[1]]].label.clone();
    assert_eq!(label(&scene), ids[1]);
    scene.name(&ids[1], "Ada");
    assert_eq!(label(&scene), "Ada");
    assert!(scene.communities.iter().all(|circle| circle.label != ids[1]));
}
