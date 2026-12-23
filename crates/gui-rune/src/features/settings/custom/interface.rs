//! Language, font, zoom, decorations and table rows.

use rune::{El, Tx, text};
use rune_kit::{Checkbox, Kit};
use serde_json::Value;

use super::{Open, fonts, tables};
use crate::features::settings::prefs::config_key;
use crate::features::settings::{change, rows};
use crate::i18n;
use crate::settingsmanifest::Entry;
use crate::state::State;
use crate::themes::{clamp_zoom, zoom_in, zoom_out};

const BACKGROUND: &str = "dialog.inventory.background";
const EFFECT: &str = "dialog.inventory.profile_effect";
const FRAME: &str = "dialog.inventory.icon_frame";
const NAMEPLATE: &str = "dialog.inventory.nameplate_effect";

type Toggles = &'static [(&'static str, &'static str)];

fn decorations(id: &str) -> Option<Toggles> {
    Some(match id {
        "interface.profile-appearance.user-dialog" => &[
            ("showUserDialogProfileBackground", BACKGROUND),
            ("showUserDialogProfileEffect", EFFECT),
            ("showUserDialogAvatarFrame", FRAME),
            ("showUserDialogNameplateEffect", NAMEPLATE),
        ],
        "interface.profile-appearance.hover-card" => &[
            ("showHoverCardProfileEffect", EFFECT),
            ("showHoverCardAvatarFrame", FRAME),
            ("showHoverCardNameplate", NAMEPLATE),
        ],
        "interface.profile-appearance.sidebar" => &[
            ("showSidebarAvatarFrame", FRAME),
            ("showSidebarNameplate", NAMEPLATE),
        ],
        "interface.profile-appearance.friends-locations-people" => &[
            ("showFriendsLocationsPeopleAvatarFrame", FRAME),
            ("showFriendsLocationsPeopleNameplate", NAMEPLATE),
        ],
        "interface.profile-appearance.friends-locations-worlds" => &[
            ("showFriendsLocationsWorldsAvatarFrame", FRAME),
            ("showFriendsLocationsWorldsNameplate", NAMEPLATE),
        ],
        "interface.profile-appearance.activity-journey" => &[
            ("showActivityJourneyAvatarFrame", FRAME),
            ("showActivityJourneyNameplate", NAMEPLATE),
        ],
        _ => return None,
    })
}

#[must_use]
pub fn row(s: &State, k: &Kit, layer: &mut Vec<El>, entry: &Entry) -> Option<El> {
    let label = i18n::display(entry.label_key);
    let detail = entry.description_key.map(i18n::display);
    let control = if let Some(toggles) = decorations(entry.id) {
        let id = entry.id;
        // Ticks, not chips: which of these are on has to be readable at a glance.
        rune::row().gap(14.0).flex_wrap().justify_end().max_w(400.0).children(toggles.iter().map(|(key, shown)| {
            let key = *key;
            let on = s.features.settings.prefs.bool(key);
            Checkbox::new(on)
                .label(i18n::display(shown))
                .on_toggle_tx(move |s: &mut State, tx| {
                    change::set(s, key, (!on).to_string(), tx);
                })
                .build(k)
                .key(format!("{id}:{key}"))
        }))
    } else {
        match entry.id {
            "interface.appearance.language" => language(s, k, layer, &label),
            // macOS draws with its own fonts.
            "interface.appearance.font-family" if cfg!(target_os = "macos") => return None,
            "interface.appearance.font-family" => fonts::controls(s, k, layer),
            "interface.appearance.zoom" => zoom(s, k),
            "interface.tables.page-sizes" => {
                rows::button(k, "page-sizes", &i18n::display("common.actions.configure"), |s, _tx| {
                    tables::open_page_sizes(s);
                })
            }
            "interface.tables.entry-limits" => {
                rows::button(k, "entry-limits", &i18n::display("common.actions.configure"), |s, _tx| {
                    tables::open_limits(s);
                    s.features.settings.custom.open = Open::TableLimits;
                })
            }
            _ => return None,
        }
    };
    Some(rows::line(k, s, entry.id, &label, detail.as_deref(), control))
}

fn language(s: &State, k: &Kit, layer: &mut Vec<El>, label: &str) -> El {
    let items = i18n::LANGUAGES
        .iter()
        .map(|(code, name)| ((*code).to_owned(), (*name).to_owned()))
        .collect();
    let current = s.features.settings.prefs.str("appLanguage");
    rows::select(k, s, layer, "language", label, items, &current, |s, code, tx| {
        change::set(s, "appLanguage", code, tx);
    })
}

fn set_zoom(s: &mut State, level: u32, tx: &mut Tx) {
    change::set(s, "VRCX_ZoomLevel", clamp_zoom(i64::from(level)).to_string(), tx);
}

fn zoom(s: &State, k: &Kit) -> El {
    let level = s.zoom_level;
    rows::controls([
        rows::button(k, "zoom-out", "−", move |s, tx| set_zoom(s, zoom_out(level), tx))
            .label(i18n::display("app_menu.zoom_out"))
            .help(i18n::display("app_menu.zoom_out")),
        rows::button(k, "zoom-reset", &format!("{level}%"), |s, tx| {
            set_zoom(s, crate::themes::DEFAULT_ZOOM_LEVEL, tx);
        }),
        rows::button(k, "zoom-in", "+", move |s, tx| set_zoom(s, zoom_in(level), tx))
            .label(i18n::display("app_menu.zoom_in"))
            .help(i18n::display("app_menu.zoom_in")),
    ])
}

const THEME_KEYS: [&str; 4] = [
    "VRCX_communityThemeEnabled",
    "VRCX_communityThemeId",
    "VRCX_communityThemeInstalledThemes",
    "VRCX_backgroundImageEnabled",
];

/// Reads the theme choice again: the themes page changes it behind this one.
pub fn load(s: &mut State) {
    s.backend.blocking(
        "appConfigListValues",
        |host| {
            let entries = host.local_data().config_list_values();
            entries.map_err(|error| error.to_string())
        },
        |s, result, _tx| {
            let Ok(entries) = result else { return };
            let prefs = &mut s.features.settings.prefs;
            for name in THEME_KEYS {
                let key = config_key(name);
                if let Some(entry) = entries.iter().find(|entry| entry.key == key) {
                    prefs.put(name, entry.value.clone());
                }
            }
        },
    );
}

/// What the window is themed by, named the way React names it.
fn theme_source(s: &State) -> String {
    let prefs = &s.features.settings.prefs;
    if prefs.bool("VRCX_communityThemeEnabled") {
        let id = prefs.str("VRCX_communityThemeId");
        let installed: Option<Value> =
            serde_json::from_str(&prefs.str("VRCX_communityThemeInstalledThemes")).ok();
        let name = installed
            .as_ref()
            .and_then(Value::as_array)
            .and_then(|themes| themes.iter().find(|theme| theme["themeId"] == id.as_str()))
            .and_then(|theme| theme["themeName"].as_str());
        return name.map_or_else(|| i18n::display("view.themes.source.community"), str::to_owned);
    }
    if prefs.bool("VRCX_backgroundImageEnabled") {
        return i18n::display("view.themes.source.background");
    }
    i18n::display("view.themes.source.built_in")
}

/// What themes the window, and the way to the page where that is chosen.
#[must_use]
pub fn themes(s: &State, k: &Kit) -> El {
    let open = rows::button(
        k,
        "open-themes",
        &i18n::display("view.themes.action.open_themes"),
        |s, tx| crate::shell::go(s, crate::state::Route::Themes, tx),
    );
    let current = format!(
        "{}: {}",
        i18n::display("view.themes.settings.current_source"),
        theme_source(s)
    );
    // A picture or a community theme decides between light and dark itself.
    let mode = (!crate::features::themes::sets_appearance(s)).then(|| {
        rune::row().w_full().px(12.0).py(4.0).child(crate::features::themes::mode(s, k))
    });
    let mut children = vec![rows::note(k, &i18n::display("view.themes.settings.description")).px(12.0)];
    children.extend(mode);
    children.push(
        rune::row()
            .w_full()
            .px(12.0)
            .py(6.0)
            .gap(12.0)
            .items_center()
            .flex_wrap()
            .child(open)
            .child(text(current).font(k.ty.ui).color(k.c.text_muted)),
    );
    crate::ui::section(k, &i18n::display("view.themes.settings.header"), children)
}
