//! VRC+ cosmetics in the dock: the frame round a picture and the theme behind a
//! name, each with its own side panel switch. The art and its cache are the Now
//! page's.

use rune::{El, el};
use rune_kit::Kit;
use serde_json::Value;

use crate::features::now::decorations;
use crate::shell::config;
use crate::shell::slice;
use crate::state::State;
use crate::store::{Friend, Presence};
use crate::ui;

/// Whether frames and nameplates are switched on; both are unless turned off.
fn shown(s: &State) -> (bool, bool) {
    slice::read(s, |sh| {
        (
            config::flag(sh, "showSidebarAvatarFrame", true),
            config::flag(sh, "showSidebarNameplate", true),
        )
    })
}

/// Asks for what the friends and the signed-in user wear.
pub fn want(s: &mut State) {
    let (frame, plate) = shown(s);
    decorations::want_for(s, frame, plate);
    // The signed-in user is not on the roster.
    let Some(user) = s.store.session.as_ref().map(|it| it.user.clone()) else { return };
    for (slot, on) in [("iconFrame", frame), ("nameplateEffect", plate)] {
        let id = user.get(slot).and_then(Value::as_str).unwrap_or_default().trim().to_owned();
        if on && !id.is_empty() {
            fetch(s, id);
        }
    }
}

/// Asks for the art of one decoration, once.
pub(super) fn fetch(s: &mut State, id: String) {
    if s.features.now.decorations.templates.contains_key(&id) {
        return;
    }
    s.features.now.decorations.templates.insert(id.clone(), Value::Null);
    let template = id.clone();
    s.backend.call(
        "app__vrchat_media_inventory_template_get",
        move |host| async move {
            let response = host.vrchat_remote().inventory_template(template).await;
            let response = response.map_err(|error| error.to_string())?;
            if response.status >= 400 {
                return Err(format!("VRChat answered {}", response.status));
            }
            serde_json::from_str::<Value>(&response.data).map_err(|error| error.to_string())
        },
        move |s, result, _| match result {
            Ok(item) => {
                s.features.now.decorations.templates.insert(id, item);
            }
            Err(error) => tracing::warn!(%error, "no profile decoration"),
        },
    );
}

/// The picture and status dot, inside their frame if they wear one.
pub fn avatar(s: &State, k: &Kit, friend: &Friend, size: f32) -> El {
    let base = ui::avatar(s, k, friend, size);
    let frame = shown(s).0.then(|| decorations::frame(s, friend, size)).flatten();
    framed(k, friend, size, base, frame)
}

/// `base` in its frame, with the status dot again so the frame does not cover it.
fn framed(k: &Kit, friend: &Friend, size: f32, base: El, frame: Option<El>) -> El {
    let Some(frame) = frame else { return base };
    let framed = el().size(size, size).child(base).child(frame);
    framed.children((!matches!(friend.presence, Presence::Offline)).then(|| ui::status_dot(k, friend, size)))
}

/// The theme behind a row; it goes first among the row's children.
pub fn nameplate(s: &State, k: &Kit, friend: &Friend, radius: f32) -> Option<El> {
    shown(s).1.then(|| decorations::plate_on(s, friend, false, radius, k.c.bg_deep)).flatten()
}

/// The pointer's shade over a row with a theme. Under it, it would end where the picture starts.
pub(super) fn shade(k: &Kit, radius: f32) -> El {
    rune::el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(radius)
        .fill(rune::Color::TRANSPARENT)
        .group_fill(k.c.text_base.alpha(0.1))
}

/// What the person the card is about wears; they need not be a friend.
pub(super) fn want_worn(s: &mut State, user: &Value) {
    for slot in ["iconFrame", "nameplateEffect"] {
        let id = user.get(slot).and_then(Value::as_str).unwrap_or_default().trim().to_owned();
        if !id.is_empty() {
            fetch(s, id);
        }
    }
}

/// The card's picture, with its own frame switch.
pub(super) fn card_avatar(s: &State, k: &Kit, friend: &Friend, size: f32) -> El {
    let base = ui::avatar(s, k, friend, size);
    let on = slice::read(s, |sh| config::flag(sh, "showHoverCardAvatarFrame", true));
    framed(k, friend, size, base, on.then(|| decorations::frame(s, friend, size)).flatten())
}

/// The theme behind the card's name, off unless asked for.
pub(super) fn card_nameplate(s: &State, friend: &Friend) -> Option<El> {
    let on = slice::read(s, |sh| config::flag(sh, "showHoverCardNameplate", false));
    on.then(|| decorations::plate(s, friend, true, 8.0)).flatten()
}
