//! Language, font, zoom, decorations and table rows.

use rune::{El, Tx};
use rune_kit::Kit;

use super::{Open, fonts, tables};
use crate::features::settings::{change, rows};
use crate::i18n;
use crate::settingsmanifest::Entry;
use crate::state::State;
use crate::themes::{clamp_zoom, zoom_in, zoom_out};
use crate::ui;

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
        rune::row().gap(4.0).flex_wrap().children(toggles.iter().map(|(key, shown)| {
            let key = *key;
            let on = s.features.settings.prefs.bool(key);
            ui::chip(k, &format!("{id}:{key}"), &i18n::display(shown), on, move |s, tx| {
                change::set(s, key, (!on).to_string(), tx);
            })
        }))
    } else {
        match entry.id {
            "interface.appearance.language" => language(s, k, layer, &label),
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
        rows::button(k, "zoom-out", "−", move |s, tx| set_zoom(s, zoom_out(level), tx)),
        rows::button(k, "zoom-reset", &format!("{level}%"), |s, tx| {
            set_zoom(s, crate::themes::DEFAULT_ZOOM_LEVEL, tx);
        }),
        rows::button(k, "zoom-in", "+", move |s, tx| set_zoom(s, zoom_in(level), tx)),
    ])
}

/// The way to the themes page, where the theme and its colours are chosen.
#[must_use]
pub fn themes(k: &Kit) -> El {
    let open = rows::button(
        k,
        "open-themes",
        &i18n::display("view.themes.action.open_themes"),
        |s, tx| crate::shell::go(s, crate::state::Route::Themes, tx),
    );
    crate::ui::section(
        k,
        &i18n::display("view.themes.settings.header"),
        vec![
            rows::note(k, &i18n::display("view.themes.settings.description")).px(12.0),
            rune::row().w_full().px(12.0).child(open),
        ],
    )
}
