//! The groups behind group instances: their names and roles.

use serde_json::Value;

use crate::location::parse_location;
use crate::state::State;

/// A group as far as this page needs it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Group {
    pub name: String,
    pub owner_id: String,
    /// `(id, name, order)`.
    pub roles: Vec<(String, String, Option<i64>)>,
}

impl Group {
    pub fn from_json(json: &Value) -> Self {
        let text = |value: &Value, key: &str| {
            value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
        };
        Self {
            name: text(json, "name"),
            owner_id: text(json, "ownerId"),
            roles: json
                .get("roles")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|role| {
                    let order = role.get("order").and_then(Value::as_i64);
                    (text(role, "id"), text(role, "name"), order)
                })
                .filter(|(id, name, _)| !id.is_empty() && !name.is_empty())
                .collect(),
        }
    }
}

/// Asks for the groups behind group instances.
pub fn want<'a>(s: &mut State, locations: impl IntoIterator<Item = &'a str>) {
    for location in locations {
        if let Some(id) = parse_location(location).group_id {
            if !id.is_empty() && !s.features.now.info.groups.contains_key(&id) {
                load(s, id);
            }
        }
    }
}

pub fn load(s: &mut State, id: String) {
    s.features.now.info.groups.insert(id.clone(), None);
    let input = serde_json::json!({ "groupId": id, "includeRoles": true });
    s.backend.call(
        "app__vrchat_group_get",
        move |host| async move {
            let input = serde_json::from_value(input).map_err(|error| error.to_string())?;
            let response = host.groups().get(input).await.map_err(|error| error.to_string())?;
            if !(200..300).contains(&response.status) {
                return Err(format!("group lookup answered {}", response.status));
            }
            serde_json::from_str::<Value>(&response.data).map_err(|error| error.to_string())
        },
        move |s, result, _| {
            if let Ok(json) = result {
                s.features.now.info.groups.insert(id, Some(Group::from_json(&json)));
                s.features.now.info.touch();
            }
        },
    );
}
