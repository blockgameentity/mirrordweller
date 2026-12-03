//! Theme colours and zoom levels, ported 1:1 from
//! `src/shared/constants/themes.ts` and `src/features/themes/themeHelpers.ts`.

/// `DEFAULT_THEME_COLOR_KEY`.
pub const DEFAULT_THEME_COLOR_KEY: &str = "default";

/// A `ThemeColorConfig`, with the defaults the module fills in applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeColor {
    pub key: &'static str,
    pub label: &'static str,
    pub swatch: &'static str,
    pub primary: Option<&'static str>,
    pub primary_dark: Option<&'static str>,
    pub foreground: &'static str,
    pub foreground_dark: &'static str,
    pub ring: Option<&'static str>,
    pub ring_dark: Option<&'static str>,
}

const NEUTRAL_FOREGROUND: &str = "var(--color-neutral-50)";
const DARK_FOREGROUND: &str = "var(--color-neutral-950)";

/// `THEME_COLOR_CONFIG`, in declaration order, with the module's back-filling
/// already applied (`foreground`/`ring` default to the primary).
pub static THEME_COLOR_CONFIG: &[ThemeColor] = &[
    ThemeColor {
        key: "default",
        label: "Neutral",
        swatch: "var(--color-neutral-700)",
        primary: None,
        primary_dark: None,
        foreground: NEUTRAL_FOREGROUND,
        foreground_dark: NEUTRAL_FOREGROUND,
        ring: None,
        ring_dark: None,
    },
    ThemeColor {
        key: "blue",
        label: "Blue",
        swatch: "var(--color-blue-600)",
        primary: Some("var(--color-blue-600)"),
        primary_dark: Some("var(--color-blue-500)"),
        foreground: "var(--color-blue-50)",
        foreground_dark: "var(--color-blue-50)",
        ring: Some("var(--color-blue-500)"),
        ring_dark: Some("var(--color-blue-400)"),
    },
    ThemeColor {
        key: "green",
        label: "Green",
        swatch: "var(--color-lime-600)",
        primary: Some("var(--color-lime-600)"),
        primary_dark: Some("var(--color-lime-500)"),
        foreground: "var(--color-lime-50)",
        foreground_dark: "var(--color-lime-50)",
        ring: Some("var(--color-lime-500)"),
        ring_dark: Some("var(--color-lime-400)"),
    },
    ThemeColor {
        key: "orange",
        label: "Orange",
        swatch: "var(--color-orange-600)",
        primary: Some("var(--color-orange-600)"),
        primary_dark: Some("var(--color-orange-500)"),
        foreground: "var(--color-orange-50)",
        foreground_dark: "var(--color-orange-50)",
        ring: Some("var(--color-orange-500)"),
        ring_dark: Some("var(--color-orange-400)"),
    },
    ThemeColor {
        key: "red",
        label: "Red",
        swatch: "var(--color-red-600)",
        primary: Some("var(--color-red-600)"),
        primary_dark: Some("var(--color-red-500)"),
        foreground: "var(--color-red-50)",
        foreground_dark: "var(--color-red-50)",
        ring: Some("var(--color-red-500)"),
        ring_dark: Some("var(--color-red-400)"),
    },
    ThemeColor {
        key: "rose",
        label: "Rose",
        swatch: "var(--color-rose-600)",
        primary: Some("var(--color-rose-600)"),
        primary_dark: Some("var(--color-rose-500)"),
        foreground: "var(--color-rose-50)",
        foreground_dark: "var(--color-rose-50)",
        ring: Some("var(--color-rose-500)"),
        ring_dark: Some("var(--color-rose-400)"),
    },
    ThemeColor {
        key: "violet",
        label: "Violet",
        swatch: "var(--color-violet-600)",
        primary: Some("var(--color-violet-600)"),
        primary_dark: Some("var(--color-violet-500)"),
        foreground: "var(--color-violet-50)",
        foreground_dark: "var(--color-violet-50)",
        ring: Some("var(--color-violet-500)"),
        ring_dark: Some("var(--color-violet-400)"),
    },
    ThemeColor {
        key: "yellow",
        label: "Yellow",
        swatch: "var(--color-yellow-400)",
        primary: Some("var(--color-yellow-400)"),
        primary_dark: Some("var(--color-yellow-300)"),
        foreground: DARK_FOREGROUND,
        foreground_dark: DARK_FOREGROUND,
        ring: Some("var(--color-yellow-500)"),
        ring_dark: Some("var(--color-yellow-400)"),
    },
];

/// `THEME_COLOR_STYLE_PROPERTIES`: the CSS variables a colour writes to.
pub static THEME_COLOR_STYLE_PROPERTIES: [(&str, &str); 6] = [
    ("primary", "--vrcx-theme-primary"),
    ("primaryDark", "--vrcx-theme-primary-dark"),
    ("foreground", "--vrcx-theme-primary-foreground"),
    ("foregroundDark", "--vrcx-theme-primary-foreground-dark"),
    ("ring", "--vrcx-theme-ring"),
    ("ringDark", "--vrcx-theme-ring-dark"),
];

/// Looks a colour up by key.
#[must_use]
pub fn theme_color(key: &str) -> Option<&'static ThemeColor> {
    THEME_COLOR_CONFIG.iter().find(|color| color.key == key)
}

/// `THEME_COLORS`: the key/label/swatch triples the picker renders.
#[must_use]
pub fn theme_colors() -> Vec<(&'static str, &'static str, &'static str)> {
    THEME_COLOR_CONFIG
        .iter()
        .map(|color| (color.key, color.label, color.swatch))
        .collect()
}

/// `THEME_MODE_OPTIONS`.
pub static THEME_MODE_OPTIONS: [&str; 3] = ["system", "light", "dark"];

/// `themeModeLabel`'s key.
#[must_use]
pub fn theme_mode_label_key(mode: &str) -> String {
    format!("view.settings.appearance.appearance.theme_mode_{mode}")
}

/// `themeColorLabel`'s key.
#[must_use]
pub fn theme_color_label_key(color: &str) -> String {
    format!("view.settings.appearance.theme_color.{color}")
}

/// `ThemeSource`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    BuiltIn,
    Background,
    Community,
}

impl Source {
    /// The source's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::BuiltIn => "built-in",
            Self::Background => "background",
            Self::Community => "community",
        }
    }
}

/// `resolveActiveThemeSource`: a local preview or an enabled community theme
/// wins, then a background image, then the built-in theme.
#[must_use]
pub fn active_theme_source(
    background_image_enabled: bool,
    community_theme_enabled: bool,
    has_local_preview: bool,
) -> Source {
    if has_local_preview || community_theme_enabled {
        return Source::Community;
    }
    if background_image_enabled {
        return Source::Background;
    }
    Source::BuiltIn
}

/// `resolveThemeAuthorUrl`: the declared URL, else the author's GitHub page.
#[must_use]
pub fn theme_author_url(author_url: Option<&str>, author_github: &str) -> String {
    match author_url.map(str::trim).filter(|url| !url.is_empty()) {
        Some(url) => url.to_owned(),
        None => format!("https://github.com/{author_github}"),
    }
}

/// `DEFAULT_ZOOM_LEVEL`.
pub const DEFAULT_ZOOM_LEVEL: u32 = 100;
/// `MIN_ZOOM_LEVEL`.
pub const MIN_ZOOM_LEVEL: u32 = 50;
/// `MAX_ZOOM_LEVEL`.
pub const MAX_ZOOM_LEVEL: u32 = 200;
/// `ZOOM_STEP`.
pub const ZOOM_STEP: u32 = 5;

/// Clamps a zoom level into the supported range.
#[must_use]
pub fn clamp_zoom(level: i64) -> u32 {
    level.clamp(i64::from(MIN_ZOOM_LEVEL), i64::from(MAX_ZOOM_LEVEL)) as u32
}

/// One zoom step up, clamped.
#[must_use]
pub fn zoom_in(level: u32) -> u32 {
    clamp_zoom(i64::from(level) + i64::from(ZOOM_STEP))
}

/// One zoom step down, clamped.
#[must_use]
pub fn zoom_out(level: u32) -> u32 {
    clamp_zoom(i64::from(level) - i64::from(ZOOM_STEP))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_palette_matches_the_web_config() {
        assert_eq!(THEME_COLOR_CONFIG.len(), 8);
        assert_eq!(theme_color("default").expect("default").swatch, "var(--color-neutral-700)");
        assert_eq!(theme_color("default").expect("default").label, "Neutral");
        assert!(theme_color("nope").is_none());
        // Green uses the lime scale, as the web config does.
        assert_eq!(theme_color("green").expect("green").primary, Some("var(--color-lime-600)"));
        // Yellow's foreground is dark, not the neutral-50 default.
        assert_eq!(theme_color("yellow").expect("yellow").foreground, DARK_FOREGROUND);
        // Every non-default colour has a ring.
        for color in THEME_COLOR_CONFIG.iter().filter(|c| c.key != DEFAULT_THEME_COLOR_KEY) {
            assert!(color.primary.is_some(), "{}", color.key);
            assert!(color.ring.is_some(), "{}", color.key);
            assert!(color.primary_dark.is_some(), "{}", color.key);
        }
        let keys: Vec<&str> = theme_colors().iter().map(|(key, _, _)| *key).collect();
        assert_eq!(
            keys,
            vec!["default", "blue", "green", "orange", "red", "rose", "violet", "yellow"]
        );
    }

    #[test]
    fn the_style_properties_are_the_css_variables() {
        assert_eq!(THEME_COLOR_STYLE_PROPERTIES.len(), 6);
        assert!(THEME_COLOR_STYLE_PROPERTIES
            .iter()
            .all(|(_, value)| value.starts_with("--vrcx-theme-")));
    }

    #[test]
    fn labels_are_the_translation_keys() {
        assert_eq!(
            theme_mode_label_key("dark"),
            "view.settings.appearance.appearance.theme_mode_dark"
        );
        assert_eq!(
            theme_color_label_key("blue"),
            "view.settings.appearance.theme_color.blue"
        );
        assert_eq!(THEME_MODE_OPTIONS, ["system", "light", "dark"]);
    }

    #[test]
    fn the_active_source_prefers_community_then_background() {
        assert_eq!(active_theme_source(false, false, false), Source::BuiltIn);
        assert_eq!(active_theme_source(true, false, false), Source::Background);
        assert_eq!(active_theme_source(false, true, false), Source::Community);
        assert_eq!(active_theme_source(true, true, false), Source::Community);
        // A local preview implies community even when nothing is enabled.
        assert_eq!(active_theme_source(false, false, true), Source::Community);
        assert_eq!(active_theme_source(true, true, true), Source::Community);
        assert_eq!(Source::BuiltIn.key(), "built-in");
        assert_eq!(Source::Community.key(), "community");
    }

    #[test]
    fn author_urls_fall_back_to_github() {
        assert_eq!(theme_author_url(Some("https://x.test"), "ada"), "https://x.test");
        assert_eq!(theme_author_url(Some("  https://x.test  "), "ada"), "https://x.test");
        assert_eq!(theme_author_url(None, "ada"), "https://github.com/ada");
        assert_eq!(theme_author_url(Some("   "), "ada"), "https://github.com/ada");
        assert_eq!(theme_author_url(Some(""), "ada"), "https://github.com/ada");
    }

    #[test]
    fn zoom_levels_clamp_and_step() {
        assert_eq!(DEFAULT_ZOOM_LEVEL, 100);
        assert_eq!(clamp_zoom(100), 100);
        assert_eq!(clamp_zoom(0), MIN_ZOOM_LEVEL);
        assert_eq!(clamp_zoom(-50), MIN_ZOOM_LEVEL);
        assert_eq!(clamp_zoom(1000), MAX_ZOOM_LEVEL);
        assert_eq!(zoom_in(100), 105);
        assert_eq!(zoom_out(100), 95);
        assert_eq!(zoom_in(199), MAX_ZOOM_LEVEL);
        assert_eq!(zoom_out(51), MIN_ZOOM_LEVEL);
        assert_eq!(zoom_in(MAX_ZOOM_LEVEL), MAX_ZOOM_LEVEL);
        assert_eq!(zoom_out(MIN_ZOOM_LEVEL), MIN_ZOOM_LEVEL);
    }
}
