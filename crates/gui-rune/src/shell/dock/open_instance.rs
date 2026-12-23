//! An open instance of one of the user's groups, read once from what VRChat sent.
//! The answer itself describes the whole world and is not kept.

use serde_json::Value;

use super::groups_data::location_of;
use crate::location::parse_location;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenInstance {
    pub group: String,
    pub group_name: String,
    pub icon: String,
    pub location: String,
    pub world_id: String,
    /// Empty when the answer left it out.
    pub world_name: String,
    pub picture: String,
    pub users: Option<u64>,
    pub capacity: Option<u64>,
    pub age_gated: bool,
    pub closed: bool,
}

fn text(value: &Value, pointers: &[&str]) -> String {
    pointers
        .iter()
        .filter_map(|p| value.pointer(p).and_then(Value::as_str))
        .find(|found| !found.trim().is_empty())
        .unwrap_or_default()
        .to_owned()
}

fn number(value: &Value, pointers: &[&str]) -> Option<u64> {
    pointers.iter().find_map(|p| value.pointer(p).and_then(Value::as_u64))
}

impl OpenInstance {
    /// `None` for what belongs to no group.
    #[must_use]
    pub fn read(it: &Value) -> Option<Self> {
        let location = location_of(it);
        let parsed = parse_location(&location);
        let group = ["/group/id", "/group/groupId", "/instance/group/id", "/groupId", "/ownerId"]
            .iter()
            .map(|pointer| text(it, &[pointer]))
            .find(|id| id.starts_with("grp_"))
            .or(parsed.group_id)?;
        let flag = |pointers: &[&str], wanted: bool| {
            pointers.iter().any(|p| it.pointer(p).and_then(Value::as_bool) == Some(wanted))
        };
        let icons = [
            "/group/iconUrl",
            "/group/icon",
            "/group/thumbnailUrl",
            "/group/imageUrl",
            "/group/bannerUrl",
            "/instance/group/iconUrl",
            "/groupIconUrl",
            "/iconUrl",
            "/thumbnailUrl",
        ];
        let pictures = [
            "/world/thumbnailImageUrl",
            "/world/imageUrl",
            "/instance/world/thumbnailImageUrl",
            "/instance/world/imageUrl",
        ];
        Some(Self {
            group,
            group_name: text(it, &["/group/name", "/instance/group/name", "/groupName", "/name"]),
            icon: text(it, &icons),
            world_id: parsed.world_id,
            world_name: text(it, &["/world/name", "/instance/world/name", "/worldName"]),
            picture: text(it, &pictures),
            users: number(
                it,
                &["/userCount", "/n_users", "/instance/userCount", "/instance/n_users"],
            ),
            capacity: number(
                it,
                &["/capacity", "/instance/capacity", "/world/capacity", "/instance/world/capacity"],
            )
            .filter(|capacity| *capacity > 0),
            age_gated: flag(&["/ageGate", "/instance/ageGate"], true) || parsed.age_gate,
            closed: flag(&["/active", "/instance/active"], false)
                || !text(it, &["/closedAt", "/instance/closedAt"]).is_empty(),
            location,
        })
    }

    #[must_use]
    pub fn full(&self) -> bool {
        matches!((self.users, self.capacity), (Some(users), Some(capacity)) if users >= capacity)
    }

    /// `26/40`, as far as it is known.
    #[must_use]
    pub fn head_count(&self) -> String {
        match (self.users, self.capacity) {
            (Some(users), Some(capacity)) => format!("{users}/{capacity}"),
            (Some(users), None) => users.to_string(),
            (None, _) => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_answer_is_read_whichever_way_it_is_nested() {
        let flat = OpenInstance::read(&json!({
            "ownerId": "grp_a", "location": "wrld_x:1~group(grp_a)", "n_users": 7, "capacity": 8,
            "world": { "name": "Cabin", "thumbnailImageUrl": "https://example.invalid/t" },
        }))
        .expect("a group's instance");
        assert_eq!((flat.world_name.as_str(), flat.head_count().as_str()), ("Cabin", "7/8"));
        assert!(!flat.full() && !flat.closed && !flat.age_gated);

        let nested = OpenInstance::read(&json!({
            "instance": { "location": "wrld_x:1~group(grp_b)~ageGate", "userCount": 9, "active": false },
            "world": { "capacity": 9 },
        }))
        .expect("the location names the group");
        assert_eq!(nested.group, "grp_b");
        assert!(nested.full() && nested.closed && nested.age_gated);

        assert_eq!(OpenInstance::read(&json!({ "location": "wrld_x:1", "ownerId": "usr_a" })), None);
    }
}
