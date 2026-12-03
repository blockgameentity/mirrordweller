use super::*;

/// `buildAppendDefinitions`: tool entries only join the layout when the stored
/// layout already mentions them.
#[must_use]
pub fn append_definitions(layout: &[Entry], hidden: &[String]) -> Vec<&'static Definition> {
    let keys = collect_keys(layout);
    let hidden: std::collections::BTreeSet<&str> = hidden.iter().map(String::as_str).collect();
    DEFINITIONS
        .iter()
        .filter(|d| {
            if is_tool_nav_key(d.key) {
                keys.contains(d.key)
            } else {
                !hidden.contains(d.key)
            }
        })
        .collect()
}

/// `normalizeHiddenKeys`: unknown and duplicated keys are dropped, tool keys
/// are never hidden.
#[must_use]
pub fn normalize_hidden(keys: &[String]) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for key in keys {
        if key.is_empty() || seen.contains(key) || definition(key).is_none() || is_tool_nav_key(key) {
            continue;
        }
        seen.insert(key.clone());
        out.push(key.clone());
    }
    out
}

/// The whole stored model: layout, hidden keys and the resolved menu.
#[derive(Debug, Clone)]
pub struct NavModel {
    pub layout: Vec<Entry>,
    pub hidden: Vec<String>,
    pub menu: Vec<MenuItem>,
}

impl NavModel {
    /// The default model with no stored preferences.
    #[must_use]
    pub fn default_model() -> Self {
        Self::from_stored(None, false)
    }

    /// Builds the model from the stored JSON value, exactly as
    /// `loadNavMenuModel` does. Unparseable or malformed input falls back to the
    /// default layout instead of failing.
    ///
    /// `notification_center` is the `notificationLayout` setting: when it is
    /// `notification-center`, the `notification` entry is removed from the menu.
    #[must_use]
    pub fn from_stored(stored: Option<&Value>, notification_center: bool) -> Self {
        let default = default_layout();
        let (mut layout, mut hidden) = match stored {
            None => (default.clone(), Vec::new()),
            Some(value @ Value::Array(_)) => (parse_layout(value), Vec::new()),
            Some(value @ Value::Object(_)) => {
                let layout = parse_layout(value.get("layout").unwrap_or(&Value::Null));
                let hidden = value
                    .get("hiddenKeys")
                    .and_then(Value::as_array)
                    .map(|keys| {
                        keys.iter()
                            .filter_map(Value::as_str)
                            .filter(|key| !is_tool_nav_key(key))
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                (layout, hidden)
            }
            Some(_) => (default.clone(), Vec::new()),
        };
        if layout.is_empty() {
            layout = default;
        }
        hidden = normalize_hidden(&hidden);

        let append = append_definitions(&layout, &hidden);
        let layout = sanitize(&layout, &hidden, &append);
        let mut menu = menu_items(&layout);
        if notification_center {
            menu = menu
                .into_iter()
                .map(|mut item| {
                    item.children.retain(|child| child.key != "notification");
                    item
                })
                .filter(|item| item.key != "notification" && (item.children.is_empty() == !item.is_folder()))
                .collect();
        }
        Self { layout, hidden, menu }
    }

    /// The JSON shape `saveNavMenuModel` writes.
    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({
            "layout": layout_to_json(&self.layout),
            "hiddenKeys": self.hidden,
        })
    }

    /// The menu row for `route`, if the layout shows it.
    #[must_use]
    pub fn entry_for(&self, route: Route) -> Option<&MenuItem> {
        fn find(items: &[MenuItem], route: Route) -> Option<&MenuItem> {
            for item in items {
                if item.route == Some(route) {
                    return Some(item);
                }
                if let Some(found) = find(&item.children, route) {
                    return Some(found);
                }
            }
            None
        }
        find(&self.menu, route)
    }

    /// Every route the sidebar currently offers.
    #[must_use]
    pub fn routes(&self) -> Vec<Route> {
        fn walk(items: &[MenuItem], out: &mut Vec<Route>) {
            for item in items {
                if let Some(route) = item.route {
                    out.push(route);
                }
                walk(&item.children, out);
            }
        }
        let mut out = Vec::new();
        walk(&self.menu, &mut out);
        out
    }
}

pub(super) fn parse_layout(value: &Value) -> Vec<Entry> {
    let Some(entries) = value.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries {
        let Some(object) = entry.as_object() else {
            continue;
        };
        match object.get("type").and_then(Value::as_str) {
            Some("item") => {
                let Some(key) = object.get("key").and_then(Value::as_str) else {
                    continue;
                };
                out.push(Entry::Item(Item {
                    key: key.to_owned(),
                    icon: object.get("icon").and_then(Value::as_str).map(str::to_owned),
                }));
            }
            Some("folder") => {
                let items: Vec<Item> = object
                    .get("items")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(|item| match item {
                                Value::String(key) => Some(Item {
                                    key: key.clone(),
                                    icon: None,
                                }),
                                Value::Object(map) => map.get("key").and_then(Value::as_str).map(|key| Item {
                                    key: key.to_owned(),
                                    icon: map.get("icon").and_then(Value::as_str).map(str::to_owned),
                                }),
                                _ => None,
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                out.push(Entry::Folder(Folder {
                    id: object
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    name: object
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    name_key: object
                        .get("nameKey")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    icon: object
                        .get("icon")
                        .and_then(Value::as_str)
                        .unwrap_or(DEFAULT_FOLDER_ICON)
                        .to_owned(),
                    items,
                }));
            }
            _ => {}
        }
    }
    out
}

pub(super) fn layout_to_json(layout: &[Entry]) -> Value {
    Value::Array(
        layout
            .iter()
            .map(|entry| match entry {
                Entry::Item(item) => {
                    let mut map = serde_json::Map::new();
                    map.insert("type".into(), Value::String("item".into()));
                    map.insert("key".into(), Value::String(item.key.clone()));
                    if let Some(icon) = &item.icon {
                        map.insert("icon".into(), Value::String(icon.clone()));
                    }
                    Value::Object(map)
                }
                Entry::Folder(folder) => {
                    let items = folder
                        .items
                        .iter()
                        .map(|item| match &item.icon {
                            None => Value::String(item.key.clone()),
                            Some(icon) => json!({ "key": item.key, "icon": icon }),
                        })
                        .collect();
                    let mut map = serde_json::Map::new();
                    map.insert("type".into(), Value::String("folder".into()));
                    map.insert("id".into(), Value::String(folder.id.clone()));
                    map.insert("name".into(), Value::String(folder.name.clone()));
                    if let Some(name_key) = &folder.name_key {
                        map.insert("nameKey".into(), Value::String(name_key.clone()));
                    }
                    map.insert("icon".into(), Value::String(folder.icon.clone()));
                    map.insert("items".into(), Value::Array(items));
                    Value::Object(map)
                }
            })
            .collect(),
    )
}

/// Whether a route is reachable without a session, as `isPublicRoute` decides.
#[must_use]
pub fn is_public(route: Route) -> bool {
    matches!(route, Route::Login)
}

#[cfg(test)]
#[path = "nav_tests.rs"]
mod tests;
