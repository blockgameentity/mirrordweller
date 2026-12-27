//! The new-instance form: what is remembered between worlds, and the request or
//! the location it turns into.

use std::collections::HashMap;

use rune::TextEdit;
use serde_json::{Value, json};
use vrcx_0_contracts::vrchat_requests::InstanceCreateRequest;
use vrcx_0_contracts::{ConfigWriteEntry, resolve_config_key};

use crate::instance_tags::{LegacyInstanceTag, build_legacy_instance_tag};

pub const ACCESS_TYPES: [(&str, &str); 6] = [
    ("public", "public"),
    ("friends+", "friend_plus"),
    ("friends", "friend"),
    ("invite+", "invite_plus"),
    ("invite", "invite"),
    ("group", "group"),
];

pub const REGIONS: [(&str, &str); 4] =
    [("US West", "usw"), ("US East", "use"), ("Europe", "eu"), ("Japan", "jp")];

pub const PRESET_LIMIT: usize = 10;

/// Choices a caller makes for the form, over the remembered ones.
#[derive(Debug, Clone, Default)]
pub struct Preset {
    /// A group to create the room in; it makes the access type "group".
    pub group_id: Option<String>,
    /// Shown until my own groups arrive.
    pub group_name: Option<String>,
    /// `public`, `friends+`, `friends`, `invite+`, `invite` or `group`.
    pub access: Option<String>,
    /// `members`, `plus` or `public`.
    pub group_access: Option<String>,
    /// The form's name (`Europe`) or a location's code (`eu`).
    pub region: Option<String>,
}

impl Preset {
    pub fn apply(&self, form: &mut Form) {
        let known = |access: &&str| ACCESS_TYPES.iter().any(|(it, _)| it == access);
        if let Some(access) = self.access.as_deref().filter(known) {
            form.access = access.to_owned();
        }

        if let Some(group) = self.group_id.as_deref().filter(|it| !it.is_empty()) {
            form.access = "group".into();
            form.group_id = TextEdit::new(group.to_owned());
            let unlisted = form.groups.iter().all(|(id, _)| id != group);
            if let Some(name) = self.group_name.as_ref().filter(|_| unlisted) {
                form.groups.push((group.to_owned(), name.clone()));
            }
        }
        let grouped = |access: &&str| matches!(*access, "members" | "plus" | "public");
        if let Some(access) = self.group_access.as_deref().filter(grouped) {
            form.group_access = access.to_owned();
        }

        let region = self.region.as_deref().and_then(|wanted| {
            let code = if wanted.eq_ignore_ascii_case("us") { "usw" } else { wanted };
            REGIONS.iter().find(|(name, it)| *name == wanted || it.eq_ignore_ascii_case(code))
        });
        if let Some((name, _)) = region {
            form.region = (*name).to_owned();
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Form {


    /// Build a location by hand instead of asking VRChat to create one.
    pub legacy: bool,
    /// Invite myself, or open in the running game, once created.
    pub self_invite: bool,
    pub access: String,
    pub region: String,
    pub group_id: TextEdit,
    pub group_access: String,
    pub performance: String,
    pub age_gate: bool,
    pub queue: bool,
    pub display_name: TextEdit,
    pub presets: Vec<String>,
    pub description: TextEdit,
    pub category: String,
    pub vibes: Vec<String>,
    pub languages: Vec<String>,
    pub instance_name: TextEdit,
    pub user_id: TextEdit,
    pub strict: bool,
    pub role_ids: TextEdit,
    /// The instance name used when none is typed.
    pub seed: String,
    /// My groups, `(ID, name)`.
    pub groups: Vec<(String, String)>,
    /// What the room list tells about the room is shown.
    pub details: bool,
    /// What was remembered has arrived.
    pub ready: bool,
    pub submitting: bool,
}

impl Form {
    /// The form as `stored` (resolved key to value) remembers it.
    #[must_use]
    pub fn restored(stored: &HashMap<String, String>, me: &str, self_invite: bool, seed: String) -> Self {
        let get = |key: &str| stored.get(&resolve_config_key(key)).cloned();
        let or = |key: &str, fallback: &str| {
            get(key).filter(|value| !value.is_empty()).unwrap_or_else(|| fallback.to_owned())
        };
        let list = |key: &str| -> Vec<String> {
            get(key).and_then(|raw| serde_json::from_str(&raw).ok()).unwrap_or_default()
        };
        let details = ["instanceDialogDescription", "instanceDialogVibeIds", "instanceDialogLanguages"]
            .iter()
            .any(|key| get(key).is_some_and(|value| !matches!(value.trim(), "" | "[]")));
        Self {
            self_invite,
            details,
            access: or("instanceDialogAccessType", "public"),
            region: or("instanceRegion", "US West"),
            group_id: TextEdit::new(or("instanceDialogGroupId", "")),
            group_access: or("instanceDialogGroupAccessType", "plus"),
            performance: or("instanceDialogMinimumAvatarPerformance", ""),
            age_gate: get("instanceDialogAgeGate").as_deref() == Some("true"),
            queue: get("instanceDialogQueueEnabled").as_deref() != Some("false"),
            display_name: TextEdit::new(or("instanceDialogDisplayName", "")),
            presets: list("instanceDialogDisplayNamePresets"),
            description: TextEdit::new(or("instanceDialogDescription", "")),
            category: or("instanceDialogCategoryId", ""),
            vibes: list("instanceDialogVibeIds"),
            languages: list("instanceDialogLanguages"),
            instance_name: TextEdit::new(or("instanceDialogInstanceName", "")),
            user_id: TextEdit::new(or("instanceDialogUserId", me)),
            seed,
            ready: true,
            ..Self::default()
        }
    }

    /// The rows that remember the form.
    #[must_use]
    pub fn rows(&self, me: &str) -> Vec<ConfigWriteEntry> {
        let list = |value: &[String]| serde_json::to_string(value).unwrap_or_else(|_| "[]".into());
        let user = if self.user_id.text == me { String::new() } else { self.user_id.text.clone() };
        [
            ("instanceDialogAccessType", self.access.clone()),
            ("instanceRegion", self.region.clone()),
            ("instanceDialogGroupId", self.group_id.text.clone()),
            ("instanceDialogGroupAccessType", self.group_access.clone()),
            ("instanceDialogMinimumAvatarPerformance", self.performance.clone()),
            ("instanceDialogAgeGate", self.age_gate.to_string()),
            ("instanceDialogQueueEnabled", self.queue.to_string()),
            ("instanceDialogDisplayName", self.display_name.text.clone()),
            ("instanceDialogDisplayNamePresets", list(&self.presets)),
            ("instanceDialogDescription", self.description.text.clone()),
            ("instanceDialogCategoryId", self.category.clone()),
            ("instanceDialogVibeIds", list(&self.vibes)),
            ("instanceDialogLanguages", list(&self.languages)),
            ("instanceDialogInstanceName", self.instance_name.text.clone()),
            ("instanceDialogUserId", user),
        ]
        .into_iter()
        .map(|(key, value)| ConfigWriteEntry { key: resolve_config_key(key), value })
        .collect()
    }

    pub fn add_preset(&mut self) {
        let name = self.display_name.text.trim().to_owned();
        if !name.is_empty() {
            self.presets.retain(|it| *it != name);
            self.presets.insert(0, name);
            self.presets.truncate(PRESET_LIMIT);
        }
    }

    /// Back to the defaults, keeping which tab, presets and groups.
    pub fn reset(&mut self, me: &str) {
        let mut fresh = Self::restored(&HashMap::new(), me, self.self_invite, self.seed.clone());
        fresh.legacy = self.legacy;
        fresh.presets = std::mem::take(&mut self.presets);
        fresh.groups = std::mem::take(&mut self.groups);
        *self = fresh;
    }

    /// The request VRChat takes, or `Err` when a group instance has no group.
    pub fn request(
        &self,
        world_id: &str,
        me: &str,
        categories: &[(String, String)],
        vibes: &[(String, String)],
    ) -> Result<InstanceCreateRequest, String> {
        let group = self.group_id.text.trim();
        if self.access == "group" && group.is_empty() {
            return Err(crate::i18n::display("dialog.world.error.group_id_is_required_for_group_instances"));
        }
        let kind = match self.access.as_str() {
            "friends" => "friends",
            "friends+" => "hidden",
            "invite" | "invite+" => "private",
            "group" => "group",
            _ => "public",
        };
        let region = crate::instance_tags::region_code(&self.region).unwrap_or("us");
        let mut body = json!({
            "type": kind,
            "canRequestInvite": self.access == "invite+",
            "worldId": world_id,
            "region": region,
        });
        match self.access.as_str() {
            "public" => {}
            "group" => body["ownerId"] = group.into(),
            _ => body["ownerId"] = me.into(),
        }
        if self.access == "group" {
            body["groupAccessType"] = self.group_access.clone().into();
            body["queueEnabled"] = self.queue.into();
            if self.group_access == "members" {
                let roles: Vec<&str> =
                    self.role_ids.text.split(',').map(str::trim).filter(|id| !id.is_empty()).collect();
                body["roleIds"] = json!(roles);
            }
            if !self.performance.is_empty() {
                body["minimumAvatarPerformance"] = self.performance.clone().into();
            }
            if self.age_gate {
                body["ageGate"] = true.into();
            }
        }
        let trimmed = |edit: &TextEdit, limit: usize| -> Option<Value> {
            let text: String = edit.text.trim().chars().take(limit).collect();
            (!text.is_empty()).then(|| text.into())
        };
        if let Some(name) = trimmed(&self.display_name, 128) {
            body["displayName"] = name;
        }
        if let Some(description) = trimmed(&self.description, 256) {
            body["description"] = description;
        }
        // The remembered category if it is still offered, else the first one.
        let category = categories
            .iter()
            .find(|(id, _)| *id == self.category)
            .or_else(|| categories.first())
            .map_or(self.category.clone(), |(id, _)| id.clone());
        if !category.is_empty() {
            body["categoryId"] = category.into();
        }
        // A remembered vibe VRChat no longer offers would be refused.
        let offered: Vec<&String> =
            self.vibes.iter().filter(|vibe| vibes.iter().any(|(id, _)| id == *vibe)).collect();
        if !offered.is_empty() {
            body["vibeIds"] = json!(offered);
        }
        if !self.languages.is_empty() {
            body["languages"] = json!(self.languages);
        }
        serde_json::from_value(body).map_err(|error| error.to_string())
    }

    /// The location the legacy tab builds.
    #[must_use]
    pub fn legacy_location(&self, world_id: &str, me: &str) -> String {
        let name: String = self.instance_name.text.chars().filter(char::is_ascii_alphanumeric).collect();
        let user = self.user_id.text.trim();
        let group = self.group_id.text.trim();
        let tag = build_legacy_instance_tag(&LegacyInstanceTag {
            instance_name: if name.is_empty() { &self.seed } else { &name },
            user_id: Some(if user.is_empty() { me } else { user }),
            access_type: &self.access,
            group_id: (!group.is_empty()).then_some(group),
            group_access_type: Some(&self.group_access),
            region: &self.region,
            age_gate: self.age_gate,
            strict: self.strict && matches!(self.access.as_str(), "invite" | "friends"),
        });
        format!("{world_id}:{tag}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(access: &str) -> Form {
        let mut form = Form::restored(&HashMap::new(), "usr_me", false, "00042".into());
        form.access = access.into();
        form
    }

    #[test]
    fn invite_plus_is_a_private_room_that_takes_requests() {
        let sent = serde_json::to_value(form("invite+").request("wrld_a", "usr_me", &[], &[]).expect("valid"))
            .expect("json");
        assert_eq!((sent["type"].as_str(), sent["canRequestInvite"].as_bool()), (Some("private"), Some(true)));
        assert_eq!(sent["ownerId"], "usr_me");
        assert!(sent.get("queueEnabled").is_none());
    }

    #[test]
    fn a_group_room_needs_a_group_and_carries_its_settings() {
        let mut draft = form("group");
        assert!(draft.request("wrld_a", "usr_me", &[], &[]).is_err());
        draft.group_id = TextEdit::new("grp_a");
        draft.group_access = "members".into();
        draft.role_ids = TextEdit::new("grol_a, grol_b,");
        let sent = serde_json::to_value(draft.request("wrld_a", "usr_me", &[], &[]).expect("valid")).expect("json");
        assert_eq!(sent["ownerId"], "grp_a");
        assert_eq!(sent["roleIds"], json!(["grol_a", "grol_b"]));
    }

    #[test]
    fn only_offered_vibes_are_sent_and_the_newest_name_leads() {
        let mut draft = form("public");
        draft.vibes = vec!["gone".into(), "chill".into()];
        let offered = [("chill".to_owned(), "Chill".to_owned())];
        let sent = serde_json::to_value(draft.request("wrld_a", "usr_me", &[], &offered).expect("valid")).expect("json");
        assert_eq!(sent["vibeIds"], json!(["chill"]));

        draft.presets = (0..PRESET_LIMIT).map(|n| n.to_string()).collect();
        for name in ["new", "3"] {
            draft.display_name = TextEdit::new(name);
            draft.add_preset();
        }
        assert_eq!(&draft.presets[..2], ["3", "new"]);
        assert_eq!(draft.presets.len(), PRESET_LIMIT);
    }

    #[test]
    fn the_legacy_location_uses_the_seed_when_no_name_is_typed() {
        assert!(form("public").legacy_location("wrld_a", "usr_me").starts_with("wrld_a:00042"));
    }
}
