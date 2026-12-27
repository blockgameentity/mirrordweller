//! My instance: the live table of the players in it.

mod circles;
mod counting;
mod demo;
mod demo_looks;
mod groups;
mod header;
mod layout;
pub mod load;
mod model;
mod mutual;
mod phone;
mod preview;
mod rows;
mod table;
#[cfg(test)]
mod tests;
pub mod view;

pub use demo::demo;
pub use table::open;

use crate::features::people::colour;

/// Asking about strangers is running, so the mutual graph must not fetch.
pub fn room_scan_running(s: &App) -> bool {
    s.features.now.players.scan.running()
}


use std::collections::{HashMap, HashSet};

use rune::TextEdit;
use serde_json::Value;

use crate::playerlist::Scope;
use crate::state::State as App;
use crate::store::Load;

/// How the names and ranks are coloured, as set in Appearance.
#[derive(Debug, Clone, Default)]
pub struct Colours {
    pub random: bool,
    pub style: String,
    pub trust: Option<Value>,
}

#[derive(Debug, Clone, Default)]
pub struct State {
    /// The instance everything below is about.
    pub location: String,
    pub context: model::Context,
    pub players: Vec<model::Source>,
    pub load: Load,
    pub profiles: HashMap<String, Value>,
    pub asked: HashSet<String>,
    pub counting: bool,
    /// The links friends have in their bio, as last seen: a user lookup has none.
    pub links: HashMap<String, Vec<String>>,
    pub moderation: HashMap<String, model::Moderation>,
    pub colours: Colours,
    pub scope: Option<Scope>,
    pub query: TextEdit,
    pub layout: layout::Keep,
    pub groups: groups::Roles,
    pub scan: mutual::Scan,
    pub preview: Option<String>,
    pub zoom: preview::Zoom,
}

/// A new instance: nothing typed or looked up for the last one carries over.
pub fn left_instance(s: &mut App) {
    let players = &mut s.features.now.players;
    players.location.clear();
    players.context = model::Context::default();
    players.players.clear();
    players.load = Load::Idle;
    players.scope = None;
    players.query = TextEdit::default();
    players.groups.selected.clear();
    players.scan = mutual::Scan::default();
    players.preview = None;
}
