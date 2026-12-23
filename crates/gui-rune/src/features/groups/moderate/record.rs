//! What one row of a member, ban, invite or request says.

use serde_json::Value;

use crate::features::groups::host::{first, str_of, strings, when};
use crate::i18n;
use crate::searchpage::replace_bio_symbols;

pub fn user_id(row: &Value) -> &str {
    let id = first(row, &["userId", "targetUserId"]);
    if !id.is_empty() {
        return id;
    }
    let nested = str_of(&row["user"], "id");
    if nested.is_empty() { str_of(row, "actorId") } else { nested }
}

pub fn label(row: &Value) -> String {
    let name = [
        str_of(&row["user"], "displayName"),
        first(row, &["displayName", "targetDisplayName", "actorDisplayName", "userId", "targetUserId", "actorId", "id"]),
    ]
    .into_iter()
    .find(|text| !text.is_empty())
    .unwrap_or("\u{2014}");
    replace_bio_symbols(name)
}

pub fn status(row: &Value) -> &str {
    first(row, &["action", "eventType", "type", "membershipStatus", "visibility"])
}

pub fn status_label(status: &str) -> String {
    match status {
        "member" | "invited" | "banned" | "requested" | "blocked" | "userblocked" | "joined"
        | "active" | "pending" => {
            i18n::display(&format!("dialog.group_member_moderation.status.{status}"))
        }
        other => other.to_owned(),
    }
}

pub fn date(row: &Value) -> &str {
    first(row, &["createdAt", "created_at", "updatedAt", "updated_at", "joinedAt", "joined_at"])
}

pub fn note(row: &Value) -> &str {
    first(row, &["description", "note", "managerNotes"])
}

pub fn role_ids(row: &Value) -> Vec<String> {
    let own = strings(&row["roleIds"]);
    if own.is_empty() { strings(&row["user"]["roleIds"]) } else { own }
}

pub fn role_name(profile: &Value, id: &str) -> String {
    profile["roles"]
        .as_array()
        .and_then(|roles| roles.iter().find(|role| str_of(role, "id") == id))
        .map_or_else(|| i18n::display("dialog.group.label.role"), |role| str_of(role, "name").to_owned())
}

pub fn roles(profile: &Value, row: &Value) -> String {
    role_ids(row).iter().map(|id| role_name(profile, id)).collect::<Vec<_>>().join(", ")
}

/// The roles held, or the note when there are none.
pub fn detail(profile: &Value, row: &Value) -> String {
    let roles = roles(profile, row);
    if roles.is_empty() { note(row).to_owned() } else { roles }
}

/// Everything the search box looks through.
pub fn haystack(profile: &Value, row: &Value) -> String {
    let status = status(row);
    [
        label(row),
        user_id(row).to_owned(),
        roles(profile, row),
        status.to_owned(),
        status_label(status),
        when(date(row)),
        str_of(row, "description").to_owned(),
        str_of(row, "note").to_owned(),
        str_of(row, "managerNotes").to_owned(),
    ]
    .join("\n")
    .to_lowercase()
}

pub fn picture(row: &Value) -> &str {
    let user = &row["user"];
    first(user, &["thumbnailUrl", "profilePicOverrideThumbnail", "iconUrl", "userIcon", "currentAvatarThumbnailImageUrl"])
}
