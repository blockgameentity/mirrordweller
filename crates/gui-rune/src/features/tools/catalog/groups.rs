//! What the page lists and in which order: the four groups, the search and the
//! two lists the user keeps (quick access and recently used).

use crate::i18n;
use crate::toolscatalog::{self, Tool};

/// One heading of the page and the catalog keys under it.
pub struct Group {
    pub key: &'static str,
    pub title: (&'static str, &'static str),
    pub tools: &'static [&'static str],
}

pub static GROUPS: [Group; 4] = [
    Group {
        key: "automation",
        title: ("ui.tools.group_automation", "Automation"),
        tools: &[
            "presence-schedule",
            "presence-room-rules",
            "presence-invite-requests",
            "app-launcher",
            "llm-endpoints",
        ],
    },
    Group {
        key: "vrchat",
        title: ("ui.tools.group_vrchat", "VRChat"),
        tools: &[
            "chatbox",
            "screenshot-metadata",
            "gallery",
            "inventory",
            "launch-options",
            "vrchat-config",
            "vrc-photos",
            "steam-screenshots",
            "vrchat-data",
            "group-calendar",
            "my-groups",
            "group-moderation",
            "moderation-reports",
            "edit-invite-message",
            "purchase-history",
        ],
    },
    Group {
        key: "data",
        title: ("ui.tools.group_data", "Data"),
        tools: &[
            "profile-backup",
            "offline-record",
            "registry-backup",
            "vrcx-data",
            "export-friend-list",
            "discord-names",
            "export-notes",
            "export-own-avatars",
        ],
    },
    Group {
        key: "diagnostics",
        title: ("ui.tools.group_diagnostics", "Diagnostics"),
        tools: &["vrchat-log", "crash-dumps"],
    },
];

pub fn title(tool: &Tool) -> String {
    i18n::display(tool.title_key)
}

pub fn description(tool: &Tool) -> String {
    i18n::display(tool.description_key)
}

/// Whether the search box keeps `tool`: it reads what is on screen.
pub fn matches(tool: &Tool, query: &str) -> bool {
    let needle = query.trim().to_lowercase();
    needle.is_empty()
        || format!("{}\n{}", title(tool), description(tool)).to_lowercase().contains(&needle)
}

/// Adds `key` to quick access; false when it is already there.
pub fn add(quick: &mut Vec<String>, key: &str) -> bool {
    let key = toolscatalog::normalize_pinned_tool_key(key);
    if !toolscatalog::is_known(key) || quick.iter().any(|it| it == key) {
        return false;
    }
    quick.push(key.to_owned());
    true
}

pub fn remove(quick: &mut Vec<String>, key: &str) {
    let key = toolscatalog::normalize_pinned_tool_key(key);
    quick.retain(|it| it != key);
}

/// Moves `key` one place among the tools in `shown`, so that a tool this
/// machine hides never makes a move look like it did nothing.
pub fn shift(quick: &mut [String], shown: &[&str], key: &str, up: bool) {
    let Some(at) = shown.iter().position(|it| *it == key) else { return };
    let other = if up { at.checked_sub(1) } else { Some(at + 1) };
    let Some(other) = other.and_then(|other| shown.get(other)) else { return };
    let place = |name: &str| quick.iter().position(|it| it == name);
    if let (Some(a), Some(b)) = (place(key), place(other)) {
        quick.swap(a, b);
    }
}

/// A drag from place `from` to place `to` among the tools in `shown`. Tools
/// this machine hides keep their places.
pub fn reorder(quick: &mut [String], shown: &[&str], from: usize, to: usize) -> bool {
    let mut order: Vec<&str> = shown.to_vec();
    if !crate::features::tools::common::moved(&mut order, from, to) {
        return false;
    }
    let slots: Vec<usize> =
        (0..quick.len()).filter(|at| shown.contains(&quick[*at].as_str())).collect();
    for (at, key) in slots.into_iter().zip(order) {
        key.clone_into(&mut quick[at]);
    }
    true
}

/// The recent list after `key` was opened.
pub fn opened(recent: &[String], key: &str) -> Vec<String> {
    let mut keys = vec![key];
    keys.extend(recent.iter().map(String::as_str).filter(|it| *it != key));
    toolscatalog::normalize_recent(&keys)
}

/// The host capabilities `tool` asks for.
pub fn capabilities(tool: &Tool) -> impl Iterator<Item = &'static str> {
    tool.required_capabilities.iter().copied().chain(tool.required_capability)
}
