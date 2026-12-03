use super::*;

impl Default for Context {
    fn default() -> Self {
        Self {
            platform: host_platform(),
            game_log_ingest: true,
            update_check_disabled_build: false,
        }
    }
}

/// The platform the build runs on, spelled as the manifest spells it.
#[must_use]
pub fn host_platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        "linux"
    }
}

/// `getSettingsManifestEntry`.
#[must_use]
pub fn entry(id: &str) -> Option<&'static Entry> {
    if id.is_empty() {
        return None;
    }
    entries().find(|entry| entry.id == id)
}

/// `getSettingsCard`.
#[must_use]
pub fn card(id: &str) -> Option<&'static Card> {
    CARDS.iter().find(|card| card.id == id)
}

/// `getSettingsTabLabelKey`.
#[must_use]
pub fn tab_label_key(tab: &str) -> Option<&'static str> {
    TABS.iter().find(|(value, _)| *value == tab).map(|(_, key)| *key)
}

/// The cards of one tab, in declaration order.
#[must_use]
pub fn cards_of(tab: &str) -> Vec<&'static Card> {
    CARDS.iter().filter(|card| card.tab == tab).collect()
}

/// The entries of one card, in declaration order.
#[must_use]
pub fn entries_of(card_id: &str) -> Vec<&'static Entry> {
    entries().filter(|entry| entry.card_id == card_id).collect()
}

/// `isSettingsHostPlatform`.
#[must_use]
pub fn is_host_platform(value: &str) -> bool {
    matches!(value, "windows" | "macos" | "linux")
}

/// `meetsRequirement`.
#[must_use]
pub(super) fn meets_requirement(requirement: Option<&str>, context: Context) -> bool {
    match requirement {
        Some("game-log-ingest") => context.game_log_ingest,
        Some("update-check-disabled-build") => context.update_check_disabled_build,
        Some("update-check-enabled-build") => !context.update_check_disabled_build,
        _ => true,
    }
}

/// `resolveSettingForContext`: the row as this host shows it, or `None` when a
/// platform or runtime gate excludes it.
#[must_use]
pub fn resolve_for_context(entry: &Entry, context: Context) -> Option<Entry> {
    let platform = if is_host_platform(context.platform) {
        Some(context.platform)
    } else {
        None
    };
    if !entry.platforms.is_empty() && !platform.is_some_and(|p| entry.platforms.contains(&p)) {
        return None;
    }
    if !meets_requirement(entry.requires, context) {
        return None;
    }
    let mut resolved = *entry;
    if let Some(platform) = platform {
        if let Some((_, key)) = entry.platform_label_keys.iter().find(|(name, _)| *name == platform) {
            resolved.label_key = key;
        }
    }
    Some(resolved)
}

/// Every entry one tab shows on this host, cards in order.
#[must_use]
pub fn visible_entries(tab: &str, context: Context) -> Vec<Entry> {
    cards_of(tab)
        .into_iter()
        .flat_map(|card| entries_of(card.id))
        .filter_map(|entry| resolve_for_context(entry, context))
        .collect()
}

/// The rows one card shows on this host.
#[must_use]
pub fn visible_card_entries(card_id: &str, context: Context) -> Vec<Entry> {
    entries_of(card_id)
        .into_iter()
        .filter_map(|entry| resolve_for_context(entry, context))
        .collect()
}

/// `getSettingAncestors`: the dependency chain, nearest first, without loops.
#[must_use]
pub fn ancestors(start: &Entry) -> Vec<&'static Entry> {
    let mut out: Vec<&'static Entry> = Vec::new();
    let mut parent = start.depends_on.and_then(entry);
    while let Some(current) = parent {
        if out.iter().any(|seen| seen.id == current.id) {
            break;
        }
        out.push(current);
        parent = current.depends_on.and_then(entry);
    }
    out
}

/// `getSettingDeepLinkPath`: `/settings?tab=…&setting=…`, or `/settings`.
#[must_use]
pub fn deep_link_path(id: &str) -> String {
    match entry(id) {
        Some(entry) => format!("/settings?tab={}&setting={}", entry.tab, entry.id),
        None => "/settings".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tabs_match_the_web_build() {
        assert_eq!(TABS.len(), 10);
        assert_eq!(TABS[0], ("system", "view.settings.category.system"));
        assert_eq!(tab_label_key("advanced"), Some("view.settings.category.advanced"));
        assert_eq!(tab_label_key("nonsense"), None);
        // Every card belongs to a tab, and every tab but `feedback` — which the
        // web build declares without any card — has at least one.
        for card in &CARDS {
            assert!(tab_label_key(card.tab).is_some(), "{}", card.id);
        }
        for (tab, _) in TABS {
            let expected = tab != "feedback";
            assert_eq!(!cards_of(tab).is_empty(), expected, "{tab}");
        }
    }

    #[test]
    fn ids_are_derived_from_the_card_and_the_key() {
        let first = entry("system.startup.start-at-login").expect("defined");
        assert_eq!(first.tab, "system");
        assert_eq!(first.card_id, "system.startup");
        assert_eq!(first.pref_key, Some("isStartAtWindowsStartup"));
        assert!(!first.requires_restart);
        // A dependency is expanded to the full id.
        let delayed = entry("system.window.background-mode-delay-minutes").expect("defined");
        assert_eq!(delayed.depends_on, Some("system.window.background-mode-delay"));
        assert_eq!(entry("no.such.setting"), None);
        assert_eq!(entry(""), None);
        assert_eq!(card("system.startup").expect("card").tab, "system");
        assert!(card("nope").is_none());
    }

    #[test]
    fn the_manifest_has_every_card_and_setting() {
        assert_eq!(CARDS.len(), 45);
        assert_eq!(entries().count(), 175);
        // Ids are unique, and every label is a dotted translation key.
        let mut seen = std::collections::BTreeSet::new();
        for entry in entries() {
            assert!(seen.insert(entry.id), "duplicate {}", entry.id);
            assert!(entry.label_key.contains('.'), "{}", entry.label_key);
        }
    }

    #[test]
    fn platform_gates_hide_rows_elsewhere() {
        let linux_only = entry("system.window.linux-rendering").expect("defined");
        assert_eq!(linux_only.platforms, &["linux"]);
        let linux = Context { platform: "linux", ..Context::default() };
        let mac = Context { platform: "macos", ..Context::default() };
        assert!(resolve_for_context(linux_only, linux).is_some());
        assert!(resolve_for_context(linux_only, mac).is_none());
        // A platform label swaps in for the label the row carries elsewhere.
        let startup = entry("system.startup.start-at-login").expect("defined");
        assert_eq!(
            resolve_for_context(startup, linux).expect("row").label_key,
            "view.settings.general.application.startup_system"
        );
        let windows = Context { platform: "windows", ..Context::default() };
        assert_eq!(
            resolve_for_context(startup, windows).expect("row").label_key,
            "view.settings.general.application.startup"
        );
        // An unknown platform excludes every gated row.
        let odd = Context { platform: "plan9", ..Context::default() };
        assert!(resolve_for_context(linux_only, odd).is_none());
        assert!(resolve_for_context(startup, odd).is_some());
    }

    #[test]
    fn runtime_requirements_gate_on_the_context() {
        let no_ingest = Context { game_log_ingest: false, ..Context::default() };
        let enabled = Context { update_check_disabled_build: false, ..Context::default() };
        let disabled = Context { update_check_disabled_build: true, ..Context::default() };
        for entry in entries() {
            match entry.requires {
                Some("game-log-ingest") => {
                    assert!(resolve_for_context(entry, no_ingest).is_none(), "{}", entry.id);
                }
                Some("update-check-enabled-build") => {
                    assert!(resolve_for_context(entry, enabled).is_some());
                    assert!(resolve_for_context(entry, disabled).is_none());
                }
                Some("update-check-disabled-build") => {
                    assert!(resolve_for_context(entry, disabled).is_some());
                    assert!(resolve_for_context(entry, enabled).is_none());
                }
                _ => {}
            }
        }
    }

    #[test]
    fn ancestors_follow_the_chain_without_looping() {
        let delayed = entry("system.window.background-mode-delay-minutes").expect("defined");
        let chain = ancestors(delayed);
        assert_eq!(chain.len(), 1);
        assert_eq!(chain[0].id, "system.window.background-mode-delay");
        let root = entry("system.startup.start-at-login").expect("defined");
        assert!(ancestors(root).is_empty());
    }

    #[test]
    fn deep_links_point_at_the_tab_and_the_setting() {
        assert_eq!(
            deep_link_path("system.startup.start-at-login"),
            "/settings?tab=system&setting=system.startup.start-at-login"
        );
        assert_eq!(deep_link_path("nonsense"), "/settings");
        assert_eq!(deep_link_path(""), "/settings");
    }

    #[test]
    fn a_tab_lists_only_the_rows_its_host_shows() {
        let linux = Context { platform: "linux", ..Context::default() };
        let rows = visible_entries("system", linux);
        assert!(!rows.is_empty());
        assert!(!rows.iter().any(|row| row.id == "system.window.system-window-frame"));
        let windows = Context { platform: "windows", ..Context::default() };
        let rows = visible_entries("system", windows);
        assert!(rows.iter().any(|row| row.id == "system.window.system-window-frame"));
        assert!(visible_entries("nonsense", linux).is_empty());
        assert_eq!(visible_card_entries("system.startup", linux).len(), 2);
        assert!(visible_card_entries("nope", linux).is_empty());
    }

    #[test]
    fn the_host_platform_is_one_the_manifest_knows() {
        assert!(is_host_platform(host_platform()));
        assert!(is_host_platform("linux"));
        assert!(!is_host_platform("plan9"));
        assert_eq!(Context::default().platform, host_platform());
    }
}
