//! Made-up cosmetics, arrivals and friend circles, so that they can be looked
//! at offline. Pictures are drawn here, not fetched.

use std::collections::HashMap;

use serde_json::json;
use vrcx_0_contracts::mutual_graph::{MutualGraphLinkOutput, MutualGraphSnapshotOutput};

use super::circles::Circles;
use super::mutual::{Node, Person};
use crate::features::now::info::Lookup;
use crate::state::State;

const FRAME: &str = "demo://frame";
const WORLD: &str = "demo://world";

fn pixels(width: u32, height: u32, colour: impl Fn(f32, f32) -> [u8; 4]) -> rune::Pixels {
    let data = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x as f32 / width as f32, y as f32 / height as f32)))
        .flat_map(|(x, y)| colour(x, y))
        .collect();
    let picture = rune::Pixels::new();
    picture.set(width, height, data);
    picture
}

/// A gold ring, clear inside and out.
fn ring(x: f32, y: f32) -> [u8; 4] {
    let distance = (x - 0.5).hypot(y - 0.5);
    let alpha = if (0.36..0.48).contains(&distance) { 255 } else { 0 };
    [255, (170.0 + y * 60.0) as u8, 60, alpha]
}

fn dress(s: &mut State) {
    let now = &mut s.features.now;
    now.prefs.people_cosmetics = [true, true];
    now.prefs.worlds_cosmetics = [true, true];
    let art = &mut now.decorations;
    art.local.insert(FRAME.into(), pixels(128, 128, ring));
    let sky = |x: f32, y: f32| [(40.0 + x * 160.0) as u8, (60.0 + y * 120.0) as u8, 180, 255];
    art.local.insert(WORLD.into(), pixels(320, 240, sky));
    let frame = json!({ "metadata": { "assets": [{ "type": "base", "url": FRAME }] } });
    art.templates.insert("demo-frame".into(), frame);
    let plate = json!({ "metadata": { "gradientStart": "#7a5cff", "gradientEnd": "#ff5fa8" } });
    art.templates.insert("demo-plate".into(), plate);
    for lookup in now.info.worlds.values_mut() {
        if let Lookup::Ready(world) = lookup {
            world.thumbnail = WORLD.into();
            world.image = WORLD.into();
        }
    }
}

fn friend_id(s: &State, name: &str) -> Option<String> {
    s.store.roster.friends.values().find(|friend| friend.name == name).map(|friend| friend.id.clone())
}

/// Two circles of friends, and strangers who share some of them.
fn circles(s: &mut State) {
    let groups = [["Kestrel", "Miru", "Oda"], ["Nim", "Tavi", "Juno"]];
    let mut links = Vec::new();
    let mut graph: HashMap<String, Node> = HashMap::new();
    for group in groups {
        let ids: Vec<String> = group.iter().filter_map(|name| friend_id(s, name)).collect();
        for id in &ids {
            let mutuals: Vec<String> = ids.iter().filter(|other| *other != id).cloned().collect();
            links.extend(mutuals.iter().map(|other| MutualGraphLinkOutput {
                friend_id: id.clone(),
                mutual_id: other.clone(),
            }));
            let node = Node { fetched: true, opted_out: false, count: mutuals.len(), mutuals };
            graph.insert(id.clone(), node);
        }
    }
    let mut friend_ids: Vec<String> = graph.keys().cloned().collect();
    friend_ids.sort();
    let snapshot = MutualGraphSnapshotOutput { friend_ids, links, meta: Vec::new() };
    let names = |id: &str| s.store.roster.friends.get(id).map(|friend| friend.name.clone());
    let found = Circles::new(&snapshot, names, &[]);
    let person = |name: &str| friend_id(s, name).map(|id| Person { id, name: name.into(), image: String::new() });
    let shared: [(&str, &[&str]); 4] = [
        ("Marlow", &["Kestrel", "Miru"]),
        ("Quillon", &["Oda", "Miru", "Kestrel"]),
        ("Ember Vale", &["Nim", "Tavi"]),
        ("Rin", &["Juno", "Nim"]),
    ];
    let results: Vec<(String, Vec<Person>)> = shared
        .into_iter()
        .filter_map(|(stranger, names)| {
            let source = s.features.now.players.players.iter().find(|p| p.name == stranger)?;
            Some((source.user_id.clone(), names.iter().filter_map(|name| person(name)).collect()))
        })
        .collect();
    let scan = &mut s.features.now.players.scan;
    scan.shown = true;
    scan.completed = true;
    scan.graph_loaded = true;
    scan.graph = graph;
    scan.circles = found;
    scan.results = results.into_iter().map(|(id, list)| (id, Ok(list))).collect();
}

pub fn fill(s: &mut State) {
    dress(s);
    for (name, frame, plate) in [("Kestrel", true, true), ("Nim", true, true), ("Juno", true, true), ("Tavi", false, true)] {
        let Some(id) = friend_id(s, name) else { continue };
        if let Some(friend) = s.store.roster.friends.get_mut(&id) {
            if frame {
                std::sync::Arc::make_mut(&mut friend.extra).insert("iconFrame".into(), json!("demo-frame"));
            }
            if plate {
                std::sync::Arc::make_mut(&mut friend.extra).insert("nameplateEffect".into(), json!("demo-plate"));
            }
        }
    }
    if let Some(friend) = friend_id(s, "Tavi").and_then(|id| s.store.roster.friends.get_mut(&id)) {
        friend.leaving = true;
    }
    s.store.roster.touch();
    if let Some(id) = friend_id(s, "Nim") {
        s.features.now.decorations.recent.insert(id, 0);
    }
    circles(s);
}
