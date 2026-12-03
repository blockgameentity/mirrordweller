//! `src/shared/constants/link.ts`: every external URL the shell offers.

use crate::vrchatweburls::{password_url, register_url};

/// `AVTRDB_AVATAR_SEARCH_URL`.
pub const AVTRDB_AVATAR_SEARCH_URL: &str = "https://api.avtrdb.com/v3/avatar/search/vrcx";

/// `OPENROUTER_API_BASE_URL`.
pub const OPENROUTER_API_BASE_URL: &str = "https://openrouter.ai/api/v1";

/// `links`: the named destinations the about dialog and the tools open.
pub const LINKS: &[(&str, &str)] = &[
    ("wiki", "https://github.com/Map1en/VRCX-0/wiki"),
    ("github", "https://github.com/Map1en/VRCX-0"),
    ("githubSponsors", "https://github.com/sponsors/Map1en"),
    ("afdian", "https://ifdian.net/a/map1en_"),
    ("kofi", "https://ko-fi.com/map1en_"),
    ("issues", "https://github.com/Map1en/VRCX-0/issues"),
    ("releases", "https://github.com/Map1en/VRCX-0/releases"),
    (
        "contributorsApi",
        "https://api.github.com/repos/Map1en/VRCX-0/contributors?per_page=100",
    ),
    (
        "license",
        "https://github.com/Map1en/VRCX-0/blob/master/LICENSE",
    ),
    ("discord", "https://discord.gg/fehKP3SVPN"),
    ("vrchatStatus", "https://status.vrchat.com/"),
    (
        "vrchatDocsConfigurationFile",
        "https://docs.vrchat.com/docs/configuration-file",
    ),
    (
        "vrchatDocsLaunchOptions",
        "https://docs.vrchat.com/docs/launch-options",
    ),
    (
        "communityThemesRepository",
        "https://github.com/Map1en/VRCX-0-Community-Themes",
    ),
    (
        "communityThemesIndex",
        "https://raw.githubusercontent.com/Map1en/VRCX-0-Community-Themes/master/themes/index.json",
    ),
    ("communityThemesStatsApi", "https://theme.vrcx-0.dev"),
];

/// One of the two links that are derived rather than written out.
#[must_use]
pub fn derived(key: &str) -> Option<String> {
    match key {
        "vrchatPassword" => Some(password_url()),
        "vrchatRegister" => Some(register_url()),
        _ => None,
    }
}

/// The URL for a key: a literal entry first, then the derived pair.
#[must_use]
pub fn link(key: &str) -> Option<String> {
    LINKS
        .iter()
        .find(|(candidate, _)| *candidate == key)
        .map(|(_, url)| (*url).to_owned())
        .or_else(|| derived(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_literal_links_are_all_https_and_derived_ones_come_from_the_web_urls() {
        assert!(LINKS.len() >= 16);
        for (key, url) in LINKS {
            assert!(url.starts_with("https://"), "{key}");
        }
        assert_eq!(link("wiki").as_deref(), Some("https://github.com/Map1en/VRCX-0/wiki"));
        assert_eq!(
            link("vrchatPassword").as_deref(),
            Some("https://vrchat.com/home/password")
        );
        assert_eq!(
            link("vrchatRegister").as_deref(),
            Some("https://vrchat.com/register")
        );
        assert_eq!(link("nope"), None);
        assert_eq!(derived("wiki"), None);
    }
}

