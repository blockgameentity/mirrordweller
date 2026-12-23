//! Reading the signed-in user's object, and the rules React applies to it.

use serde_json::{Map, Value, json};

use crate::fileutils::extract_file_id;

/// The fields VRChat's profile endpoint answers better than the session does.
const APPEARANCE: &[&str] = &[
    "ageVerificationStatus", "ageVerified", "backgroundGradientBottom", "backgroundGradientTop",
    "backgroundTemplateId", "backgroundTextureId", "backgroundType", "badges", "bannerColor",
    "bannerCustomUrl", "bannerType", "bannerUrl", "bio", "bioLinks", "hasVrcPlus", "iconFrame",
    "iconType", "iconUrl", "isEconomyCreator", "nameplateEffect", "profileEffect", "pronouns",
    "themeId", "themes", "userIcon",
];

pub const STATUS_TEXT_LIMIT: usize = 32;
pub const PRONOUN_LIMIT: usize = 32;
pub const BIO_LIMIT: usize = 512;
pub const LINK_LIMIT: usize = 1000;
pub const PRESET_LIMIT: usize = 10;
pub const PRESETS_KEY: &str = "VRCX_statusPresets";

#[must_use]
pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default().trim()
}

#[must_use]
pub fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

#[must_use]
pub fn array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

#[must_use]
pub fn strings<'a>(value: &'a Value, key: &str) -> Vec<&'a str> {
    array(value, key).iter().filter_map(Value::as_str).collect()
}

#[must_use]
pub fn clip(value: &str, limit: usize) -> String {
    value.chars().take(limit).collect()
}

/// Lays every field of `over` on `base`.
pub fn merge(base: &mut Value, over: &Value) {
    let Some(over) = over.as_object() else { return };
    if !base.is_object() {
        *base = Value::Object(Map::new());
    }
    if let Some(base) = base.as_object_mut() {
        for (key, value) in over {
            base.insert(key.clone(), value.clone());
        }
    }
}

/// The session's user with the profile endpoint's fields on top.
#[must_use]
pub fn with_appearance(session: &Value, appearance: &Value) -> Value {
    let mut user = session.clone();
    let picked: Map<String, Value> = APPEARANCE
        .iter()
        .filter_map(|key| appearance.get(*key).map(|value| ((*key).to_owned(), value.clone())))
        .collect();
    merge(&mut user, &Value::Object(picked));
    user
}

#[must_use]
pub fn is_moderator(user: &Value) -> bool {
    let developer = text(user, "developerType");
    strings(user, "tags").contains(&"admin_moderator")
        || (!developer.is_empty() && developer != "none")
}

#[must_use]
pub fn is_vrc_plus(user: &Value) -> bool {
    flag(user, "hasVrcPlus") || strings(user, "tags").contains(&"system_supporter")
}

/// The statuses this account may choose, with the key of each name.
#[must_use]
pub fn statuses(user: &Value) -> Vec<(&'static str, &'static str)> {
    let mut all = vec![
        ("join me", "dialog.user.status.join_me"),
        ("active", "dialog.user.status.online"),
        ("ask me", "dialog.user.status.ask_me"),
        ("busy", "dialog.user.status.busy"),
    ];
    if is_moderator(user) {
        all.push(("offline", "dialog.user.status.offline"));
    }
    all
}

#[must_use]
pub fn status_key(status: &str) -> &'static str {
    match status {
        "join me" => "dialog.user.status.join_me",
        "ask me" => "dialog.user.status.ask_me",
        "busy" => "dialog.user.status.busy",
        "offline" => "dialog.user.status.offline",
        _ => "dialog.user.status.online",
    }
}

/// The status in VRChat's spelling, or empty when it is not one.
#[must_use]
pub fn normalize_status(status: &str) -> &'static str {
    match status.trim().to_lowercase().as_str() {
        "active" | "online" => "active",
        "join me" | "joinme" => "join me",
        "ask me" | "askme" => "ask me",
        "busy" => "busy",
        "offline" => "offline",
        _ => "",
    }
}

/// Status texts used before, newest first and without repeats.
#[must_use]
pub fn history(user: &Value) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    for item in array(user, "statusHistory") {
        let found = item.as_str().map(str::trim).unwrap_or_else(|| {
            let status = text(item, "status");
            if status.is_empty() { text(item, "statusDescription") } else { status }
        });
        if !found.is_empty() && !rows.iter().any(|row| row == found) {
            rows.push(found.to_owned());
        }
    }
    rows.truncate(PRESET_LIMIT);
    rows
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preset {
    pub status: String,
    /// `None` leaves the status text alone, as older presets did.
    pub text: Option<String>,
}

#[must_use]
pub fn parse_presets(raw: &str) -> Vec<Preset> {
    serde_json::from_str::<Vec<Value>>(raw)
        .unwrap_or_default()
        .iter()
        .map(|preset| Preset {
            status: normalize_status(text(preset, "status")).to_owned(),
            text: preset.get("statusDescription").map(|v| v.as_str().unwrap_or_default().to_owned()),
        })
        .collect()
}

/// The stored form, the one React writes.
#[must_use]
pub fn presets_json(presets: &[Preset]) -> String {
    let rows: Vec<Value> = presets
        .iter()
        .map(|preset| match &preset.text {
            Some(text) => json!({ "status": preset.status, "statusDescription": text }),
            None => json!({ "status": preset.status }),
        })
        .collect();
    Value::Array(rows).to_string()
}

/// Pronouns arrive as a string, or from older profiles as a list.
#[must_use]
pub fn pronouns(user: &Value) -> String {
    match user.get("pronouns") {
        Some(Value::Array(_)) => strings(user, "pronouns").join(", "),
        _ => text(user, "pronouns").to_owned(),
    }
}

/// Trimmed, non-empty links, no more than the profile shows.
#[must_use]
pub fn clean_links<'a>(links: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    links
        .into_iter()
        .map(|link| clip(link.trim(), LINK_LIMIT))
        .filter(|link| !link.is_empty())
        .take(crate::profilelimits::PROFILE_LIST_LIMIT)
        .collect()
}

/// Which tags to take away and which to add so the languages read `next` in
/// this order: VRChat keeps the order tags were added in.
#[must_use]
pub fn language_changes(now: &[String], next: &[String]) -> (Vec<String>, Vec<String>) {
    let kept = now.iter().zip(next).take_while(|(a, b)| a == b).count();
    let tag = |key: &String| format!("language_{key}");
    (now[kept..].iter().map(tag).collect(), next[kept..].iter().map(tag).collect())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaField {
    Icon,
    Banner,
}

/// What is chosen for a picture: a file, a colour, or (both empty) the avatar.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chosen {
    pub file_id: String,
    /// `#rrggbb`.
    pub color: String,
}

impl Chosen {
    #[must_use]
    pub fn is_avatar(&self) -> bool {
        self.file_id.is_empty() && self.color.is_empty()
    }

    #[must_use]
    pub fn of(user: &Value, field: MediaField) -> Self {
        if field == MediaField::Icon {
            return Self { file_id: extract_file_id(text(user, "userIcon")), color: String::new() };
        }
        let color = banner_color(user);
        let custom = color.is_empty() && text(user, "bannerType") != "avatarBanner";
        let file_id =
            if custom { extract_file_id(text(user, "bannerCustomUrl")) } else { String::new() };
        Self { file_id, color }
    }
}

#[must_use]
pub fn banner_color(user: &Value) -> String {
    let color = text(user, "bannerColor");
    let hex = color.len() == 6 && color.chars().all(|c| c.is_ascii_hexdigit());
    if text(user, "bannerType") == "color" && hex { format!("#{color}") } else { String::new() }
}

/// The profile update that puts `file_id` (empty: the avatar) in `field`.
#[must_use]
pub fn media_update(field: MediaField, endpoint: &str, file_id: &str) -> Value {
    let endpoint = crate::vrchatendpoint::normalize_endpoint_domain(Some(endpoint));
    let url = if file_id.is_empty() {
        String::new()
    } else {
        format!("{endpoint}/file/{file_id}/1")
    };
    match field {
        MediaField::Icon => json!({ "userIcon": url }),
        MediaField::Banner if url.is_empty() => json!({ "bannerType": "avatarBanner" }),
        MediaField::Banner => json!({ "bannerType": "customImage", "bannerCustomUrl": url }),
    }
}

#[must_use]
pub fn color_update(hex: &str) -> Value {
    json!({ "bannerType": "color", "bannerColor": hex.trim_start_matches('#').to_lowercase() })
}

/// Without VRC+ only icons taken with the in-game camera can be used.
#[must_use]
pub fn usable_without_vrc_plus(field: MediaField, file: &Value) -> bool {
    field == MediaField::Icon && strings(file, "tags").contains(&"cameraIcon")
}

/// The newest version's download address.
#[must_use]
pub fn file_url(file: &Value) -> &str {
    array(file, "versions")
        .last()
        .and_then(|version| version.get("file"))
        .map_or("", |file| text(file, "url"))
}

/// `bit-mountain` as `Bit Mountain`.
#[must_use]
pub fn texture_label(id: &str) -> String {
    id.split('-')
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(letters).collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The asset of an inventory item to draw as its thumbnail.
#[must_use]
pub fn item_preview(item: &Value) -> &str {
    let assets = item.pointer("/metadata/assets").and_then(Value::as_array);
    let asset = ["base", "mainAnimation", "introAnimation"].iter().find_map(|kind| {
        assets?
            .iter()
            .find(|asset| text(asset, "type") == *kind && !text(asset, "url").is_empty())
    });
    asset.map_or_else(
        || match text(item, "imageUrl") {
            "" => text(item, "thumbnailUrl"),
            url => url,
        },
        |asset| text(asset, "url"),
    )
}

#[must_use]
pub fn item_name(item: &Value) -> &str {
    [
        text(item, "name"),
        item.get("template").map_or("", |template| text(template, "name")),
        text(item, "displayName"),
        text(item, "id"),
    ]
    .into_iter()
    .find(|name| !name.is_empty())
    .unwrap_or_default()
}
