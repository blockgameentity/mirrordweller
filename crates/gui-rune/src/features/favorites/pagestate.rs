//! What each of the three pages remembers while the window is open.

use std::collections::BTreeSet;

use rune::{PointerPress, TextEdit};
use rune_kit::shell::Reorder;

use super::model::Src;

/// The field that names a new group or renames one.
#[derive(Debug, Clone)]
pub struct Naming {
    pub src: Src,
    /// The group being renamed; `None` for a new local group.
    pub group: Option<String>,
    pub text: TextEdit,
}

#[derive(Debug, Clone, Default)]
pub struct PageState {
    pub search: TextEdit,
    /// Worlds only: the search looks through author tags.
    pub by_tag: bool,
    /// The local group is being put in order by hand.
    pub ordering: bool,
    /// Item keys that are ticked.
    pub selected: BTreeSet<String>,
    /// The item a shift-click extends from.
    pub anchor: Option<String>,
    /// The item whose right-click menu is open.
    pub menu: Option<(String, PointerPress)>,
    /// The group whose right-click menu is open.
    pub group_menu: Option<(Src, String, PointerPress)>,
    pub naming: Option<Naming>,
    /// The page's width as last laid out; zero before the first frame.
    pub width: f32,
    pub group_drag: Reorder,
    pub item_drag: Reorder,
}

impl PageState {
    /// Forgets the ticks, as a change of group or search must.
    pub fn clear_selection(&mut self) {
        self.selected.clear();
        self.anchor = None;
        self.menu = None;
    }

    /// The search text, once it is long enough to search with.
    #[must_use]
    pub fn query(&self) -> Option<String> {
        let query = self.search.text.trim().to_lowercase();
        (query.chars().count() >= 3).then_some(query)
    }
}
