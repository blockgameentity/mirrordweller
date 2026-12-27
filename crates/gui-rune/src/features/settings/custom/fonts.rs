//! The interface font: a listed family, the CJK pack, or one of your own.

use rune::{El, TextEdit, Tx, col, row, text};
use rune_kit::{Kit, TextInput};

use super::{Open, dialog};
use crate::features::settings::{change, rows, save};
use crate::fonts::{
    APP_CJK_FONT_PACK_DEFAULT_KEY, APP_CJK_FONT_PACKS, APP_FONT_CONFIG, BACKUP_FAMILIES, css_name,
};
use crate::i18n;
use crate::settingsvalues::{
    CustomFontDraft, FontPrefs, compose_custom_font_family, create_custom_font_draft_from_prefs,
    is_valid_font_family_list,
};
use crate::state::State;
use crate::store::Load;

const MONO: &str = "ui-monospace, monospace";

#[derive(Debug, Clone, Default)]
pub struct Data {
    pub primary: TextEdit,
    pub secondary: TextEdit,
    pub css: TextEdit,
    pub installed: Vec<String>,
    pub load: Load,
}

/// Loads installed font family names on demand when appearance settings or custom fonts open.
pub fn ensure_loaded(s: &mut State, notify_empty: bool) {
    if !s.features.settings.custom.font.installed.is_empty()
        || matches!(s.features.settings.custom.font.load, Load::Loading)
    {
        return;
    }
    s.features.settings.custom.font.load = Load::Loading;
    s.backend.blocking(
        "appListSystemFonts",
        |_host| Ok::<_, String>(vrcx_0_host_desktop::system_fonts::list_installed_font_families()),
        move |s, result, _tx| {
            let font = &mut s.features.settings.custom.font;
            match result {
                Ok(installed) => {
                    if notify_empty && installed.is_empty() {
                        s.ui.toasts.error(i18n::display(
                            "view.settings.appearance.appearance.font_family_custom_detection_unavailable_toast",
                        ));
                    }
                    font.installed = installed;
                    font.load = Load::Ready;
                }
                Err(error) => font.load = Load::Failed(error),
            }
        },
    );
}

fn label_of(key: &str) -> String {
    match key {
        "inter" => "Inter".into(),
        "geist" => "Geist".into(),
        "nunito_sans" => "Nunito Sans".into(),
        "ibm_plex_sans" => "IBM Plex Sans".into(),
        "jetbrains_mono" => "JetBrains Mono".into(),
        "noto_sans" => "Noto Sans".into(),
        "system_ui" => "System UI".into(),
        _ => i18n::t("ui.settings.font_custom", "Custom…"),
    }
}

/// The family list the window draws with.
#[must_use]
pub fn family_stack(key: &str, custom: &str, cjk: &str) -> String {
    let mut stack = match key {
        "custom" if !custom.trim().is_empty() => custom.trim().to_owned(),
        _ => css_name(key).filter(|name| !name.is_empty()).unwrap_or("system-ui").to_owned(),
    };
    if let Some((_, packs)) = APP_CJK_FONT_PACKS.iter().find(|(name, _)| *name == cjk) {
        for pack in *packs {
            stack.push_str(", ");
            stack.push_str(pack);
        }
    }
    stack.push_str(", ");
    stack.push_str(BACKUP_FAMILIES);
    stack
}

/// Languages for which the CJK font can be chosen; others take the system's.
fn chooses_cjk(language: &str) -> bool {
    matches!(language, "ja" | "ko" | "zh-CN" | "zh-TW")
}

/// Geist ships with the app, Inter is built into Rune, and the system's own and
/// a typed one need no file. The rest are offered only when installed.
fn available(key: &str, installed: &[String]) -> bool {
    matches!(key, "geist" | "inter" | "system_ui" | "custom")
        || installed.iter().any(|family| family.eq_ignore_ascii_case(&label_of(key)))
}

/// The stored choice, or Geist when its font is not on this computer.
fn effective(stored: &str, installed: &[String]) -> String {
    if available(stored, installed) { stored.to_owned() } else { "geist".to_owned() }
}

/// Puts the stored font on the window.
pub fn apply(s: &State, tx: &mut Tx) {
    let prefs = &s.features.settings.prefs;
    let stack = family_stack(
        &effective(&prefs.str("VRCX_fontFamily"), &s.features.settings.custom.font.installed),
        &prefs.str("customFontFamily"),
        &if chooses_cjk(&prefs.str("appLanguage")) {
            prefs.str("VRCX_cjkFontPack")
        } else {
            "system".to_owned()
        },
    );
    tx.set_font_families(stack, MONO);
}

fn choose_family(s: &mut State, key: String, tx: &mut Tx) {
    if key == "custom" {
        open(s);
        return;
    }
    change::set(s, "VRCX_fontFamily", key, tx);
    apply(s, tx);
}

#[must_use]
pub fn controls(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let prefs = &s.features.settings.prefs;
    let installed = &s.features.settings.custom.font.installed;
    let family = effective(&prefs.str("VRCX_fontFamily"), installed);
    let families = APP_FONT_CONFIG
        .iter()
        .filter(|font| available(font.key, installed))
        .map(|font| (font.key.to_owned(), label_of(font.key)))
        .collect();
    let packs = APP_CJK_FONT_PACKS
        .iter()
        .map(|(key, _)| {
            let shown = match *key {
                "noto" => "Noto CJK".to_owned(),
                "puhuiti" => "Alibaba PuHuiTi".to_owned(),
                _ => i18n::t("ui.settings.font_system_cjk", "System CJK"),
            };
            ((*key).to_owned(), shown)
        })
        .collect();
    let label = i18n::display("view.settings.appearance.appearance.font_family");
    let cjk = i18n::t("ui.settings.cjk_font", "CJK font");
    let cjk_current = prefs.raw("VRCX_cjkFontPack").unwrap_or(APP_CJK_FONT_PACK_DEFAULT_KEY);
    let main = rows::select(k, s, layer, "font-family", &label, families, &family, choose_family);
    let shows_cjk = family != "custom" && chooses_cjk(&prefs.str("appLanguage"));
    let pack = shows_cjk.then(|| rows::select(k, s, layer, "cjk-font", &cjk, packs, cjk_current, |s, key, tx| {
        change::set(s, "VRCX_cjkFontPack", key, tx);
        apply(s, tx);
    }));
    let edit = (family == "custom").then(|| {
        rows::button(k, "font-edit", &i18n::display("common.actions.configure"), |s, _tx| open(s))
    });
    col().gap(6.0).items_end().child(main).children(pack).children(edit)
}

pub fn open(s: &mut State) {
    let prefs = &s.features.settings.prefs;
    let draft = create_custom_font_draft_from_prefs(&FontPrefs {
        custom_font_primary: prefs.str("customFontPrimary"),
        custom_font_secondary: prefs.str("customFontSecondary"),
        custom_font_override: prefs.str("customFontOverride"),
        custom_font_family: prefs.str("customFontFamily"),
        app_font_family: prefs.str("VRCX_fontFamily"),
    });
    let font = &mut s.features.settings.custom.font;
    font.primary = TextEdit::new(draft.primary);
    font.secondary = TextEdit::new(draft.secondary);
    font.css = TextEdit::new(draft.override_family);
    s.features.settings.custom.open = Open::Font;
    ensure_loaded(s, true);
}

fn save_custom(s: &mut State, tx: &mut Tx) {
    let font = &s.features.settings.custom.font;
    let draft = CustomFontDraft {
        primary: font.primary.text.trim().to_owned(),
        secondary: font.secondary.text.trim().to_owned(),
        override_family: font.css.text.trim().to_owned(),
    };
    let family = compose_custom_font_family(&draft);
    if !is_valid_font_family_list(&family) {
        s.ui.toasts.error(i18n::display(
            "view.settings.appearance.appearance.font_family_custom_invalid",
        ));
        return;
    }
    let entries = [
        ("customFontPrimary", draft.primary),
        ("customFontSecondary", draft.secondary),
        ("customFontOverride", draft.override_family),
        ("customFontFamily", family),
        ("VRCX_fontFamily", "custom".to_owned()),
    ];
    save::save_many(s, entries.map(|(name, value)| (name.to_owned(), value)).to_vec());
    apply(s, tx);
    s.features.settings.custom.open = Open::None;
    s.ui.toasts.success(i18n::display("common.settings_saved"));
}

/// Installed families matching what is typed, to pick from.
fn matches(k: &Kit, installed: &[String], typed: &str, second: bool) -> El {
    let needle = typed.trim().to_lowercase();
    let found = installed
        .iter()
        .filter(|name| name.to_lowercase() != needle && name.to_lowercase().contains(&needle))
        .take(8);
    row().gap(4.0).flex_wrap().children(found.map(|name| {
        let picked = name.clone();
        crate::ui::chip(k, &format!("font:{second}:{name}"), name, false, move |s, _tx| {
            let font = &mut s.features.settings.custom.font;
            let field = if second { &mut font.secondary } else { &mut font.primary };
            *field = TextEdit::new(picked.clone());
        })
    }))
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let font = &s.features.settings.custom.font;
    let heading = |words: String| text(words).font(k.ty.small_medium).color(k.c.text_muted);
    let primary = i18n::t("ui.settings.font_primary", "Main font");
    let secondary = i18n::t("ui.settings.font_secondary", "Fallback font");
    let css = i18n::t("ui.settings.font_css", "Or a CSS family list (replaces both)");
    let mut body = vec![
        heading(primary.clone()),
        TextInput::new(&font.primary)
            .width(None)
            .label(primary)
            .on_edit(|s: &mut State| &mut s.features.settings.custom.font.primary)
            .build(k)
            .key("font-primary"),
        matches(k, &font.installed, &font.primary.text, false),
        heading(secondary.clone()),
        TextInput::new(&font.secondary)
            .width(None)
            .label(secondary)
            .on_edit(|s: &mut State| &mut s.features.settings.custom.font.secondary)
            .build(k)
            .key("font-secondary"),
        matches(k, &font.installed, &font.secondary.text, true),
        heading(css.clone()),
        TextInput::new(&font.css)
            .width(None)
            .label(css)
            .on_edit(|s: &mut State| &mut s.features.settings.custom.font.css)
            .on_submit(save_custom)
            .build(k)
            .key("font-css"),
    ];
    if let Load::Failed(error) = &font.load {
        body.push(rows::note(k, error));
    }
    let save = rows::primary(k, "font-save", &i18n::display("common.actions.save"), save_custom);
    body.push(rune::row().w_full().justify_end().child(save));
    let title = i18n::display("view.settings.appearance.appearance.font_family");
    dialog(k, layer, "settings-font", title, 460.0, body);
}

#[cfg(test)]
mod tests {
    use super::effective;

    #[test]
    fn a_font_that_is_not_installed_falls_back_to_geist() {
        let installed = ["noto sans".to_owned()];
        assert_eq!(effective("noto_sans", &installed), "noto_sans");
        assert_eq!(effective("nunito_sans", &installed), "geist");
        assert_eq!(effective("inter", &[]), "inter");
        assert_eq!(effective("custom", &[]), "custom");
        assert_eq!(effective("", &[]), "geist");
    }
}
