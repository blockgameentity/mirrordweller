//! Favorites sorting and density, ported 1:1 from
//! `src/features/favorites/favoritesItems.ts` and
//! `src/features/favorites/favoritesDensity.ts`.

/// `FavoriteKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Kind {
    /// The default the derive picks; every caller passes a kind explicitly.
    #[default]
    Friend,
    World,
    Avatar,
}

impl Kind {
    /// The kind's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Friend => "friend",
            Self::World => "world",
            Self::Avatar => "avatar",
        }
    }
}

/// `FavoriteSortValue`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SortValue {
    Name,
    Date,
    Players,
    Custom,
}

impl SortValue {
    /// `DEFAULT_SORT_VALUE`.
    pub const DEFAULT: SortValue = SortValue::Date;

    /// The sort's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Date => "date",
            Self::Players => "players",
            Self::Custom => "custom",
        }
    }

    /// Parses a stored key, mapping anything unknown to `None`.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "name" => Some(Self::Name),
            "date" => Some(Self::Date),
            "players" => Some(Self::Players),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }

    /// `SORT_VALUES_BY_KIND`: which sorts a kind offers.
    #[must_use]
    pub fn allowed_for(self, kind: Kind) -> bool {
        match kind {
            Kind::World => true,
            Kind::Friend | Kind::Avatar => self != Self::Players,
        }
    }
}

/// `normalizeFavoriteSortValue`: unknown or kind-inappropriate sorts fall back
/// to `date`.
#[must_use]
pub fn normalize_sort_value(kind: Kind, value: Option<&str>) -> SortValue {
    let trimmed = value.unwrap_or("").trim();
    match SortValue::parse(trimmed) {
        Some(sort) if sort.allowed_for(kind) => sort,
        _ => SortValue::DEFAULT,
    }
}

/// `normalizeFavoriteSearchValue`.
#[must_use]
pub fn normalize_search_value(value: &str) -> String {
    value.trim().to_lowercase()
}

/// `normalizeFavoriteEntityId`: any value collapses to its trimmed text.
#[must_use]
pub fn normalize_entity_id(value: Option<&str>) -> String {
    value.unwrap_or("").trim().to_owned()
}

/// A sortable favorite, as `SortableFavoriteItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SortableItem {
    pub id: String,
    pub title: String,
    pub order_index: Option<i64>,
    pub custom_index: Option<i64>,
    pub player_count: Option<i64>,
}

/// Case-insensitive, locale-free title comparison.
///
/// The web build uses `localeCompare` with `sensitivity: 'base'`, which ignores
/// case and accents. This port compares the case-folded strings, which is the
/// same ordering for the ASCII titles the app shows.
fn compare_titles(left: &str, right: &str) -> std::cmp::Ordering {
    left.to_lowercase().cmp(&right.to_lowercase())
}

/// `sortFavoriteItems`: players descending, then custom index, then order
/// index, then title, then id. The sort is stable.
#[must_use]
pub fn sort_items(items: &[SortableItem], sort_value: SortValue) -> Vec<SortableItem> {
    let mut out = items.to_vec();
    out.sort_by(|left, right| {
        if sort_value == SortValue::Players {
            let delta = right.player_count.unwrap_or(0) - left.player_count.unwrap_or(0);
            if delta != 0 {
                return delta.cmp(&0);
            }
            return std::cmp::Ordering::Equal;
        }
        if sort_value == SortValue::Custom {
            let delta = left.custom_index.unwrap_or(-1) - right.custom_index.unwrap_or(-1);
            if delta != 0 {
                return delta.cmp(&0);
            }
        }
        if sort_value == SortValue::Date || sort_value == SortValue::Custom {
            let left_order = left.order_index.unwrap_or(i64::MAX);
            let right_order = right.order_index.unwrap_or(i64::MAX);
            let delta = left_order - right_order;
            if delta != 0 {
                return delta.cmp(&0);
            }
        }
        let title = compare_titles(&left.title, &right.title);
        if title != std::cmp::Ordering::Equal {
            return title;
        }
        left.id.cmp(&right.id)
    });
    out
}

/// `favoriteGroupType`: the API favorite type a group of this kind uses.
#[must_use]
pub fn group_type(kind: Kind, group_type: Option<&str>) -> &'static str {
    match group_type {
        Some("avatar") => "avatar",
        Some("world") => "world",
        Some("vrcPlusWorld") => "vrcPlusWorld",
        Some("friend") => "friend",
        _ => match kind {
            Kind::World => "world",
            Kind::Friend => "friend",
            Kind::Avatar => "avatar",
        },
    }
}

/// `FavoritesDensity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Density {
    Standard,
    Compact,
}

impl Density {
    /// The density's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Compact => "compact",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "standard" => Some(Self::Standard),
            "compact" => Some(Self::Compact),
            _ => None,
        }
    }
}

/// `DEFAULT_FAVORITES_DENSITY_BY_KIND`.
#[must_use]
pub fn default_density(kind: Kind) -> Density {
    match kind {
        Kind::Friend => Density::Compact,
        Kind::World | Kind::Avatar => Density::Standard,
    }
}

/// `FAVORITES_DENSITY_OPTIONS`: the values and label keys the picker offers.
pub const DENSITY_OPTIONS: [(&str, &str); 2] = [
    ("standard", "view.friends_locations.density_options.standard"),
    ("compact", "view.friends_locations.density_options.compact"),
];

/// `sanitizeFavoritesDensity`.
#[must_use]
pub fn sanitize_density(kind: Kind, value: Option<&str>) -> Density {
    value
        .map(str::trim)
        .and_then(Density::parse)
        .unwrap_or_else(|| default_density(kind))
}

/// `FAVORITES_GROUP_LABEL_EXTRA_HEIGHT`.
pub const GROUP_LABEL_EXTRA_HEIGHT: f32 = 16.0;

/// A density config, keeping the two layouts the app has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DensityConfig {
    /// A media tile with text underneath.
    Cover {
        value: Density,
        grid_min_width: f32,
        grid_gap: f32,
        text_area_height: f32,
        image_aspect_ratio: f32,
    },
    /// A row with media on the left.
    Row {
        value: Density,
        grid_min_width: f32,
        grid_gap: f32,
        row_height: f32,
        media_width: f32,
        media_height: f32,
    },
}

impl DensityConfig {
    /// The density this config describes.
    #[must_use]
    pub fn value(self) -> Density {
        match self {
            Self::Cover { value, .. } | Self::Row { value, .. } => value,
        }
    }

    /// `layout`.
    #[must_use]
    pub fn layout(self) -> &'static str {
        match self {
            Self::Cover { .. } => "cover",
            Self::Row { .. } => "row",
        }
    }

    /// `gridMinWidth`.
    #[must_use]
    pub fn grid_min_width(self) -> f32 {
        match self {
            Self::Cover { grid_min_width, .. } | Self::Row { grid_min_width, .. } => grid_min_width,
        }
    }

    /// `gridGap`.
    #[must_use]
    pub fn grid_gap(self) -> f32 {
        match self {
            Self::Cover { grid_gap, .. } | Self::Row { grid_gap, .. } => grid_gap,
        }
    }
}

const WORLD_AVATAR_STANDARD: DensityConfig = DensityConfig::Cover {
    value: Density::Standard,
    grid_min_width: 220.0,
    grid_gap: 10.0,
    text_area_height: 60.0,
    image_aspect_ratio: 4.0 / 3.0,
};

const WORLD_AVATAR_COMPACT: DensityConfig = DensityConfig::Row {
    value: Density::Compact,
    grid_min_width: 240.0,
    grid_gap: 8.0,
    row_height: 60.0,
    media_width: 64.0,
    media_height: 48.0,
};

const FRIEND_STANDARD: DensityConfig = DensityConfig::Row {
    value: Density::Standard,
    grid_min_width: 260.0,
    grid_gap: 10.0,
    row_height: 72.0,
    media_width: 44.0,
    media_height: 44.0,
};

const FRIEND_COMPACT: DensityConfig = DensityConfig::Row {
    value: Density::Compact,
    grid_min_width: 260.0,
    grid_gap: 8.0,
    row_height: 52.0,
    media_width: 36.0,
    media_height: 36.0,
};

/// `getFavoritesDensityConfig`.
#[must_use]
pub fn density_config(kind: Kind, value: Option<&str>) -> DensityConfig {
    let density = sanitize_density(kind, value);
    match (kind, density) {
        (Kind::Friend, Density::Standard) => FRIEND_STANDARD,
        (Kind::Friend, Density::Compact) => FRIEND_COMPACT,
        (Kind::World | Kind::Avatar, Density::Standard) => WORLD_AVATAR_STANDARD,
        (Kind::World | Kind::Avatar, Density::Compact) => WORLD_AVATAR_COMPACT,
    }
}

/// `getFavoritesCardHeight`: a cover tile scales with the column, a row does not.
#[must_use]
pub fn card_height(config: DensityConfig, column_width: f32, show_group_label: bool) -> f32 {
    let group_extra = if show_group_label {
        GROUP_LABEL_EXTRA_HEIGHT
    } else {
        0.0
    };
    match config {
        DensityConfig::Cover {
            text_area_height,
            image_aspect_ratio,
            ..
        } => (column_width / image_aspect_ratio).round() + text_area_height + group_extra,
        DensityConfig::Row { row_height, .. } => row_height + group_extra,
    }
}

#[cfg(test)]
#[path = "favorites_tests.rs"]
mod tests;
