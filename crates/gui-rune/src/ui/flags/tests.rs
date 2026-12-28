use super::*;

#[test]
fn every_language_vrchat_offers_has_a_flag() {
    for (code, _) in crate::trust::LANGUAGE_NAMES.iter().filter(|(code, _)| *code != "zxx") {
        assert!(languages::flag_code(code).and_then(art).is_some(), "{code}");
    }
}

#[test]
fn every_country_has_a_name() {
    for (code, _) in art::FLAGS.iter().filter(|(code, _)| !["eo", "tok"].contains(code)) {
        assert!(country(code).is_some(), "{code}");
    }
}

#[test]
fn a_flag_says_which_country_it_is() {
    assert_eq!(region_words("eu"), "Europe");
    assert_eq!(region_words("JP"), "Japan");
    assert_eq!(region_words("use"), "United States · US East");
    // An instance that says only `us` runs in the west.
    assert_eq!(region_words("us"), "United States · US West");
    assert_eq!(language_words("deu"), "Germany · Deutsch");
    assert_eq!(language_words("de"), language_words("deu"));
    assert_eq!(language_words("language_pt-BR"), language_words("por"));
    assert_eq!(language_words("epo"), "Esperanto");
}

#[test]
fn an_unknown_region_keeps_its_code() {
    let k = Kit::neutral(true);
    assert!(region_flag(&k, "").is_none());
    assert!(region_flag(&k, "mars").is_some());
    assert_eq!(region_words("mars"), "MARS");
}

#[test]
fn every_sign_language_is_told_from_the_spoken_one() {
    for (code, name) in crate::trust::LANGUAGE_NAMES {
        let named_so = ["sign language", "gebarentaal", "gebärdensprache", "langue des signes", "手話", "수화"]
            .iter()
            .any(|word| name.to_lowercase().contains(word));
        assert_eq!(languages::is_signed(code), named_so, "{code} {name}");
    }
}

#[test]
fn every_flag_sits_at_the_top_of_a_square() {
    // Centred by the renderer instead, it would start on half a pixel at 125%.
    for (code, icon) in art::FLAGS {
        assert_eq!(icon.view_box(), Some([0.0, 0.0, 640.0, 640.0]), "{code}");
    }
}
