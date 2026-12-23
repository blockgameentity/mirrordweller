use super::*;

/// The world-room tab the panel shows, when it is one.
#[must_use]
pub fn is_world_rooms(layout: &[TabItem], tab: &str) -> bool {
    layout
        .iter()
        .any(|item| matches!(item, TabItem::WorldRooms { id, .. } if id == tab))
}

/// The filter field's placeholder, by the active tab.
#[must_use]
pub fn filter_placeholder(layout: &[TabItem], tab: &str) -> &'static str {
    if tab == SystemTab::Groups.key() {
        "side_panel.filter_groups"
    } else if is_world_rooms(layout, tab) {
        "side_panel.filter_instances"
    } else {
        "side_panel.filter_friends"
    }
}

/// The active tab, falling back to friends when the stored one is hidden.
#[must_use]
pub fn active_tab(layout: &[TabItem], active: &str, groups_visible: bool) -> String {
    let visible = visible_tabs(layout);
    if visible.iter().any(|item| item.id() == active) {
        return active.to_owned();
    }
    if groups_visible && active == SystemTab::Groups.key() {
        return active.to_owned();
    }
    visible
        .first()
        .map_or_else(|| SystemTab::Friends.key().to_owned(), |item| item.id().to_owned())
}

#[cfg(test)]
#[path = "sidepanel_tests.rs"]
mod tests;
