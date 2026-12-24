//! "Discover": the VRChat search and the worlds people are in right now.

pub mod host;
pub mod hot;
pub mod hot_view;
pub mod model;
pub mod providers;
pub mod results;
pub mod view;

use rune::TextEdit;
use serde_json::Value;

use crate::searchsizes::Tab;
use crate::store::Load;

/// One tab's answer.
#[derive(Debug, Clone, Default)]
pub struct Results {
    /// Everything answered so far. An avatar provider answers with all at once.
    pub rows: Vec<Value>,
    /// What was asked, to ask it again further on.
    pub request: Value,
    /// Where the next rows start, while there may be more.
    pub next: Option<u32>,
    pub adding: bool,
    /// Why the next rows did not come.
    pub failed: Option<String>,
    /// The text that was searched; `None` before the first search.
    pub query: Option<String>,
    pub load: Load,
    pub seq: u64,
}

impl Results {
    /// Forgets the answer and any request still in flight.
    pub fn reset(&mut self) {
        *self = Results { seq: self.seq + 1, ..Results::default() };
    }
}

#[derive(Debug, Clone, Default)]
pub struct Discover {
    /// `None` is the "hot" tab.
    pub tab: Option<Tab>,
    pub text: TextEdit,
    /// Sort people by last login.
    pub last_login: bool,
    /// Include community labs worlds.
    pub labs: bool,
    pub categories: Vec<model::Category>,
    pub category: Option<usize>,
    pub users: Results,
    pub worlds: Results,
    pub avatars: Results,
    pub groups: Results,
    pub providers: providers::Config,
    pub hot: hot::Hot,
    /// The stored settings have been read.
    pub ready: bool,
    /// A search handed over before the settings were read.
    pub search_when_ready: bool,
    /// The width of the results, measured.
    pub width: f32,
}

impl Discover {
    pub fn results(&self, tab: Tab) -> &Results {
        match tab {
            Tab::User => &self.users,
            Tab::World => &self.worlds,
            Tab::Avatar => &self.avatars,
            Tab::Group => &self.groups,
        }
    }

    pub fn results_mut(&mut self, tab: Tab) -> &mut Results {
        match tab {
            Tab::User => &mut self.users,
            Tab::World => &mut self.worlds,
            Tab::Avatar => &mut self.avatars,
            Tab::Group => &mut self.groups,
        }
    }
}
