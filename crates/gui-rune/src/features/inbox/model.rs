//! One notification, read from the JSON shape React and the realtime events use.

use serde_json::Value;

use vrcx_0_core::vrchat_emojis::default_emoji_image_url;

use crate::notifications::{self as rules, SeenLike};
use crate::vrchatendpoint::convert_file_url_to_image_url;

/// Every type the type filter offers, by section (i18n key suffix, types).
pub(super) const SECTIONS: [(&str, &[&str]); 4] = [
    (
        "social",
        &[
            "friendRequest", "ignoredFriendRequest", "invite", "requestInvite", "inviteResponse",
            "requestInviteResponse", "invite.instance.contentGated", "message", "boop",
        ],
    ),
    (
        "group",
        &[
            "groupChange", "group.announcement", "group.event.created", "group.event.starting",
            "group.post", "group.informative", "group.invite", "group.joinRequest",
            "group.transfer", "group.queueReady", "event.announcement",
        ],
    ),
    (
        "moderation",
        &[
            "moderation.warning.group", "moderation.report.closed",
            "moderation.contentrestriction", "moderation.notice", "moderation.sanction",
            "votetokick",
        ],
    ),
    (
        "other",
        &[
            "instance.closed", "economy.alert", "economy.received.gift", "badge.earned",
            "vrcplus.gift", "avatarreview.success", "avatarreview.failure", "promo.redeem",
            "twitchdrop.fulfilled", "text.adventure",
        ],
    ),
];

pub(super) fn known(kind: &str) -> bool {
    SECTIONS.iter().any(|(_, types)| types.contains(&kind))
}

/// What must be answered and so sits in the first part of the list.
pub(super) fn wants_answer(kind: &str) -> bool {
    matches!(kind, "friendRequest" | "invite" | "requestInvite" | "group.invite")
}

/// Whether time runs out on it: what needs an answer, or a place held in a queue.
pub(super) fn runs_out(kind: &str) -> bool {
    wants_answer(kind) || kind == "group.queueReady"
}

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.trim().to_owned(),
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    }
}

/// A button VRChat attached to the notification.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Response {
    pub kind: String,
    pub data: Value,
    pub text: String,
    pub icon: String,
}

impl Response {
    pub fn replies_to_boop(&self) -> bool {
        let kind = self.kind.to_lowercase();
        kind == "reply" || kind == "boop" || self.icon == "reply"
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Note<'a>(pub &'a Value);

impl<'a> Note<'a> {
    pub fn str(self, key: &str) -> String {
        text(&self.0[key])
    }

    /// The first non-empty of `details.x`, `data.x` or top-level `x`, per path.
    pub fn first(self, paths: &[&str]) -> String {
        paths
            .iter()
            .map(|path| match path.split_once('.') {
                Some((outer, inner)) => text(&self.0[outer][inner]),
                None => text(&self.0[*path]),
            })
            .find(|value| !value.is_empty())
            .unwrap_or_default()
    }

    pub fn id(self) -> String {
        self.str("id")
    }

    pub fn kind(self) -> String {
        self.str("type")
    }

    pub fn version(self) -> i64 {
        self.0["version"].as_i64().unwrap_or(0)
    }

    pub fn sender_id(self) -> String {
        self.str("senderUserId")
    }

    pub fn millis(self) -> i64 {
        rules::timestamp(rules::Timestamp {
            created_at: self.0.get("createdAt").filter(|v| !v.is_null()),
            created_at_camel: self.0.get("created_at"),
        })
    }

    fn seen_like(self) -> SeenLike {
        SeenLike {
            is_expired: self.0["$isExpired"].as_bool(),
            expired: self.0["expired"].as_bool(),
            expires_at: Some(self.str("expiresAt")).filter(|v| !v.is_empty()),
            version: u32::try_from(self.version()).ok().filter(|v| *v > 0),
            kind: self.kind(),
            seen: self.0["seen"].as_bool(),
        }
    }

    pub fn expired(self, now: i64) -> bool {
        rules::is_expired(&self.seen_like(), now)
    }

    pub fn unseen(self, now: i64) -> bool {
        rules::is_unseen(&self.seen_like(), now)
    }

    /// An invite or invite request that still waits for the user.
    pub fn pending_invite(self, now: i64) -> bool {
        rules::is_invite_type(Some(&self.kind())) && !self.expired(now)
    }

    pub fn responses(self) -> Vec<Response> {
        let Some(list) = self.0["responses"].as_array() else { return Vec::new() };
        list.iter()
            .filter(|r| r.is_object())
            .map(|r| Response {
                kind: text(&r["type"]),
                data: r["data"].clone(),
                text: text(&r["text"]),
                icon: text(&r["icon"]),
            })
            .collect()
    }

    pub fn dismiss_response(self) -> Option<Response> {
        self.responses().into_iter().find(|r| r.kind == "delete")
    }

    pub fn is_from_group(self) -> bool {
        rules::is_group_sender(&self.sender_id(), &self.kind())
    }

    pub fn sender_name(self) -> String {
        if self.is_from_group() {
            return self.first(&[
                "data.groupName", "data.ownerName", "details.groupName", "groupName",
                "senderUsername",
            ]);
        }
        self.first(&[
            "senderDisplayName", "details.senderDisplayName", "data.senderDisplayName",
            "senderUsername", "senderUserId",
        ])
    }

    /// Who it is from, else what it is: a closed instance has no sender.
    pub fn title(self) -> String {
        let sender = self.sender_name();
        if sender.is_empty() { super::ops::type_label(&self.kind()) } else { sender }
    }

    pub fn group_id(self) -> String {
        let responses: Vec<(String, String)> =
            self.responses().into_iter().map(|r| (r.kind, text(&r.data))).collect();
        let from_response = rules::event_response_group_id(&responses);
        let id = self.first(&["data.groupId", "data.ownerId", "details.groupId"]);
        if !id.is_empty() {
            return id;
        }
        if !from_response.is_empty() {
            return from_response;
        }
        Some(self.sender_id()).filter(|id| id.starts_with("grp_")).unwrap_or_default()
    }

    /// The raw picture the notification itself carries.
    pub fn picture(self) -> String {
        let icon = if self.is_from_group() { "" } else { "senderUserIcon" };
        let url = self.first(&["details.imageUrl", "imageUrl", icon]);
        if url.starts_with("default_") { String::new() } else { url }
    }

    pub fn headline(self) -> String {
        if !rules::is_broadcast_type(&self.kind()) {
            return String::new();
        }
        self.first(&["data.announcementTitle", "data.title"])
    }

    pub fn body(self) -> String {
        let kind = self.kind();
        if kind == "instance.closed" {
            return String::new();
        }
        if rules::is_invite_view_type(&kind) {
            return self.first(&[
                "details.inviteMessage", "details.requestMessage", "details.responseMessage",
                "inviteMessage", "requestMessage", "responseMessage",
            ]);
        }
        let key = self.first(&["details.messageKey"]);
        if !key.is_empty() {
            let params: Vec<(String, String)> = self.0["details"]["messageParams"]
                .as_object()
                .map(|map| map.iter().map(|(k, v)| (k.clone(), text(v))).collect())
                .unwrap_or_default();
            let params: Vec<(&str, &str)> =
                params.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            return crate::i18n::display_with(&key, &params);
        }
        let message = self.str("message");
        let body = if kind == "boop" {
            let emoji = self.emoji_id();
            let said = rules::boop_body(&message, Some(emoji.as_str()).filter(|e| e.starts_with("default_")));
            match emoji.strip_prefix("default_") {
                // One VRChat added since has no picture here, so its name stands in.
                Some(name) if said.is_empty() && self.emoji_url().is_empty() => name.replace('_', " "),
                _ => said,
            }
        } else {
            message
        };
        if body.is_empty() && !known(&kind) { self.str("title") } else { body }
    }

    /// The default or uploaded emoji of a boop.
    pub fn emoji_id(self) -> String {
        let image = self.first(&["details.imageUrl", "imageUrl"]);
        let id = self.first(&["details.emojiId"]);
        if id.is_empty() && image.starts_with("default_") { image } else { id }
    }

    pub fn emoji_url(self) -> String {
        let id = self.emoji_id();
        if id.starts_with("default_") {
            default_emoji_image_url(&id)
        } else if id.is_empty() {
            String::new()
        } else {
            thumbnail(&self.first(&["details.imageUrl", "imageUrl"]))
        }
    }

    /// Where it is about: a location tag and the world's name.
    pub fn place(self) -> Option<(String, String)> {
        if rules::is_broadcast_type(&self.kind()) {
            return None;
        }
        let location = self.first(&["details.worldId", "data.worldId", "location"]);
        if location.is_empty() {
            return None;
        }
        let name = self.first(&["details.worldName", "worldName", "data.worldName"]);
        Some((location, name))
    }

    /// The link and its text, unless it only points back at the sender.
    pub fn link(self) -> Option<(String, String)> {
        if rules::is_broadcast_type(&self.kind()) {
            return None;
        }
        let href = self.str("link");
        if href.is_empty() || href.strip_prefix("user:") == Some(self.sender_id().as_str()) {
            return None;
        }
        let shown = self.first(&["linkText", "link"]);
        Some((href, shown))
    }

    pub fn matches(self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        query.is_empty()
            || [
                "type", "senderDisplayName", "senderUsername", "senderUserId", "title",
                "message", "linkText", "link", "details.worldName", "details.worldId",
                "details.inviteMessage", "details.requestMessage", "details.responseMessage",
                "data.groupName",
            ]
            .iter()
            .any(|path| self.first(&[path]).to_lowercase().contains(&query))
    }
}

pub(super) fn thumbnail(url: &str) -> String {
    convert_file_url_to_image_url(Some(url), "64", None)
}
