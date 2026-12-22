//! The world as the interface reads it: VRChat's object, decoded the way
//! `worldProfileRepository.normalize` does, and the tag families it carries.

use serde_json::Value;

use crate::i18n;

/// A world's numbers, names and tags. `raw` keeps everything else.
#[derive(Debug, Clone, Default)]
pub struct World {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author_id: String,
    pub author_name: String,
    pub image_url: String,
    pub thumbnail_url: String,
    pub release_status: String,
    pub capacity: i64,
    pub recommended_capacity: i64,
    pub visits: i64,
    pub favorites: i64,
    pub occupants: i64,
    pub public_occupants: i64,
    pub private_occupants: i64,
    pub heat: i64,
    pub popularity: i64,
    pub version: i64,
    pub tags: Vec<String>,
    pub url_list: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
    pub publication_date: String,
    pub labs_publication_date: String,
    pub preview_youtube_id: String,
    pub store_id: String,
    pub raw: Value,
}

fn string(value: &Value, key: &str) -> String {
    value.get(key).and_then(Value::as_str).unwrap_or_default().trim().to_owned()
}

fn number(value: &Value, key: &str) -> i64 {
    match value.get(key) {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

fn strings(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default()
}

/// VRChat writes "none" where a date never happened.
fn date(value: &Value, key: &str) -> String {
    let text = string(value, key);
    if text == "none" { String::new() } else { text }
}

impl World {
    /// `None` when the answer is not a world.
    #[must_use]
    pub fn parse(raw: Value) -> Option<Self> {
        let id = string(&raw, "id");
        if id.is_empty() {
            return None;
        }
        let author_id = string(&raw, "authorId");
        let author_name = [string(&raw, "authorName"), author_id.clone(), "Unknown author".to_owned()]
            .into_iter()
            .find(|name| !name.is_empty())
            .unwrap_or_default();
        let release_status = string(&raw, "releaseStatus");
        Some(Self {
            id,
            name: string(&raw, "name"),
            description: string(&raw, "description"),
            author_id,
            author_name,
            image_url: string(&raw, "imageUrl"),
            thumbnail_url: string(&raw, "thumbnailImageUrl"),
            release_status: if release_status.is_empty() { "unknown".into() } else { release_status },
            capacity: number(&raw, "capacity"),
            recommended_capacity: number(&raw, "recommendedCapacity"),
            visits: number(&raw, "visits"),
            favorites: number(&raw, "favorites"),
            occupants: number(&raw, "occupants"),
            public_occupants: number(&raw, "publicOccupants"),
            private_occupants: number(&raw, "privateOccupants"),
            heat: number(&raw, "heat"),
            popularity: number(&raw, "popularity"),
            version: number(&raw, "version"),
            tags: strings(&raw, "tags"),
            url_list: strings(&raw, "urlList"),
            created_at: date(&raw, "created_at"),
            updated_at: date(&raw, "updated_at"),
            publication_date: date(&raw, "publicationDate"),
            labs_publication_date: date(&raw, "labsPublicationDate"),
            preview_youtube_id: string(&raw, "previewYoutubeId"),
            store_id: string(&raw, "storeId"),
            raw,
        })
    }

    #[must_use]
    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|it| it == tag)
    }

    #[must_use]
    pub fn is_labs(&self) -> bool {
        self.has_tag("system_labs")
    }

    /// Published covers labs: both can be unpublished again.
    #[must_use]
    pub fn is_published(&self) -> bool {
        self.has_tag("system_approved") || self.is_labs()
    }

    #[must_use]
    pub fn author_tags(&self) -> Vec<&str> {
        self.tags.iter().filter_map(|tag| tag.strip_prefix("author_tag_")).filter(|tag| !tag.is_empty()).collect()
    }

    /// The package URL VRChat lets an author download.
    #[must_use]
    pub fn package_url(&self) -> String {
        let direct = string(&self.raw, "unityPackageUrl");
        if !direct.is_empty() {
            return direct;
        }
        self.raw.get("unityPackage").map(|package| string(package, "url")).unwrap_or_default()
    }

    /// The platforms the world is built for, in the order they are shown.
    #[must_use]
    pub fn platforms(&self) -> Vec<Platform> {
        let mut names = strings(&self.raw, "platforms");
        for package in self.packages() {
            for key in ["platform", "platformName"] {
                names.push(string(package, key));
            }
            if let Some(asset) = package.get("assetVersion") {
                names.push(string(asset, "platform"));
            }
        }
        let found: Vec<Platform> = names.iter().filter_map(|name| Platform::parse(name)).collect();
        [Platform::Pc, Platform::Quest, Platform::Ios]
            .into_iter()
            .filter(|platform| found.contains(platform))
            .collect()
    }

    #[must_use]
    pub fn packages(&self) -> &[Value] {
        self.raw.get("unityPackages").and_then(Value::as_array).map_or(&[], Vec::as_slice)
    }

    /// Content warnings, as the label to show.
    #[must_use]
    pub fn warnings(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for tag in self.tags.iter().filter(|tag| tag.starts_with("content_")) {
            if !out.iter().any(|(it, _)| it == tag) {
                out.push((tag.clone(), content_label(tag)));
            }
        }
        out
    }

    /// Features the author switched off.
    #[must_use]
    pub fn restrictions(&self) -> Vec<(String, String)> {
        FEATURE_TAGS
            .iter()
            .filter(|(tag, _)| self.has_tag(tag))
            .map(|(tag, fallback)| {
                let key = format!("dialog.world.tags.{}", tag.trim_start_matches("feature_"));
                ((*tag).to_owned(), i18n::t(&key, fallback))
            })
            .collect()
    }

    #[must_use]
    pub fn attributes(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.has_tag("debug_allowed") {
            out.push(i18n::display("dialog.world.tags.debug_allowed"));
        }
        if !self.package_url().is_empty() {
            out.push(i18n::display("dialog.world.tags.future_proofing"));
        }
        out
    }
}

const FEATURE_TAGS: [(&str, &str); 9] = [
    ("feature_avatar_scaling_disabled", "Avatar scaling disabled"),
    ("feature_focus_view_disabled", "Focus view disabled"),
    ("feature_emoji_disabled", "Emoji disabled"),
    ("feature_stickers_disabled", "Stickers disabled"),
    ("feature_pedestals_disabled", "Pedestals disabled"),
    ("feature_prints_disabled", "Prints disabled"),
    ("feature_drones_disabled", "Drones disabled"),
    ("feature_props_disabled", "Items disabled"),
    ("feature_third_person_view_disabled", "Third person disabled"),
];

#[must_use]
pub fn content_label(tag: &str) -> String {
    let bare = tag.trim_start_matches("content_");
    i18n::t(&format!("dialog.world.tags.{tag}"), bare)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Pc,
    Quest,
    Ios,
}

impl Platform {
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "standalonewindows" | "pc" | "windows" => Some(Self::Pc),
            "android" | "quest" => Some(Self::Quest),
            "ios" => Some(Self::Ios),
            _ => None,
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Pc => "PC",
            Self::Quest => "Android",
            Self::Ios => "iOS",
        }
    }
}

/// A count short enough for a narrow column: 12.3K, 4M.
#[must_use]
pub fn compact(value: i64) -> String {
    let scaled = |divisor: f64, unit: &str| {
        let number = format!("{:.1}", value as f64 / divisor);
        format!("{}{unit}", number.strip_suffix(".0").unwrap_or(&number))
    };
    match value {
        v if v >= 1_000_000 => scaled(1_000_000.0, "M"),
        v if v >= 1_000 => scaled(1_000.0, "K"),
        v => v.to_string(),
    }
}

/// Time spent, in the two largest units that are not zero.
#[must_use]
pub fn duration(ms: i64) -> String {
    let seconds = ms.max(0) / 1000;
    let parts = [(seconds / 86_400, "d"), (seconds / 3600 % 24, "h"), (seconds / 60 % 60, "m"), (seconds % 60, "s")];
    let shown: Vec<String> =
        parts.iter().skip_while(|(n, _)| *n == 0).take(2).filter(|(n, _)| *n > 0).map(|(n, u)| format!("{n}{u}")).collect();
    if shown.is_empty() { "0s".into() } else { shown.join(" ") }
}

/// The answer VRChat gave, or the message it refused with.
pub fn answer(status: i32, data: &str) -> Result<Value, String> {
    let json: Value = serde_json::from_str(data).unwrap_or(Value::Null);
    if (200..300).contains(&status) {
        return Ok(json);
    }
    let message = json
        .pointer("/error/message")
        .or_else(|| json.get("error"))
        .and_then(Value::as_str)
        .map(|text| text.trim_matches('"').to_owned());
    Err(message.unwrap_or_else(|| format!("VRChat answered with status {status}")))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_world_reads_its_platforms_in_order_and_falls_back_for_the_author() {
        let world = World::parse(json!({
            "id": "wrld_a", "authorId": "usr_b", "capacity": "32",
            "publicationDate": "none",
            "unityPackages": [{"platform": "android"}, {"platform": "standalonewindows"}],
        }))
        .expect("a world");
        assert_eq!(world.platforms(), [Platform::Pc, Platform::Quest]);
        assert_eq!((world.author_name.as_str(), world.capacity), ("usr_b", 32));
        assert_eq!(world.publication_date, "");
        assert!(World::parse(json!({"error": "no"})).is_none());
    }

    #[test]
    fn labs_worlds_count_as_published() {
        let world = World::parse(json!({"id": "wrld_a", "tags": ["system_labs", "author_tag_chill"]})).expect("a world");
        assert!(world.is_published() && world.is_labs());
        assert_eq!(world.author_tags(), ["chill"]);
    }

    #[test]
    fn counts_and_durations_stay_short() {
        assert_eq!((compact(950), compact(12_340), compact(4_000_000)), ("950".into(), "12.3K".into(), "4M".into()));
        assert_eq!(duration(3_900_000), "1h 5m");
        assert_eq!(duration(3_600_000), "1h");
        assert_eq!(duration(0), "0s");
    }

    #[test]
    fn a_refusal_carries_vrchats_message() {
        assert_eq!(answer(404, r#"{"error":{"message":"\"World not found\""}}"#), Err("World not found".into()));
    }
}
