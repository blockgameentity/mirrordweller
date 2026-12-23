//! Unopened bundles, for the dot in the navigation: asked for a minute after
//! sign-in, then every three hours, and seen once the inventory is shown.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use super::load::{body, input};
use super::model::text_at;
use crate::backend::Host;
use crate::state::{Route, State};

const IGNORED_TEMPLATE: &str = "invt_08e50f24-8807-4ec2-a0f9-9e008371280b";
const FIRST_CHECK: Duration = Duration::from_secs(60);
const INTERVAL: Duration = Duration::from_secs(3 * 60 * 60);

#[derive(Debug, Clone, Default)]
pub struct Bundles {
    /// The account the ids belong to.
    owner: String,
    ids: Vec<String>,
    seen: Vec<String>,
    /// The running watch; raising it ends the older ones.
    watch: Arc<AtomicU64>,
}

impl Bundles {
    fn unseen(&self) -> bool {
        self.ids.iter().any(|id| !self.seen.contains(id))
    }

    fn set(&mut self, ids: Vec<String>) {
        self.seen.retain(|id| ids.contains(id));
        self.ids = ids;
    }

    fn mark_seen(&mut self) {
        self.seen.clone_from(&self.ids);
    }
}

/// Whether the signed-in account has a bundle it has not looked at.
pub fn unseen_bundles(s: &State) -> bool {
    let bundles = &s.features.gallery.bundles;
    bundles.owner == s.store.me() && bundles.unseen()
}

/// The inventory is on screen.
pub fn mark_seen(s: &mut State) {
    s.features.gallery.bundles.mark_seen();
}

/// The bundle ids in VRChat's answer.
fn ids(answer: &Value) -> Vec<String> {
    let rows = answer["data"].as_array();
    rows.into_iter()
        .flatten()
        .filter(|item| text_at(item, "/templateId") != IGNORED_TEMPLATE)
        .map(|item| text_at(item, "/id").to_owned())
        .filter(|id| !id.is_empty())
        .collect()
}

async fn fetch(host: &Host) -> Result<Vec<String>, String> {
    let params = input(json!({"n": 100, "offset": 0, "types": "bundle", "order": "newest"}))?;
    body(host.vrchat_remote().inventory_items(params).await).map(|answer| ids(&answer))
}

fn land(s: &mut State, owner: &str, found: Vec<String>) {
    if s.store.me() != owner {
        return;
    }
    let shown = s.route == Route::Inventory;
    let bundles = &mut s.features.gallery.bundles;
    bundles.set(found);
    if shown {
        bundles.mark_seen();
    }
}

/// Reads the bundles once, as after opening one.
pub fn refresh(s: &mut State) {
    let owner = s.store.me().to_owned();
    if owner.is_empty() {
        return;
    }
    s.backend.call(
        "app__vrchat_media_inventory_items_get",
        |host| async move { fetch(&host).await },
        move |s, result: Result<Vec<String>, String>, _tx| {
            if let Ok(found) = result {
                land(s, &owner, found);
            }
        },
    );
}

/// Keeps one watch running for whoever is signed in.
pub fn follow(s: &mut State) {
    let owner = s.store.me().to_owned();
    if s.features.gallery.bundles.owner == owner {
        return;
    }
    let watch = Arc::clone(&s.features.gallery.bundles.watch);
    let generation = watch.fetch_add(1, Ordering::Relaxed) + 1;
    s.features.gallery.bundles = Bundles { owner: owner.clone(), watch: Arc::clone(&watch), ..Bundles::default() };
    if owner.is_empty() {
        return;
    }
    s.backend.call(
        "app__vrchat_media_inventory_items_get",
        move |host| async move {
            let current = || watch.load(Ordering::Relaxed) == generation;
            tokio::time::sleep(FIRST_CHECK).await;
            while current() {
                if let Ok(found) = fetch(&host).await {
                    let owner = owner.clone();
                    host.app().update(move |s, _tx| land(s, &owner, found));
                }
                tokio::time::sleep(INTERVAL).await;
            }
            Ok::<_, String>(())
        },
        |_s, _result, _tx| {},
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_bundle_is_unseen_until_the_inventory_is_shown() {
        let mut bundles = Bundles::default();
        bundles.set(ids(&json!({"data": [
            {"id": "inv_a"},
            {"id": "inv_b", "templateId": IGNORED_TEMPLATE},
        ]})));
        assert!(bundles.unseen());
        bundles.mark_seen();
        assert!(!bundles.unseen());
        bundles.set(vec!["inv_a".into(), "inv_c".into()]);
        assert!(bundles.unseen());
    }
}
