//! The sidebar's icon choices, ported 1:1 from `src/shared/constants/navIcons.ts`.
//!
//! Every key is the lucide icon's component name behind the `lucide:` prefix the
//! nav model stores, and every label is the name the picker shows.

/// `LUCIDE_ICON_PREFIX`.
pub const LUCIDE_ICON_PREFIX: &str = "lucide:";

/// `DEFAULT_NAV_ICON_KEY`.
pub const DEFAULT_NAV_ICON_KEY: &str = "lucide:Circle";

/// `DEFAULT_FOLDER_ICON`.
pub const DEFAULT_FOLDER_ICON: &str = "lucide:Folder";

/// `navIconEntries`: the key behind the prefix, and its label.
pub const NAV_ICON_ENTRIES: &[(&str, &str)] = &[
    ("Circle", "Circle"),
    ("Rss", "RSS"),
    ("MapPin", "Map Pin"),
    ("History", "History"),
    ("Logs", "Logs"),
    ("TextSearch", "Text Search"),
    ("Footprints", "Browse History"),
    ("Gamepad2", "Gamepad"),
    ("UsersRound", "Round Users"),
    ("Search", "Search"),
    ("Heart", "Heart"),
    ("UserStar", "Favorite User"),
    ("UserRoundCheck", "Friend"),
    ("Globe", "Globe"),
    ("MapPinned", "Map"),
    ("Smile", "Smile"),
    ("Box", "Model"),
    ("Cuboid", "3D Model"),
    ("Boxes", "Model Library"),
    ("Contact", "Contact"),
    ("ContactRound", "Round Contact"),
    ("PersonStanding", "Person Standing"),
    ("BookOpen", "Book"),
    ("ShieldAlert", "Shield"),
    ("ShieldUser", "Moderation"),
    ("Bell", "Bell"),
    ("Image", "Image"),
    ("ChartBar", "Chart"),
    ("Users", "Users"),
    ("Waypoints", "Connections"),
    ("Wrench", "Tools"),
    ("Star", "Star"),
    ("Folder", "Folder"),
    ("LayoutDashboard", "Dashboard"),
    ("Camera", "Camera"),
    ("Images", "Images"),
    ("Database", "Database"),
    ("DatabaseBackup", "Database Backup"),
    ("Server", "Server"),
    ("ServerCog", "Server Cog"),
    ("RadioTower", "Radio Tower"),
    ("Receipt", "Receipt"),
    ("Archive", "Archive"),
    ("Package", "Package"),
    ("SlidersHorizontal", "Sliders"),
    ("SquareTerminal", "Terminal"),
    ("Bot", "Bot"),
    ("Plug", "Plug"),
    ("CalendarDays", "Calendar"),
    ("FileText", "File Text"),
    ("Download", "Download"),
    ("MessageSquareText", "Message"),
    ("Flag", "Flag"),
    ("Settings", "Settings"),
    ("House", "Home"),
    ("Compass", "Compass"),
    ("Tags", "Tags"),
    ("UserRound", "User"),
    ("Activity", "Activity"),
    ("Rocket", "Rocket"),
    ("Gauge", "Gauge"),
    ("List", "List"),
    ("PanelLeft", "Panel"),
];

/// The full key for an entry, prefix and all.
#[must_use]
pub fn icon_key(name: &str) -> String {
    format!("{LUCIDE_ICON_PREFIX}{name}")
}

/// `isNavIconKey`: whether a stored value names a lucide icon.
#[must_use]
pub fn is_nav_icon_key(value: &str) -> bool {
    value.starts_with(LUCIDE_ICON_PREFIX) && value.len() > LUCIDE_ICON_PREFIX.len()
}

/// The label a picker shows for a key, falling back to the bare name.
#[must_use]
pub fn icon_label(value: &str) -> &str {
    let name = value.strip_prefix(LUCIDE_ICON_PREFIX).unwrap_or(value);
    NAV_ICON_ENTRIES
        .iter()
        .find(|(key, _)| *key == name)
        .map_or(name, |(_, label)| *label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_keys_are_both_in_the_list_and_prefixed() {
        assert!(NAV_ICON_ENTRIES
            .iter()
            .any(|(key, _)| icon_key(key) == DEFAULT_NAV_ICON_KEY));
        assert!(is_nav_icon_key(DEFAULT_NAV_ICON_KEY));
        assert_eq!(icon_label(DEFAULT_NAV_ICON_KEY), "Circle");
        assert_eq!(icon_label("lucide:Rss"), "RSS");
    }

    #[test]
    fn a_key_outside_the_list_keeps_its_bare_name_and_the_prefix_check_is_strict() {
        assert_eq!(icon_label("lucide:NotAnIcon"), "NotAnIcon");
        assert_eq!(icon_label("Circle"), "Circle");
        assert!(!is_nav_icon_key(""));
        assert!(!is_nav_icon_key("lucide:"));
        assert!(!is_nav_icon_key("lucide"));
        assert!(is_nav_icon_key("lucide:Circle"));
    }
}

