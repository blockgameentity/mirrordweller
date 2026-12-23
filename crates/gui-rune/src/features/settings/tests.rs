use rune_kit::Kit;

use super::control::{Control, control};
use super::{FEATURE, page};
use crate::settingsmanifest::{self, TABS};
use crate::state::{Route, State};
use crate::store::Load;

fn loaded(tab: &'static str) -> State {
    let mut s = State { route: Route::Settings, ..State::default() };
    s.features.settings.load = Load::Ready;
    s.features.settings.tab = Some(tab);
    s
}

#[test]
fn every_category_draws() {
    let k = Kit::neutral(true);
    for (tab, _) in TABS {
        let s = loaded(tab);
        let mut layer = Vec::new();
        assert!((FEATURE.page)(&s, &k, &mut layer, Route::Settings).is_some());
    }
}

#[test]
fn every_dialog_draws_before_its_data_arrives() {
    use super::custom::{Open, filters};
    let k = Kit::neutral(true);
    let dialogs = [
        Open::PageSizes,
        Open::TableLimits,
        Open::Font,
        Open::Translation,
        Open::Youtube,
        Open::Providers,
        Open::GameLogImport,
        Open::Purge,
        Open::CropPrints,
        Open::VrcxRunning,
        Open::ApiTypes,
        Open::Filters(filters::Surface::Desktop),
    ];
    for open in dialogs {
        let mut s = loaded("system");
        s.features.settings.custom.open = open;
        let mut layer = Vec::new();
        (FEATURE.overlays)(&s, &k, &mut layer);
        assert!(!layer.is_empty());
    }
}

#[test]
fn every_entry_has_a_control_or_a_row_of_its_own() {
    let k = Kit::neutral(true);
    // These appear once something is loaded or only on some systems.
    let conditional = [
        "system.window.tray-shortcut",
        "advanced.storage.browse-history-retention",
        "advanced.troubleshooting.deep-link-registration",
    ];
    let mut missing = Vec::new();
    for entry in settingsmanifest::entries() {
        if !matches!(control(entry.id), Control::Custom) || conditional.contains(&entry.id) {
            continue;
        }
        let s = loaded(entry.tab);
        let mut layer = Vec::new();
        if super::custom::row(&s, &k, &mut layer, entry).is_none() {
            missing.push(entry.id);
        }
    }
    assert!(missing.is_empty(), "no row for {missing:?}");
}

#[test]
fn rows_that_depend_on_a_switch_hide_with_it() {
    let mut s = loaded("media");
    let entry = settingsmanifest::entry("media.prints.auto-delete-limit").unwrap();
    assert!(!page::shown(&s, entry));
    s.features.settings.prefs.put("autoDeleteOldPrints", "true".to_owned());
    s.features.settings.prefs.put("saveInstancePrints", "true".to_owned());
    assert!(page::shown(&s, entry));
}
