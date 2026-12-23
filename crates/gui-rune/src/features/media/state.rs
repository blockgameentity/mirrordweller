//! What the screenshots page remembers, and how its grid is laid out.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use rune::TextEdit;
use vrcx_0_core::screenshots::{
    ScreenshotExportProgress, ScreenshotFacet, ScreenshotFolderTree, ScreenshotLibraryImage,
    ScreenshotLibraryScanStatus,
};

use super::model::{self, Scope, SortKey};
use crate::store::Load;

pub type Shot = ScreenshotLibraryImage;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Browse,
    Results,
    Detail,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Density {
    #[default]
    Standard,
    Compact,
    Dense,
}

impl Density {
    pub const ALL: [Self; 3] = [Self::Standard, Self::Compact, Self::Dense];

    /// The stored value, as React wrote it.
    pub fn key(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Compact => "compact",
            Self::Dense => "dense",
        }
    }

    pub fn parse(value: &str) -> Self {
        Self::ALL.into_iter().find(|each| each.key() == value).unwrap_or_default()
    }

    /// Smallest tile width, gap and height of the words under the picture.
    pub fn tile(self) -> (f32, f32, f32) {
        match self {
            Self::Standard => (208.0, 12.0, 42.0),
            Self::Compact => (150.0, 8.0, 36.0),
            Self::Dense => (116.0, 6.0, 20.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Month { label: String, key: String, count: usize },
    Tiles { from: usize, to: usize },
}

pub const HEADER_HEIGHT: f32 = 36.0;

#[derive(Debug, Clone, Default)]
pub struct Grid {
    /// The pictures in view, in drawing order. The viewer pages through them.
    pub shown: Arc<Vec<Shot>>,
    pub rows: Arc<Vec<Row>>,
    pub width: f32,
    pub columns: usize,
    pub tile: (f32, f32),
    /// The first row on screen.
    pub first: usize,
    /// Bumped on every relayout so the list rereads its keys.
    pub version: u64,
}

impl Grid {
    /// Where `row` starts, from the top of the list.
    pub fn top_of(&self, row: usize, gap: f32) -> f32 {
        self.rows
            .iter()
            .take(row)
            .map(|each| match each {
                Row::Month { .. } => HEADER_HEIGHT,
                Row::Tiles { .. } => self.tile.1 + gap,
            })
            .sum()
    }

    pub fn row_of(&self, path: &str) -> Option<usize> {
        let at = self.shown.iter().position(|shot| shot.path == path)?;
        self.rows
            .iter()
            .position(|row| matches!(row, Row::Tiles { from, to } if (*from..*to).contains(&at)))
    }

    /// The month the first row on screen belongs to.
    pub fn month(&self) -> Option<(&str, &str)> {
        self.rows.iter().take(self.first + 1).rev().find_map(|row| match row {
            Row::Month { key, label, .. } => Some((key.as_str(), label.as_str())),
            Row::Tiles { .. } => None,
        })
    }

    /// Splits the pictures into rows of `columns`, under day headings when asked.
    pub fn relayout(&mut self, density: Density, days: bool) {
        let (min, gap, words) = density.tile();
        let room = if self.width > 0.0 { self.width } else { 720.0 };
        self.columns = (((room + gap) / (min + gap)).floor() as usize).max(1);
        let width = ((room - gap * (self.columns - 1) as f32) / self.columns as f32).floor();
        self.tile = (width, (width * 9.0 / 16.0).floor() + words);
        let mut rows = Vec::with_capacity(self.shown.len() / self.columns + 1);
        let mut at = 0;
        while at < self.shown.len() {
            let mut end = self.shown.len();
            if days {
                let ms = model::captured_ms(&self.shown[at]);
                let key = model::day_key(ms);
                end = at
                    + self.shown[at..]
                        .iter()
                        .take_while(|shot| model::day_key(model::captured_ms(shot)) == key)
                        .count();
                rows.push(Row::Month { label: model::day_label(ms), key, count: end - at });
            }
            while at < end {
                let to = (at + self.columns).min(end);
                rows.push(Row::Tiles { from: at, to });
                at = to;
            }
        }
        self.rows = Arc::new(rows);
        self.version += 1;
    }
}

#[derive(Debug, Clone, Default)]
pub struct Favorites {
    pub images: Arc<Vec<Shot>>,
    pub paths: Arc<HashSet<String>>,
    pub missing: u32,
    pub generation: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Search {
    pub draft: TextEdit,
    /// Offer people and worlds under the field while it is typed in.
    pub suggesting: bool,
    pub date_from: TextEdit,
    pub date_to: TextEdit,
    pub scope: Scope,
    pub found: Arc<Vec<Shot>>,
    pub without_people: i64,
    pub loading: bool,
    pub error: Option<String>,
    pub list: bool,
    pub sort: SortKey,
    pub ascending: bool,
    pub generation: u64,
}

/// One picture's embedded and file details.
#[derive(Debug, Clone, Default)]
pub struct Meta {
    pub path: String,
    pub name: String,
    pub previous: (String, String),
    pub next: (String, String),
    pub resolution: String,
    pub size: i64,
    pub taken_ms: i64,
    pub world_id: String,
    pub world_name: String,
    pub instance: String,
    pub author_id: String,
    pub author_name: String,
    pub players: Vec<(String, String)>,
    pub note: String,
    pub application: String,
    pub error: String,
}

#[derive(Debug, Clone, Default)]
pub struct Detail {
    pub path: String,
    pub meta: Option<Arc<Meta>>,
    pub loading: bool,
    pub error: Option<String>,
    pub hide_details: bool,
    pub uploading: bool,
    pub deleting: bool,
    pub generation: u64,
}

#[derive(Debug, Clone)]
pub struct Deleting {
    pub done: usize,
    pub total: usize,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Debug, Clone, Default)]
pub struct Library {
    pub mode: Mode,
    pub prefs_loaded: bool,
    pub scan: ScreenshotLibraryScanStatus,
    pub scanning: bool,
    pub scan_error: Option<String>,
    pub tree: Option<Arc<ScreenshotFolderTree>>,
    pub tree_load: Load,
    pub tree_generation: u64,
    pub toggled: HashSet<String>,
    pub folder: String,
    /// The folder stored by the last session, until the tree is here.
    pub wanted: String,
    pub images: Arc<Vec<Shot>>,
    pub images_load: Load,
    pub images_generation: u64,
    pub favorites: Favorites,
    pub people: Arc<Vec<ScreenshotFacet>>,
    pub worlds: Arc<Vec<ScreenshotFacet>>,
    pub former_friends: Arc<HashSet<String>>,
    pub scroll: HashMap<String, f32>,
    pub oldest_first: bool,
    pub density: Density,
    pub selected: Vec<String>,
    pub anchor: Option<String>,
    pub deleting: Option<Deleting>,
    pub export: Option<ScreenshotExportProgress>,
}
