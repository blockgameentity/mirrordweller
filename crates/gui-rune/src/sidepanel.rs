//! The right-hand side panel, ported from `src/components/sidebar/SidePanel.tsx`,
//! `FriendsSidebar.tsx`, `world-rooms/worldRoomsModel.ts` and
//! `src/shared/utils/sidebarTabLayout.ts`.
//!
//! The panel is a rail of tabs (friends, groups, favourite collections, world
//! rooms) beside a filtered list. The tab layout is the same normalised JSON the
//! web build stores, so a saved layout applies unchanged.

use serde_json::Value;

use rune::tok::{radius, space, type_};
use rune::{El, col, el, row, text, text_input};
use rune::TextStyle;

use crate::state::{FriendRow, State};
use crate::theme::Palette;

/// `SidebarSystemTabId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SystemTab {
    #[default]
    Friends,
    Groups,
}

impl SystemTab {
    /// The tab's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Friends => "friends",
            Self::Groups => "groups",
        }
    }

    /// The tab's default icon key.
    #[must_use]
    pub fn icon(self) -> &'static str {
        match self {
            Self::Friends => "lucide:UserRound",
            Self::Groups => "lucide:UsersRound",
        }
    }

    /// `sidebarTabFallbackIcon`.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "friends" => Some(Self::Friends),
            "groups" => Some(Self::Groups),
            _ => None,
        }
    }
}

/// `SidebarTabLayoutItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabItem {
    /// A `system` tab: friends or groups.
    System {
        key: SystemTab,
        icon: String,
        visible: bool,
    },
    /// A `favoriteCollection` tab.
    FavoriteCollection {
        id: String,
        name: String,
        icon: String,
        visible: bool,
        source_group_keys: Vec<String>,
    },
    /// A `worldRooms` tab.
    WorldRooms {
        id: String,
        world_id: String,
        name: String,
        visible: bool,
    },
}

impl TabItem {
    /// The item's id, which is also its tab value.
    #[must_use]
    pub fn id(&self) -> &str {
        match self {
            Self::System { key, .. } => key.key(),
            Self::FavoriteCollection { id, .. } | Self::WorldRooms { id, .. } => id,
        }
    }

    /// The item's icon key.
    #[must_use]
    pub fn icon(&self) -> &str {
        match self {
            Self::System { icon, .. } | Self::FavoriteCollection { icon, .. } => icon,
            Self::WorldRooms { .. } => "lucide:DoorOpen",
        }
    }

    /// The name the rail and the tab list show.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::System { key, .. } => key.key().to_owned(),
            Self::FavoriteCollection { name, .. } | Self::WorldRooms { name, .. } => name.clone(),
        }
    }

    /// `visible`.
    #[must_use]
    pub fn visible(&self) -> bool {
        match self {
            Self::System { visible, .. }
            | Self::FavoriteCollection { visible, .. }
            | Self::WorldRooms { visible, .. } => *visible,
        }
    }

    /// Sets `visible` in place.
    pub fn set_visible(&mut self, on: bool) {
        match self {
            Self::System { visible, .. }
            | Self::FavoriteCollection { visible, .. }
            | Self::WorldRooms { visible, .. } => *visible = on,
        }
    }

    /// The JSON the web build stores this item as.
    #[must_use]
    pub fn to_json(&self) -> Value {
        match self {
            Self::System { key, icon, visible } => serde_json::json!({
                "id": key.key(),
                "type": "system",
                "systemTab": key.key(),
                "icon": icon,
                "visible": visible,
            }),
            Self::FavoriteCollection {
                id,
                name,
                icon,
                visible,
                source_group_keys,
            } => serde_json::json!({
                "id": id,
                "type": "favoriteCollection",
                "name": name,
                "icon": icon,
                "visible": visible,
                "sourceGroupKeys": source_group_keys,
            }),
            Self::WorldRooms {
                id,
                world_id,
                name,
                visible,
            } => serde_json::json!({
                "id": id,
                "type": "worldRooms",
                "worldId": world_id,
                "name": name,
                "visible": visible,
            }),
        }
    }
}

/// `DEFAULT_SIDEBAR_TAB_LAYOUT`.
#[must_use]
pub fn default_layout() -> Vec<TabItem> {
    vec![
        TabItem::System {
            key: SystemTab::Friends,
            icon: SystemTab::Friends.icon().to_owned(),
            visible: true,
        },
        TabItem::System {
            key: SystemTab::Groups,
            icon: SystemTab::Groups.icon().to_owned(),
            visible: true,
        },
    ]
}

fn normalize_text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.trim().to_owned(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string().trim().to_owned(),
    }
}

fn unique_strings(value: Option<&Value>) -> Vec<String> {
    let Some(Value::Array(items)) = value else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for item in items {
        let text = normalize_text(Some(item));
        if !text.is_empty() && !out.iter().any(|existing| existing == &text) {
            out.push(text);
        }
    }
    out
}

/// `normalizeNavIconKey`'s observable half: a non-empty string, else the
/// fallback.
fn icon_key(value: Option<&Value>, fallback: &str) -> String {
    let key = normalize_text(value);
    if key.is_empty() {
        fallback.to_owned()
    } else {
        key
    }
}

/// `parseLayoutValue`: the stored value, or an empty array.
fn parse_layout_value(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(items) => items.clone(),
        Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return Vec::new();
            }
            match serde_json::from_str::<Value>(trimmed) {
                Ok(Value::Array(items)) => items,
                _ => Vec::new(),
            }
        }
        _ => Vec::new(),
    }
}

/// `normalizeSidebarTabLayout`: every item validated, the two system tabs
/// guaranteed, friends first and groups last.
#[must_use]
pub fn normalize_layout(value: &Value) -> Vec<TabItem> {
    let mut out: Vec<TabItem> = Vec::new();
    let mut seen_system: Vec<SystemTab> = Vec::new();
    let mut seen_ids: Vec<String> = Vec::new();
    let mut seen_worlds: Vec<String> = Vec::new();

    for raw in parse_layout_value(value) {
        let Value::Object(_) = &raw else {
            continue;
        };
        let kind = raw.get("type").and_then(Value::as_str).unwrap_or("");
        if kind == "system" {
            let name = {
                let explicit = normalize_text(raw.get("systemTab"));
                if explicit.is_empty() {
                    normalize_text(raw.get("id"))
                } else {
                    explicit
                }
            };
            let Some(system) = SystemTab::parse(&name) else {
                continue;
            };
            if seen_system.contains(&system) {
                continue;
            }
            // The friends tab is always visible; groups follow the stored flag.
            let visible = match system {
                SystemTab::Friends => true,
                SystemTab::Groups => raw.get("visible") != Some(&Value::Bool(false)),
            };
            out.push(TabItem::System {
                key: system,
                icon: icon_key(raw.get("icon"), system.icon()),
                visible,
            });
            seen_system.push(system);
            continue;
        }
        if kind == "favoriteCollection" {
            let id = normalize_text(raw.get("id"));
            if id.is_empty() || seen_ids.iter().any(|seen| seen == &id) {
                continue;
            }
            seen_ids.push(id.clone());
            let name = {
                let name = normalize_text(raw.get("name"));
                if name.is_empty() {
                    "Favorite Collection".to_owned()
                } else {
                    name
                }
            };
            out.push(TabItem::FavoriteCollection {
                id,
                name,
                icon: icon_key(raw.get("icon"), "lucide:UserStar"),
                visible: raw.get("visible") != Some(&Value::Bool(false)),
                source_group_keys: unique_strings(raw.get("sourceGroupKeys")),
            });
            continue;
        }
        if kind == "worldRooms" {
            let id = normalize_text(raw.get("id"));
            let world_id = normalize_text(raw.get("worldId"));
            if id.is_empty()
                || !world_id.starts_with("wrld_")
                || seen_ids.iter().any(|seen| seen == &id)
                || seen_worlds.iter().any(|seen| seen == &world_id)
            {
                continue;
            }
            seen_ids.push(id.clone());
            seen_worlds.push(world_id.clone());
            let name = {
                let name = normalize_text(raw.get("name"));
                if name.is_empty() {
                    world_id.clone()
                } else {
                    name
                }
            };
            out.push(TabItem::WorldRooms {
                id,
                world_id,
                name,
                visible: raw.get("visible") != Some(&Value::Bool(false)),
            });
        }
    }

    if !seen_system.contains(&SystemTab::Friends) {
        out.insert(
            0,
            TabItem::System {
                key: SystemTab::Friends,
                icon: SystemTab::Friends.icon().to_owned(),
                visible: true,
            },
        );
    }
    if !seen_system.contains(&SystemTab::Groups) {
        out.push(TabItem::System {
            key: SystemTab::Groups,
            icon: SystemTab::Groups.icon().to_owned(),
            visible: true,
        });
    }
    out
}

#[path = "sidepanel_split.rs"]
mod split;
pub use split::*;
