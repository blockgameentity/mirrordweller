//! The things that are always there: pages, tools, settings and actions.

use std::collections::HashSet;

use vrcx_0_host_desktop::host_capabilities::{CapabilityStatus, current_host_capabilities};

use super::model::{Command, Item, Section as Group, Target};
use crate::i18n;
use crate::section::Section;
use crate::settingsmanifest::{self, Context};
use crate::state::Route;
use crate::toolscatalog;

/// One entry and the words, besides its name, that find it.
#[derive(Debug, Clone)]
pub struct Entry {
    pub group: Group,
    pub item: Item,
    pub words: String,
}

fn entry(group: Group, item: Item, words: impl Into<String>) -> Entry {
    Entry { group, item, words: words.into() }
}

fn pages() -> Vec<Entry> {
    Route::ALL
        .into_iter()
        .filter(|route| *route != Route::Login)
        .map(|route| {
            // The name the old navigation used still finds the page.
            let old = i18n::display(&route.label());
            let (name, place, hint) = match Section::of(route) {
                Some(section) => {
                    let tab = section.tabs().iter().find(|tab| tab.route == route);
                    let position = Section::ALL.iter().position(|it| *it == section);
                    let home = section.tabs().first().is_some_and(|tab| tab.route == route);
                    let hint = position
                        .filter(|_| home)
                        .map(|at| format!("Ctrl {}", at + 1))
                        .unwrap_or_default();
                    let name = tab.map_or_else(|| old.clone(), |tab| tab.label());
                    (name, section.label(), hint)
                }
                None => {
                    let name = match route {
                        Route::Settings => i18n::display("app_menu.settings"),
                        Route::Themes => i18n::display("app.routes.themes"),
                        _ => i18n::t("ui.command.inbox", "Inbox"),
                    };
                    (name, String::new(), String::new())
                }
            };
            let mut item = Item::new(Target::Page(route), name).detail(place.clone());
            item.hint = hint;
            // The tool that only opens this page finds it too, by its own words.
            let tool = toolscatalog::TOOLS.iter().find(|tool| super::tool::route_for(tool.key) == Some(route));
            let tool = tool.map(|it| format!("{} {}", i18n::display(it.title_key), it.key));
            let tool = tool.unwrap_or_default();
            entry(Group::Pages, item, format!("{old} {place} {} {tool}", route.slug().as_key()))
        })
        .collect()
}

/// Tools this machine cannot run.
fn unavailable() -> HashSet<&'static str> {
    let host = current_host_capabilities();
    let status = |name: &str| -> Option<&CapabilityStatus> {
        match name {
            "screenshotCache" => Some(&host.screenshot_cache),
            "vrchatPathDiscovery" => Some(&host.vrchat_path_discovery),
            "gameLaunch" => Some(&host.game_launch),
            "gameProcessMonitor" => Some(&host.game_process_monitor),
            "registryPrefs" => Some(&host.registry_prefs),
            _ => None,
        }
    };
    toolscatalog::TOOLS
        .iter()
        .filter(|tool| {
            let supported_only = tool.required_capability_mode == Some("supported");
            let needed = tool.required_capabilities.iter().copied().chain(tool.required_capability);
            !needed.into_iter().all(|name| {
                status(name).is_some_and(|it| {
                    if supported_only { it.supported && it.enabled } else { it.available }
                })
            })
        })
        .map(|tool| tool.key)
        .collect()
}

fn tools() -> Vec<Entry> {
    let unavailable = unavailable();
    toolscatalog::TOOLS
        .iter()
        // A tool that only opens a page is that page's row.
        .filter(|tool| !unavailable.contains(tool.key) && super::tool::route_for(tool.key).is_none())
        .map(|tool| {
            let detail = i18n::display(tool.description_key);
            let item = Item::new(Target::Tool(tool.key), i18n::display(tool.title_key))
                .detail(detail.clone());
            entry(Group::Pages, item, format!("{detail} {} {}", tool.key, tool.category))
        })
        .collect()
}

fn settings() -> Vec<Entry> {
    let context = Context {
        platform: settingsmanifest::host_platform(),
        game_log_ingest: true,
        update_check_disabled_build: crate::release::updates_off(),
    };
    settingsmanifest::TABS
        .iter()
        .flat_map(|(tab, _)| settingsmanifest::visible_entries(tab, context))
        .map(|row| {
            let place = [
                settingsmanifest::tab_label_key(row.tab).map(i18n::display),
                settingsmanifest::card(row.card_id).map(|card| i18n::display(card.title_key)),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" \u{b7} ");
            let words = row.description_key.map(i18n::display).unwrap_or_default();
            let item = Item::new(Target::Setting(row.id), settingsmanifest::full_label(&row))
                .detail(place.clone());
            entry(Group::Settings, item, format!("{words} {place}"))
        })
        .chain(crate::features::settings::beyond().into_iter().map(|row| {
            let place = row.place();
            let words = format!("{} {place}", row.words);
            entry(Group::Settings, Item::new(Target::Setting(row.id), row.label).detail(place), words)
        }))
        .collect()
}

fn actions() -> Vec<Entry> {
    let rows: [(Command, String, &str); 12] = [
        (
            Command::Status,
            i18n::t("ui.command.status", "Change status"),
            "status join me active online ask me busy do not disturb",
        ),
        (
            Command::Profile,
            i18n::t("ui.command.profile", "Edit profile"),
            "bio pronouns avatar picture languages",
        ),
        (
            Command::RefreshFriends,
            i18n::display("side_panel.refresh_tooltip"),
            "reload sync update",
        ),
        (Command::Lock, i18n::t("ui.command.lock", "Lock Mirrordweller"), "privacy lock password"),
        (Command::Shortcuts, i18n::display("app_menu.keyboard_shortcuts"), "keys hotkeys help"),
        (Command::Updates, i18n::display("app_menu.check_updates"), "update version upgrade"),
        (Command::Changelog, i18n::display("nav_menu.changelog"), "release notes what's new"),
        (Command::About, i18n::display("app_menu.about"), "version licenses notices"),
        (Command::Background, i18n::display("app_menu.start_background_mode"), "tray minimize hide"),
        (Command::Restart, i18n::display("app_menu.restart"), "reload relaunch"),
        (Command::SignOut, i18n::display("app_menu.logout"), "log out logout switch account"),
        (Command::Quit, i18n::display("app_menu.quit"), "exit close"),
    ];
    rows.into_iter()
        .map(|(command, name, words)| {
            entry(Group::Actions, Item::new(Target::Command(command), name), words)
        })
        .collect()
}

/// Built when the panel opens: labels follow the language.
#[must_use]
pub fn build() -> Vec<Entry> {
    let mut all = pages();
    all.extend(tools());
    all.extend(settings());
    all.extend(actions());
    all
}
