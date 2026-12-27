//! Which flag stands for a language, and what the language is called.

use crate::i18n;

/// The three letters people's languages have, the two letters rooms' have, and the flag.
/// A language spoken in many countries has the flag of the one it is named after, except
/// English, which VRChat's players know by the American one.
#[rustfmt::skip]
pub static LANGUAGES: &[(&str, &str, &str)] = &[
    ("afr", "af", "za"), ("ara", "ar", "sa"), ("ase", "", "us"), ("asf", "", "au"),
    ("ben", "bn", "bd"), ("bfi", "", "gb"), ("bul", "bg", "bg"), ("ces", "cs", "cz"),
    ("cmn", "", "cn"), ("cym", "cy", "gb-wls"), ("dan", "da", "dk"), ("deu", "de", "de"),
    ("dse", "", "nl"), ("ell", "el", "gr"), ("eng", "en", "us"), ("epo", "eo", "eo"),
    ("est", "et", "ee"), ("fil", "tl", "ph"), ("fin", "fi", "fi"), ("fra", "fr", "fr"),
    ("fsl", "", "fr"), ("gla", "gd", "gb-sct"), ("gle", "ga", "ie"), ("gsg", "", "de"),
    ("heb", "he", "il"), ("hin", "hi", "in"), ("hmn", "", "cn"), ("hrv", "hr", "hr"),
    ("hun", "hu", "hu"), ("hye", "hy", "am"), ("ind", "id", "id"), ("isl", "is", "is"),
    ("ita", "it", "it"), ("jpn", "ja", "jp"), ("jsl", "", "jp"), ("kor", "ko", "kr"),
    ("kvk", "", "kr"), ("lav", "lv", "lv"), ("lit", "lt", "lt"), ("ltz", "lb", "lu"),
    ("mar", "mr", "in"), ("mkd", "mk", "mk"), ("mlt", "mt", "mt"), ("mri", "mi", "nz"),
    ("msa", "ms", "my"), ("nld", "nl", "nl"), ("nor", "no", "no"), ("nzs", "", "nz"),
    ("pol", "pl", "pl"), ("por", "pt", "pt"), ("ron", "ro", "ro"), ("rus", "ru", "ru"),
    ("sco", "", "gb-sct"), ("slk", "sk", "sk"), ("slv", "sl", "si"), ("spa", "es", "es"),
    ("swe", "sv", "se"), ("tel", "te", "in"), ("tha", "th", "th"), ("tok", "", "tok"),
    ("tur", "tr", "tr"), ("tws", "", "cn"), ("ukr", "uk", "ua"), ("vie", "vi", "vn"),
    ("wuu", "", "cn"), ("yue", "", "hk"), ("zho", "zh", "cn"),
];

fn entry(code: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    let code = code.trim().trim_start_matches("language_").to_ascii_lowercase();
    // `pt-BR` is a kind of `pt`.
    let base = code.split(['-', '_']).next().filter(|it| !it.is_empty())?;
    LANGUAGES.iter().find(|(three, two, _)| *three == base || *two == base)
}

/// Whether `language` is signed: it shares its flag with what is spoken there.
#[must_use]
pub fn is_signed(language: &str) -> bool {
    const SIGNED: [&str; 9] = ["ase", "asf", "bfi", "dse", "fsl", "gsg", "jsl", "kvk", "nzs"];
    entry(language).is_some_and(|(three, _, _)| SIGNED.contains(three))
}

/// The code of the flag that stands for `language`.
#[must_use]
pub fn flag_code(language: &str) -> Option<&'static str> {
    // The two ways to write Chinese stand beside each other in lists.
    if language.eq_ignore_ascii_case("zh-TW") {
        return Some("tw");
    }
    entry(language).map(|(_, _, flag)| *flag)
}

/// The language's own name, or the translated one where there is one.
#[must_use]
pub fn language_name(language: &str) -> String {
    if language == "mul" {
        return i18n::t("ui.worldview.multilingual", "Several languages");
    }
    let code = entry(language).map_or(language, |(three, _, _)| *three);
    let own = crate::trust::language_display_name(code);
    i18n::t(&format!("common.spoken_language.{code}"), &own)
}
