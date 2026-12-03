use super::*;

pub(super) fn can_place(key: &str, used: &std::collections::BTreeSet<String>, hidden: &std::collections::BTreeSet<&str>) -> bool {
    !key.is_empty() && !used.contains(key) && !hidden.contains(key) && definition(key).is_some()
}

pub(super) fn push_item(
    out: &mut Vec<Entry>,
    used: &mut std::collections::BTreeSet<String>,
    hidden: &std::collections::BTreeSet<&str>,
    key: &str,
    icon: Option<&str>,
) {
    if !can_place(key, used, hidden) {
        return;
    }
    let default_icon = definition(key).map_or(DEFAULT_NAV_ICON, |d| d.icon);
    let icon = normalize_icon(icon, default_icon);
    used.insert(key.to_owned());
    out.push(Entry::Item(Item {
        key: key.to_owned(),
        icon: (icon != default_icon).then_some(icon),
    }));
}

/// `normalizeNavIconKey`: only known Lucide names survive, otherwise the
/// fallback is used, and `Icon` suffixes are stripped.
#[must_use]
pub fn normalize_icon(value: Option<&str>, fallback: &str) -> String {
    let name = icon_name(value);
    if KNOWN_ICONS.contains(&name.as_str()) {
        return format!("lucide:{name}");
    }
    let fallback_name = icon_name(Some(fallback));
    if KNOWN_ICONS.contains(&fallback_name.as_str()) {
        format!("lucide:{fallback_name}")
    } else {
        String::new()
    }
}

pub(super) fn icon_name(value: Option<&str>) -> String {
    let trimmed = value.unwrap_or("").trim();
    let raw = trimmed.strip_prefix("lucide:").unwrap_or(trimmed);
    raw.strip_suffix("Icon").unwrap_or(raw).to_owned()
}

/// The Lucide names `navIcons.ts` accepts.
pub static KNOWN_ICONS: &[&str] = &[
    "Circle", "Rss", "MapPin", "History", "Logs", "TextSearch", "Footprints", "Gamepad2",
    "UsersRound", "Search", "Heart", "UserStar", "UserRoundCheck", "Globe", "MapPinned", "Smile",
    "Box", "Cuboid", "Boxes", "Contact", "ContactRound", "PersonStanding", "BookOpen",
    "ShieldAlert", "ShieldUser", "Bell", "Image", "ChartBar", "Users", "Waypoints", "Wrench",
    "Star", "Folder", "LayoutDashboard", "Camera", "Images", "Database", "DatabaseBackup",
    "Server", "ServerCog", "RadioTower", "Receipt", "Archive", "Package", "SlidersHorizontal",
    "SquareTerminal", "Bot", "Plug", "CalendarDays", "FileText", "Download", "MessageSquareText",
    "Flag", "Settings", "House", "Compass", "Tags", "UserRound", "Activity", "Rocket", "Gauge",
    "List", "PanelLeft",
];

/// Builds `MenuItem`s from a sanitised layout, as `buildMenuItems` does.
pub fn menu_items(layout: &[Entry]) -> Vec<MenuItem> {
    let mut items = Vec::new();
    for entry in layout {
        match entry {
            Entry::Item(item) => {
                if let Some(definition) = definition(&item.key) {
                    items.push(MenuItem {
                        key: definition.key.to_owned(),
                        icon: normalize_icon(item.icon.as_deref(), definition.icon),
                        title_key: definition.label_key.to_owned(),
                        route: definition.route,
                        children: Vec::new(),
                    });
                }
            }
            Entry::Folder(folder) => {
                let children: Vec<MenuItem> = folder
                    .items
                    .iter()
                    .filter_map(|item| {
                        let definition = definition(&item.key)?;
                        Some(MenuItem {
                            key: definition.key.to_owned(),
                            icon: normalize_icon(item.icon.as_deref(), definition.icon),
                            title_key: definition.label_key.to_owned(),
                            route: definition.route,
                            children: Vec::new(),
                        })
                    })
                    .collect();
                if !children.is_empty() {
                    items.push(MenuItem {
                        key: folder.id.clone(),
                        icon: normalize_icon(Some(&folder.icon), DEFAULT_FOLDER_ICON),
                        title_key: folder
                            .name_key
                            .clone()
                            .unwrap_or_else(|| "nav_menu.custom_nav.folder_name_placeholder".to_owned()),
                        route: None,
                        children,
                    });
                }
            }
        }
    }
    items
}

/// `getNavShortcutEntries`: the first nine visible rows, folders flattened,
/// each with its `1`–`9` position.
#[must_use]
pub fn shortcut_entries(menu: &[MenuItem]) -> Vec<(usize, &MenuItem)> {
    let mut out = Vec::new();
    for item in menu {
        let rows: &[MenuItem] = if item.children.is_empty() {
            std::slice::from_ref(item)
        } else {
            &item.children
        };
        for row in rows {
            out.push((out.len() + 1, row));
            if out.len() == POSITION_LIMIT {
                return out;
            }
        }
    }
    out
}

#[path = "nav_part.rs"]
mod part;
pub use part::*;
