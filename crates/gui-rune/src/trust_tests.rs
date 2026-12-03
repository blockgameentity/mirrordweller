//! Tests moved out of `trust.rs` so both files stay inside the
//! 400-line cap.

use super::*;


use serde_json::json;

#[test]
fn the_trust_table_matches_the_web_constants() {
    assert_eq!(TRUST_COLORS.len(), 7);
    assert_eq!(trust_color("untrusted").expect("x").default, "#CCCCCC");
    assert_eq!(trust_color("veteran").expect("x").presets.len(), 6);
    assert_eq!(trust_color("vip").expect("x").class_name, "x-tag-vip");
    assert!(trust_color("nope").is_none());
    for entry in TRUST_COLORS {
        assert!(entry.label_key.starts_with("view.settings.appearance.user_colors"));
        assert!(is_valid_trust_color(entry.default));
    }
}

#[test]
fn trust_colours_are_validated_and_uppercased() {
    let colors = normalize_trust_colors(Some(&json!({
        "basic": " #abcdef ",
        "known": "not a color",
        "trusted": "#12345"
    })));
    let get = |key: &str| {
        colors
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, color)| color.clone())
            .expect("present")
    };
    assert_eq!(get("basic"), "#ABCDEF");
    assert_eq!(get("known"), "#2BCF5C");
    assert_eq!(get("trusted"), "#FF7B42");
    // Unmentioned keys keep their defaults.
    assert_eq!(get("troll"), "#782F2F");
}

#[test]
fn trust_colours_accept_a_json_string_source() {
    let colors = normalize_trust_colors(Some(&json!("{\"basic\":\"#000000\"}")));
    assert_eq!(
        colors
            .iter()
            .find(|(key, _)| *key == "basic")
            .map(|(_, color)| color.as_str()),
        Some("#000000")
    );
    // Garbage falls back to the defaults.
    for source in [None, Some(json!("nope")), Some(json!(42)), Some(json!(""))] {
        let colors = normalize_trust_colors(source.as_ref());
        assert_eq!(colors.len(), TRUST_COLORS.len());
        assert_eq!(colors[1].1, "#1778FF");
    }
    // A JSON string that is not an object is ignored.
    let colors = normalize_trust_colors(Some(&json!("[1,2]")));
    assert_eq!(colors[0].1, "#CCCCCC");
}

#[test]
fn trust_colour_validation_needs_six_hex_digits() {
    assert!(is_valid_trust_color("#abcdef"));
    assert!(is_valid_trust_color("  #ABCDEF  "));
    assert!(!is_valid_trust_color("#abc"));
    assert!(!is_valid_trust_color("abcdef"));
    assert!(!is_valid_trust_color("#abcdeg"));
    assert!(!is_valid_trust_color(""));
}

#[test]
fn moderators_and_trolls_win_over_the_class() {
    assert_eq!(resolve_trust_color_key(Some(&json!({ "$isModerator": true }))), "vip");
    assert_eq!(resolve_trust_color_key(Some(&json!({ "$isTroll": true }))), "troll");
    assert_eq!(
        resolve_trust_color_key(Some(&json!({ "$isProbableTroll": true }))),
        "troll"
    );
    // A moderator flag outranks a troll flag.
    assert_eq!(
        resolve_trust_color_key(Some(&json!({ "$isModerator": true, "$isTroll": true }))),
        "vip"
    );
    // Falsy flags do nothing.
    assert_eq!(
        resolve_trust_color_key(Some(&json!({ "$isModerator": false, "$trustClass": "x-tag-basic" }))),
        "basic"
    );
    assert_eq!(
        resolve_trust_color_key(Some(&json!({ "$isModerator": 0, "$trustClass": "x-tag-known" }))),
        "known"
    );
}

#[test]
fn the_trust_class_is_stripped_and_validated() {
    assert_eq!(
        resolve_trust_color_key(Some(&json!({ "$trustClass": "x-tag-veteran" }))),
        "veteran"
    );
    assert_eq!(
        resolve_trust_color_key(Some(&json!({ "trustClass": "trusted" }))),
        "trusted"
    );
    // An unknown class falls back to untrusted.
    assert_eq!(
        resolve_trust_color_key(Some(&json!({ "$trustClass": "x-tag-nonsense" }))),
        "untrusted"
    );
    // `$trustClass` wins over `trustClass`.
    assert_eq!(
        resolve_trust_color_key(Some(&json!({ "$trustClass": "basic", "trustClass": "known" }))),
        "basic"
    );
    assert_eq!(resolve_trust_color_key(None), "untrusted");
    assert_eq!(resolve_trust_color_key(Some(&json!("usr_1"))), "untrusted");
}

#[test]
fn getting_a_trust_colour_resolves_the_key_first() {
    let colors = json!({ "basic": "#000000" });
    assert_eq!(trust_color_for(Some(&json!({ "$trustClass": "basic" })), Some(&colors)), "#000000");
    // Untouched keys keep their defaults.
    assert_eq!(
        trust_color_for(Some(&json!({ "$trustClass": "known" })), Some(&colors)),
        "#2BCF5C"
    );
    // No colour map at all is still the defaults.
    assert_eq!(trust_color_for(None, None), "#CCCCCC");
}

#[test]
fn custom_theme_colours_normalise() {
    assert_eq!(normalize_custom_theme_color("#ABCDEF").as_deref(), Some("#abcdef"));
    assert_eq!(normalize_custom_theme_color("abcdef").as_deref(), Some("#abcdef"));
    assert_eq!(normalize_custom_theme_color("#abc").as_deref(), Some("#aabbcc"));
    assert_eq!(normalize_custom_theme_color("#abcd"), None);
    assert_eq!(normalize_custom_theme_color("nope"), None);
    assert_eq!(normalize_custom_theme_color(""), None);
}

#[test]
fn theme_colours_fall_back_to_the_default_key() {
    assert_eq!(normalize_theme_color("blue"), "blue");
    assert_eq!(normalize_theme_color("  BLUE  "), "blue");
    assert_eq!(normalize_theme_color("#123456"), "#123456");
    assert_eq!(normalize_theme_color("nope"), "default");
    assert_eq!(normalize_theme_color(""), "default");
}

#[test]
fn a_custom_theme_colour_becomes_a_full_config() {
    let resolved = resolve_theme_color("#000000");
    assert_eq!(resolved.key, "#000000");
    assert_eq!(resolved.primary, "#000000");
    assert_eq!(resolved.ring, "#000000");
    // Black is dark, so the foreground is white.
    assert_eq!(resolved.foreground, "#ffffff");
    assert_eq!(resolved.foreground_dark, "#ffffff");

    let light = resolve_theme_color("#ffffff");
    assert_eq!(light.foreground, "#000000");

    // A preset keeps its own values.
    let preset = resolve_theme_color("green");
    assert_eq!(preset.label, "Green");
    assert_eq!(preset.primary, "var(--color-lime-600)");
    assert_eq!(preset.ring_dark, "var(--color-lime-400)");
}

#[test]
fn the_brightness_threshold_is_128() {
    // `#808080`: 128 * (299+587+114)/1000 = 128 -> black text.
    assert_eq!(resolve_foreground("#808080"), "#000000");
    assert_eq!(resolve_foreground("#7f7f7f"), "#ffffff");
    assert_eq!(resolve_foreground("#ff0000"), "#ffffff");
    assert_eq!(resolve_foreground("#fefefe"), "#000000");
    // A short string cannot be read and reads as white.
    assert_eq!(resolve_foreground("#fff"), "#ffffff");
}

#[test]
fn language_keys_normalise() {
    assert_eq!(normalize_language_key(Some(&json!(" ENG "))), "eng");
    assert_eq!(normalize_language_key(Some(&json!("language_jpn"))), "jpn");
    assert_eq!(normalize_language_key(Some(&json!(42))), "42");
    assert_eq!(normalize_language_key(Some(&json!(null))), "");
    assert_eq!(normalize_language_key(None), "");
}

#[test]
fn native_names_and_short_codes() {
    assert_eq!(native_language_name(Some(&json!("jpn"))), "日本語");
    assert_eq!(native_language_name(Some(&json!("ENG"))), "English");
    // An unknown key is upper-cased.
    assert_eq!(native_language_name(Some(&json!("xyz"))), "XYZ");
    assert_eq!(native_language_name(None), "");

    assert_eq!(language_short_code(Some(&json!("eng"))), "ENG");
    assert_eq!(language_short_code(Some(&json!("ase"))), "ASE");
    assert_eq!(language_short_code(None), "");
}

#[test]
fn profile_language_keys_are_capped_and_unique() {
    let values = json!(["eng", "ENG", "jpn", "fra", "deu", "spa"]);
    assert_eq!(
        normalize_profile_language_keys(Some(&values)),
        vec!["eng", "jpn", "fra", "deu"]
    );
    assert!(normalize_profile_language_keys(None).is_empty());
    assert!(normalize_profile_language_keys(Some(&json!("eng"))).is_empty());
    // Empty strings are skipped.
    assert_eq!(
        normalize_profile_language_keys(Some(&json!(["", "eng"]))),
        vec!["eng"]
    );
}

#[test]
fn option_labels_carry_the_short_code() {
    let option = LanguageOption {
        key: Some("jpn".into()),
        value: Some("Japanese".into()),
        ..LanguageOption::default()
    };
    assert_eq!(language_option_label(&option), "Japanese (JPN)");
    // With no display value the native name is used.
    let bare = LanguageOption {
        key: Some("jpn".into()),
        ..LanguageOption::default()
    };
    assert_eq!(language_option_label(&bare), "日本語 (JPN)");
    // With no key there is no suffix.
    let unkeyed = LanguageOption {
        value: Some("Custom".into()),
        key: Some(String::new()),
        ..LanguageOption::default()
    };
    // The value doubles as the key here, so the display keeps its case.
    assert_eq!(language_option_label(&unkeyed), "Custom (CUSTOM)");
}

#[test]
fn fallback_options_are_sorted_by_key() {
    let options = fallback_language_options();
    assert_eq!(options.len(), LANGUAGE_NAMES.len());
    let keys: Vec<&str> = options.iter().map(|(key, _)| key.as_str()).collect();
    let mut sorted = keys.clone();
    sorted.sort_unstable();
    assert_eq!(keys, sorted);
    assert!(options.iter().any(|(key, value)| key == "jpn" && value == "日本語"));
}

#[test]
fn config_options_come_from_the_language_constants() {
    let config = json!({
        "constants": {
            "LANGUAGE": {
                "SPOKEN_LANGUAGE_OPTIONS": {
                    "ENG": "English",
                    "JPN": "日本語",
                    "EMPTY": "   ",
                    "": "nope"
                }
            }
        }
    });
    let options = language_options_from_config(Some(&config));
    assert_eq!(
        options,
        vec![
            ("eng".to_owned(), "English".to_owned()),
            ("jpn".to_owned(), "日本語".to_owned()),
        ]
    );
    // Anything missing yields nothing.
    for broken in [None, Some(&json!({})), Some(&json!({ "constants": {} }))] {
        assert!(language_options_from_config(broken).is_empty());
    }
}

#[test]
fn profile_rows_read_languages_then_tags() {
    let profile = json!({
        "$languages": [{ "key": "eng", "value": "English" }, "jpn"],
        "languages": ["jpn", "fra"],
        "tags": ["language_deu", "not a language", "language_eng"]
    });
    assert_eq!(
        profile_language_rows(Some(&profile)),
        vec![
            ("eng".to_owned(), "English".to_owned()),
            ("jpn".to_owned(), "日本語".to_owned()),
            ("fra".to_owned(), "Français".to_owned()),
            ("deu".to_owned(), "Deutsch".to_owned()),
        ]
    );
    assert!(profile_language_rows(None).is_empty());
    assert!(profile_language_rows(Some(&json!("usr_1"))).is_empty());
    assert!(profile_language_rows(Some(&json!({}))).is_empty());
}
