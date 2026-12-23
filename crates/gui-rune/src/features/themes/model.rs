//! Small values the page and its actions share.

/// How strongly the background picture is dimmed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scrim {
    Subtle,
    #[default]
    Balanced,
    Clear,
}

impl Scrim {
    pub const ALL: [Self; 3] = [Self::Subtle, Self::Balanced, Self::Clear];

    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Subtle => "subtle",
            Self::Balanced => "balanced",
            Self::Clear => "clear",
        }
    }

    #[must_use]
    pub fn from_stored(value: &str) -> Self {
        Self::ALL.into_iter().find(|scrim| scrim.key() == value).unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Browse,
    Installed,
}

/// A theme folder being tried out.
#[derive(Debug, Clone, Default)]
pub struct Preview {
    pub name: String,
    pub version: String,
    pub dark_mode: bool,
    pub accent_mode: bool,
    pub css: String,
}

/// The providers of the daily picture.
pub const PROVIDERS: [(&str, &str); 3] = [
    ("nasa-epic", "NASA EPIC"),
    ("aic-public-domain", "Art Institute of Chicago"),
    ("nasa-apod-safe", "NASA APOD"),
];

pub const ROTATIONS: [u16; 4] = [15, 30, 60, 180];
pub const MAX_ROTATION: u16 = 24 * 60;

/// `bit-mountain` as "Bit Mountain".
#[must_use]
pub fn texture_label(key: &str) -> String {
    key.split('-')
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A theme tested with an older major or minor release than this one.
#[must_use]
pub fn tested_with_older(tested_with: &str, app: &str) -> bool {
    let parse = |version: &str| -> Option<(u64, u64)> {
        let mut parts = version.trim().trim_start_matches('v').split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        Some((major, minor))
    };
    matches!((parse(tested_with), parse(app)), (Some(t), Some(a)) if t < a)
}

#[must_use]
pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).find(|part| !part.is_empty()).unwrap_or(path)
}
