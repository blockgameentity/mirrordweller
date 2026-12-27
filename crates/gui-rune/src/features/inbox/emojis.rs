//! Boops with an emoji from the sender's inventory only name the item.

use crate::features::gallery::sprite::Sheet;
use crate::features::invites;
use crate::state::State;

use super::model::{Note, thumbnail};

pub(super) fn item_id(note: Note) -> String {
    // The file alone does not say how an emoji moves.
    if note.kind() != "boop"
        || !(note.emoji_id().is_empty() || note.emoji_id().starts_with("file_"))
    {
        return String::new();
    }
    note.first(&["details.inventoryItemId"])
}

pub(super) fn emojis(s: &mut State) {
    let wanted: Vec<(String, String)> = s
        .features
        .inbox
        .rows
        .iter()
        .map(Note)
        .map(|note| (note.sender_id(), item_id(note)))
        .filter(|(user, item)| {
            !user.is_empty() && !item.is_empty() && !s.features.inbox.pictures.contains_key(item)
        })
        .take(20)
        .collect();
    for (user, item) in wanted {
        if s.features
            .inbox
            .pictures
            .insert(item.clone(), String::new())
            .is_some()
        {
            continue;
        }
        let asked = item.clone();
        s.backend.call(
            "app__vrchat_media_user_inventory_item_get",
            move |host| async move {
                let response = host.vrchat_remote().user_inventory_item(user, asked).await;
                invites::vrchat_json(response).map(|json| {
                    let url = [
                        "/imageUrl",
                        "/thumbnailUrl",
                        "/item/imageUrl",
                        "/item/thumbnailUrl",
                        "/template/imageUrl",
                        "/template/thumbnailUrl",
                        "/metadata/imageUrl",
                    ]
                    .iter()
                    .filter_map(|path| json.pointer(path)?.as_str())
                    .find(|url| !url.is_empty())
                    .unwrap_or_default()
                    .to_owned();
                    (url, json.get("metadata").and_then(Sheet::of))
                })
            },
            move |s, result, _tx| {
                // Without a picture the message stands alone.
                if let Ok((url, sheet)) = result {
                    if let Some(sheet) = sheet {
                        s.features.inbox.sheets.insert(item.clone(), sheet);
                    }
                    s.features.inbox.pictures.insert(item, thumbnail(&url));
                }
            },
        );
    }
}
