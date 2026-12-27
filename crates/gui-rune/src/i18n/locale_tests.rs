use super::locale::{category, dictionary, lookup_in};
use super::*;

#[test]
fn every_language_has_a_dictionary() {
    for (index, (code, _)) in LANGUAGES.iter().enumerate() {
        assert!(lookup_in(index, "nav_tooltip.charts").is_some(), "{code} has no strings");
    }
}

#[test]
fn a_missing_translation_falls_back_to_english() {
    assert_eq!(t("no.such.key", "Fallback"), "Fallback");
}

#[test]
fn plural_categories_follow_the_language() {
    for (language, count, expected) in [
        ("en", 1, "one"),
        ("en", 0, "other"),
        ("ru", 21, "one"),
        ("ru", 11, "many"),
        ("ru", 3, "few"),
        ("ru", 13, "many"),
        ("cs", 4, "few"),
        ("cs", 5, "other"),
        ("ja", 1, "other"),
        ("fr", 0, "one"),
    ] {
        assert_eq!(category(language, count), expected, "{language} {count}");
    }
}

fn placeholders(text: &str) -> Vec<&str> {
    let mut found: Vec<&str> = text
        .split('{')
        .skip(1)
        .filter_map(|rest| rest.split_once('}').map(|(name, _)| name))
        .collect();
    found.sort_unstable();
    found
}

/// What this interface adds is translated in full, with the same placeholders. A counted
/// phrase needs exactly the forms its language has.
#[test]
fn every_added_label_is_translated() {
    let english = dictionary(0);
    let counted = |key: &str| {
        let base = key.strip_suffix("_other")?;
        english.contains_key(&format!("{base}_one")).then(|| base.to_owned())
    };
    let bases: Vec<String> = english.keys().filter_map(|key| counted(key)).collect();
    let mut wrong = Vec::new();
    for (index, (code, _)) in LANGUAGES.iter().enumerate().skip(1) {
        let said = dictionary(index);
        let forms: &[&str] = match *code {
            "ja" | "ko" | "zh-CN" | "zh-TW" => &["other"],
            "ru" => &["one", "few", "many"],
            "cs" => &["one", "few", "other"],
            _ => &["one", "other"],
        };
        let of_base = |key: &str| bases.iter().any(|base| key.strip_prefix(base.as_str()).is_some_and(|form| form.starts_with('_')));
        let plain = english.iter().filter(|(key, _)| !of_base(key)).map(|(key, text)| (key.clone(), text));
        let counted = bases.iter().flat_map(|base| {
            forms.iter().map(move |form| (format!("{base}_{form}"), &english[&format!("{base}_other")]))
        });
        for (key, text) in plain.chain(counted) {
            match said.get(&key) {
                None => wrong.push(format!("{code}: {key} is missing")),
                Some(own) if placeholders(own) != placeholders(text) => {
                    wrong.push(format!("{code}: {key} has other placeholders"));
                }
                Some(_) => {}
            }
        }
        wrong.extend(
            said.keys()
                .filter(|key| key.starts_with("ui.") && !english.contains_key(*key) && !of_base(key))
                .map(|key| format!("{code}: {key} is not used")),
        );
    }
    wrong.sort();
    assert!(wrong.is_empty(), "{} problems: {:#?}", wrong.len(), &wrong[..wrong.len().min(30)]);
}

/// Every `ui.` key in the code is in the English file, so translators see it.
#[test]
fn every_added_key_in_the_code_is_in_the_english_file() {
    fn keys(dir: &std::path::Path, found: &mut std::collections::BTreeSet<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                keys(&path, found);
            } else if path.extension().is_some_and(|kind| kind == "rs") && !path.to_string_lossy().contains("test") {
                let code = std::fs::read_to_string(&path).unwrap();
                found.extend(code.split("\"ui.").skip(1).filter_map(|rest| {
                    let (key, _) = rest.split_once('"')?;
                    let plain = key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_.".contains(c));
                    plain.then(|| format!("ui.{key}"))
                }));
            }
        }
    }
    let mut used = std::collections::BTreeSet::new();
    keys(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut used);
    let english = dictionary(0);
    let missing: Vec<&String> = used
        .iter()
        .filter(|key| !english.contains_key(*key) && !english.contains_key(&format!("{key}_other")))
        .collect();
    assert!(missing.is_empty(), "add these to locales/ui/en.json: {missing:#?}");
}

/// The pseudo-language marks what came out of the dictionaries, so an unmarked
/// section or tab is one that bypasses translation.
#[test]
fn every_section_and_tab_is_translated() {
    use crate::section::{Section, page_label};
    use crate::state::Route;

    set_language("xx");
    let mut labels = Vec::new();
    for section in Section::ALL {
        labels.push(section.label());
        labels.extend(section.tabs().iter().map(|tab| tab.label()));
    }
    labels.extend(Route::ALL.into_iter().filter(|route| *route != Route::Login).map(page_label));
    set_language("en");
    for label in labels {
        assert!(label.starts_with('⟦') && label.ends_with('⟧'), "not translated: {label}");
    }
}

#[test]
fn placeholders_have_single_braces() {
    // `display_with` fills in `{name}` and would leave the outer pair of `{{name}}` standing.
    for (key, english) in entries() {
        assert!(!english.contains("{{"), "{key}");
        for (index, (code, _)) in LANGUAGES.iter().enumerate() {
            assert!(lookup_in(index, key).is_none_or(|text| !text.contains("{{")), "{code} {key}");
        }
    }
}
