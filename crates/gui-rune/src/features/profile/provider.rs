//! The avatar search provider, set up in Settings, asked for someone's avatars.

use std::sync::Arc;

use serde_json::{Value, json};

use super::host::{input, say};
use super::prefs::db_key;
use crate::backend::Host;

const DEFAULT_PROVIDER: &str = "https://api.avtrdb.com/v3/avatar/search/vrcx";

pub(super) async fn search(host: &Arc<Host>, user_id: &str) -> Result<Vec<Value>, String> {
    let rows = super::prefs::all(host)?;
    let get = |name: &str| rows.get(&db_key(name)).map(String::as_str);
    let enabled = get("avatarRemoteDatabase").is_none_or(|v| v == "true");
    let mut providers: Vec<String> = get("VRCX_avatarRemoteDatabaseProviderList")
        .and_then(|list| serde_json::from_str(list).ok())
        .unwrap_or_else(|| vec![DEFAULT_PROVIDER.to_owned()]);
    let chosen = get("VRCX_avatarRemoteDatabaseProvider").unwrap_or_default();
    if !chosen.is_empty() && !providers.iter().any(|p| p == chosen) {
        providers.push(chosen.to_owned());
    }
    let provider = if chosen.is_empty() {
        providers.first().cloned().unwrap_or_default()
    } else {
        chosen.to_owned()
    };
    if !enabled || provider.is_empty() {
        return Ok(Vec::new());
    }
    let id = match get("id").filter(|id| !id.is_empty()) {
        Some(id) => id.to_owned(),
        None => {
            let id = random_id();
            let entry = input(json!({ "key": db_key("id"), "value": id }))?;
            host.local_data().config_set_values(vec![entry]).map_err(say)?;
            id
        }
    };
    let join = if provider.contains('?') { '&' } else { '?' };
    let url = format!("{provider}{join}search={user_id}&n=5000");
    let response = host.external_api().avatar_search(url, id).await.map_err(say)?;
    let response = serde_json::to_value(response).map_err(say)?;
    let status = response.get("status").and_then(Value::as_u64).unwrap_or(0);
    if status != 200 {
        return Err(format!("Avatar search failed ({status})"));
    }
    let data = response.get("data").cloned().unwrap_or_default();
    let data = match data {
        Value::String(text) => serde_json::from_str(&text).map_err(say)?,
        other => other,
    };
    Ok(data
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(normalise)
        .filter(|avatar| super::model::text(avatar, "authorId") == user_id)
        .collect())
}

/// A stable random id the provider can count requests by.
fn random_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    // Each `RandomState` is seeded from the system's randomness.
    let word = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    let hex = format!("{:016x}{:016x}", word(), word());
    let (a, b, c, d, e) = (&hex[..8], &hex[8..12], &hex[13..16], &hex[17..20], &hex[20..32]);
    format!("{a}-{b}-4{c}-a{d}-{e}")
}

/// Providers spell the same fields their own way.
fn normalise(row: &Value) -> Value {
    let pick = |keys: &[&str]| {
        keys.iter().find_map(|key| row.get(key).filter(|v| !v.is_null())).cloned()
    };
    let mut out = row.as_object().cloned().unwrap_or_default();
    for (name, keys) in [
        ("id", &["id", "Id", "_id", "avatarId", "AvatarId"][..]),
        ("name", &["name", "Name"]),
        ("description", &["description", "Description"]),
        ("authorId", &["authorId", "AuthorId", "author_id"]),
        ("authorName", &["authorName", "AuthorName", "author_name"]),
        ("imageUrl", &["imageUrl", "ImageUrl", "image_url"]),
        ("thumbnailImageUrl", &["thumbnailImageUrl", "ThumbnailImageUrl", "thumbnail_image_url"]),
        ("created_at", &["created_at", "createdAt", "CreatedAt"]),
        ("updated_at", &["updated_at", "updatedAt", "UpdatedAt"]),
        ("releaseStatus", &["releaseStatus", "ReleaseStatus", "release_status"]),
    ] {
        if let Some(value) = pick(keys) {
            out.insert(name.to_owned(), value);
        }
    }
    Value::Object(out)
}
