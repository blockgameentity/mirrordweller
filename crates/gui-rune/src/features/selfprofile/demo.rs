//! A made-up account for snapshots and tests.

use serde_json::{Value, json};

use super::model::Preset;
use super::state::{Listing, Tab};
use super::{editor, status};
use crate::state::State;
use crate::store::Load;

fn user(id: &str) -> Value {
    json!({
        "id": id,
        "displayName": "Aster Vale",
        "iconFrame": "demo-frame",
        "nameplateEffect": "demo-plate",
        "status": "ask me",
        "statusDescription": "building a world, ping me",
        "statusHistory": ["building a world, ping me", "music night", "afk, snacks", "photo walk"],
        "tags": ["system_supporter", "language_eng", "language_jpn"],
        "bio": "I make cosy worlds and take too many pictures.\nDrawing streams on Fridays.",
        "bioLinks": ["https://example.com/aster", "https://example.org/gallery"],
        "pronouns": "they/them",
        "allowAvatarCopying": false,
        "isBoopingEnabled": true,
        "hasSharedConnectionsOptOut": false,
        "hasDiscordFriendsOptOut": true,
        "contentFilters": ["content_gore"],
        "homeLocation": "wrld_00000000-0000-4000-8000-000000000003",
        "bannerType": "color",
        "bannerColor": "3b6ea5",
        "backgroundType": "texture",
        "backgroundTextureId": "bokeh",
        "badges": [
            { "badgeId": "bdg_1", "badgeName": "Supporter", "badgeDescription": "Holds VRC+.",
              "assignedAt": "2025-02-11T10:00:00Z", "showcased": true, "hidden": false },
            { "badgeId": "bdg_2", "badgeName": "World Jam 2025",
              "badgeDescription": "Entered a world into the spring jam and saw it through to the end.",
              "showcased": false, "hidden": true },
        ],
    })
}

fn listing(rows: Vec<Value>) -> Listing {
    Listing { load: Load::Ready, rows }
}

fn files(tag: &str, count: usize) -> Vec<Value> {
    (0..count)
        .map(|n| {
            let tags = if n == 0 { vec![tag, "cameraIcon"] } else { vec![tag] };
            json!({ "id": format!("file_{tag}-{n}"), "tags": tags, "versions": [] })
        })
        .collect()
}

fn decoration(n: usize, slot: &str, name: &str, on: bool) -> Value {
    json!({
        "id": format!("inv_{n}"), "name": name, "itemType": slot,
        "equipSlot": if on { slot } else { "" }, "equipSlots": [slot], "flags": ["equippable"],
    })
}

/// Fills the two dialogs' state.
pub fn demo(s: &mut State) {
    let id = s.store.me().to_owned();
    if let Some(session) = s.store.session.as_mut() {
        session.user = user(&id);
    }
    let me = &mut s.features.selfprofile;
    me.account = id;
    me.load = Load::Ready;
    me.appearance = json!({});
    me.presets = vec![
        Preset { status: "join me".into(), text: Some("come hang out".into()) },
        Preset { status: "busy".into(), text: Some("recording".into()) },
        Preset { status: "active".into(), text: None },
    ];
    let editor = &mut me.editor;
    editor.icons = listing(files("icon", 5));
    editor.banners = listing(files("gallery", 4));
    editor.items = listing(vec![
        decoration(1, "iconFrame", "Sakura Ring", true),
        decoration(2, "iconFrame", "Circuit Halo", false),
        decoration(3, "profileEffect", "Falling Stars", false),
        decoration(4, "nameplateEffect", "Aurora", true),
    ]);
    editor.groups = listing(vec![
        json!({ "groupId": "grp_1", "name": "Night Owls Club" }),
        json!({ "groupId": "grp_2", "name": "World Builders Collective" }),
    ]);
    editor.represented = json!({ "groupId": "grp_2", "name": "World Builders Collective" });
    editor.standing = json!({ "standing": "good", "sanctions": [] });
    editor.standing_load = Load::Ready;
    editor.here = "wrld_00000000-0000-4000-8000-000000000001".into();
}

/// Opens one of the dialogs over the demo page, for the window's scenes:
/// `status`, or the profile editor on the tab named.
pub fn demo_dialog(s: &mut State, name: &str) {
    let tab = match name {
        "status" => {
            s.ui.open = Some(status::NAME.to_owned());
            return;
        }
        "pictures" => Tab::Pictures,
        "decorations" => Tab::Decorations,
        "background" => Tab::Background,
        "badges" => Tab::Badges,
        "settings" => Tab::Settings,
        "account" => Tab::Account,
        _ => Tab::Details,
    };
    s.ui.open = Some(editor::NAME.to_owned());
    s.features.selfprofile.editor.tab = tab;
}
