//! Release version parsing and comparison, ported 1:1 from
//! `src/shared/utils/releaseVersion.ts`.

/// `ReleaseChannel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Stable,
    Beta,
}

impl Channel {
    /// The channel's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Beta => "beta",
        }
    }
}

/// The version the title bar's about row shows, as `formatReleaseDisplayVersion`
/// renders `VERSION`.
pub const DISPLAY_VERSION: &str = "2.35.0";

/// `getVrcxBuildLabel`: the build's label, lowercased. Rune builds take it from
/// `VRCX_0_BUILD_LABEL` at compile time and default to no label.
fn build_label() -> String {
    option_env!("VRCX_0_BUILD_LABEL")
        .unwrap_or("")
        .trim()
        .to_lowercase()
}

/// `isPreviewBuildLabel`: `preview` or `test`.
#[must_use]
pub fn is_preview_build_label(label: &str) -> bool {
    matches!(label, "preview" | "test")
}

/// `isDevKitBuild`.
#[must_use]
pub fn is_devkit_build_label(label: &str) -> bool {
    label == "devkit"
}

/// `getBuildBadgeLabel`: the configured badge, else the dictionary's label for
/// a preview or dev kit build, else nothing.
#[must_use]
pub fn build_badge() -> Option<String> {
    let configured = option_env!("VRCX_0_BUILD_BADGE").unwrap_or("").trim();
    if !configured.is_empty() {
        return Some(configured.to_owned());
    }
    let label = build_label();
    if is_devkit_build_label(&label) {
        crate::i18n::translate("app_menu.devkit_build_badge").map(str::to_owned)
    } else if is_preview_build_label(&label) {
        crate::i18n::translate("app_menu.preview_build_badge").map(str::to_owned)
    } else {
        None
    }
}

/// `MAX_MAJOR_VERSION`.
pub const MAX_MAJOR: u64 = 99;
/// `MAX_MINOR_VERSION`.
pub const MAX_MINOR: u64 = 999;
/// `MAX_PATCH_VERSION`.
pub const MAX_PATCH: u64 = 999;
/// `MAX_BETA_VERSION`.
pub const MAX_BETA: u64 = 999_999;

/// A parsed release version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch_number: u64,
    pub beta_number: Option<u64>,
    pub channel: Channel,
    pub build_version: String,
    pub canonical_version: String,
    pub display_version: String,
}

/// `RELEASE_VERSION_PATTERN`: `v?<major>.<minor>.<patch>[-beta.<n>]`, where
/// major is `[1-9][0-9]*` and minor/patch are `0|[1-9][0-9]*`.
fn parse_pattern(text: &str) -> Option<(&str, &str, &str, Option<&str>)> {
    let rest = text.strip_prefix('v').unwrap_or(text);
    let (core, beta) = match rest.find("-beta.") {
        Some(index) => (&rest[..index], Some(&rest[index + 6..])),
        None => (rest, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?;
    let minor = parts.next()?;
    let patch = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    // No leading zeros, except the literal `0`.
    let valid = |value: &str, allow_zero: bool| -> bool {
        if !value.bytes().all(|b| b.is_ascii_digit()) || value.is_empty() {
            return false;
        }
        if value.len() > 1 && value.starts_with('0') {
            return false;
        }
        allow_zero || value != "0"
    };
    if !valid(major, false) || !valid(minor, true) || !valid(patch, true) {
        return None;
    }
    if let Some(beta) = beta {
        if !valid(beta, false) {
            return None;
        }
    }
    Some((major, minor, patch, beta))
}

/// `parseReleaseVersion`.
#[must_use]
pub fn parse(text: &str) -> Option<Version> {
    let trimmed = text.trim();
    let (major, minor, patch, beta) = parse_pattern(trimmed)?;
    let major: u64 = major.parse().ok()?;
    let minor: u64 = minor.parse().ok()?;
    let patch: u64 = patch.parse().ok()?;
    let beta = beta.map(str::parse).transpose().ok()?;
    if !(1..=MAX_MAJOR).contains(&major)
        || minor > MAX_MINOR
        || patch > MAX_PATCH
        || beta.is_some_and(|beta| !(1..=MAX_BETA).contains(&beta))
    {
        return None;
    }
    Some(build(major, minor, patch, beta))
}

fn build(major: u64, minor: u64, patch: u64, beta: Option<u64>) -> Version {
    let base = format!("{major}.{minor}.{patch}");
    let canonical = match beta {
        Some(beta) => format!("{base}-beta.{beta}"),
        None => base,
    };
    Version {
        major,
        minor,
        patch_number: patch,
        beta_number: beta,
        channel: if beta.is_none() {
            Channel::Stable
        } else {
            Channel::Beta
        },
        build_version: canonical.clone(),
        canonical_version: canonical.clone(),
        display_version: canonical,
    }
}

/// `formatReleaseDisplayVersion`.
#[must_use]
pub fn display(text: &str) -> String {
    parse(text).map_or_else(|| text.trim().to_owned(), |version| version.display_version)
}

/// `releaseChannelForVersion`.
#[must_use]
pub fn channel(text: &str) -> Option<Channel> {
    parse(text).map(|version| version.channel)
}

/// `compareReleaseVersions`. `None` sorts before any parsed version.
#[must_use]
pub fn compare(left: Option<&Version>, right: Option<&Version>) -> i32 {
    match (left, right) {
        (None, None) => 0,
        (None, Some(_)) => -1,
        (Some(_), None) => 1,
        (Some(left), Some(right)) => {
            let core = (left.major, left.minor, left.patch_number)
                .cmp(&(right.major, right.minor, right.patch_number));
            if core != std::cmp::Ordering::Equal {
                return if core == std::cmp::Ordering::Less { -1 } else { 1 };
            }
            match (left.beta_number, right.beta_number) {
                // A stable release beats any beta of the same core.
                (None, None) => 0,
                (None, Some(_)) => 1,
                (Some(_), None) => -1,
                (Some(left), Some(right)) => {
                    if left == right {
                        0
                    } else if left < right {
                        -1
                    } else {
                        1
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_versions_parse() {
        let version = parse("1.2.3").expect("parsed");
        assert_eq!(version.major, 1);
        assert_eq!(version.minor, 2);
        assert_eq!(version.patch_number, 3);
        assert_eq!(version.beta_number, None);
        assert_eq!(version.channel, Channel::Stable);
        assert_eq!(version.canonical_version, "1.2.3");
        assert_eq!(version.display_version, "1.2.3");
        // A leading `v` and surrounding whitespace are allowed.
        assert_eq!(display("  v1.2.3  "), "1.2.3");
        assert_eq!(display("1.2.3 "), "1.2.3");
        // Zeros are valid for minor and patch.
        assert_eq!(display("1.0.0"), "1.0.0");
        assert_eq!(display("99.999.999"), "99.999.999");
    }

    #[test]
    fn beta_versions_parse() {
        let version = parse("1.2.3-beta.4").expect("parsed");
        assert_eq!(version.beta_number, Some(4));
        assert_eq!(version.channel, Channel::Beta);
        assert_eq!(version.build_version, "1.2.3-beta.4");
        assert_eq!(display("v2.0.0-beta.999999"), "2.0.0-beta.999999");
        assert_eq!(channel("1.2.3-beta.1"), Some(Channel::Beta));
        assert_eq!(channel("1.2.3"), Some(Channel::Stable));
        assert_eq!(channel("nope"), None);
    }

    #[test]
    fn malformed_versions_do_not_parse() {
        for text in [
            "",
            "nope",
            "1",
            "1.2",
            "1.2.3.4",
            "0.1.2",       // major must be >= 1
            "01.2.3",      // no leading zero on major
            "1.02.3",      // ... or minor
            "1.2.03",      // ... or patch
            "1.2.3-beta",  // beta needs a number
            "1.2.3-beta.0",
            "1.2.3-beta.02",
            "1.2.3-alpha.1",
            "100.0.0",     // major over the cap
            "1.1000.0",    // minor over the cap
            "1.0.1000",    // patch over the cap
            "1.0.0-beta.1000000",
            "1.2.3\nbeta.1",
        ] {
            assert!(parse(text).is_none(), "{text:?}");
        }
        // `display` keeps the trimmed original when the parse fails.
        assert_eq!(display(" nope "), "nope");
        assert_eq!(display(""), "");
    }

    #[test]
    fn comparison_orders_core_then_channel() {
        let cmp = |a: &str, b: &str| compare(parse(a).as_ref(), parse(b).as_ref());
        assert_eq!(cmp("1.0.0", "1.0.0"), 0);
        assert_eq!(cmp("1.0.0", "1.0.1"), -1);
        assert_eq!(cmp("1.1.0", "1.0.9"), 1);
        assert_eq!(cmp("2.0.0", "1.999.999"), 1);
        // A stable release beats a beta of the same core.
        assert_eq!(cmp("1.0.0", "1.0.0-beta.1"), 1);
        assert_eq!(cmp("1.0.0-beta.1", "1.0.0"), -1);
        assert_eq!(cmp("1.0.0-beta.1", "1.0.0-beta.2"), -1);
        assert_eq!(cmp("1.0.0-beta.2", "1.0.0-beta.1"), 1);
        assert_eq!(cmp("1.0.0-beta.2", "1.0.0-beta.2"), 0);
    }

    #[test]
    fn unparsed_versions_sort_first() {
        assert_eq!(compare(None, None), 0);
        assert_eq!(compare(None, parse("1.0.0").as_ref()), -1);
        assert_eq!(compare(parse("1.0.0").as_ref(), None), 1);
    }

    #[test]
    fn sorting_a_list_puts_unparsed_versions_first() {
        let mut versions: Vec<Option<Version>> = vec![
            parse("2.0.0"),
            None,
            parse("1.0.0-beta.2"),
            parse("1.0.0"),
        ];
        versions.sort_by(|a, b| {
            compare(a.as_ref(), b.as_ref())
                .cmp(&0)
        });
        let rendered: Vec<String> = versions
            .iter()
            .map(|v| v.as_ref().map_or_else(|| "-".to_owned(), |v| v.canonical_version.clone()))
            .collect();
        assert_eq!(rendered, vec!["-", "1.0.0-beta.2", "1.0.0", "2.0.0"]);
    }

    #[test]
    fn the_limits_are_the_web_values() {
        assert_eq!(MAX_MAJOR, 99);
        assert_eq!(MAX_MINOR, 999);
        assert_eq!(MAX_PATCH, 999);
        assert_eq!(MAX_BETA, 999_999);
        assert_eq!(Channel::Stable.key(), "stable");
        assert_eq!(Channel::Beta.key(), "beta");
    }
}
