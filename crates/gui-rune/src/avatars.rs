//! Avatar platform resolution and tag colours, ported 1:1 from
//! `src/shared/utils/avatarPlatform.ts`, `src/shared/constants/tags.ts` and
//! `src/features/my-avatars/myAvatarsDisplay.ts`.

use serde_json::{Map, Value};

/// A tag colour pair, as `TAG_COLORS` entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TagColor {
    pub name: &'static str,
    pub label: &'static str,
    /// Background, low opacity.
    pub bg: &'static str,
    /// Foreground text.
    pub text: &'static str,
}

/// `TAG_COLORS`, in declaration order.
pub static TAG_COLORS: &[TagColor] = &[
    TagColor { name: "default", label: "Default", bg: "oklch(0.4 0 0 / 0.2)", text: "oklch(0.7 0 0)" },
    TagColor { name: "blue", label: "Blue", bg: "oklch(0.488 0.243 264 / 0.2)", text: "oklch(0.65 0.2 264)" },
    TagColor { name: "green", label: "Green", bg: "oklch(0.648 0.2 132 / 0.2)", text: "oklch(0.7 0.18 132)" },
    TagColor { name: "orange", label: "Orange", bg: "oklch(0.646 0.222 41 / 0.2)", text: "oklch(0.72 0.19 41)" },
    TagColor { name: "red", label: "Red", bg: "oklch(0.577 0.245 27 / 0.2)", text: "oklch(0.68 0.2 27)" },
    TagColor { name: "rose", label: "Rose", bg: "oklch(0.586 0.253 18 / 0.2)", text: "oklch(0.7 0.2 18)" },
    TagColor { name: "violet", label: "Violet", bg: "oklch(0.541 0.281 293 / 0.2)", text: "oklch(0.68 0.22 293)" },
    TagColor { name: "yellow", label: "Yellow", bg: "oklch(0.852 0.199 92 / 0.2)", text: "oklch(0.82 0.17 92)" },
];

/// `getTagColor`: the djb2 hash of the tag name picks a colour, skipping the
/// grey default, so a tag always renders the same way.
#[must_use]
pub fn tag_color(tag_name: &str) -> &'static TagColor {
    // `charCodeAt` walks UTF-16 code units, not bytes, so a non-ASCII tag hashes
    // to the same index the web build picks.
    let mut hash: u32 = 5381;
    for unit in tag_name.encode_utf16() {
        hash = (hash.wrapping_shl(5)).wrapping_add(hash).wrapping_add(u32::from(unit));
    }
    // `>>> 0` above keeps this as JS's unsigned 32-bit value.
    let span = (TAG_COLORS.len() - 1) as u32;
    let index = (hash % span) as usize + 1;
    &TAG_COLORS[index]
}

/// `resolveMyAvatarTagBadgeStyle`: a custom colour wins, with its alpha
/// stripped from the text colour.
#[must_use]
pub fn tag_badge_style(custom_color: Option<&str>, tag: &str) -> (String, String) {
    match custom_color.filter(|color| !color.is_empty()) {
        Some(color) => (color.to_owned(), strip_alpha_from_oklch(color)),
        None => {
            let color = tag_color(tag);
            (color.bg.to_owned(), color.text.to_owned())
        }
    }
}

/// `/\/ [\d.]+\)$/` replaced with `)`: `oklch(0.5 0.1 20 / 0.4)` becomes
/// `oklch(0.5 0.1 20)`. Text without that suffix is untouched.
#[must_use]
pub fn strip_alpha_from_oklch(color: &str) -> String {
    let Some(stripped) = color.strip_suffix(')') else {
        return color.to_owned();
    };
    let Some(slash) = stripped.rfind('/') else {
        return color.to_owned();
    };
    let alpha = stripped[slash + 1..].trim();
    let is_alpha = !alpha.is_empty()
        && alpha
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.')
        && stripped[..slash].ends_with(' ');
    if !is_alpha {
        return color.to_owned();
    }
    format!("{})", stripped[..slash].trim_end())
}

/// `MY_AVATAR_TAG_BADGE_CLASS_NAME`.
pub const MY_AVATAR_TAG_BADGE_CLASS_NAME: &str = "rounded-sm px-1 py-0 text-xs leading-tight";

/// `resolveMyAvatarPerformanceLabel`: `-` when unset.
#[must_use]
pub fn performance_label(value: Option<&str>) -> &str {
    value.filter(|v| !v.is_empty()).unwrap_or("-")
}

/// `resolveMyAvatarActionDisabled`: no id, or an in-flight update.
#[must_use]
pub fn action_disabled(id: Option<&str>, is_updating: bool) -> bool {
    is_updating || id.filter(|id| !id.is_empty()).is_none()
}

/// The platforms an avatar ships for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Platforms {
    pub is_pc: bool,
    pub is_quest: bool,
    pub is_ios: bool,
}

/// `getAvailablePlatforms`: only `standard`/`security` variants count.
#[must_use]
pub fn available_platforms(unity_packages: Option<&Value>) -> Platforms {
    let mut platforms = Platforms::default();
    for package in packages(unity_packages) {
        if !is_counted_variant(package) {
            continue;
        }
        match package.get("platform").and_then(Value::as_str) {
            Some("standalonewindows") => platforms.is_pc = true,
            Some("android") => platforms.is_quest = true,
            Some("ios") => platforms.is_ios = true,
            _ => {}
        }
    }
    platforms
}

fn packages(value: Option<&Value>) -> impl Iterator<Item = &Map<String, Value>> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
}

fn is_counted_variant(package: &Map<String, Value>) -> bool {
    match package.get("variant").and_then(Value::as_str) {
        None => true,
        Some("standard" | "security") => true,
        Some(_) => false,
    }
}

fn normalize_rating(value: Option<&Value>) -> &str {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|rating| !rating.is_empty() && *rating != "None")
        .unwrap_or("")
}

/// The resolved platform packages, as `getPlatformInfo` returns them.
#[derive(Debug, Clone, PartialEq)]
pub struct PlatformInfo {
    pub pc: Value,
    pub android: Value,
    pub ios: Value,
}

/// `getPlatformInfo`: the best package per platform, with its performance
/// rating filled from the analysis or the avatar's own rating.
#[must_use]
pub fn platform_info(
    unity_packages: Option<&Value>,
    performance: Option<&Value>,
    file_analysis: Option<&Value>,
) -> PlatformInfo {
    let mut pc: Option<&Map<String, Value>> = None;
    let mut android: Option<&Map<String, Value>> = None;
    let mut ios: Option<&Map<String, Value>> = None;

    for package in packages(unity_packages) {
        if !is_counted_variant(package) {
            continue;
        }
        let rating = normalize_rating(package.get("performanceRating"));
        let slot = match package.get("platform").and_then(Value::as_str) {
            Some("standalonewindows") => &mut pc,
            Some("android") => &mut android,
            Some("ios") => &mut ios,
            // A package with no platform is ignored, as in the web version.
            _ => continue,
        };
        // A package without a rating does not displace one that has it.
        let existing_rating = slot
            .and_then(|existing| existing.get("performanceRating"))
            .map(|value| normalize_rating(Some(value)))
            .unwrap_or("");
        if rating.is_empty() && !existing_rating.is_empty() {
            continue;
        }
        *slot = Some(package);
    }

    PlatformInfo {
        pc: enrich(pc, "standalonewindows", performance, file_analysis, "standalonewindows"),
        android: enrich(android, "android", performance, file_analysis, "android"),
        ios: enrich(ios, "ios", performance, file_analysis, "ios"),
    }
}

fn enrich(
    package: Option<&Map<String, Value>>,
    platform: &str,
    performance: Option<&Value>,
    file_analysis: Option<&Value>,
    key: &str,
) -> Value {
    let fallback = performance.and_then(|value| value.get(key));
    let analysis = file_analysis.and_then(|value| value.get(key));
    let package_value = package.map_or_else(|| Value::Object(Map::new()), |p| Value::Object(p.clone()));

    let rating = {
        let from_analysis = normalize_rating(analysis.and_then(|a| a.get("performanceRating")));
        if !from_analysis.is_empty() {
            from_analysis.to_owned()
        } else {
            let from_package = normalize_rating(package_value.get("performanceRating"));
            if !from_package.is_empty() {
                from_package.to_owned()
            } else {
                normalize_rating(fallback).to_owned()
            }
        }
    };

    let has_platform = package_value.get("platform").is_some();
    if !has_platform && rating.is_empty() && analysis.is_none() {
        return package_value;
    }

    let mut object = package_value.as_object().cloned().unwrap_or_default();
    if !has_platform {
        object.insert("platform".into(), Value::String(platform.to_owned()));
    }
    if rating.is_empty() {
        object.remove("performanceRating");
    } else {
        object.insert("performanceRating".into(), Value::String(rating));
    }
    Value::Object(object)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tag_colours_are_deterministic_and_skip_the_default() {
        for name in ["", "favorite", "vip", "test", "日本語"] {
            let color = tag_color(name);
            assert_ne!(color.name, "default", "{name}");
            // Stable across calls.
            assert_eq!(tag_color(name).name, color.name);
        }
        // djb2 of "" is 5381; 5381 % 7 + 1 = 6, so the palette skips grey to violet.
        assert_eq!(tag_color("").name, "violet");
        // The same tag always lands on the same colour.
        assert_eq!(tag_color("vip").name, tag_color("vip").name);
        // Every name in the palette is reachable and unique.
        let mut names = std::collections::BTreeSet::new();
        for color in TAG_COLORS {
            assert!(names.insert(color.name));
        }
        assert_eq!(names.len(), 8);
    }

    #[test]
    fn alpha_is_stripped_from_custom_tag_colours() {
        assert_eq!(strip_alpha_from_oklch("oklch(0.5 0.1 20 / 0.4)"), "oklch(0.5 0.1 20)");
        assert_eq!(strip_alpha_from_oklch("oklch(0.5 0.1 20)"), "oklch(0.5 0.1 20)");
        // Non-numeric alpha stays.
        assert_eq!(strip_alpha_from_oklch("oklch(0.5 0.1 20 / var(--a))"), "oklch(0.5 0.1 20 / var(--a))");
        assert_eq!(strip_alpha_from_oklch("#fff"), "#fff");
        assert_eq!(strip_alpha_from_oklch(""), "");
        assert_eq!(strip_alpha_from_oklch("a / )"), "a / )");
    }

    #[test]
    fn a_custom_colour_wins_over_the_palette() {
        let (bg, text) = tag_badge_style(Some("oklch(0.5 0.1 20 / 0.4)"), "favorite");
        assert_eq!(bg, "oklch(0.5 0.1 20 / 0.4)");
        assert_eq!(text, "oklch(0.5 0.1 20)");
        let (bg, text) = tag_badge_style(None, "favorite");
        assert_eq!(bg, tag_color("favorite").bg);
        assert_eq!(text, tag_color("favorite").text);
        // An empty custom colour falls back too.
        let (bg, _) = tag_badge_style(Some(""), "favorite");
        assert_eq!(bg, tag_color("favorite").bg);
    }

    #[test]
    fn labels_and_disabled_states() {
        assert_eq!(performance_label(Some("Poor")), "Poor");
        assert_eq!(performance_label(None), "-");
        assert_eq!(performance_label(Some("")), "-");
        assert!(!action_disabled(Some("avtr_1"), false));
        assert!(action_disabled(Some("avtr_1"), true));
        assert!(action_disabled(None, false));
        assert!(action_disabled(Some(""), false));
        assert_eq!(MY_AVATAR_TAG_BADGE_CLASS_NAME, "rounded-sm px-1 py-0 text-xs leading-tight");
    }

    #[test]
    fn platforms_ignore_non_standard_variants() {
        let packages = json!([
            { "platform": "standalonewindows", "variant": "standard" },
            { "platform": "android", "variant": "security" },
            { "platform": "ios", "variant": "future" },
            { "platform": "ios" }
        ]);
        let platforms = available_platforms(Some(&packages));
        assert!(platforms.is_pc);
        assert!(platforms.is_quest);
        // The `future` variant is skipped, but the plain ios package counts.
        assert!(platforms.is_ios);

        assert_eq!(available_platforms(None), Platforms::default());
        assert_eq!(available_platforms(Some(&json!(null))), Platforms::default());
        assert_eq!(available_platforms(Some(&json!([]))), Platforms::default());
    }

    #[test]
    fn platform_info_picks_the_rated_package() {
        let packages = json!([
            { "platform": "standalonewindows", "performanceRating": "None", "id": "unrated" },
            { "platform": "standalonewindows", "performanceRating": "Good", "id": "rated" }
        ]);
        let info = platform_info(Some(&packages), None, None);
        assert_eq!(info.pc["id"], json!("rated"));
        // Empty platforms still come back as objects.
        assert!(info.android.is_object());
        assert!(info.ios.is_object());
    }

    #[test]
    fn the_performance_analysis_fills_a_missing_rating() {
        let packages = json!([{ "platform": "android" }]);
        let performance = json!({ "android": "Medium" });
        let info = platform_info(Some(&packages), Some(&performance), None);
        assert_eq!(info.android["performanceRating"], json!("Medium"));
        assert_eq!(info.android["platform"], json!("android"));

        // The analysis wins over both.
        let analysis = json!({ "android": { "performanceRating": "VeryPoor" } });
        let info = platform_info(Some(&packages), Some(&performance), Some(&analysis));
        assert_eq!(info.android["performanceRating"], json!("VeryPoor"));
    }

    #[test]
    fn a_package_with_nothing_known_is_returned_as_is() {
        let info = platform_info(None, None, None);
        assert_eq!(info.pc, json!({}));
        assert_eq!(info.android, json!({}));
        assert_eq!(info.ios, json!({}));

        // `None` and `-` ratings are dropped rather than stored.
        let packages = json!([{ "platform": "ios", "performanceRating": "None" }]);
        let info = platform_info(Some(&packages), None, None);
        assert!(info.ios.get("performanceRating").is_none());
    }

    #[test]
    fn every_rating_source_is_normalised() {
        let packages = json!([
            { "platform": "standalonewindows", "performanceRating": "  Excellent  " }
        ]);
        let info = platform_info(Some(&packages), None, None);
        assert_eq!(info.pc["performanceRating"], json!("Excellent"));

        // A package with no platform is ignored entirely.
        let packages = json!([{ "performanceRating": "Good" }]);
        let info = platform_info(Some(&packages), None, None);
        assert_eq!(info.pc, json!({}));
    }
}
