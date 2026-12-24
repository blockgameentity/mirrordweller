//! The font families the appearance settings offer, ported 1:1 from
//! `src/shared/constants/fonts.ts`.
//!
//! The web build loads these over the network and swaps a CSS value; Rune asks
//! the platform for the family by name, so only the family stacks carry over.

/// `APP_CJK_FONT_PACK_DEFAULT_KEY`.
pub const APP_CJK_FONT_PACK_DEFAULT_KEY: &str = "noto";

/// The default font, shipped with the app (licence: `LICENSES/geist-OFL.txt`).
pub const GEIST: &[u8] = include_bytes!("../assets/fonts/Geist-wght.ttf");

/// Ends every family list. The named fonts are for marks that belong to no
/// script, such as `【】` and `！`: Rune finds other writing by its script, but
/// draws those as boxes unless a listed font has them.
#[cfg(target_os = "linux")]
pub const BACKUP_FAMILIES: &str = "system-ui, sans-serif, 'Noto Sans CJK JP'";
#[cfg(target_os = "macos")]
pub const BACKUP_FAMILIES: &str =
    "system-ui, sans-serif, 'Hiragino Sans', 'PingFang SC', 'Noto Sans CJK JP'";
#[cfg(windows)]
pub const BACKUP_FAMILIES: &str =
    "system-ui, sans-serif, 'Yu Gothic UI', 'Microsoft YaHei UI', 'Malgun Gothic'";
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
pub const BACKUP_FAMILIES: &str = "system-ui, sans-serif, 'Noto Sans CJK JP', 'Noto Sans JP', \
    'Source Han Sans', 'Yu Gothic UI', 'Microsoft YaHei UI', 'Malgun Gothic', 'Hiragino Sans', \
    'PingFang SC'";

/// What the window draws with until the stored choice is read.
#[must_use]
pub fn default_families() -> &'static str {
    static STACK: std::sync::LazyLock<String> =
        std::sync::LazyLock::new(|| format!("'Geist', {BACKUP_FAMILIES}"));
    &STACK
}

/// One entry of `APP_FONT_CONFIG`.
pub struct Font {
    pub key: &'static str,
    /// `cssName`: the family stack, which is what a renderer wants.
    pub css_name: &'static str,
}

/// `APP_FONT_CONFIG`, in declaration order.
pub const APP_FONT_CONFIG: &[Font] = &[
    Font {
        key: "inter",
        css_name: "'Inter Variable', 'Inter'",
    },
    Font {
        key: "geist",
        css_name: "'Geist Variable', 'Geist'",
    },
    Font {
        key: "nunito_sans",
        css_name: "'Nunito Sans'",
    },
    Font {
        key: "ibm_plex_sans",
        css_name: "'IBM Plex Sans'",
    },
    Font {
        key: "jetbrains_mono",
        css_name: "'JetBrains Mono'",
    },
    Font {
        key: "noto_sans",
        css_name: "'Noto Sans'",
    },
    Font {
        key: "system_ui",
        css_name: "system-ui",
    },
    // `custom` carries the user's own stack, so it has no fixed name.
    Font {
        key: "custom",
        css_name: "",
    },
];

/// The stack for a stored key, or `None` when the key is not one of the listed
/// families. `custom` resolves to the empty stack, which the caller replaces.
#[must_use]
pub fn css_name(key: &str) -> Option<&'static str> {
    APP_FONT_CONFIG
        .iter()
        .find(|font| font.key == key)
        .map(|font| font.css_name)
}

/// `APP_CJK_FONT_PACK_CONFIG`'s keys.
pub const APP_CJK_FONT_PACKS: &[(&str, &[&str])] = &[
    ("noto", &[]),
    ("puhuiti", &["'PHT Sans SC'", "'PHT Sans TC'", "'PHT Sans JP'", "'PHT Sans KR'"]),
    ("system", &[]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_listed_and_resolve_to_their_stacks() {
        assert_eq!(css_name("system_ui"), Some("system-ui"));
        assert_eq!(css_name("custom"), Some(""));
    }

    #[test]
    fn an_unlisted_family_resolves_to_nothing() {
        assert_eq!(css_name(""), None);
        assert_eq!(css_name("comic_sans"), None);
        assert!(APP_CJK_FONT_PACKS
            .iter()
            .any(|(key, _)| *key == APP_CJK_FONT_PACK_DEFAULT_KEY));
    }
}
