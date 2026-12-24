//! The design system: one kit, one set of building blocks.
//!
//! Every page is made from these, so it looks and behaves like its neighbours.
//! `DESIGN.md` beside this crate says when to use which.

pub mod blocks;
pub mod flow;
mod clear;
pub mod contrast;
pub mod date_range;
pub mod icon_table;
pub mod icons;
pub mod image;
pub mod kit;
mod lines;
mod more;
pub mod motion;
pub mod open;
pub mod overlay;
mod toast;
pub mod people;
mod prose;
pub mod region;
pub mod rune_words;
pub mod table_layout;

pub use blocks::{AHEAD, DIALOG_BODY, REFILL, TAB_PAD, chip, empty, filter_bar, filter_bars, loading, page, rows, rows_versioned, section, stat, tab};
pub use flow::{flow, flow_versioned};
pub use clear::ClearWhen;
pub use icon_table::by_name as icon_by_name;
pub use image::Images;
pub use kit::{kit, status_color};
pub use more::more;
pub use overlay::{Confirm, Toasts};
pub use people::{avatar, group_icon, person_chip, person_row, status_dot};
pub use prose::{one_line, text_actions, text_button, text_link, tidy};
pub use region::region_badge;

/// Window furniture that belongs to no feature.
#[derive(Debug, Clone, Default)]
pub struct Ui {
    pub toasts: Toasts,
    pub confirm: Option<Confirm>,
    pub images: Images,
    pub tray: Tray,
    /// The open menu or select, by key: one at a time across the window.
    pub open: Option<String>,
    /// The open entity fills the page instead of the dock.
    pub detail_wide: bool,
    /// The page last used in each section.
    pub last_in_section: std::collections::HashMap<crate::section::Section, crate::state::Route>,
}

impl Ui {
    /// Whether the menu, select or popover `key` is the open one.
    #[must_use]
    pub fn is_open(&self, key: &str) -> bool {
        self.open.as_deref() == Some(key)
    }

    /// Opens `key`, or closes it when it is already open.
    pub fn toggle(&mut self, key: &str) {
        self.open = if self.is_open(key) { None } else { Some(key.to_owned()) };
    }
}

/// What the tray icon shows; the shell feature draws it.
#[derive(Debug, Clone, Default)]
pub struct Tray {
    pub unseen: bool,
    /// Bumped when the menu must be rebuilt.
    pub revision: u64,
}
