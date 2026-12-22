//! My instance: the live table of the players in it.

mod groups;
mod header;
mod layout;
pub mod load;
mod model;
mod mutual;
mod rows;
mod table;
#[cfg(test)]
mod tests;
pub mod view;

/// The web's `src/features/people/colour.rs`, which its feature keeps private.
#[path = "../../people/colour.rs"]
mod colour;

use std::collections::{HashMap, HashSet};

use rune::PointerPress;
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
    pub moderation: HashMap<String, model::Moderation>,
    pub colours: Colours,
    pub scope: Option<Scope>,
    pub query: TextEdit,
    pub layout: layout::Keep,
    pub menu: Option<(String, PointerPress)>,
    pub groups: groups::Roles,
    pub scan: mutual::Scan,
    pub description_open: bool,
    pub preview: Option<String>,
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
    players.description_open = false;
    players.preview = None;
}
