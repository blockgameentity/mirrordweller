//! One of my avatars (or a licensed one), and how the list narrows and sorts.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashSet};

use serde_json::Value;

use crate::avatarperformance::Rank;
use crate::avatars::{Platforms, available_platforms, platform_info};

/// A tag kept on this computer, with its chosen colour.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tag {
    pub tag: String,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author_id: String,
    pub author_name: String,
    pub release_status: String,
    pub thumbnail_url: String,
    pub image_url: String,
    pub tags: Vec<Tag>,
    /// VRChat's own tags, content warnings and author tags among them.
    pub vrc_tags: Vec<String>,
    pub time_spent: i64,
    pub version: i64,
    pub updated_at: String,
    pub created_at: String,
    pub platforms: Platforms,
    pub pc_rank: String,
    pub android_rank: String,
    pub ios_rank: String,
    pub licensed: bool,
    pub primary_style: String,
    pub secondary_style: String,
}

pub fn string(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::String(text)) => text.trim().to_owned(),
        _ => String::new(),
    }
}

/// VRChat sends both `updated_at` and `updatedAt`.
pub fn either(value: &Value, a: &str, b: &str) -> String {
    let first = string(value, a);
    if first.is_empty() { string(value, b) } else { first }
}

pub fn int(value: Option<&Value>) -> i64 {
    match value {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

pub fn local_tags(value: Option<&Value>) -> Vec<Tag> {
    let mut out: Vec<Tag> = Vec::new();
    for entry in value.and_then(Value::as_array).into_iter().flatten() {
        let tag = string(entry, "tag");
        if tag.is_empty() || out.iter().any(|seen| seen.tag == tag) {
            continue;
        }
        let color = Some(string(entry, "color")).filter(|color| !color.is_empty());
        out.push(Tag { tag, color });
    }
    out
}

impl Row {
    /// `None` without an id: nothing can be done with such a row.
    #[must_use]
    pub fn parse(value: &Value, licensed: bool) -> Option<Self> {
        let id = string(value, "id");
        if id.is_empty() {
            return None;
        }
        let packages = value.get("unityPackages");
        let info = platform_info(packages, value.get("performance"), None);
        let rank = |package: &Value| string(package, "performanceRating");
        let styles = value.get("styles").cloned().unwrap_or_default();
        Some(Self {
            id,
            name: string(value, "name"),
            description: string(value, "description"),
            author_id: either(value, "authorId", "author_id"),
            author_name: either(value, "authorName", "author_name"),
            release_status: either(value, "releaseStatus", "release_status"),
            thumbnail_url: either(value, "thumbnailImageUrl", "thumbnail_image_url"),
            image_url: either(value, "imageUrl", "image_url"),
            tags: local_tags(value.get("$tags")),
            vrc_tags: value
                .get("tags")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
            time_spent: int(value.get("$timeSpent")).max(0),
            version: int(value.get("version")),
            updated_at: either(value, "updated_at", "updatedAt"),
            created_at: either(value, "created_at", "createdAt"),
            platforms: available_platforms(packages),
            pc_rank: rank(&info.pc),
            android_rank: rank(&info.android),
            ios_rank: rank(&info.ios),
            licensed,
            primary_style: string(&styles, "primary"),
            secondary_style: string(&styles, "secondary"),
        })
    }

    /// What VRChat answered after a change, over what was already known here.
    pub fn merge(&mut self, value: &Value) {
        let Some(mut next) = Self::parse(value, self.licensed) else {
            return;
        };
        if next.id != self.id {
            return;
        }
        next.tags = std::mem::take(&mut self.tags);
        next.time_spent = self.time_spent;
        if next.thumbnail_url.is_empty() {
            next.thumbnail_url = std::mem::take(&mut self.thumbnail_url);
        }
        *self = next;
    }

    #[must_use]
    pub fn is_public(&self) -> bool {
        self.release_status == "public"
    }

    #[must_use]
    pub fn picture(&self) -> &str {
        if self.thumbnail_url.is_empty() { &self.image_url } else { &self.thumbnail_url }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Release {
    #[default]
    All,
    Public,
    Private,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PlatformFilter {
    #[default]
    All,
    Pc,
    Android,
    Ios,
}

#[derive(Debug, Clone, Default)]
pub struct Filters {
    pub release: Release,
    pub platform: PlatformFilter,
    pub tags: BTreeSet<String>,
}

impl Filters {
    /// How many filters are on; the search box is not one of them.
    #[must_use]
    pub fn active(&self) -> usize {
        usize::from(self.release != Release::All)
            + usize::from(self.platform != PlatformFilter::All)
            + self.tags.len()
    }

    #[must_use]
    pub fn matches(&self, row: &Row, query: &str) -> bool {
        let release = match self.release {
            Release::All => true,
            Release::Public => row.release_status == "public",
            Release::Private => row.release_status == "private",
        };
        let platform = match self.platform {
            PlatformFilter::All => true,
            PlatformFilter::Pc => row.platforms.is_pc,
            PlatformFilter::Android => row.platforms.is_quest,
            PlatformFilter::Ios => row.platforms.is_ios,
        };
        // Any one of the picked tags is enough.
        let tagged =
            self.tags.is_empty() || row.tags.iter().any(|tag| self.tags.contains(&tag.tag));
        if !(release && platform && tagged) {
            return false;
        }
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return true;
        }
        row.name.to_lowercase().contains(&query)
            || row.description.to_lowercase().contains(&query)
            || row.tags.iter().any(|tag| tag.tag.to_lowercase().contains(&query))
    }
}

/// Every local tag in use, sorted.
#[must_use]
pub fn all_tags(rows: &[Row]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out: Vec<String> = rows
        .iter()
        .flat_map(|row| &row.tags)
        .filter(|tag| seen.insert(tag.tag.as_str()))
        .map(|tag| tag.tag.clone())
        .collect();
    out.sort_by_key(|tag| tag.to_lowercase());
    out
}

fn rank(value: &str) -> usize {
    Rank::parse(value).map_or(0, |rank| 5 - rank.index())
}

fn tag_line(row: &Row) -> String {
    row.tags.iter().map(|tag| tag.tag.as_str()).collect::<Vec<_>>().join(", ").to_lowercase()
}

/// Ascending order by the column the web table and grid sort by.
#[must_use]
pub fn compare(column: &str, a: &Row, b: &Row) -> Ordering {
    match column {
        "name" => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        "customTags" => tag_line(a).cmp(&tag_line(b)),
        "visibility" => a.release_status.cmp(&b.release_status),
        "timeSpent" => a.time_spent.cmp(&b.time_spent),
        "version" => a.version.cmp(&b.version),
        // Better ranks count as more, so descending lists the lightest first.
        "pcPerf" => rank(&a.pc_rank).cmp(&rank(&b.pc_rank)),
        "androidPerf" => rank(&a.android_rank).cmp(&rank(&b.android_rank)),
        "iosPerf" => rank(&a.ios_rank).cmp(&rank(&b.ios_rank)),
        "updated_at" => a.updated_at.cmp(&b.updated_at),
        "created_at" => a.created_at.cmp(&b.created_at),
        _ => Ordering::Equal,
    }
}

/// The rows to show, as indices into `rows`.
#[must_use]
pub fn visible(rows: &[Row], filters: &Filters, query: &str, sort: (&str, bool)) -> Vec<usize> {
    let mut out: Vec<usize> =
        (0..rows.len()).filter(|i| filters.matches(&rows[*i], query)).collect();
    let (column, descending) = sort;
    out.sort_by(|a, b| {
        let order = compare(column, &rows[*a], &rows[*b]);
        if descending { order.reverse() } else { order }
    });
    out
}

/// Empty when no time was spent.
#[must_use]
pub fn time_text(ms: i64) -> String {
    if ms <= 0 { String::new() } else { crate::i18n::duration::text(ms) }
}

/// Who may use an avatar, in words.
#[must_use]
pub fn visibility_text(status: &str) -> String {
    match status {
        "public" => crate::i18n::display("dialog.avatar.tags.public"),
        "private" => crate::i18n::display("dialog.avatar.tags.private"),
        other => other.to_owned(),
    }
}

/// An ISO timestamp as a local date and time; empty stays empty.
#[must_use]
pub fn date_text(iso: &str) -> String {
    crate::i18n::moment::written(iso, crate::i18n::moment::full)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn row(name: &str, release: &str, platform: &str, tag: &str, time: i64) -> Row {
        Row::parse(
            &json!({
                "id": format!("avtr_{name}"), "name": name, "releaseStatus": release,
                "unityPackages": [{"platform": platform, "performanceRating": "Good"}],
                "$tags": [{"tag": tag}], "$timeSpent": time,
            }),
            false,
        )
        .expect("an id")
    }

    #[test]
    fn filters_and_search_narrow_the_list() {
        let rows = [
            row("Fox", "public", "standalonewindows", "furry", 10),
            row("Robot", "private", "android", "mech", 30),
        ];
        let mut filters = Filters::default();
        assert_eq!(visible(&rows, &filters, "", ("timeSpent", true)), [1, 0]);
        assert_eq!(visible(&rows, &filters, "MEC", ("name", false)), [1]);
        filters.platform = PlatformFilter::Pc;
        assert_eq!(visible(&rows, &filters, "", ("name", false)), [0]);
        filters.release = Release::Private;
        assert!(visible(&rows, &filters, "", ("name", false)).is_empty());
        assert_eq!(filters.active(), 2);
        filters = Filters { tags: ["mech".to_owned()].into(), ..Filters::default() };
        assert_eq!(visible(&rows, &filters, "", ("name", false)), [1]);
        assert_eq!(all_tags(&rows), ["furry", "mech"]);
    }

    #[test]
    fn a_save_answer_keeps_the_local_tags_and_time() {
        let mut kept = row("Fox", "private", "android", "mine", 99);
        kept.merge(&json!({"id": "avtr_Fox", "name": "Vixen", "releaseStatus": "public"}));
        assert_eq!((kept.name.as_str(), kept.is_public(), kept.time_spent), ("Vixen", true, 99));
        assert_eq!(kept.tags.len(), 1);
        kept.merge(&json!({"id": "avtr_other", "name": "No"}));
        assert_eq!(kept.name, "Vixen");
    }

    #[test]
    fn time_reads_short() {
        assert_eq!(time_text(0), "");
        assert_eq!(time_text(12 * 60_000), "12m");
        assert_eq!(time_text(26 * 3_600_000), "1d 2h");
    }
}
