//! Naming the avatar in an entry and finding it again.

use rune::Tx;
use serde_json::Value;
use vrcx_0_contracts::FileMetadataOutput;

use super::row::Row;
use crate::backend::Host;
use crate::entitydialog::Kind;
use crate::state::State;
use crate::{i18n, shell};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Info {
    pub name: String,
    pub owner_id: String,
    pub pending: bool,
}

/// The avatar's name as far as it is known.
pub fn label(s: &State, name: &str, image_url: &str) -> String {
    if !name.trim().is_empty() {
        return name.trim().to_owned();
    }
    match s.features.feed.avatars.get(image_url) {
        Some(info) if !info.name.is_empty() => info.name.clone(),
        Some(info) if info.pending => i18n::t("ui.feed.resolving_avatar", "Looking up the avatar…"),
        _ => i18n::display("dialog.user.info.unknown_avatar"),
    }
}

/// Whose avatar it is, when known.
pub fn owner(s: &State, hint: &str, image_url: &str) -> String {
    if !hint.is_empty() {
        return hint.to_owned();
    }
    s.features.feed.avatars.get(image_url).map(|info| info.owner_id.clone()).unwrap_or_default()
}

/// Reads the file record of an avatar picture that arrived without a name.
pub fn lookup(s: &mut State, row: &Row) {
    let url = row.image_url.trim().to_owned();
    let hinted = !row.avatar_name.trim().is_empty() || !row.owner_id.trim().is_empty();
    if url.is_empty() || hinted || s.features.feed.avatars.contains_key(&url) {
        return;
    }
    s.features.feed.avatars.insert(url.clone(), Info { pending: true, ..Info::default() });
    let asked = url.clone();
    s.backend.call(
        "app_file_metadata_get",
        move |host| async move {
            Ok::<_, String>(host.local_data().file_metadata_get(asked).await)
        },
        move |s, result: Result<Option<FileMetadataOutput>, String>, _tx| {
            let file = result.ok().flatten();
            let info = file.map_or_else(Info::default, |file| Info {
                name: file.avatar_name.unwrap_or_default(),
                owner_id: file.owner_id,
                pending: false,
            });
            s.features.feed.avatars.insert(url, info);
        },
    );
}

/// The `file_…` id inside a picture's address.
fn file_id(url: &str) -> &str {
    let Some(start) = url.find("file_") else { return "" };
    let rest = &url[start..];
    let end = rest[5..]
        .find(|c: char| !c.is_ascii_alphanumeric() && c != '-')
        .map_or(rest.len(), |at| at + 5);
    &rest[..end]
}

enum Found {
    Avatar(String, String),
    Author(String, String),
    Missing(&'static str),
}

/// Opens the avatar a picture belongs to, or whoever made it.
pub fn open(s: &mut State, row: &Row, previous: bool, tx: &mut Tx) {
    let (url, name, owner_id) = if previous {
        (&row.previous_image_url, &row.previous_avatar_name, &row.previous_owner_id)
    } else {
        (&row.image_url, &row.avatar_name, &row.owner_id)
    };
    let url = url.trim().to_owned();
    if url.is_empty() {
        return;
    }
    if row.user_id == s.store.me() {
        let user = s.store.session.as_ref().map(|session| &session.user);
        let id = user.and_then(|user| user["currentAvatar"].as_str()).unwrap_or_default();
        if !id.is_empty() {
            let id = id.to_owned();
            shell::inspect(s, Kind::Avatar, &id, name, tx);
            return;
        }
    }
    let (name, owner_id, user_id) = (name.clone(), owner_id.clone(), row.user_id.clone());
    s.backend.call(
        "feed_avatar_resolve",
        move |host| async move { resolve(&host, url, name, owner_id, user_id).await },
        |s, result, tx| match result {
            Ok(Found::Avatar(id, name)) => shell::inspect(s, Kind::Avatar, &id, &name, tx),
            Ok(Found::Author(id, name)) => shell::inspect(s, Kind::User, &id, &name, tx),
            Ok(Found::Missing(key)) => s.ui.toasts.info(i18n::display(key)),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

async fn resolve(
    host: &Host,
    url: String,
    mut name: String,
    mut owner_id: String,
    user_id: String,
) -> Result<Found, String> {
    if owner_id.is_empty() {
        if let Some(file) = host.local_data().file_metadata_get(url.clone()).await {
            owner_id = file.owner_id;
            if let Some(found) = file.avatar_name.filter(|found| !found.is_empty()) {
                name = found;
            }
        }
    }
    let cached = host
        .local_data()
        .avatar_find_by_image_url(url.clone())
        .map_err(|error| error.to_string())?;
    if let Some(cached) = cached {
        let value = serde_json::to_value(cached).map_err(|error| error.to_string())?;
        if let Some(id) = value["id"].as_str().filter(|id| !id.is_empty()) {
            let title = value["name"].as_str().unwrap_or(&name).to_owned();
            return Ok(Found::Avatar(id.to_owned(), title));
        }
    }
    // The public index is a convenience: without it the author still opens.
    match search(host, &url, &name).await {
        Ok(Some((id, title))) => return Ok(Found::Avatar(id, title)),
        Ok(None) => {}
        Err(error) => tracing::warn!(%error, "avatar index lookup failed"),
    }
    Ok(if owner_id.is_empty() {
        Found::Missing("view.feed.error.avatar_author_unavailable")
    } else if owner_id == user_id {
        Found::Missing("view.feed.error.avatar_is_private_or_not_found")
    } else {
        Found::Author(owner_id, name)
    })
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// Asks the configured avatar database for the one using this picture.
async fn search(host: &Host, url: &str, name: &str) -> Result<Option<(String, String)>, String> {
    let wanted = file_id(url);
    let query = if name.trim().is_empty() { wanted } else { name.trim() };
    if wanted.is_empty() || query.chars().count() < 3 {
        return Ok(None);
    }
    if !host.config_bool("avatarRemoteDatabase", true) {
        return Ok(None);
    }
    let fallback = "https://api.avtrdb.com/v3/avatar/search/vrcx";
    let listed: Vec<String> =
        serde_json::from_str(&host.config_string("avatarRemoteDatabaseProviderList", "[]"))
            .unwrap_or_default();
    let selected = host.config_string("avatarRemoteDatabaseProvider", "");
    let provider = if !selected.is_empty() {
        selected
    } else {
        listed.into_iter().next().unwrap_or_else(|| fallback.to_owned())
    };
    let joiner = if provider.contains('?') { '&' } else { '?' };
    let address = format!("{provider}{joiner}search={}&n=5000", encode(query));
    let response = host
        .external_api()
        .avatar_search(address, host.config_string("id", ""))
        .await
        .map_err(|error| error.to_string())?;
    if response.status != 200 {
        return Err(format!("avatar database answered {}", response.status));
    }
    let list: Vec<Value> = serde_json::from_str(&response.data).map_err(|error| error.to_string())?;
    let text = |item: &Value, keys: &[&str]| {
        keys.iter().find_map(|key| item[*key].as_str()).unwrap_or_default().to_owned()
    };
    Ok(list.iter().find_map(|item| {
        let image = text(item, &["imageUrl", "ImageUrl", "image_url"]);
        let thumb = text(item, &["thumbnailImageUrl", "ThumbnailImageUrl", "thumbnail_image_url"]);
        if file_id(&image) != wanted && file_id(&thumb) != wanted {
            return None;
        }
        let id = text(item, &["id", "Id", "_id", "avatarId", "AvatarId"]);
        (!id.is_empty()).then(|| (id, text(item, &["name", "Name"])))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_address_names_its_file() {
        assert_eq!(file_id("https://x/api/1/image/file_1a-2b/3/256"), "file_1a-2b");
        assert_eq!(file_id("https://x/nothing"), "");
        assert_eq!(encode("a b&c"), "a%20b%26c");
    }
}
