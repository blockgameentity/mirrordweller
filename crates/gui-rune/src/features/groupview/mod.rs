//! A group, in the dock or as a full page: who it is, what it posts and plans,
//! its members, pictures, rooms and shop.

mod actions;
mod api;
mod editor;
mod event_form;
mod event_form_view;
mod event_model;
pub(crate) mod events;
pub(crate) mod events_model;
mod events_view;
mod gallery;
mod gallery_view;
mod head;
mod image_field;
mod info;
mod instance_actions;
mod instances;
mod instances_model;
mod load;
mod members;
mod members_view;
mod menu;
mod model;
mod post_form;
mod posts;
mod profile_form;
mod roles;
mod roles_model;
mod roles_view;
mod store_tab;
mod translate;
mod widgets;
mod visits;
mod strip;
mod rooms_view;
mod demo;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use rune::{El, Tx, col};
use rune_kit::Kit;
use serde_json::Value;

use super::Feature;
use crate::entitydialog::Kind;
use crate::state::State;
use crate::store::Load;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Info,
    Instances,
    Events,
    Posts,
    Members,
    Gallery,
    Store,
    Json,
}

/// What this feature remembers. Everything but the chosen tab, the rooms and
/// the saved collections belongs to the group on screen and goes with it.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    pub id: String,
    /// Bumped per group shown, so late answers for another one are dropped.
    pub generation: u64,
    pub profile: Value,
    pub load: Load,
    pub tab: Tab,
    /// Keys of texts, series and member buckets the user opened.
    pub expanded: BTreeSet<String>,
    pub posts: posts::Posts,
    pub events: events::Events,
    pub members: members::Members,
    pub gallery: gallery::Gallery,
    pub roles: roles::Roles,
    pub instances: instances::Instances,
    pub store: store_tab::Store,
    pub collections: Vec<menu::Collection>,
    pub owner_name: String,
    /// Authors and editors looked up by id; empty while asked, or unknown.
    pub names: std::collections::HashMap<String, String>,
    pub visits: Vec<visits::Visit>,
    /// How wide the tab line was drawn.
    pub strip_width: f32,
    /// The dialog this feature has open, and what is typed into it.
    pub dialog: Option<editor::Open>,
    pub forms: editor::Forms,
    /// When this was asked for, and the groups shown before.
    pub read: Option<std::time::Instant>,
    pub kept: crate::store::Shelf<Slice>,
}

impl Slice {
    #[must_use]
    pub fn is(&self, id: &str, generation: u64) -> bool {
        self.id == id && self.generation == generation
    }
}

pub use demo::demo;

pub static FEATURE: Feature = Feature {
    detail,
    overlays: editor::overlays,
    inspected,
    on_event: instances::on_event,
    ..Feature::named("groupview")
};

fn shown(s: &State) -> Option<&str> {
    s.dialog.active.as_ref().filter(|it| it.kind == Kind::Group).map(|it| it.entity_id.as_str())
}

fn inspected(s: &mut State, tx: &mut Tx) {
    let Some(id) = shown(s).map(str::to_owned) else {
        return;
    };
    load::open(s, &id, tx);
}

fn detail(s: &State, k: &Kit, layer: &mut Vec<El>, wide: bool) -> Option<El> {
    let id = shown(s)?;
    let gv = &s.features.groupview;
    let pad = if wide { 20.0 } else { 12.0 };
    let body = col().key("group-view").w_full().h_full().min_h(0.0);
    if gv.id != id || gv.load != Load::Ready {
        let load = if gv.id == id { gv.load.clone() } else { Load::Loading };
        return Some(body.children(crate::ui::loading(k, &load, load::reload)));
    }
    let content = match gv.tab {
        Tab::Info => info::view(s, k, layer, pad),
        Tab::Instances => instances::view(s, k, layer, pad),
        Tab::Events => events_view::view(s, k, layer, pad),
        Tab::Posts => posts::view(s, k, pad),
        Tab::Members => members_view::view(s, k, layer, pad),
        Tab::Gallery => gallery_view::view(s, k, pad),
        Tab::Store => store_tab::view(s, k, pad),
        Tab::Json => info::json(s, k, pad),
    };
    let page = col()
        .key("group-page")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        .child(head::view(s, k, layer, wide, pad))
        .child(strip::build(s, k, layer, wide, pad))
        .child(content.w_full());
    Some(body.child(page))
}
