//! Tests moved out of `settingspage.rs` so both files stay under the line cap.

use super::*;

    #[test]
    fn short_labels_humanise_the_last_key_segment() {
        assert_eq!(short_label("view.settings.category.system"), "System");
        assert_eq!(short_label("view.settings.general.application.startup"), "Startup");
        assert_eq!(
            short_label("view.settings.advanced.advanced_ui.behavior.header"),
            "Header"
        );
        assert_eq!(short_label(""), "");
        assert_eq!(short_label("noseparators"), "Noseparators");
    }

    #[test]
    fn an_unknown_stored_tab_falls_back_to_system() {
        assert_eq!(active_tab("interface"), "interface");
        assert_eq!(active_tab("nonsense"), "system");
        assert_eq!(active_tab(""), "system");
    }

    #[test]
    fn every_tab_has_its_own_glyph() {
        let mut seen: Vec<&str> = Vec::new();
        for (tab, _) in settingsmanifest::TABS {
            let glyph = tab_icon(tab);
            assert!(!seen.contains(&glyph), "{tab}");
            seen.push(glyph);
        }
        assert_eq!(tab_icon("nonsense"), "C");
    }

    #[test]
    fn the_search_matches_the_id_and_both_keys() {
        let entry = settingsmanifest::entry("system.startup.start-at-login").expect("defined");
        assert!(matches_query(entry, ""));
        assert!(matches_query(entry, "  START-AT "));
        assert!(matches_query(entry, "application.startup"));
        assert!(!matches_query(entry, "nonsense"));
        // A row without a description still matches on the id.
        let delayed = settingsmanifest::entry("system.window.background-mode-delay").expect("defined");
        assert!(matches_query(delayed, "background"));
    }

    #[test]
    fn a_tab_lists_its_rows_on_this_host() {
        let context = Context { platform: "linux", ..Context::default() };
        let rows = rows_of("system", context, "");
        assert!(!rows.is_empty());
        // The Linux-only row is here and the Windows-only one is not.
        assert!(rows.iter().any(|row| row.id == "system.window.linux-rendering"));
        assert!(!rows.iter().any(|row| row.id == "system.window.system-window-frame"));
        // The search narrows to the rows whose id or keys carry the word, and
        // the feedback tab has no cards at all.
        let searched = rows_of("system", context, "startup");
        assert!(!searched.is_empty());
        assert!(searched.iter().all(|row| matches_query(row, "startup")));
        assert!(searched.len() < rows.len());
        assert!(rows_of("feedback", context, "").is_empty());
    }

    #[test]
    fn toggles_default_to_off_and_round_trip() {
        let entry = settingsmanifest::entry("system.startup.start-minimized").expect("defined");
        let mut toggles = Toggles::new();
        assert!(!toggle_value(&toggles, entry));
        toggles.insert("isStartAsMinimizedState".to_owned(), true);
        assert!(toggle_value(&toggles, entry));
        // A row with no preference key never reads a value.
        let bare = settingsmanifest::entry("system.window.tray-shortcut").expect("defined");
        assert!(!toggle_value(&toggles, bare));
    }

    #[test]
    fn the_page_draws_the_header_and_the_rail_beside_the_cards() {
        use crate::theme;
        let p = theme::palette(true);
        let mut state = crate::State::default();
        // The header row and the rail/content row.
        assert_eq!(page(&state, &p, Vec::new()).len(), 2);
        // The shell's own rows join the card column without adding pages.
        assert_eq!(page(&state, &p, vec![el()]).len(), 2);
        state.settings_tab = "interface".into();
        assert_eq!(active_tab(&state.settings_tab), "interface");
        assert_eq!(page(&state, &p, Vec::new()).len(), 2);
        // Still a page when the search matches nothing.
        state.settings_query.text = "no such setting".into();
        assert_eq!(page(&state, &p, Vec::new()).len(), 2);
        // An unknown tab still draws, on the system tab's rows.
        state.settings_tab = "nonsense".into();
        state.settings_query.text.clear();
        assert_eq!(page(&state, &p, Vec::new()).len(), 2);
    }

    #[test]
    fn every_tab_but_feedback_draws_cards() {
        let context = Context::default();
        for (tab, _) in settingsmanifest::TABS {
            let rows = rows_of(tab, context, "");
            assert_eq!(rows.is_empty(), tab == "feedback", "{tab}");
        }
    }
