use super::*;

/// `serializeSidebarTabLayout`: the normalised JSON string.
#[must_use]
pub fn serialize_layout(layout: &[TabItem]) -> String {
    let value = Value::Array(layout.iter().map(TabItem::to_json).collect());
    serde_json::to_string(&Value::Array(
        normalize_layout(&value).iter().map(TabItem::to_json).collect(),
    ))
    .unwrap_or_else(|_| "[]".to_owned())
}

/// `getVisibleSidebarTabs`.
#[must_use]
pub fn visible_tabs(layout: &[TabItem]) -> Vec<TabItem> {
    layout.iter().filter(|item| item.visible()).cloned().collect()
}

/// `moveSidebarTab`: out-of-range indices leave the layout alone.
#[must_use]
pub fn move_tab(layout: &[TabItem], from: usize, to: usize) -> Vec<TabItem> {
    if from == to || from >= layout.len() || to >= layout.len() {
        return layout.to_vec();
    }
    let mut next = layout.to_vec();
    let item = next.remove(from);
    next.insert(to, item);
    next
}

/// `createFavoriteCollectionTab`: a fresh, unique id.
pub fn create_favorite_collection(layout: &[TabItem], label: &str) -> TabItem {
    let mut index = layout
        .iter()
        .filter(|item| matches!(item, TabItem::FavoriteCollection { .. }))
        .count();
    let id = loop {
        index += 1;
        let candidate = format!("favorite-collection-{index}");
        if !layout.iter().any(|item| item.id() == candidate) {
            break candidate;
        }
    };
    TabItem::FavoriteCollection {
        id,
        name: if label.trim().is_empty() {
            "Favorite Collection".to_owned()
        } else {
            label.trim().to_owned()
        },
        icon: "lucide:UserStar".to_owned(),
        visible: true,
        source_group_keys: Vec::new(),
    }
}

/// `upsertWorldRoomsTab`: reusing the stored tab, or appending a new one.
#[must_use]
pub fn upsert_world_rooms(layout: &[TabItem], world_id: &str, name: &str) -> (Vec<TabItem>, String) {
    let normalized = normalize_layout(&Value::Array(
        layout.iter().map(TabItem::to_json).collect(),
    ));
    if let Some(existing) = normalized.iter().find(|item| {
        matches!(item, TabItem::WorldRooms { world_id: id, .. } if id == world_id)
    }) {
        let id = existing.id().to_owned();
        let next = normalized
            .into_iter()
            .map(|item| {
                if item.id() == id {
                    match item {
                        TabItem::WorldRooms {
                            id,
                            world_id,
                            name,
                            ..
                        } => TabItem::WorldRooms {
                            id,
                            world_id,
                            name,
                            visible: true,
                        },
                        other => other,
                    }
                } else {
                    item
                }
            })
            .collect();
        return (next, id);
    }
    let mut id = format!("world-rooms-{world_id}");
    let mut suffix = 2;
    while normalized.iter().any(|item| item.id() == id) {
        id = format!("world-rooms-{world_id}-{suffix}");
        suffix += 1;
    }
    let mut next = normalized;
    next.push(TabItem::WorldRooms {
        id: id.clone(),
        world_id: world_id.to_owned(),
        name: if name.trim().is_empty() {
            world_id.to_owned()
        } else {
            name.trim().to_owned()
        },
        visible: true,
    });
    (normalize_layout(&Value::Array(next.iter().map(TabItem::to_json).collect())), id)
}

#[path = "sidepanel_part.rs"]
mod part;
pub use part::*;
