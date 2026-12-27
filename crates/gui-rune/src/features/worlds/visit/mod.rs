//! One visit looked into, and what can be done with its room. The Visited page
//! and the record of past instances both draw it through a [`Place`].

use std::collections::HashMap;

use vrcx_0_contracts::AvatarWearSegment;

use crate::state::State;
use crate::store::Load;

pub(crate) mod actions;
pub(crate) mod dialogs;
mod load;
pub(crate) mod model;
mod panel;
mod table;
mod timeline;
#[cfg(test)]
mod tests;

pub(crate) use load::{load, start};
pub(crate) use super::util::{length, ms, written};
pub(crate) use model::{Player, Stay};
pub use model::Visit;
pub(crate) use panel::build;

/// The chosen visit and what was read about it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Details {
    pub visit: Visit,
    pub load: Load,
    /// Tells a late answer that another visit has since been chosen.
    pub seq: u64,
    pub players: Vec<Player>,
    pub stays: Vec<Stay>,
    pub avatars: Vec<AvatarWearSegment>,
    /// The timeline rather than the table.
    pub timeline: bool,
    /// Names of creators and players who are not friends.
    pub names: HashMap<String, String>,
    pub world_name: String,
    pub thumbnail: String,
}

impl Details {
    /// The world's name: as logged, else as VRChat knows it, else its id.
    pub(crate) fn world(&self) -> String {
        [&self.visit.world_name, &self.world_name]
            .into_iter()
            .find(|name| !name.is_empty())
            .cloned()
            .unwrap_or_else(|| crate::location::parse_location(&self.visit.location).world_id)
    }

    /// The name shown for a user: oneself, a friend, one looked up, or the id.
    pub(crate) fn name_of(&self, s: &State, id: &str) -> String {
        if let Some(friend) = s.store.roster.friends.get(id) {
            return friend.name.clone();
        }
        match &s.store.session {
            Some(session) if session.user_id == id => session.display_name.clone(),
            _ => self.names.get(id).cloned().unwrap_or_else(|| id.to_owned()),
        }
    }
}

/// Where the details are kept by whoever draws them.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    pub get: fn(&State) -> Option<&Details>,
    pub get_mut: fn(&mut State) -> Option<&mut Details>,
    /// Back to the list.
    pub close: fn(&mut State),
    /// Called before a profile is opened, so a dialog can get out of its way.
    pub leave: fn(&mut State),
    pub width: fn(&State) -> f32,
}
