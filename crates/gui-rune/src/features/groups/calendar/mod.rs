//! The group calendar: this month's events of my groups, and what is on
//! elsewhere.

pub mod actions;
pub mod card;
pub mod hover;
pub mod load;
pub mod model;
pub mod month;
pub mod overview;
pub mod timeline;
pub mod view;

use std::collections::{BTreeSet, HashMap};

use chrono::{Datelike, Local, NaiveDate};
use rune::TextEdit;
use serde_json::Value;

use crate::store::Load;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Month,
    Timeline,
    List,
    Discover,
}

impl View {
    pub const ALL: [View; 4] = [View::Month, View::Timeline, View::List, View::Discover];

    #[must_use]
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Month => "dialog.group_calendar.calendar_view",
            Self::Timeline => "dialog.group_calendar.timeline_view",
            Self::List => "dialog.group_calendar.list_view",
            Self::Discover => "dialog.group_calendar.discover_view",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Discover {
    /// Events happening now rather than upcoming ones.
    pub live: bool,
    pub by_follows: bool,
    pub linked_only: bool,
    pub events: Vec<Value>,
    pub cursor: String,
    pub generation: u64,
    pub load: Load,
}

#[derive(Debug, Clone)]
pub struct Calendar {
    pub owner: String,
    pub view: View,
    pub selected: NaiveDate,
    pub featured: bool,
    /// 0 is Sunday.
    pub week_start: u32,
    pub hour12: bool,
    pub generation: u64,
    pub load: Load,
    /// The events of `month`.
    pub events: Vec<Value>,
    pub following: BTreeSet<String>,
    pub names: HashMap<String, String>,
    pub profiles: HashMap<String, Value>,
    pub search: TextEdit,
    pub collapsed: BTreeSet<String>,
    /// Events and series showing their full text or all their dates.
    pub expanded: BTreeSet<String>,
    /// The date chosen in a series, by series key.
    pub picked: HashMap<String, usize>,
    pub discover: Discover,
    /// Width of one hour in the timeline.
    pub hour_width: f32,
    /// How far the timeline is scrolled, and the width it shows.
    pub scroll_x: f32,
    pub port: (f32, f32),
    pub hover: hover::Hover,
}

impl Default for Calendar {
    fn default() -> Self {
        Self {
            owner: String::new(),
            view: View::default(),
            selected: today(),
            featured: false,
            week_start: 1,
            hour12: false,
            generation: 0,
            load: Load::Idle,
            events: Vec::new(),
            following: BTreeSet::new(),
            names: HashMap::new(),
            profiles: HashMap::new(),
            search: TextEdit::default(),
            collapsed: BTreeSet::new(),
            expanded: BTreeSet::new(),
            picked: HashMap::new(),
            discover: Discover::default(),
            hour_width: 40.0,
            scroll_x: 0.0,
            port: (0.0, 0.0),
            hover: hover::Hover::default(),
        }
    }
}

#[must_use]
pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

impl Calendar {
    /// The first day of the month on screen.
    #[must_use]
    pub fn month(&self) -> NaiveDate {
        self.selected.with_day(1).unwrap_or(self.selected)
    }

    #[must_use]
    pub fn group_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.names.get(id).map(String::as_str).filter(|name| !name.is_empty()).unwrap_or(id)
    }
}
