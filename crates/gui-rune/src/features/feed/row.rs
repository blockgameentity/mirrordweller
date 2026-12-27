//! One feed entry, from the database or from the live stream.

use serde_json::Value;
use vrcx_0_contracts::feed::{FeedCursorInput, FeedRowOutput};

use super::kind::Kind;
use crate::searchpage::replace_bio_symbols as typed;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub kind: Option<Kind>,
    pub created_at: String,
    pub at_ms: i64,
    pub row_id: Option<i64>,
    pub source_rank: Option<i64>,
    pub user_id: String,
    pub display_name: String,
    pub owner_user_id: String,
    pub location: String,
    pub world_name: String,
    pub group_name: String,
    pub previous_location: String,
    /// Milliseconds spent where they were before.
    pub time: Option<i64>,
    pub status: String,
    pub status_description: String,
    pub previous_status: String,
    pub previous_status_description: String,
    pub bio: String,
    pub previous_bio: String,
    pub avatar_name: String,
    pub previous_avatar_name: String,
    pub owner_id: String,
    pub previous_owner_id: String,
    pub image_url: String,
    pub thumbnail_url: String,
    pub previous_image_url: String,
    pub previous_thumbnail_url: String,
    pub avatar_tags: Vec<String>,
    pub previous_avatar_tags: Vec<String>,
}

impl Row {
    pub fn from_output(out: FeedRowOutput) -> Self {
        let created_at = out.created_at.unwrap_or_default();
        Self {
            kind: out.r#type.as_deref().and_then(Kind::parse),
            at_ms: crate::iso::parse_millis(&created_at).unwrap_or(0),
            created_at,
            row_id: out.row_id,
            source_rank: out.source_rank,
            user_id: out.user_id.unwrap_or_default(),
            display_name: out.display_name.unwrap_or_default(),
            owner_user_id: out.owner_user_id.unwrap_or_default(),
            location: out.location.unwrap_or_default(),
            world_name: out.world_name.unwrap_or_default(),
            group_name: out.group_name.unwrap_or_default(),
            previous_location: out.previous_location.unwrap_or_default(),
            time: out.time,
            status: out.status.unwrap_or_default(),
            status_description: typed(&out.status_description.unwrap_or_default()),
            previous_status: out.previous_status.unwrap_or_default(),
            previous_status_description: typed(&out.previous_status_description.unwrap_or_default()),
            bio: out.bio.unwrap_or_default(),
            previous_bio: out.previous_bio.unwrap_or_default(),
            avatar_name: out.avatar_name.unwrap_or_default(),
            previous_avatar_name: out.previous_avatar_name.unwrap_or_default(),
            owner_id: out.owner_id.unwrap_or_default(),
            previous_owner_id: out.previous_owner_id.unwrap_or_default(),
            image_url: out.current_avatar_image_url.unwrap_or_default(),
            thumbnail_url: out.current_avatar_thumbnail_image_url.unwrap_or_default(),
            previous_image_url: out.previous_current_avatar_image_url.unwrap_or_default(),
            previous_thumbnail_url: out
                .previous_current_avatar_thumbnail_image_url
                .unwrap_or_default(),
            avatar_tags: out.current_avatar_tags.unwrap_or_default(),
            previous_avatar_tags: out.previous_current_avatar_tags.unwrap_or_default(),
        }
    }

    /// A live `FeedLiveEntry` in its JSON form; `None` for kinds the feed
    /// does not list.
    pub fn from_live(entry: &Value, owner: &str) -> Option<Self> {
        let text = |key: &str| {
            entry.get(key).and_then(Value::as_str).map(str::trim).unwrap_or_default().to_owned()
        };
        let kind = Kind::parse(&text("type"))?;
        let created_at = text("created_at");
        let mut row = Self {
            kind: Some(kind),
            at_ms: crate::iso::parse_millis(&created_at).unwrap_or(0),
            created_at,
            user_id: text("userId"),
            display_name: text("displayName"),
            owner_user_id: owner.to_owned(),
            ..Self::default()
        };
        match kind {
            Kind::Online | Kind::Offline | Kind::Gps => {
                row.location = text("location");
                row.world_name = text("worldName");
                row.group_name = text("groupName");
                row.time = entry.get("time").and_then(Value::as_i64);
                if kind == Kind::Gps {
                    row.previous_location = text("previousLocation");
                }
            }
            Kind::Status => {
                row.status = text("status");
                row.status_description = typed(&text("statusDescription"));
                row.previous_status = text("previousStatus");
                row.previous_status_description = typed(&text("previousStatusDescription"));
            }
            Kind::Bio => {
                row.bio = text("bio");
                row.previous_bio = text("previousBio");
            }
            Kind::Avatar => {
                row.owner_id = text("ownerId");
                row.previous_owner_id = text("previousOwnerId");
                row.avatar_name = text("avatarName");
                row.previous_avatar_name = text("previousAvatarName");
                row.image_url = text("currentAvatarImageUrl");
                row.previous_image_url = text("previousCurrentAvatarImageUrl");
                row.thumbnail_url = text("currentAvatarThumbnailImageUrl");
                row.previous_thumbnail_url = text("previousCurrentAvatarThumbnailImageUrl");
            }
        }
        Some(row)
    }

    pub fn kind_key(&self) -> &'static str {
        self.kind.map_or("", Kind::key)
    }

    /// The row's identity on screen.
    pub fn id(&self) -> String {
        match self.row_id {
            Some(id) => {
                format!("row:{}:{}:{id}", self.kind_key(), self.source_rank.unwrap_or_default())
            }
            None => self.content_key(),
        }
    }

    /// Two copies of one event, live and stored, share this.
    pub fn content_key(&self) -> String {
        format!("{}:{}:{}:{}", self.kind_key(), self.created_at, self.user_id, self.location)
    }

    /// The id a `realtimeEntryCorrection` or feed patch names a row by.
    pub fn correction_id(&self) -> String {
        match (self.row_id, self.source_rank) {
            (Some(id), Some(rank)) => format!("row:{}:{rank}:{id}", self.kind_key()),
            (Some(id), None) => format!("row:{}:{id}", self.kind_key()),
            _ => format!("{}:", self.content_key()),
        }
    }

    pub fn cursor(&self) -> Option<FeedCursorInput> {
        if self.created_at.is_empty() {
            return None;
        }
        Some(FeedCursorInput {
            created_at: self.created_at.clone(),
            source_rank: self.source_rank?,
            row_id: self.row_id?,
        })
    }

    /// The location the row shows: an "Online" entry sometimes records
    /// `offline`, which says nothing.
    pub fn shown_location(&self) -> &str {
        let status = crate::location::normalize_location_status(&self.location);
        if self.kind == Some(Kind::Online)
            && (status == "offline" || status.starts_with("offline "))
        {
            ""
        } else {
            &self.location
        }
    }

    /// Whether there is more to show than the sentence says.
    pub fn can_expand(&self) -> bool {
        match self.kind {
            Some(Kind::Gps) => !self.previous_location.is_empty(),
            Some(Kind::Status) => self.status_description != self.previous_status_description,
            Some(Kind::Avatar) => [
                &self.previous_thumbnail_url,
                &self.previous_image_url,
                &self.thumbnail_url,
                &self.image_url,
            ]
            .iter()
            .any(|url| !url.is_empty()),
            Some(Kind::Bio) => !self.bio.is_empty() || !self.previous_bio.is_empty(),
            _ => false,
        }
    }
}

pub fn last_cursor(rows: &[Row]) -> Option<FeedCursorInput> {
    rows.iter().rev().find_map(Row::cursor)
}
