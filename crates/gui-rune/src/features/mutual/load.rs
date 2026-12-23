//! Settings, the cached snapshot and laying the graph out.

use std::sync::Arc;

use serde_json::Value;
use vrcx_0_contracts::mutual_graph::MutualGraphSnapshotOutput;

use super::model::{self, Scene};
use crate::backend::Host;
use crate::mutual::{apply_filters, normalize_excluded, Layout};
use crate::state::State;

pub(super) const EXCLUDED_KEY: &str = "VRCX_MutualGraphExcludedFriends";
const KEYS: [(&str, &str); 4] = [
    ("layoutIterations", "VRCX_0_MutualGraphLayoutIterations"),
    ("layoutSpacing", "VRCX_0_MutualGraphLayoutSpacing"),
    ("edgeCurvature", "VRCX_0_MutualGraphEdgeCurvature"),
    ("communitySeparation", "VRCX_0_MutualGraphCommunitySeparation"),
];

/// The stored layout settings and hidden people.
pub(super) fn read_prefs(host: &Host) -> (Layout, Vec<String>) {
    let mut settings = Layout::default();
    for (name, key) in KEYS {
        let value = host.storage_get(key).and_then(|v| v.parse::<f64>().ok());
        if let Some(value) = value {
            settings.set(name, value);
        }
    }
    let excluded = host
        .storage_get(EXCLUDED_KEY)
        .and_then(|v| serde_json::from_str::<Value>(&v).ok());
    (settings, normalize_excluded(excluded.as_ref()))
}

pub(super) fn enter(s: &mut State) {
    let owner = s.store.me().to_owned();
    if owner.is_empty() {
        return;
    }
    s.features.mutual.owner = owner;
    if !s.features.mutual.prefs_loaded {
        s.backend.blocking(
            "storage_get",
            |host| Ok::<_, String>(read_prefs(host)),
            |s, result, _| {
                if let Ok((settings, excluded)) = result {
                    s.features.mutual.settings = settings;
                    s.features.mutual.excluded = excluded;
                }
                s.features.mutual.prefs_loaded = true;
                // The snapshot may have arrived first.
                if s.features.mutual.snapshot.is_some() {
                    lay_out(s);
                }
            },
        );
    }
    if s.features.mutual.snapshot.is_none() && !s.features.mutual.loading {
        reload(s);
    } else if names_are_stale(s) {
        lay_out(s);
    }
}

/// The friend list arrived after the graph was drawn with bare ids.
pub(super) fn names_are_stale(s: &State) -> bool {
    !s.features.mutual.laying_out
        && s.features
            .mutual
            .scene
            .graph
            .nodes
            .iter()
            .any(|node| node.label == node.id && name_of(s, &node.id).is_some())
}

pub(super) fn reload(s: &mut State) {
    let owner = s.features.mutual.owner.clone();
    if owner.is_empty() {
        return;
    }
    let slice = &mut s.features.mutual;
    slice.generation += 1;
    let generation = slice.generation;
    slice.loading = true;
    slice.error.clear();
    s.backend.blocking(
        "mutual_graph_snapshot_get",
        move |host| host.local_data().mutual_graph_snapshot_get(owner),
        move |s, result, _| {
            if generation != s.features.mutual.generation {
                return;
            }
            s.features.mutual.loading = false;
            match result {
                Ok(snapshot) => land(s, snapshot),
                Err(error) => s.features.mutual.error = error,
            }
        },
    );
}

fn land(s: &mut State, snapshot: MutualGraphSnapshotOutput) {
    s.features.mutual.snapshot = Some(Arc::new(snapshot));
    if s.features.mutual.prefs_loaded {
        lay_out(s);
    }
}

fn name_of(s: &State, id: &str) -> Option<String> {
    let friend = s.store.roster.friends.get(id)?;
    (!friend.name.is_empty()).then(|| friend.name.clone())
}

/// The graph for the current snapshot and exclusions, not yet placed.
fn graph(s: &State) -> Option<crate::mutual::Graph> {
    let snapshot = s.features.mutual.snapshot.as_ref()?;
    Some(model::build(snapshot, |id| name_of(s, id), &s.features.mutual.excluded))
}

/// Builds the scene off the UI thread.
pub(super) fn lay_out(s: &mut State) {
    let Some(graph) = graph(s) else { return };
    let slice = &mut s.features.mutual;
    slice.layout_generation += 1;
    let generation = slice.layout_generation;
    slice.laying_out = true;
    let settings = slice.settings;
    s.backend.blocking(
        "mutual_graph_layout",
        move |_| Ok::<_, String>(Scene::new(graph, &settings)),
        move |s, result, tx| {
            if generation != s.features.mutual.layout_generation {
                return;
            }
            s.features.mutual.laying_out = false;
            if let Ok(scene) = result {
                place(s, scene);
                s.features.mutual.zoom.0.fit(tx);
                pictures(s);
            }
        },
    );
}

/// Takes a finished scene into use.
pub(super) fn place(s: &mut State, scene: Scene) {
    let slice = &mut s.features.mutual;
    slice.scene = Arc::new(scene);
    slice.selected = slice.selected.take().filter(|id| slice.scene.index.contains_key(id));
    slice.hovered = None;
    reposition(s);
}

/// Places again without running the layout: separation and spacing only.
pub(super) fn reposition(s: &mut State) {
    let slice = &mut s.features.mutual;
    let (at, size) = slice.scene.positions(&slice.settings);
    slice.at = Arc::new(at);
    slice.size = size;
    slice.filters.focused_community = slice
        .filters
        .focused_community
        .filter(|c| *c < slice.scene.communities.len());
    refilter(s);
}

pub(super) fn refilter(s: &mut State) {
    let slice = &mut s.features.mutual;
    let scene = &slice.scene;
    let kept = apply_filters(&scene.graph, &slice.filters, |id| {
        scene.index.get(id).map(|i| scene.community_of[*i])
    });
    let mut shown = vec![false; scene.graph.nodes.len()];
    for node in &kept.nodes {
        if let Some(i) = scene.index.get(&node.id) {
            shown[*i] = true;
        }
    }
    let visible = |id: &String| scene.index.get(id).is_some_and(|i| shown[*i]);
    slice.selected = slice.selected.take().filter(|id| visible(id));
    slice.shown = Arc::new(shown);
    slice.revision += 1;
}

/// Saves one layout setting.
pub(super) fn save_setting(s: &State, name: &str) {
    let Some(value) = s.features.mutual.settings.get(name) else { return };
    let Some((_, key)) = KEYS.iter().find(|(n, _)| *n == name) else { return };
    store(s, key, value.to_string());
}

pub(super) fn save_excluded(s: &State) {
    match serde_json::to_string(&s.features.mutual.excluded) {
        Ok(value) => store(s, EXCLUDED_KEY, value),
        Err(error) => tracing::warn!(%error, "could not encode the hidden friends"),
    }
}

fn store(s: &State, key: &'static str, value: String) {
    s.backend.blocking(
        "storage_set",
        move |host| {
            host.storage_set(key.to_owned(), value);
            host.storage_flush()
        },
        |s, result, _| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

/// Pictures of the people the roster does not have, asked for when they show.
pub(super) fn pictures(s: &mut State) {
    let slice = &s.features.mutual;
    let Some(focus) = slice.selected.as_ref().or(slice.hovered.as_ref()) else { return };
    let Some(&i) = slice.scene.index.get(focus) else { return };
    let wanted: Vec<String> = std::iter::once(i)
        .chain(slice.scene.neighbors[i].iter().copied())
        .map(|n| slice.scene.graph.nodes[n].id.clone())
        .filter(|id| !s.store.roster.friends.contains_key(id))
        .filter(|id| !slice.pictures.contains_key(id))
        .take(24)
        .collect();
    for id in wanted {
        // Marks it as asked, so a failure is not retried on every hover.
        s.features.mutual.pictures.insert(id.clone(), String::new());
        let user = id.clone();
        s.backend.call(
            "get_user_via_cache",
            move |host| async move { host.get_user_via_cache(user, false, false, None).await },
            move |s, result, _| {
                let Ok(response) = result else { return };
                let Ok(value) = serde_json::from_str::<Value>(&response.data) else { return };
                let url = ["iconUrl", "userIcon", "profilePicOverrideThumbnail", "currentAvatarThumbnailImageUrl"]
                    .iter()
                    .filter_map(|key| value[*key].as_str())
                    .find(|url| !url.is_empty());
                if let Some(url) = url {
                    s.features.mutual.pictures.insert(id, url.to_owned());
                    s.features.mutual.revision += 1;
                }
            },
        );
    }
}
