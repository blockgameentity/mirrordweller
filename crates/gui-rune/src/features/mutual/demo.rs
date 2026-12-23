//! Three hundred made-up friends in a few circles, so an offline snapshot
//! shows the graph at a real size.

use std::sync::Arc;

use rune::{el, El};
use rune_kit::{Dialog, Kit};

use vrcx_0_contracts::mutual_graph::{
    MutualGraphLinkOutput, MutualGraphMetaOutput, MutualGraphSnapshotOutput,
};

use super::{load, model};
use crate::state::State;

const SIZES: [usize; 8] = [80, 62, 48, 36, 28, 20, 12, 6];
const FIRST: [&str; 20] = [
    "Miru", "Kestrel", "Oda", "Nim", "Tavi", "Juno", "Pip", "Sable", "Rook", "Wren", "Ash",
    "Lumi", "Fen", "Quill", "Echo", "Vesper", "Moss", "Kite", "Orin", "Zia",
];
const SECOND: [&str; 16] = [
    "", "_vr", " the Fox", "chan", " 2", "boo", "_x", " Sky", "tail", " Byte", "paw", "_88",
    " Nova", "leaf", "bit", " Moon",
];

/// A small repeatable random number.
fn next(seed: &mut u64) -> usize {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 8) as usize
}

pub(super) fn snapshot(ids: &[String]) -> MutualGraphSnapshotOutput {
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut links = Vec::new();
    let mut start = 0;
    // The last few stay alone, as some friends always do.
    let joined = ids.len().saturating_sub(8);
    for size in SIZES {
        let end = (start + size).min(joined);
        for i in start + 1..end {
            for _ in 0..1 + next(&mut seed) % 6 {
                // Early members are the popular ones.
                let j = start + (next(&mut seed) % (i - start)).min(next(&mut seed) % (i - start));
                links.push((i, j));
            }
        }
        start = end;
    }
    for _ in 0..ids.len() / 6 {
        links.push((next(&mut seed) % joined.max(1), next(&mut seed) % joined.max(1)));
    }
    MutualGraphSnapshotOutput {
        friend_ids: ids.to_vec(),
        links: links
            .into_iter()
            .map(|(a, b)| MutualGraphLinkOutput {
                friend_id: ids[a].clone(),
                mutual_id: ids[b].clone(),
            })
            .collect(),
        meta: ids
            .iter()
            .enumerate()
            .filter(|(i, _)| i % 23 != 7)
            .map(|(i, id)| MutualGraphMetaOutput {
                friend_id: id.clone(),
                last_fetched_at: "2026-12-20T18:30:00Z".to_owned(),
                opted_out: i % 17 == 5,
                total_count: None,
            })
            .collect(),
    }
}

pub(super) fn name(index: usize) -> String {
    format!("{}{}", FIRST[index % FIRST.len()], SECOND[(index / FIRST.len()) % SECOND.len()])
}

pub fn demo(s: &mut State) {
    let mut ids: Vec<String> = s.store.roster.friends.keys().cloned().collect();
    ids.sort();
    let known = ids.len();
    ids.extend((known..300).map(|i| format!("usr_00000000-0000-4000-9000-{i:012}")));
    let snapshot = snapshot(&ids);
    let graph = model::build(
        &snapshot,
        |id| {
            let friend = s.store.roster.friends.get(id).map(|f| f.name.clone());
            friend.or_else(|| ids.iter().position(|other| other == id).map(name))
        },
        &[],
    );
    let me = s.store.me().to_owned();
    let slice = &mut s.features.mutual;
    slice.owner = me;
    slice.prefs_loaded = true;
    slice.snapshot = Some(Arc::new(snapshot));
    // Fewer passes than the default keeps building the demo quick.
    let settings = crate::mutual::Layout { layout_iterations: 300.0, ..slice.settings };
    load::place(s, model::Scene::new(graph, &settings));
}

/// The graph of one friend, shown in a dialog of its own: the
/// `demo-mutual-person` scene.
pub fn demo_person(s: &mut State) {
    let linked = s.features.mutual.scene.neighbors.first().cloned().unwrap_or_default();
    show_person(s, &linked);
}

/// The same with `count` mutual friends, as narrow as the profile dock: the
/// `demo-mutual-dock-*` scenes.
pub fn demo_dock(s: &mut State, count: usize) {
    let many: Vec<usize> = (1..s.features.mutual.scene.graph.nodes.len()).take(count).collect();
    s.features.mutual.preview_docked = true;
    show_person(s, &many);
}

fn show_person(s: &mut State, mutual: &[usize]) {
    let scene = s.features.mutual.scene.clone();
    let person = |i: usize| super::PersonMutual {
        id: scene.graph.nodes[i].id.clone(),
        name: scene.graph.nodes[i].label.clone(),
        image_url: String::new(),
    };
    if scene.graph.nodes.is_empty() {
        return;
    }
    let centre = person(0);
    let mutual: Vec<_> = mutual.iter().map(|i| person(*i)).collect();
    s.features.mutual.preview_person = Some(centre.id.clone());
    super::person_prepare(s, centre, &mutual);
}

pub(super) fn preview(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(id) = &s.features.mutual.preview_person else { return };
    // The dock gives the graph about 292 by 360 points.
    let (width, height) =
        if s.features.mutual.preview_docked { (324.0, 360.0) } else { (640.0, 400.0) };
    Dialog::new("mutual-person-preview", crate::i18n::t("ui.mutual.graph", "Mutual friends graph"))
        .open(true)
        .width(width)
        .fit()
        .child(el().w_full().px(16.0).pb(16.0).child(super::person_view(s, k, id, height)))
        .on_close(|s: &mut State| s.features.mutual.preview_person = None)
        .build(k, layer);
}
