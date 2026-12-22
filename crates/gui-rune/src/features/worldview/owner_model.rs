//! What the author changes: the drafts behind the edit dialogs and the request
//! each one turns into.

use rune::TextEdit;
use vrcx_0_contracts::vrchat_requests::WorldUpdateRequest;

use super::model::World;
use crate::i18n;

/// The fields of one update, all left alone.
#[must_use]
pub fn patch(id: &str) -> WorldUpdateRequest {
    WorldUpdateRequest {
        id: id.to_owned(),
        name: None,
        description: None,
        capacity: None,
        recommended_capacity: None,
        preview_youtube_id: None,
        tags: None,
        url_list: None,
        disabled_prop_abilities: None,
    }
}

/// Name, description, capacities and the preview video.
#[derive(Debug, Clone, Default)]
pub struct Details {
    pub name: TextEdit,
    pub description: TextEdit,
    pub capacity: TextEdit,
    pub recommended: TextEdit,
    pub youtube: TextEdit,
}

impl Details {
    #[must_use]
    pub fn of(world: &World) -> Self {
        Self {
            name: TextEdit::new(world.name.clone()),
            description: TextEdit::new(world.description.clone()),
            capacity: TextEdit::new(world.capacity.to_string()),
            recommended: TextEdit::new(world.recommended_capacity.to_string()),
            youtube: TextEdit::new(world.preview_youtube_id.clone()),
        }
    }

    /// Only what differs from the world, or why it cannot be saved. `None`
    /// inside `Ok` means nothing changed.
    pub fn request(&self, world: &World) -> Result<Option<WorldUpdateRequest>, String> {
        let mut out = patch(&world.id);
        if self.name.text() != world.name {
            out.name = Some(self.name.text().to_owned());
        }
        if self.description.text() != world.description {
            out.description = Some(self.description.text().to_owned());
        }
        let capacity = |edit: &TextEdit, old: i64, key: &str| -> Result<Option<i32>, String> {
            let raw = edit.text().trim();
            if raw == old.to_string() {
                return Ok(None);
            }
            match raw.parse::<i32>() {
                Ok(value) if value > 0 => Ok(Some(value)),
                _ => Err(i18n::display_with(
                    "dialog.world.dynamic.value_must_be_a_positive_number",
                    &[("value", &i18n::display(key))],
                )),
            }
        };
        out.capacity = capacity(&self.capacity, world.capacity, "dialog.world.info.capacity")?;
        out.recommended_capacity =
            capacity(&self.recommended, world.recommended_capacity, "dialog.world.label.recommended_capacity")?;
        let youtube = youtube_id(self.youtube.text())
            .ok_or_else(|| i18n::display("dialog.world.label.youtube_preview_must_be_a_video_id_or_valid_url"))?;
        if youtube != world.preview_youtube_id {
            out.preview_youtube_id = Some(youtube);
        }
        Ok((out != patch(&world.id)).then_some(out))
    }
}

/// A video ID from an ID or a link; `None` when a long value is not a URL.
#[must_use]
pub fn youtube_id(input: &str) -> Option<String> {
    let value = input.trim();
    if value.chars().count() <= 11 {
        return Some(value.to_owned());
    }
    let (_, rest) = value.split_once("://")?;
    let (rest, _) = rest.split_once('#').unwrap_or((rest, ""));
    let (address, query) = rest.split_once('?').unwrap_or((rest, ""));
    let path = address.split_once('/').map_or("", |(_, path)| path);
    let from_query = query.split('&').find_map(|pair| pair.strip_prefix("v=")).unwrap_or_default();
    Some(if from_query.len() == 11 {
        from_query.to_owned()
    } else if path.len() == 11 {
        path.to_owned()
    } else {
        value.to_owned()
    })
}

pub const CONTENT_OPTIONS: [&str; 5] =
    ["content_horror", "content_gore", "content_violence", "content_adult", "content_sex"];

/// Default content an author can switch off, with its label.
pub const DEFAULT_CONTENT: [(&str, &str); 6] = [
    ("feature_emoji_disabled", "dialog.gallery_icons.emoji"),
    ("feature_stickers_disabled", "dialog.gallery_icons.stickers"),
    ("feature_pedestals_disabled", "dialog.world.tags.pedestals"),
    ("feature_prints_disabled", "dialog.gallery_icons.prints"),
    ("feature_drones_disabled", "dialog.inventory.drones"),
    ("feature_props_disabled", "dialog.inventory.items"),
];

pub const AVATAR_SCALING: &str = "feature_avatar_scaling_disabled";
pub const FOCUS_VIEW: &str = "feature_focus_view_disabled";
pub const THIRD_PERSON: &str = "feature_third_person_view_disabled";
pub const DEBUG: &str = "debug_allowed";
const PLAYER_MOVEMENT: &str = "player_movement";

/// The warnings, settings and author tags dialog.
#[derive(Debug, Clone, Default)]
pub struct Tags {
    /// The managed tags that are on: features, warnings and debugging.
    pub on: Vec<String>,
    pub author: TextEdit,
    pub content: TextEdit,
    pub props_move_players: bool,
}

fn csv(text: &str) -> impl Iterator<Item = &str> {
    text.split(',').map(str::trim).filter(|part| !part.is_empty())
}

/// A warning named in the text box, keeping the tag the world already has.
fn content_tag(name: &str, existing: &[String]) -> Option<String> {
    let lower = name.to_lowercase();
    let bare = lower.strip_prefix("content_").unwrap_or(&lower);
    if bare.is_empty() {
        return None;
    }
    let known = existing.iter().find(|tag| {
        tag.strip_prefix("content_").is_some_and(|suffix| suffix.eq_ignore_ascii_case(bare))
    });
    Some(known.cloned().unwrap_or_else(|| format!("content_{bare}")))
}

impl Tags {
    #[must_use]
    pub fn of(world: &World) -> Self {
        let author: Vec<&str> = world.author_tags();
        let content: Vec<&str> =
            world.tags.iter().filter_map(|tag| tag.strip_prefix("content_")).collect();
        let abilities = world.raw.get("disabledPropAbilities").and_then(|v| v.as_array());
        Self {
            on: world.tags.iter().filter(|tag| explicit(tag) || tag.starts_with("content_")).cloned().collect(),
            author: TextEdit::new(author.join(",")),
            content: TextEdit::new(content.join(",")),
            props_move_players: !abilities
                .is_some_and(|list| list.iter().any(|it| it.as_str() == Some(PLAYER_MOVEMENT))),
        }
    }

    #[must_use]
    pub fn has(&self, tag: &str) -> bool {
        self.on.iter().any(|it| it == tag)
    }

    /// Ticks or clears a box; warnings also follow into the text box.
    pub fn toggle(&mut self, tag: &str) {
        if self.has(tag) {
            self.on.retain(|it| it != tag);
        } else {
            self.on.push(tag.to_owned());
        }
        if tag.starts_with("content_") {
            let text: Vec<&str> = self.on.iter().filter_map(|it| it.strip_prefix("content_")).collect();
            self.content = TextEdit::new(text.join(","));
        }
    }

    /// The text box is the list of warnings; the boxes follow it.
    pub fn sync_content(&mut self, existing: &[String]) {
        let typed: Vec<String> =
            csv(self.content.text()).filter_map(|name| content_tag(name, existing)).collect();
        self.on.retain(|tag| !tag.starts_with("content_"));
        for tag in typed {
            if !self.has(&tag) {
                self.on.push(tag);
            }
        }
    }

    /// The world's tags with the managed ones replaced; the rest are kept.
    #[must_use]
    pub fn request(&self, world: &World) -> WorldUpdateRequest {
        let mut tags: Vec<String> = world.tags.iter().filter(|tag| !managed(tag)).cloned().collect();
        tags.extend(csv(self.author.text()).map(|name| format!("author_tag_{name}")));
        tags.extend(csv(self.content.text()).filter_map(|name| content_tag(name, &world.tags)));
        tags.extend(self.on.iter().filter(|tag| explicit(tag)).cloned());
        let mut seen = std::collections::HashSet::new();
        tags.retain(|tag| seen.insert(tag.clone()));

        let mut abilities: Vec<String> = world
            .raw
            .get("disabledPropAbilities")
            .and_then(|v| v.as_array())
            .map(|list| list.iter().filter_map(|v| v.as_str()).map(str::to_owned).collect())
            .unwrap_or_default();
        abilities.retain(|it| it != PLAYER_MOVEMENT);
        if !self.props_move_players {
            abilities.push(PLAYER_MOVEMENT.to_owned());
        }

        let mut out = patch(&world.id);
        out.tags = Some(tags);
        out.disabled_prop_abilities = Some(abilities);
        out
    }
}

fn explicit(tag: &str) -> bool {
    [AVATAR_SCALING, FOCUS_VIEW, THIRD_PERSON, DEBUG].contains(&tag)
        || DEFAULT_CONTENT.iter().any(|(it, _)| *it == tag)
}

fn managed(tag: &str) -> bool {
    tag.starts_with("author_tag_") || tag.starts_with("content_") || explicit(tag)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn world() -> World {
        World::parse(json!({
            "id": "wrld_a", "name": "Old", "capacity": 32, "recommendedCapacity": 16,
            "tags": ["system_approved", "author_tag_chill", "content_Gore", "feature_emoji_disabled"],
        }))
        .expect("a world")
    }

    #[test]
    fn saving_details_sends_only_what_changed() {
        let mut draft = Details::of(&world());
        assert_eq!(draft.request(&world()), Ok(None));
        draft.name = TextEdit::new("New");
        let sent = draft.request(&world()).expect("valid").expect("changed");
        assert_eq!((sent.name.as_deref(), sent.capacity), (Some("New"), None));
        draft.capacity = TextEdit::new("0");
        assert!(draft.request(&world()).is_err());
    }

    #[test]
    fn a_video_link_becomes_its_id() {
        assert_eq!(youtube_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ"), Some("dQw4w9WgXcQ".into()));
        assert_eq!(youtube_id("https://youtu.be/dQw4w9WgXcQ"), Some("dQw4w9WgXcQ".into()));
        assert_eq!(youtube_id("not a link at all"), None);
    }

    #[test]
    fn saving_tags_keeps_the_ones_the_dialog_does_not_manage() {
        let mut draft = Tags::of(&world());
        draft.toggle(FOCUS_VIEW);
        draft.toggle("feature_emoji_disabled");
        draft.props_move_players = false;
        let sent = draft.request(&world());
        assert_eq!(
            sent.tags.expect("tags"),
            ["system_approved", "author_tag_chill", "content_Gore", FOCUS_VIEW]
        );
        assert_eq!(sent.disabled_prop_abilities, Some(vec![PLAYER_MOVEMENT.to_owned()]));
    }
}
