use rune::{Env, Runtime};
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
        // The system picks the font on macOS.
        #[cfg(target_os = "macos")]
        "interface.appearance.font-family",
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

#[test]
fn wrist_overlay_backend_setting_is_wired() {
    let entry = settingsmanifest::entry("vr.wrist.backend").expect("vr.wrist.backend entry");
    assert_eq!(entry.tab, "vr");
    assert_eq!(entry.card_id, "vr.wrist");
    assert_eq!(entry.depends_on, Some("vr.wrist.enabled"));
    assert_eq!(entry.pref_key, Some("wristOverlayBackend"));
    assert!(!entry.requires_restart);
    assert_eq!(super::prefs::default_of("wristOverlayBackend"), "auto");

    let Control::Choice { key, options } = control(entry.id) else {
        panic!("expected choice control for vr.wrist.backend");
    };
    assert_eq!(key, "wristOverlayBackend");
    let values: Vec<&str> = options.iter().map(|(value, _)| *value).collect();
    if cfg!(target_os = "linux") {
        assert_eq!(values, vec!["auto", "wayvr", "openxr", "openvr"]);
    } else {
        assert_eq!(values, vec!["auto", "openxr", "openvr"]);
    }
    for (_, label_key) in options {
        assert!(crate::i18n::translate(label_key).is_some(), "missing i18n key {label_key}");
    }
    assert!(crate::i18n::translate(entry.label_key).is_some(), "missing i18n key {}", entry.label_key);

    let mut s = loaded("vr");
    assert!(!page::shown(&s, entry));
    s.features.settings.prefs.put("wristOverlayEnabled", "true".to_owned());
    assert!(page::shown(&s, entry));
}


#[test]
fn search_finds_rows_that_are_not_in_the_manifest() {
    let mut ids = std::collections::HashSet::new();
    for row in super::beyond() {
        assert!(settingsmanifest::entry(row.id).is_none(), "{} is listed twice", row.id);
        assert!(ids.insert(row.id));
        assert!(TABS.iter().any(|(tab, _)| *tab == row.tab), "{}", row.id);
        assert!(!row.label.is_empty() && !row.label.contains('.'), "{}: {}", row.id, row.label);
        assert!(!row.place().contains("view."), "{}: {}", row.id, row.place());
        // The row it leads to is really drawn on that page.
        let mut window = Runtime::new(loaded(row.tab), crate::view, (1600.0, 6000.0), Env::new(true, 1.0));
        window.frame(0.0);
        window.frame(1.0);
        let drawn = window.elements().iter().any(|found| found.key.as_deref() == Some(row.id));
        assert!(drawn, "{} is not on its page", row.id);
    }
}

#[test]
fn a_computer_without_a_voice_is_not_asked_how_it_should_speak() {
    let mut s = State::default();
    s.features.settings.prefs.put("notificationTTS", "Always".to_owned());
    let rows = |s: &State| {
        settingsmanifest::entries()
            .filter(|entry| entry.card_id == "notifications.tts" && page::shown(s, entry))
            .count()
    };
    assert!(rows(&s) > 2);
    s.features.settings.custom.notify.mute = true;
    assert_eq!(rows(&s), 2);
}

#[test]
fn a_row_that_does_nothing_yet_waits_behind_the_one_that_brings_it() {
    let mut s = State::default();
    let behind = |s: &State, id: &str| super::behind::behind(s, settingsmanifest::entry(id).expect("known"));
    let sound = "notifications.desktop.sound";
    assert_eq!(behind(&s, sound), Some("notifications.desktop.when-to-display"));
    assert_eq!(behind(&s, "notifications.desktop.when-to-display"), None);
    s.features.settings.prefs.put("desktopToast", "Always".to_owned());
    assert_eq!(behind(&s, sound), None);
    // Of a chain of switches the first one to press counts.
    let minutes = "system.window.background-mode-delay-minutes";
    assert_eq!(behind(&s, minutes), Some("system.window.background-mode"));
    s.features.settings.prefs.put("backgroundModeEnabled", "true".to_owned());
    assert_eq!(behind(&s, minutes), Some("system.window.background-mode-delay"));
    // Failed sign-ins are posted to the same address.
    let address = "notifications.webhook.url";
    s.features.settings.prefs.put("webhookAuthEventsEnabled", "false".to_owned());
    assert_eq!(behind(&s, address), Some("notifications.webhook.enabled"));
    s.features.settings.prefs.put("webhookAuthEventsEnabled", "true".to_owned());
    assert_eq!(behind(&s, address), None);
}
