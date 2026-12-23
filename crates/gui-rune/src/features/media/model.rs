//! What the React page computed from screenshot records: order, days, the
//! folder tree and which picture comes next.

use std::collections::BTreeMap;

use chrono::{Local, TimeZone};
use vrcx_0_core::screenshots::{
    ScreenshotFilter, ScreenshotFolderInfo, ScreenshotFolderTree, ScreenshotLibraryImage,
    ScreenshotPeopleMatch,
};

pub const FAVORITES: &str = "::favorites";
pub const TIMELINE: &str = "::timeline";
pub const WORLDS: &str = "::worlds";
pub const PEOPLE: &str = "::people";

pub fn is_virtual(folder: &str) -> bool {
    matches!(folder, FAVORITES | TIMELINE | WORLDS | PEOPLE)
}

/// When the picture was taken, or last written when it does not say.
pub fn captured_ms(image: &ScreenshotLibraryImage) -> i64 {
    if image.captured_at_ms > 0 {
        image.captured_at_ms
    } else {
        image.modified_at
    }
}

pub fn sort_images(images: &mut [ScreenshotLibraryImage], newest_first: bool) {
    images.sort_by(|left, right| {
        let order = captured_ms(left).cmp(&captured_ms(right));
        if newest_first {
            order.reverse()
        } else {
            order
        }
    });
}

fn local(ms: i64) -> Option<chrono::DateTime<Local>> {
    (ms > 0).then(|| Local.timestamp_millis_opt(ms).single()).flatten()
}

/// `YYYY-MM-DD` in local time; empty when unknown.
pub fn day_key(ms: i64) -> String {
    local(ms).map_or_else(String::new, |date| date.format("%Y-%m-%d").to_string())
}

pub fn day_label(ms: i64) -> String {
    local(ms).map_or_else(|| "\u{2014}".into(), |date| date.format("%A, %-d %B %Y").to_string())
}

pub fn date_time(ms: i64) -> String {
    local(ms).map_or_else(|| "\u{2014}".into(), |date| date.format("%Y-%m-%d %H:%M").to_string())
}

/// `2026-12` as "Dec 2026".
pub fn month_label(month_key: &str) -> String {
    chrono::NaiveDate::parse_from_str(&format!("{month_key}-01"), "%Y-%m-%d")
        .map_or_else(|_| month_key.to_owned(), |date| date.format("%b %Y").to_string())
}

pub fn bytes(size: i64) -> String {
    if size <= 0 {
        return String::new();
    }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut size = size as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < units.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    let precision = if size >= 100.0 || unit == 0 { 0 } else { 1 };
    format!("{size:.precision$} {}", units[unit])
}

pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).find(|part| !part.is_empty()).unwrap_or("")
}

/// The world's name, unless it is only an id.
pub fn world_title(image: &ScreenshotLibraryImage) -> Option<&str> {
    let from_meta = image.metadata.as_ref().and_then(|meta| meta.world.name.as_deref());
    [image.world_name.as_deref(), from_meta]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|name| !name.is_empty() && !name.starts_with("wrld_"))
}

/// A row of the folder rail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderRow {
    pub path: String,
    pub name: String,
    pub depth: usize,
    pub count: u32,
    pub expandable: bool,
    pub open: bool,
    /// A year made up to hold month folders: opening it is all it does.
    pub year: bool,
}

struct Node {
    path: String,
    name: String,
    count: u32,
    year: bool,
    children: Vec<Node>,
}

fn is_month(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.len() == 7
        && bytes[4] == b'-'
        && bytes[..4].iter().chain(&bytes[5..]).all(u8::is_ascii_digit)
}

fn node<'a>(
    info: &'a ScreenshotFolderInfo,
    children_of: &BTreeMap<&str, Vec<&'a ScreenshotFolderInfo>>,
    seen: usize,
) -> Node {
    let mut children: Vec<Node> = if seen > 32 {
        Vec::new()
    } else {
        children_of
            .get(info.path.as_str())
            .into_iter()
            .flatten()
            .map(|child| node(child, children_of, seen + 1))
            .collect()
    };
    children.sort_by(|left, right| left.name.cmp(&right.name));
    Node {
        path: info.path.clone(),
        name: info.name.clone(),
        count: info.image_count,
        year: false,
        children: group_years(&info.path, children),
    }
}

/// VRChat writes one folder a month; two or more of one year are grouped.
fn group_years(parent: &str, children: Vec<Node>) -> Vec<Node> {
    let mut months: BTreeMap<String, Vec<Node>> = BTreeMap::new();
    let mut rest = Vec::new();
    for child in children {
        if is_month(&child.name) && child.children.is_empty() {
            months.entry(child.name[..4].to_owned()).or_default().push(child);
        } else {
            rest.push(child);
        }
    }
    let mut groups = Vec::new();
    for (year, mut list) in months.into_iter().rev() {
        if list.len() < 2 {
            rest.append(&mut list);
            continue;
        }
        list.sort_by(|left, right| right.name.cmp(&left.name));
        groups.push(Node {
            path: format!("{parent}::year:{year}"),
            name: year,
            count: list.iter().map(|month| month.count).sum(),
            year: true,
            children: list,
        });
    }
    rest.sort_by(|left, right| left.name.cmp(&right.name));
    groups.append(&mut rest);
    groups
}

fn holds(node: &Node, selected: &str) -> bool {
    node.path == selected || node.children.iter().any(|child| holds(child, selected))
}

fn flatten(
    node: &Node,
    depth: usize,
    selected: &str,
    toggled: &std::collections::HashSet<String>,
    out: &mut Vec<FolderRow>,
) {
    // The root and the branch holding the selection start open; a press flips it.
    let open = (depth == 0 || holds(node, selected) && node.path != selected)
        != toggled.contains(&node.path);
    out.push(FolderRow {
        path: node.path.clone(),
        name: node.name.clone(),
        depth,
        count: node.count,
        expandable: !node.children.is_empty(),
        open,
        year: node.year,
    });
    if open {
        for child in &node.children {
            flatten(child, depth + 1, selected, toggled, out);
        }
    }
}

/// The folder tree as the rows to draw.
pub fn folder_rows(
    tree: &ScreenshotFolderTree,
    selected: &str,
    toggled: &std::collections::HashSet<String>,
) -> Vec<FolderRow> {
    let mut children_of: BTreeMap<&str, Vec<&ScreenshotFolderInfo>> = BTreeMap::new();
    let root_path = if tree.root_path.is_empty() {
        tree.folders.first().map_or("", |folder| folder.path.as_str())
    } else {
        tree.root_path.as_str()
    };
    for folder in &tree.folders {
        if folder.path != root_path {
            if let Some(parent) = folder.parent_path.as_deref() {
                children_of.entry(parent).or_default().push(folder);
            }
        }
    }
    let Some(root) = tree.folders.iter().find(|folder| folder.path == root_path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    flatten(&node(root, &children_of, 0), 0, selected, toggled, &mut out);
    out
}

/// The first of `preferred` that still exists, else the folder written last.
pub fn resolve_folder(tree: &ScreenshotFolderTree, preferred: &[&str]) -> String {
    let known = |path: &str| tree.folders.iter().any(|folder| folder.path == path);
    if let Some(found) = preferred.iter().find(|path| is_virtual(path) || known(path)) {
        return (*found).to_owned();
    }
    tree.folders
        .iter()
        .filter(|folder| folder.image_count > 0)
        .max_by(|left, right| {
            (left.latest_modified_at.unwrap_or(0), &left.path)
                .cmp(&(right.latest_modified_at.unwrap_or(0), &right.path))
        })
        .map(|folder| folder.path.clone())
        .unwrap_or_else(|| tree.root_path.clone())
}

/// What the search bar asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scope {
    pub people: Vec<String>,
    pub worlds: Vec<String>,
    pub any_person: bool,
    /// `YYYY-MM-DD`, or empty.
    pub date_from: String,
    pub date_to: String,
    pub text: String,
}

/// Local midnight of `YYYY-MM-DD`, `days` later.
pub fn day_start_ms(value: &str, days: u64) -> Option<i64> {
    let date = chrono::NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").ok()?;
    let date = date.checked_add_days(chrono::Days::new(days))?;
    let midnight = date.and_hms_opt(0, 0, 0)?;
    Local.from_local_datetime(&midnight).earliest().map(|time| time.timestamp_millis())
}

impl Scope {
    pub fn is_empty(&self) -> bool {
        self.people.is_empty()
            && self.worlds.is_empty()
            && self.date_from.is_empty()
            && self.date_to.is_empty()
            && self.text.trim().is_empty()
    }

    pub fn filter(&self) -> ScreenshotFilter {
        ScreenshotFilter {
            people: self.people.clone(),
            people_match: if self.any_person {
                ScreenshotPeopleMatch::Any
            } else {
                ScreenshotPeopleMatch::All
            },
            world_ids: self.worlds.clone(),
            from_ms: day_start_ms(&self.date_from, 0),
            to_ms: day_start_ms(&self.date_to, 1),
            text: self.text.trim().to_owned(),
        }
    }

    pub fn from_filter(filter: &ScreenshotFilter) -> Self {
        Self {
            people: filter.people.clone(),
            worlds: filter.world_ids.clone(),
            any_person: filter.people_match == ScreenshotPeopleMatch::Any,
            date_from: filter.from_ms.map(day_key).unwrap_or_default(),
            date_to: filter.to_ms.map(|ms| day_key(ms - 1)).unwrap_or_default(),
            text: filter.text.clone(),
        }
    }
}

/// The names in a picture that the search asked about.
pub fn matched(image: &ScreenshotLibraryImage, scope: &Scope) -> String {
    let text = scope.text.trim().to_lowercase();
    let players = image.metadata.iter().flat_map(|meta| &meta.players);
    let names: Vec<&str> = players
        .filter(|player| {
            scope.people.contains(&player.id)
                || !text.is_empty() && player.display_name.to_lowercase().contains(&text)
        })
        .map(|player| player.display_name.as_str())
        .collect();
    names.join(", ")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortKey {
    #[default]
    Date,
    World,
    Match,
    Author,
    Players,
}

pub fn sort_results(
    images: &mut [ScreenshotLibraryImage],
    scope: &Scope,
    key: SortKey,
    ascending: bool,
) {
    let text = |image: &ScreenshotLibraryImage| match key {
        SortKey::World => world_title(image).unwrap_or("").to_lowercase(),
        SortKey::Match => matched(image, scope).to_lowercase(),
        SortKey::Author => image
            .metadata
            .as_ref()
            .and_then(|meta| meta.author.display_name.clone())
            .unwrap_or_default()
            .to_lowercase(),
        SortKey::Date | SortKey::Players => String::new(),
    };
    let number = |image: &ScreenshotLibraryImage| match key {
        SortKey::Date => captured_ms(image),
        SortKey::Players => {
            image.metadata.as_ref().map_or(0, |meta| meta.players.len() as i64)
        }
        _ => 0,
    };
    images.sort_by(|left, right| {
        let order = text(left).cmp(&text(right)).then(number(left).cmp(&number(right)));
        let order = if ascending { order } else { order.reverse() };
        order.then_with(|| captured_ms(right).cmp(&captured_ms(left)))
    });
}

/// The paths selected after pressing `key`; with `shift`, the whole run from the
/// last one pressed.
pub fn select(
    selected: &mut Vec<String>,
    anchor: &mut Option<String>,
    keys: &[&str],
    key: &str,
    shift: bool,
) {
    let Some(at) = keys.iter().position(|each| *each == key) else { return };
    let from = anchor
        .as_deref()
        .filter(|_| shift)
        .and_then(|last| keys.iter().position(|each| *each == last))
        .unwrap_or(at);
    let on = !selected.iter().any(|each| each == key);
    for each in &keys[from.min(at)..=from.max(at)] {
        if !on {
            selected.retain(|path| path != each);
        } else if !selected.iter().any(|path| path == each) {
            selected.push((*each).to_owned());
        }
    }
    *anchor = Some(key.to_owned());
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
