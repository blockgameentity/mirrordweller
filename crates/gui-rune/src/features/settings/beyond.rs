//! Rows a category has that the manifest does not list, so that search finds them too.

use crate::i18n::{self, display};
use crate::settingsmanifest;

/// A row with controls of its own.
#[derive(Debug, Clone)]
pub struct Beyond {
    pub id: &'static str,
    pub tab: &'static str,
    pub label: String,
    /// The heading it stands under.
    pub card: String,
    /// What else finds it.
    pub words: String,
}

impl Beyond {
    fn new(id: &'static str, tab: &'static str, label: String, card: String, words: &[&str]) -> Self {
        let words = words.iter().map(|key| display(key)).collect::<Vec<_>>().join(" ");
        Self { id, tab, label, card, words }
    }

    /// Where it is: the category and the heading.
    #[must_use]
    pub fn place(&self) -> String {
        let tab = settingsmanifest::tab_label_key(self.tab).map(display).unwrap_or_default();
        format!("{tab} \u{b7} {}", self.card)
    }
}

#[must_use]
pub fn all() -> Vec<Beyond> {
    let app = i18n::t("ui.settings.app", "App");
    let themes = display("view.themes.settings.header");
    let folder = "view.settings.advanced.advanced.user_content";
    vec![
        Beyond::new("app.version", "system", display("app_menu.check_updates"), app.clone(), &[
            "nav_menu.changelog",
            "app_menu.about",
            "app_menu.keyboard_shortcuts",
        ]),
        Beyond::new("app.session", "system", display("app_menu.logout"), app, &[
            "app_menu.restart",
            "app_menu.quit",
            "app_menu.start_background_mode",
        ]),
        Beyond::new(
            "interface.themes.mode",
            "interface",
            i18n::t("ui.themes.mode", "Light or dark"),
            themes.clone(),
            &[],
        ),
        Beyond::new(
            "interface.themes.source",
            "interface",
            display("view.themes.action.open_themes"),
            themes,
            &["view.themes.settings.description"],
        ),
        Beyond::new(
            "trust-colors",
            "interface",
            display("view.settings.appearance.user_colors.trust_colors"),
            display("view.settings.appearance.user_colors.header"),
            &["view.settings.appearance.user_colors.trust_colors_description"],
        ),
        Beyond::new(
            "media.user-content.folder",
            "media",
            display(&format!("{folder}.folder")),
            display(&format!("{folder}.header")),
            &[&format!("{folder}.description"), &format!("{folder}.set_folder")],
        ),
        Beyond::new(
            "advanced.import-recovery.backup",
            "advanced",
            display("profile_backup.header"),
            settingsmanifest::card("advanced.import-recovery")
                .map(|card| display(card.title_key))
                .unwrap_or_default(),
            &["profile_backup.tools_description"],
        ),
    ]
}
