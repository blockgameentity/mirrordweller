//! The design system: one kit, one set of building blocks.
//!
//! Every page is made from these, so it looks and behaves like its neighbours.
//! `DESIGN.md` beside this crate says when to use which.

pub mod affinity;
pub mod blocks;
pub mod flow;
mod clear;
pub mod contrast;
pub mod date_range;
pub mod detail;
mod entries;
mod floating;
mod head_actions;
pub mod icon_table;
pub mod icons;
pub mod image;
pub mod kit;
mod lines;
pub mod logo;
pub mod measure;
mod more;
pub mod motion;
pub mod open;
pub mod overlay;
mod toast;
pub mod people;
mod prose;
pub mod flags;
mod scroll_list;
mod sign;
mod spread;
mod stack;
pub mod rune_words;
mod tab_line;
pub mod table_layout;

pub use affinity::{Affinity, favorite_button, favorite_mark, gold};
pub use blocks::{AHEAD, DIALOG_BODY, REFILL, TAB_PAD, chip, chip_with, counted, dialog_body, empty, fact, filter_bar, filter_bars, heading, loading, page, rows, rows_versioned, section, stat, tab};
pub use entries::{add_entry, entry};
pub use floating::floating;
pub use flow::{flow_versioned, ticks};
pub use clear::ClearWhen;
pub use detail::{action_bar, age_mark, age_mark_at, back_button, divider, icon_button, more_button, refresh_button, right_click, row_button, tinted, tag, tags, tags_and_flags};
pub use head_actions::{HeadAction, head_actions};
pub use icon_table::by_name as icon_by_name;
pub use image::Images;
pub use sign::sign;
pub use spread::{SPREAD_FROM, spread};
pub use stack::stacked;
pub use kit::{bright_knobs, kit, status_color, status_name};
pub use measure::{chip_bar, edge, phone, roomed, search_box, sliding};
pub use more::more;
pub use overlay::{Confirm, Toasts};
pub use people::{avatar, group_icon, person_chip, person_row, status_dot};
pub use prose::{one_line, plain_line, small_print, text_area, text_link, tidy};
pub use flags::{language_flag, language_flags, LanguageSelect, language_picker, location_flag, region_flag};
pub use scroll_list::ScrollList;
pub use tab_line::{TabItem, tab_line};

/// Window furniture that belongs to no feature.
#[derive(Debug, Clone, Default)]
pub struct Ui {
    pub toasts: Toasts,
    pub confirm: Option<Confirm>,
    pub images: Images,
    pub tray: Tray,
    /// The open menu or select, by key: one at a time across the window.
    pub open: Option<String>,
    /// The list of languages in the open dialog.
    pub languages: rune_kit::ComboboxState,
    /// The list of languages the app itself is in, on the login page and in Settings.
    pub app_language: rune_kit::ComboboxState,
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
