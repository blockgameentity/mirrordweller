//! Pinning from other pages: a world's instances to the side panel, a tool to
//! the sidebar.

use super::dock::tabs;
use super::nav::{self, layout::pinned_tool};
use super::slice;
use crate::sidepanel::{SystemTab, TabItem};
use crate::sidepanel::upsert_world_rooms;
use crate::state::State;
use crate::toolscatalog::{equivalent_nav_keys, normalize_pinned_tool_key};

fn is_rooms_of(item: &TabItem, world_id: &str) -> bool {
    matches!(item, TabItem::WorldRooms { world_id: id, .. } if id == world_id)
}

/// Whether the world has a tab that is showing.
#[must_use]
pub fn world_rooms_pinned(s: &State, world_id: &str) -> bool {
    s.side_panel_layout.iter().any(|item| is_rooms_of(item, world_id) && item.visible())
}

/// Adds the world's tab, or shows the one it had, and switches to it.
pub fn pin_world_rooms(s: &mut State, world_id: &str, name: &str) {
    let (layout, tab) = upsert_world_rooms(&s.side_panel_layout, world_id, name);
    tabs::save_layout(s, &layout);
    tabs::select(s, &tab);
}

/// Removes the world's tab.
pub fn unpin_world_rooms(s: &mut State, world_id: &str) {
    let (removed, kept): (Vec<TabItem>, Vec<TabItem>) =
        s.side_panel_layout.iter().cloned().partition(|item| is_rooms_of(item, world_id));
    if removed.iter().any(|item| item.id() == s.side_panel_tab) {
        s.side_panel_tab = SystemTab::Friends.key().to_owned();
    }
    tabs::save_layout(s, &kept);
}

/// Whether the sidebar lists the tool.
#[must_use]
pub fn is_tool_pinned(s: &State, tool_key: &str) -> bool {
    let pins = nav::current(s).0.keys();
    equivalent_nav_keys(tool_key).iter().any(|key| pins.contains(key))
}

/// Pins the tool in the sidebar. Does nothing for one that cannot be pinned.
pub fn pin_tool(s: &mut State, tool_key: &str) {
    let key = format!("tool-{}", normalize_pinned_tool_key(tool_key));
    // Before the stored sidebar is read, saving would replace it.
    if pinned_tool(&key).is_none() || is_tool_pinned(s, tool_key) || !slice::read(s, |sh| sh.config_loaded)
    {
        return;
    }
    let (mut layout, _) = nav::current(s);
    layout.pin_before_tools(&key);
    nav::save(s, &layout);
}

/// Takes the tool out of the sidebar, under any name it was pinned by.
pub fn unpin_tool(s: &mut State, tool_key: &str) {
    if !slice::read(s, |sh| sh.config_loaded) {
        return;
    }
    let (mut layout, _) = nav::current(s);
    for key in equivalent_nav_keys(tool_key) {
        layout.take(&key);
    }
    nav::save(s, &layout);
}
