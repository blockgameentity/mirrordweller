//! Groups that have an instance open now, from the runtime's projection.

use std::collections::HashSet;

use serde_json::Value;

use super::model::{Item, Target};
use crate::entitydialog::Kind;
use crate::vrchatids::has_group_id_prefix;

fn text<'a>(value: &'a Value, pointer: &str) -> &'a str {
    value.pointer(pointer).and_then(Value::as_str).unwrap_or_default().trim()
}

fn group_id(instance: &Value) -> Option<&str> {
    let named = ["/group/groupId", "/group/id", "/groupId"]
        .iter()
        .map(|pointer| text(instance, pointer))
        .find(|id| !id.is_empty());
    named.or_else(|| {
        ["/ownerId", "/id"]
            .iter()
            .map(|pointer| text(instance, pointer))
            .find(|id| has_group_id_prefix(Some(id)))
    })
}

/// One row per group, never the user's own.
#[must_use]
pub fn items(instances: &[Value], me: &str) -> Vec<Item> {
    let mut seen = HashSet::new();
    instances
        .iter()
        .filter(|instance| me.is_empty() || text(instance, "/group/ownerId") != me)
        .filter_map(|instance| {
            let id = group_id(instance)?;
            if !seen.insert(id.to_owned()) {
                return None;
            }
            let name = ["/group/name", "/groupName", "/name"]
                .iter()
                .map(|pointer| text(instance, pointer))
                .find(|name| !name.is_empty())
                .unwrap_or("Group");
            let mut item = Item::new(Target::Entity(Kind::Group, id.to_owned()), name)
                .detail(text(instance, "/worldName"));
            let icon = ["/group/iconUrl", "/iconUrl"]
                .iter()
                .map(|pointer| text(instance, pointer))
                .find(|url| !url.is_empty());
            item.image = icon.unwrap_or_default().to_owned();
            Some(item)
        })
        .collect()
}
