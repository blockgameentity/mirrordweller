//! What the gallery and inventory pages hold.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use serde_json::Value;

use crate::gallery::Tab;
use crate::inventory::{self, Density};
use crate::state::{Route, State};
use crate::store::Load;

/// One picture or inventory item.
#[derive(Debug, Clone, Default)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub note: String,
    pub badges: Vec<String>,
    /// The small picture.
    pub image: String,
    /// What the viewer shows.
    pub preview: String,
    /// Made-up picture for demo pages; never set by real loading.
    pub stand_in: Option<rune::Image>,
    pub raw: Value,
}

#[derive(Debug, Clone, Default)]
pub struct Shelf {
    pub load: Load,
    pub items: Arc<Vec<Item>>,
    /// Bumped whenever `items` or its view changes.
    pub version: u64,
    /// The newest request; older answers are dropped.
    pub ticket: u64,
}

/// Which grid is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Files(Tab),
    Stock(&'static str, &'static str),
}

impl Place {
    /// The shelf this place reads.
    pub fn key(self) -> String {
        match self {
            Self::Files(tab) => tab.key().to_owned(),
            Self::Stock(category, tab) => inventory::scope_key(category, tab),
        }
    }

    pub fn stock_tab(self) -> Option<&'static inventory::Tab> {
        match self {
            Self::Stock(category, tab) => inventory::tab(category, tab),
            Self::Files(_) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PrintFilter {
    #[default]
    All,
    Favorites,
    Others,
}

#[derive(Debug, Clone, Default)]
pub struct Favorites {
    pub ids: Vec<String>,
    pub max: u32,
    /// Sentence about the last warning or clean-up.
    pub notice: String,
}

/// A bulk delete under way.
#[derive(Debug, Clone)]
pub struct Deleting {
    pub done: usize,
    pub total: usize,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Debug, Clone)]
pub struct Menu {
    pub id: String,
    pub at: rune::PointerPress,
}

/// Which grid `route` shows, or `None` for a route that is not ours.
pub fn place(s: &State, route: Route) -> Option<Place> {
    let gallery = &s.features.gallery;
    match route {
        Route::Gallery => Some(Place::Files(gallery.tab)),
        Route::Inventory => {
            let category = inventory::CATEGORIES.get(gallery.category)?;
            let chosen = gallery.sub_tabs.get(category.key).copied();
            let tab = chosen
                .or_else(|| inventory::initial_sub_tab(category.key))
                .unwrap_or(category.tabs[0].key);
            Some(Place::Stock(category.key, tab))
        }
        _ => None,
    }
}

/// The signed-in user's VRC+ status.
pub fn is_vrc_plus(s: &State) -> bool {
    s.store.session.as_ref().is_some_and(|session| {
        session.user.get("$isVRCPlus").and_then(Value::as_bool).unwrap_or(false)
            || session
                .user
                .get("tags")
                .and_then(Value::as_array)
                .is_some_and(|tags| tags.iter().any(|tag| tag == "system_supporter"))
    })
}

/// What this feature remembers.
#[derive(Debug, Clone)]
pub struct Slice {
    /// The account the shelves belong to.
    pub owner: String,
    pub tab: Tab,
    pub category: usize,
    pub sub_tabs: HashMap<&'static str, &'static str>,
    pub shelves: HashMap<String, Shelf>,
    pub density: Density,
    pub stock_density: Density,
    pub selected: BTreeSet<String>,
    pub anchor: Option<String>,
    pub print_filter: PrintFilter,
    /// The user's profile, for the current icon and banner.
    /// Unopened bundles, kept while the pages come and go.
    pub bundles: super::bundles::Bundles,
    pub profile: Value,
    pub favorites: Favorites,
    pub deleting: Option<Deleting>,
    /// One change to the account at a time.
    pub busy: bool,
    /// The name of the tab a picture is being sent to.
    pub uploading: Option<String>,
    pub editor: Option<super::crop::Editor>,
    /// Counts editors, so a late decode is dropped.
    pub tickets: u64,
    pub emoji: crate::inventory::EmojiSettings,
    pub viewer: Option<super::viewer::Viewer>,
    pub zoom: crate::features::media::zoom::Zoom,
    pub menu: Option<Menu>,
    /// Where the pointer was last, for the "more" button's menu.
    pub pointer: [f32; 2],
    /// A file is being dragged over the page.
    pub dropping: bool,
    pub redeem: Option<rune::TextEdit>,
    pub width: f32,
}

impl Default for Slice {
    fn default() -> Self {
        Self {
            owner: String::new(),
            tab: Tab::DEFAULT,
            category: 0,
            sub_tabs: HashMap::new(),
            shelves: HashMap::new(),
            density: inventory::DEFAULT_DENSITY,
            stock_density: inventory::DEFAULT_DENSITY,
            selected: BTreeSet::new(),
            anchor: None,
            print_filter: PrintFilter::All,
            bundles: Default::default(),
            profile: Value::Null,
            favorites: Favorites::default(),
            deleting: None,
            busy: false,
            uploading: None,
            editor: None,
            tickets: 0,
            emoji: crate::inventory::EmojiSettings::default(),
            viewer: None,
            zoom: Default::default(),
            menu: None,
            pointer: [0.0; 2],
            dropping: false,
            redeem: None,
            width: 0.0,
        }
    }
}

impl Slice {
    pub fn shelf(&self, place: Place) -> Option<&Shelf> {
        self.shelves.get(&place.key())
    }

    pub fn item(&self, place: Place, id: &str) -> Option<&Item> {
        self.shelf(place)?.items.iter().find(|item| item.id == id)
    }

    /// Marks the grid at `key` as changed.
    pub fn touch(&mut self, key: &str) {
        if let Some(shelf) = self.shelves.get_mut(key) {
            shelf.version += 1;
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected.clear();
        self.anchor = None;
    }
}
