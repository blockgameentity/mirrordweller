//! Inventory categories, grid density and emoji upload settings, ported 1:1
//! from `src/features/tools/inventoryHelpers.ts`,
//! `src/features/tools/galleryDensity.ts` and
//! `src/features/tools/screenshotTimeline.ts`.

use serde_json::{Map, Value, json};

/// `CATEGORY_ORDER`.
pub static CATEGORY_ORDER: &[&str] = &["emojis", "stickers", "items", "cosmetics"];

/// `INITIAL_INVENTORY_SUB_TABS`.
pub static INITIAL_SUB_TABS: &[(&str, &str)] = &[
    ("emojis", "custom"),
    ("stickers", "custom"),
    ("items", "all"),
    ("cosmetics", "profile-decorations"),
];

/// Where a tab's rows come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    File,
    Inventory,
    Empty,
}

impl Source {
    /// The source's stable key, matching the web string union.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Inventory => "inventory",
            Self::Empty => "empty",
        }
    }
}

/// One inventory tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    pub key: &'static str,
    pub label_key: &'static str,
    pub source: Source,
    pub file_tags: &'static [&'static str],
    pub upload_target: Option<&'static str>,
    /// `types`, `notFlags` and `archived` of the collect params.
    pub types: &'static [&'static str],
    pub not_flags: &'static [&'static str],
    pub archived: bool,
}

impl Tab {
    /// The collect params as JSON, for the repository call.
    #[must_use]
    pub fn params(&self) -> Value {
        let mut object = Map::new();
        if !self.types.is_empty() {
            object.insert(
                "types".into(),
                Value::Array(self.types.iter().map(|t| json!(t)).collect()),
            );
        }
        if !self.not_flags.is_empty() {
            object.insert(
                "notFlags".into(),
                Value::Array(self.not_flags.iter().map(|f| json!(f)).collect()),
            );
        }
        if !self.types.is_empty() || self.archived {
            object.insert("archived".into(), json!(self.archived));
        }
        Value::Object(object)
    }
}

/// A category and its tabs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub key: &'static str,
    pub label_key: &'static str,
    pub tabs: &'static [Tab],
}

const fn file_tab(
    key: &'static str,
    label_key: &'static str,
    file_tags: &'static [&'static str],
    upload_target: &'static str,
) -> Tab {
    Tab {
        key,
        label_key,
        source: Source::File,
        file_tags,
        upload_target: Some(upload_target),
        types: &[],
        not_flags: &[],
        archived: false,
    }
}

const fn inventory_tab(
    key: &'static str,
    label_key: &'static str,
    types: &'static [&'static str],
    not_flags: &'static [&'static str],
    archived: bool,
) -> Tab {
    Tab {
        key,
        label_key,
        source: Source::Inventory,
        file_tags: &[],
        upload_target: None,
        types,
        not_flags,
        archived,
    }
}

const CUSTOM: &str = "dialog.inventory.custom";
const EXCLUSIVE: &str = "dialog.inventory.exclusive";
const ARCHIVED: &str = "dialog.inventory.archived";

static EMOJI_TABS: &[Tab] = &[
    file_tab("custom", CUSTOM, &["emoji", "emojianimated"], "emojis"),
    inventory_tab("exclusive", EXCLUSIVE, &["emoji"], &["ugc"], false),
    inventory_tab("archived", ARCHIVED, &["emoji"], &[], true),
];
static STICKER_TABS: &[Tab] = &[
    file_tab("custom", CUSTOM, &["sticker"], "stickers"),
    inventory_tab("exclusive", EXCLUSIVE, &["sticker"], &["ugc"], false),
    inventory_tab("archived", ARCHIVED, &["sticker"], &[], true),
];
static ITEM_TABS: &[Tab] = &[
    inventory_tab(
        "all",
        "dialog.inventory.all_items",
        &["bundle", "prop"],
        &["ugc"],
        false,
    ),
    inventory_tab("archived", ARCHIVED, &["bundle", "prop"], &[], true),
];
static COSMETIC_TABS: &[Tab] = &[
    inventory_tab(
        "profile-decorations",
        "dialog.inventory.profile_decorations",
        PROFILE_DECORATION_TYPES,
        &["ugc"],
        false,
    ),
    inventory_tab("drones", "dialog.inventory.drones", &["droneskin"], &["ugc"], false),
    inventory_tab("portals", "dialog.inventory.portals", &["portalskin"], &["ugc"], false),
    inventory_tab(
        "warp-effects",
        "dialog.inventory.warp_effects",
        &["warpeffect"],
        &["ugc"],
        false,
    ),
    Tab {
        key: "loading-screens",
        label_key: "dialog.inventory.loading_screens",
        source: Source::Empty,
        file_tags: &[],
        upload_target: None,
        types: &[],
        not_flags: &[],
        archived: false,
    },
    inventory_tab(
        "archived",
        ARCHIVED,
        &[
            "droneskin",
            "portalskin",
            "warpeffect",
            "profileeffect",
            "profileanimation",
            "profileframe",
        ],
        &[],
        true,
    ),
];

/// `PROFILE_DECORATION_ITEM_TYPES`.
pub static PROFILE_DECORATION_TYPES: &[&str] =
    &["profileeffect", "profileanimation", "profileframe"];

/// `CATEGORY_DEFINITIONS`, in `CATEGORY_ORDER`.
pub static CATEGORIES: &[Category] = &[
    Category {
        key: "emojis",
        label_key: "dialog.inventory.emojis",
        tabs: EMOJI_TABS,
    },
    Category {
        key: "stickers",
        label_key: "dialog.inventory.stickers",
        tabs: STICKER_TABS,
    },
    Category {
        key: "items",
        label_key: "dialog.inventory.items",
        tabs: ITEM_TABS,
    },
    Category {
        key: "cosmetics",
        label_key: "dialog.inventory.cosmetics",
        tabs: COSMETIC_TABS,
    },
];

/// Looks a category up.
#[must_use]
pub fn category(key: &str) -> Option<&'static Category> {
    CATEGORIES.iter().find(|category| category.key == key)
}

/// Looks a tab up inside a category.
#[must_use]
pub fn tab(category_key: &str, tab_key: &str) -> Option<&'static Tab> {
    category(category_key)?.tabs.iter().find(|tab| tab.key == tab_key)
}

/// `scopeKey`.
#[must_use]
pub fn scope_key(category: &str, tab: &str) -> String {
    format!("{category}:{tab}")
}

/// `INITIAL_INVENTORY_SUB_TABS` lookup.
#[must_use]
pub fn initial_sub_tab(category: &str) -> Option<&'static str> {
    INITIAL_SUB_TABS
        .iter()
        .find(|(key, _)| *key == category)
        .map(|(_, tab)| *tab)
}

/// `getLatestFileUrl`: the last version's URL, or empty.
#[must_use]
pub fn latest_file_url(file: Option<&Value>) -> String {
    file.and_then(|file| file.get("versions"))
        .and_then(Value::as_array)
        .and_then(|versions| versions.last())
        .and_then(|version| version.get("file"))
        .and_then(|file| file.get("url"))
        .and_then(Value::as_str)
        .map_or_else(String::new, str::to_owned)
}

/// `getUsefulDisplayName`: a display name that is not the id and not a blob tag.
#[must_use]
pub fn useful_display_name(file: Option<&Value>) -> String {
    let field = |key: &str| {
        file.and_then(|file| file.get(key))
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("")
            .to_owned()
    };
    let display_name = field("displayName");
    let name = field("name");
    let id = field("id");
    let visible = if display_name.is_empty() {
        name
    } else {
        display_name
    };
    if visible.is_empty() || visible == id || is_blob_name(&visible) {
        return String::new();
    }
    visible
}

/// `/^file_[\w-]+_blob$/i`.
fn is_blob_name(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("file_").or_else(|| value.strip_prefix("FILE_")) else {
        return false;
    };
    let Some(inner) = rest.strip_suffix("_blob").or_else(|| rest.strip_suffix("_BLOB")) else {
        return false;
    };
    let lowered = value.to_lowercase();
    let trimmed = lowered
        .strip_prefix("file_")
        .and_then(|s| s.strip_suffix("_blob"))
        .unwrap_or("");
    !inner.is_empty()
        && !trimmed.is_empty()
        && trimmed
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}

/// `GalleryGridDensity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]pub enum Density {
    Standard,
    Compact,
    Dense,
}

impl Density {
    /// The density's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Compact => "compact",
            Self::Dense => "dense",
        }
    }
}

/// `DEFAULT_GALLERY_GRID_DENSITY`.
pub const DEFAULT_DENSITY: Density = Density::Standard;

/// `GALLERY_GRID_DENSITY_OPTIONS`.
pub static DENSITY_OPTIONS: [(&str, &str); 3] = [
    ("standard", "dialog.gallery_icons.density_options.standard"),
    ("compact", "dialog.gallery_icons.density_options.compact"),
    ("dense", "dialog.gallery_icons.density_options.dense"),
];

/// A density's tile metrics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DensityConfig {
    pub value: Density,
    pub file_tile_min_width: f32,
    pub prints_tile_min_width: f32,
    pub tile_grid_gap: f32,
}

/// `getGalleryGridDensityConfig`.
#[must_use]
pub fn density_config(density: Density) -> DensityConfig {
    match density {
        Density::Standard => DensityConfig {
            value: Density::Standard,
            file_tile_min_width: 200.0,
            prints_tile_min_width: 280.0,
            tile_grid_gap: 12.0,
        },
        Density::Compact => DensityConfig {
            value: Density::Compact,
            file_tile_min_width: 150.0,
            prints_tile_min_width: 210.0,
            tile_grid_gap: 10.0,
        },
        Density::Dense => DensityConfig {
            value: Density::Dense,
            file_tile_min_width: 120.0,
            prints_tile_min_width: 160.0,
            tile_grid_gap: 8.0,
        },
    }
}

#[path = "inventory_part.rs"]
mod part;
pub use part::*;
