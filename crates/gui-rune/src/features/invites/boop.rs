//! Choosing the emoji a boop carries.

use rune::Tx;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use vrcx_0_application::media::InventoryItemsCollectInput;
use vrcx_0_application::social::{
    NotificationActionStatus, NotificationBoopReplyInput, NotificationTarget,
};
use vrcx_0_core::OwnerId;
use vrcx_0_contracts::vrchat_requests::{MediaFileListParams, MediaFileTag};

use crate::backend::Host;
use crate::features::gallery::sprite::Sheet;
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::vrchatemojis;

use super::{common, config};

const RECENT_KEY: &str = "VRCX_boopRecentEmojis";
const RECENT_LIMIT: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Kind {
    Default,
    File,
    Inventory,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Choice {
    pub kind: Kind,
    pub id: String,
    #[serde(default)]
    pub image_url: String,
    #[serde(default)]
    pub name: String,
    /// How it moves, when it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<Sheet>,
}

impl Choice {
    pub(super) fn same(&self, other: &Self) -> bool {
        self.kind == other.kind && self.id == other.id
    }

    /// `(emojiId, inventoryItemId)` as VRChat takes them.
    fn send_params(&self) -> (String, String) {
        match self.kind {
            Kind::Inventory => (String::new(), self.id.clone()),
            _ => (self.id.clone(), String::new()),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Source {
    Recent,
    #[default]
    Default,
    Custom,
    Inventory,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Rows {
    pub load: Load,
    pub items: Vec<Choice>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Boop {
    pub generation: u64,
    pub user_id: String,
    pub name: String,
    /// The notification being answered.
    pub reply_to: Option<NotificationTarget>,
    pub source: Source,
    pub choice: Option<Choice>,
    pub recent: Vec<Choice>,
    pub custom: Rows,
    pub inventory: Rows,
    pub sending: bool,
    pub error: String,
}

fn default_id(name: &str) -> String {
    format!("default_{}", name.replace(' ', "_").to_lowercase())
}

/// VRChat's built-in set.
pub(super) fn defaults() -> Vec<Choice> {
    // The shared catalogue lacks these two, which React offers.
    let missing = [
        ("Can't see", "Accessibility_Blind.webp"),
        ("No Headphones", "Accessibility_Deafened.webp"),
    ];
    let mut names: Vec<(&str, &str)> = Vec::new();
    for entry in vrchatemojis::catalog().into_iter().chain(missing) {
        if !names.iter().any(|(name, _)| *name == entry.0) {
            names.push(entry);
        }
    }
    names
        .into_iter()
        .map(|(name, file)| Choice {
            kind: Kind::Default,
            id: default_id(name),
            image_url: format!("https://wiki-files.vrchat.com/{file}"),
            name: name.to_owned(),
            sheet: None,
        })
        .collect()
}

/// The stored recent list, without duplicates or entries that cannot be drawn.
pub(super) fn parse_recent(raw: &str) -> Vec<Choice> {
    let entries: Vec<Value> = serde_json::from_str(raw).unwrap_or_default();
    let known = defaults();
    let mut recent: Vec<Choice> = Vec::new();
    for entry in entries {
        let Ok(mut choice) = serde_json::from_value::<Choice>(entry) else { continue };
        if choice.kind == Kind::Default {
            let Some(found) = known.iter().find(|it| it.id == choice.id) else { continue };
            choice = found.clone();
        }
        if choice.id.is_empty() || choice.image_url.is_empty() {
            continue;
        }
        if !recent.iter().any(|it| it.same(&choice)) {
            recent.push(choice);
        }
    }
    recent.truncate(RECENT_LIMIT);
    recent
}

fn record_recent(host: &Host, choice: Choice) -> Result<(), String> {
    let rows = config::read(host)?;
    let mut recent = parse_recent(config::get(&rows, RECENT_KEY));
    recent.retain(|it| !it.same(&choice));
    recent.insert(0, choice);
    recent.truncate(RECENT_LIMIT);
    let json = serde_json::to_string(&recent).map_err(|error| error.to_string())?;
    config::write(host, RECENT_KEY, json)
}

/// Whether the account has VRChat+, which allows uploaded emoji.
pub(super) fn supporter(s: &State) -> bool {
    s.store.session.as_ref().is_some_and(|session| {
        session
            .user
            .get("tags")
            .and_then(Value::as_array)
            .is_some_and(|tags| tags.iter().any(|tag| tag == "system_supporter"))
    })
}

pub(super) fn open(
    s: &mut State,
    user_id: &str,
    name: &str,
    reply_to: Option<NotificationTarget>,
    _tx: &mut Tx,
) {
    let generation = s.features.invites.next();
    s.features.invites.boop = Some(Boop {
        generation,
        user_id: user_id.to_owned(),
        name: name.to_owned(),
        reply_to,
        ..Boop::default()
    });
    s.backend.blocking(
        "config_list_values",
        config::read,
        move |s, rows, _tx| {
            if let (Some(boop), Ok(rows)) = (current(s, generation), rows) {
                boop.recent = parse_recent(config::get(&rows, RECENT_KEY));
                if !boop.recent.is_empty() {
                    boop.source = Source::Recent;
                }
            }
        },
    );
    if supporter(s) {
        load_custom(s);
    }
    load_inventory(s);
}

fn current(s: &mut State, generation: u64) -> Option<&mut Boop> {
    s.features.invites.boop.as_mut().filter(|boop| boop.generation == generation)
}

/// Uploaded emoji, newest first.
pub(super) fn parse_files(value: &Value) -> Vec<Choice> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .rev()
        .filter_map(|file| {
            let latest = file
                .get("versions")
                .and_then(Value::as_array)
                .and_then(|versions| versions.last())
                .and_then(|version| version.pointer("/file/url"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            let image_url = latest
                .filter(|url| !url.is_empty())
                .or_else(|| {
                    ["url", "imageUrl"]
                        .iter()
                        .map(|key| common::field(file, key))
                        .find(|url| !url.is_empty())
                })?;
            let id = common::field(file, "id");
            (!id.is_empty()).then(|| Choice { kind: Kind::File, id, image_url, name: String::new(), sheet: Sheet::of(file) })
        })
        .collect()
}

pub(super) fn parse_inventory(items: &[Value]) -> Vec<Choice> {
    const IMAGES: [&str; 7] = [
        "/imageUrl",
        "/thumbnailUrl",
        "/item/imageUrl",
        "/item/thumbnailUrl",
        "/template/imageUrl",
        "/template/thumbnailUrl",
        "/metadata/imageUrl",
    ];
    const NAMES: [&str; 5] = ["/name", "/item/name", "/template/name", "/displayName", "/id"];
    let first = |item: &Value, paths: &[&str]| {
        paths
            .iter()
            .filter_map(|path| item.pointer(path).and_then(Value::as_str))
            .find(|text| !text.is_empty())
            .unwrap_or_default()
            .to_owned()
    };
    items
        .iter()
        .filter_map(|item| {
            let id = common::field(item, "id");
            let image_url = first(item, &IMAGES);
            let has_file = item
                .pointer("/metadata/fileId")
                .and_then(Value::as_str)
                .is_some_and(|id| !id.is_empty());
            (!id.is_empty() && !image_url.is_empty() && has_file).then(|| Choice {
                kind: Kind::Inventory,
                id,
                image_url,
                name: first(item, &NAMES),
                sheet: item.get("metadata").and_then(Sheet::of),
            })
        })
        .collect()
}

pub(super) fn load_custom(s: &mut State) {
    let Some(boop) = s.features.invites.boop.as_mut() else { return };
    boop.custom.load = Load::Loading;
    let generation = boop.generation;
    s.backend.call(
        "app__vrchat_media_files_get",
        |host| async move {
            let params = MediaFileListParams {
                n: Some(100),
                tag: Some(MediaFileTag::Emoji),
                ..MediaFileListParams::default()
            };
            common::vrchat_json(host.vrchat_remote().media_files(params).await)
        },
        move |s, result, _tx| {
            let Some(boop) = current(s, generation) else { return };
            match result {
                Ok(json) => boop.custom = Rows { load: Load::Ready, items: parse_files(&json) },
                Err(error) => boop.custom = Rows { load: Load::Failed(error), items: Vec::new() },
            }
        },
    );
}

pub(super) fn load_inventory(s: &mut State) {
    let Some(boop) = s.features.invites.boop.as_mut() else { return };
    boop.inventory.load = Load::Loading;
    let generation = boop.generation;
    s.backend.call(
        "app__vrchat_media_inventory_items_collect",
        |host| async move {
            let input: InventoryItemsCollectInput = serde_json::from_value(serde_json::json!({
                "types": ["emoji"],
                "notFlags": ["ugc"],
                "archived": false,
            }))
            .map_err(|error| error.to_string())?;
            let output = host
                .media()
                .collect_inventory_items(input)
                .await
                .map_err(|error| error.to_string())?;
            serde_json::to_value(output.items).map_err(|error| error.to_string())
        },
        move |s, result, _tx| {
            let Some(boop) = current(s, generation) else { return };
            match result {
                Ok(json) => {
                    let items = json.as_array().map(|items| parse_inventory(items));
                    boop.inventory =
                        Rows { load: Load::Ready, items: items.unwrap_or_default() };
                }
                Err(error) => {
                    boop.inventory = Rows { load: Load::Failed(error), items: Vec::new() };
                }
            }
        },
    );
}

pub(super) fn send(s: &mut State) {
    let Some(boop) = s.features.invites.boop.as_mut() else { return };
    if boop.sending {
        return;
    }
    boop.sending = true;
    boop.error.clear();
    let (generation, user_id, reply_to) =
        (boop.generation, boop.user_id.clone(), boop.reply_to.clone());
    let choice = boop.choice.clone();
    let owner = OwnerId::new(s.store.me());
    let endpoint =
        s.store.session.as_ref().map(|session| session.endpoint.clone()).unwrap_or_default();
    let (emoji_id, inventory_item_id) =
        choice.as_ref().map(Choice::send_params).unwrap_or_default();
    s.backend.call(
        "app__vrchat_boop_send",
        move |host| async move {
            match reply_to {
                Some(target) => {
                    let outcome = host
                        .social()
                        .send_boop_reply_notification(NotificationBoopReplyInput {
                            owner_user_id: owner,
                            endpoint,
                            target,
                            emoji_id,
                            inventory_item_id,
                        })
                        .await
                        .map_err(|error| error.to_string())?;
                    host.refresh_tray_notification();
                    if outcome.status == NotificationActionStatus::RemoteFailed {
                        return Err(outcome
                            .remote_error
                            .unwrap_or_else(|| "Failed to send boop.".to_owned()));
                    }
                }
                None => {
                    let remote = host.vrchat_remote();
                    common::vrchat_json(
                        remote.boop(user_id, emoji_id, inventory_item_id).await,
                    )?;
                }
            }
            if let Some(choice) = choice {
                // A boop that went out must not be reported as failed over this.
                if let Err(error) = record_recent(&host, choice) {
                    tracing::warn!(%error, "could not remember the boop emoji");
                }
            }
            Ok::<_, String>(())
        },
        move |s, result, _tx| match result {
            Ok(()) => {
                crate::features::inbox::reload(s);
                if current(s, generation).is_some() {
                    s.features.invites.boop = None;
                }
                s.ui.toasts.success(i18n::display("common.friend_action.boop_sent"));
            }
            Err(error) => match current(s, generation) {
                Some(boop) => {
                    boop.sending = false;
                    boop.error = error;
                }
                None => s.ui.toasts.error(error),
            },
        },
    );
}
