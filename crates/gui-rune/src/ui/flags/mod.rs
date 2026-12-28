//! Regions and languages as flags. What country a flag is, and what is meant by it, shows on
//! hover, so nothing is said by the picture alone.

mod art;
mod languages;
mod picker;
#[cfg(test)]
mod tests;

use rune::{Color, El, Icon, col, el, icon, row, text};
use rune_kit::Kit;

pub use languages::language_name;
pub use picker::{LanguageSelect, language_picker};

use crate::i18n;
use crate::ui::icons;

const WIDTH: f32 = 16.0;
const HEIGHT: f32 = 12.0;

fn art(code: &str) -> Option<&'static Icon> {
    art::FLAGS.iter().find(|(known, _)| *known == code).map(|(_, icon)| icon)
}

/// The picture for a language, for lists that spell its name out beside it.
#[must_use]
pub fn language_picture(k: &Kit, language: &str) -> Option<El> {
    languages::flag_code(language).and_then(art).map(|flag| picture(k, flag))
}

/// The picture for a region, for lists that spell its name out beside it.
#[must_use]
pub fn region_picture(k: &Kit, region: &str) -> Option<El> {
    art(region_country(region)?).map(|flag| picture(k, flag))
}

fn picture(k: &Kit, flag: &'static Icon) -> El {
    // The files are cut square with the flag at the top, not in the middle: the renderer makes
    // squares, and centred in one a flag starts on half a pixel at 125% and smears.
    let flag = el().size(WIDTH, HEIGHT).clip_rounded(2.0).child(icon(flag, WIDTH).absolute(0.0, 0.0));
    if k.dark {
        return flag;
    }
    // Keeps a white flag apart from a white page, without hiding what is under it.
    flag.child(el().absolute(0.0, 0.0).size(WIDTH, HEIGHT).radius(2.0).border(1.0, Color::BLACK.alpha(0.12)))
}

/// What no flag stands for keeps its code.
fn code(k: &Kit, code: &str) -> El {
    el().h(16.0)
        .px(4.0)
        .center()
        .radius(4.0)
        .border(1.0, k.c.border_muted)
        .child(text(code.to_uppercase()).font(k.ty.small_medium).color(k.c.text_muted))
}

fn told(flag: El, key: String, words: String) -> El {
    // A little room around the picture, so it is easy to point at.
    col().key(key).h(16.0).center().help(words.clone()).label(words).child(flag)
}

fn country(code: &str) -> Option<String> {
    let key = format!("ui.country.{code}");
    let name = i18n::t(&key, "");
    (!name.is_empty()).then_some(name)
}

fn region_country(region: &str) -> Option<&'static str> {
    match region.trim().to_ascii_lowercase().as_str() {
        "us" | "usw" | "use" => Some("us"),
        "eu" => Some("eu"),
        "jp" => Some("jp"),
        _ => None,
    }
}

/// A region in words: `United States · US East`, `Japan`.
#[must_use]
pub fn region_words(region: &str) -> String {
    let lower = region.trim().to_ascii_lowercase();
    let Some(name) = region_country(&lower).and_then(country) else { return region.to_uppercase() };
    let side = match lower.as_str() {
        "us" | "usw" => "dialog.new_instance.region_usw",
        "use" => "dialog.new_instance.region_use",
        _ => return name,
    };
    format!("{name} · {}", i18n::display(side))
}

/// The flag of the region an instance runs in; nothing when none is known. Give it its own key
/// where one region can show twice side by side.
#[must_use]
pub fn region_flag(k: &Kit, region: &str) -> Option<El> {
    let region = region.trim();
    if region.is_empty() {
        return None;
    }
    let shown = region_picture(k, region).unwrap_or_else(|| code(k, region));
    Some(told(shown, format!("region-{}", region.to_ascii_uppercase()), region_words(region)))
}

/// The flag of the region the instance at `location` runs in.
#[must_use]
pub fn location_flag(k: &Kit, location: &str) -> Option<El> {
    region_flag(k, crate::location::resolve_region(&crate::location::parse_location(location)))
}

/// A language in words, its country first: `Germany · Deutsch`.
#[must_use]
pub fn language_words(language: &str) -> String {
    let name = language_name(language);
    match languages::flag_code(language).and_then(country) {
        Some(country) => format!("{country} · {name}"),
        None => name,
    }
}

/// The flag of one spoken language.
#[must_use]
pub fn language_flag(k: &Kit, language: &str) -> El {
    let shown = language_picture(k, language).unwrap_or_else(|| match language {
        "mul" => icon(&icons::GLOBE, 14.0).color(k.c.icon_muted),
        "zxx" => icon(&icons::MIC_OFF, 14.0).color(k.c.icon_muted),
        other => code(k, other),
    });
    // Beside the flag of the spoken language, that of the signed one would seem to be there twice.
    let shown = if languages::is_signed(language) {
        row().gap(1.0).items_center().child(shown).child(icon(&icons::HAND, 11.0).color(k.c.icon_muted))
    } else {
        shown
    };
    told(shown, format!("language-{language}"), language_words(language))
}

/// The flags of the languages someone speaks, or a room is in.
#[must_use]
pub fn language_flags<S: AsRef<str>>(k: &Kit, languages: impl IntoIterator<Item = S>) -> El {
    row()
        .gap(6.0)
        .items_center()
        .children(languages.into_iter().map(|language| language_flag(k, language.as_ref())))
}
