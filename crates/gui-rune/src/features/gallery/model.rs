//! Turning VRChat's JSON into the items the grids draw.

use chrono::{DateTime, Local};
use serde_json::Value;

use super::state::Item;
use crate::gallery::Tab;
use crate::inventory::{latest_file_url, useful_display_name};

/// The string at `pointer`, or empty.
pub fn text_at<'a>(value: &'a Value, pointer: &str) -> &'a str {
    value.pointer(pointer).and_then(Value::as_str).unwrap_or("")
}

/// The first of `pointers` that holds some text.
fn first<'a>(value: &'a Value, pointers: &[&str]) -> &'a str {
    pointers
        .iter()
        .map(|pointer| text_at(value, pointer))
        .find(|text| !text.is_empty())
        .unwrap_or("")
}

/// `.../file/{id}/{version}/file` as the resized `.../image/{id}/{version}/{size}`.
pub fn sized_url(url: &str, size: u32) -> String {
    let trimmed = url.trim_end_matches('/');
    let Some(stem) = trimmed.strip_suffix("/file") else { return url.to_owned() };
    if !stem.contains("/file/file_") {
        return url.to_owned();
    }
    format!("{}/{size}", stem.replacen("/file/file_", "/image/file_", 1))
}

/// An ISO timestamp in local time, or the text as it came.
pub fn when(value: &str) -> String {
    DateTime::parse_from_rfc3339(value).map_or_else(
        |_| value.to_owned(),
        |date| date.with_timezone(&Local).format("%-d %B %Y, %H:%M").to_string(),
    )
}

fn number(value: &Value, key: &str) -> Option<u64> {
    let field = value.get(key)?;
    field.as_u64().or_else(|| field.as_str()?.parse().ok()).filter(|n| *n > 0)
}

/// A file of the gallery, icon, emoji or sticker lists.
pub fn file_item(file: &Value) -> Item {
    let id = text_at(file, "/id").to_owned();
    let url = latest_file_url(Some(file));
    let name = useful_display_name(Some(file));
    let mut badges = Vec::new();
    let tags = file.get("tags").and_then(Value::as_array);
    let emoji = tags.is_some_and(|tags| {
        tags.iter().any(|tag| tag == "emoji" || tag == "emojianimated")
    });
    if emoji {
        badges.extend(super::emoji::style_label(text_at(file, "/animationStyle")));
        if text_at(file, "/loopStyle").eq_ignore_ascii_case("pingpong") {
            badges.push(crate::i18n::display("dialog.gallery_icons.emoji_loop_pingpong"));
        }
        for (key, unit) in [("framesOverTime", "view.tools.label.fps"), ("frames", "view.tools.label.frames")] {
            if let Some(n) = number(file, key) {
                badges.push(format!("{n} {}", crate::i18n::display(unit)));
            }
        }
    }
    Item {
        image: sized_url(&url, 256),
        preview: url,
        id,
        // Often empty: an id says nothing, and the details have it.
        title: name,
        badges,
        raw: file.clone(),
        ..Item::default()
    }
}

/// Newest first, each file once.
pub fn file_items(lists: Vec<Value>) -> Vec<Item> {
    let mut seen = std::collections::HashSet::new();
    let mut items: Vec<Item> = lists
        .iter()
        .filter_map(Value::as_array)
        .flatten()
        .filter(|file| seen.insert(text_at(file, "/id").to_owned()))
        .map(file_item)
        .collect();
    items.reverse();
    items
}

pub fn print_item(print: &Value) -> Item {
    let image = text_at(print, "/files/image").to_owned();
    let stamp = first(print, &["/timestamp", "/createdAt"]);
    let world = text_at(print, "/worldName");
    let note = [world, &when(stamp)]
        .iter()
        .filter(|part| !part.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" \u{b7} ");
    Item {
        id: text_at(print, "/id").to_owned(),
        title: text_at(print, "/note").to_owned(),
        note,
        preview: image.clone(),
        image,
        raw: print.clone(),
        ..Item::default()
    }
}

/// Prints, newest first.
pub fn print_items(list: &Value) -> Vec<Item> {
    let mut prints: Vec<&Value> = list.as_array().map(|list| list.iter().collect()).unwrap_or_default();
    prints.sort_by(|a, b| {
        first(b, &["/timestamp", "/createdAt"]).cmp(first(a, &["/timestamp", "/createdAt"]))
    });
    prints.into_iter().map(print_item).collect()
}

/// The inventory item's type, lower case.
pub fn item_type(item: &Value) -> String {
    first(item, &["/itemType", "/type", "/item/type"]).to_lowercase()
}

pub fn type_label(kind: &str) -> String {
    let key = match kind {
        "iconframe" | "profileframe" => "dialog.inventory.icon_frame",
        "profileeffect" => "dialog.inventory.profile_effect",
        "nameplateeffect" | "profileanimation" => "dialog.inventory.nameplate_effect",
        _ => return kind.to_owned(),
    };
    crate::i18n::display(key)
}

/// The animation a decoration plays, else its picture.
fn decoration_preview(item: &Value, image: &str) -> String {
    let assets = item.pointer("/metadata/assets").and_then(Value::as_array);
    ["mainAnimation", "introAnimation", "base"]
        .iter()
        .find_map(|wanted| {
            assets?
                .iter()
                .find(|asset| asset.get("type").and_then(Value::as_str) == Some(wanted))
                .map(|asset| text_at(asset, "/url").to_owned())
                .filter(|url| !url.is_empty())
        })
        .unwrap_or_else(|| image.to_owned())
}

pub fn stock_item(item: &Value) -> Item {
    let image = first(item, &[
        "/imageUrl",
        "/thumbnailUrl",
        "/item/imageUrl",
        "/item/thumbnailUrl",
        "/template/imageUrl",
        "/template/thumbnailUrl",
        "/metadata/imageUrl",
    ]);
    let id = text_at(item, "/id").to_owned();
    let name = first(item, &["/name", "/item/name", "/template/name", "/displayName"]);
    let kind = item_type(item);
    let mut badges = Vec::new();
    if !kind.is_empty() {
        badges.push(type_label(&kind));
    }
    if item.get("isArchived").and_then(Value::as_bool).unwrap_or(false) {
        badges.push(crate::i18n::display("dialog.inventory.archived"));
    }
    let created = text_at(item, "/created_at");
    let mut note =
        first(item, &["/description", "/item/description", "/template/description"]).to_owned();
    if !created.is_empty() {
        let date = when(created);
        note = if note.is_empty() { date } else { format!("{note}\n{date}") };
    }
    Item {
        title: if name.is_empty() { id.clone() } else { name.to_owned() },
        preview: decoration_preview(item, image),
        image: image.to_owned(),
        note,
        badges,
        id,
        raw: item.clone(),
        ..Item::default()
    }
}

/// The API tag and largest count of a file tab.
pub fn file_tag(tab: Tab) -> &'static str {
    match tab {
        Tab::Icons => "icon",
        _ => "gallery",
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn file_urls_become_sized_image_urls() {
        let url = "https://api.vrchat.cloud/api/1/file/file_ab/2/file";
        assert_eq!(sized_url(url, 256), "https://api.vrchat.cloud/api/1/image/file_ab/2/256");
        assert_eq!(sized_url("https://x.test/a.png", 256), "https://x.test/a.png");
    }

    #[test]
    fn files_are_listed_once_and_newest_first() {
        let items = file_items(vec![json!([{"id": "file_1"}, {"id": "file_2"}]), json!([{"id": "file_2"}])]);
        let ids: Vec<&str> = items.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids, ["file_2", "file_1"]);
    }

    #[test]
    fn prints_sort_by_their_time() {
        let items = print_items(&json!([
            {"id": "a", "createdAt": "2026-01-01T00:00:00Z"},
            {"id": "b", "timestamp": "2026-02-01T00:00:00Z"},
        ]));
        assert_eq!(items[0].id, "b");
    }

    #[test]
    fn an_emoji_shows_its_style_and_no_id() {
        let still = file_item(&json!({
            "id": "file_936b718c-0000", "tags": ["emoji"], "animationStyle": "stop", "loopStyle": "linear",
        }));
        assert_eq!((still.title.as_str(), still.badges.len()), ("", 0));
        let moving = file_item(&json!({
            "id": "file_1", "name": "Wave", "tags": ["emoji"], "animationStyle": "zzz",
        }));
        assert_eq!((moving.title.as_str(), moving.badges), ("Wave", vec!["ZZZ".to_owned()]));
    }
}
