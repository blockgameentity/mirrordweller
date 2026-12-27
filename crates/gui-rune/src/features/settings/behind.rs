//! Rows that mean nothing until another one is switched on: they are left out until then, and
//! the search leads to the one that brings them.

use super::control::{Control, control};
use crate::settingsmanifest::{self, Entry};
use crate::state::State;

/// Cards that say in their first row when anything is shown or spoken at all.
const MOMENTS: [(&str, &str, &str); 3] = [
    ("notifications.desktop", "notifications.desktop.when-to-display", "desktopToast"),
    ("notifications.tts", "notifications.tts.when-to-play", "notificationTTS"),
    ("vr.notifications", "vr.notifications.when-to-display", "overlayToast"),
];

const HIDDEN_FRIENDS: &str = "social.hidden-feed.users";
const WEBHOOK: &str = "notifications.webhook.enabled";

/// The row that has to be set before `entry` does anything, when it is not.
#[must_use]
pub fn behind(s: &State, entry: &Entry) -> Option<&'static str> {
    let prefs = &s.features.settings.prefs;
    let never = MOMENTS
        .into_iter()
        .find(|(card, first, key)| entry.card_id == *card && entry.id != *first && prefs.str(key) == "Never");
    if let Some((_, first, _)) = never {
        // Without a voice this row says why it cannot speak.
        let explains = entry.id == "notifications.tts.voice" && s.features.settings.custom.notify.mute;
        return (!explains).then_some(first);
    }
    match entry.id {
        // Failed sign-ins are posted without the rest.
        "notifications.webhook.url"
        | "notifications.webhook.format"
        | "notifications.webhook.fields"
        | "notifications.webhook.send-test"
        | "notifications.webhook.delivery-status"
            if !prefs.bool("webhookEnabled") && !prefs.bool("webhookAuthEventsEnabled") =>
        {
            return Some(WEBHOOK);
        }
        "social.hidden-feed.hide-all" | "social.hidden-feed.hide-notifications"
            if matches!(prefs.str("feedHiddenUsers").trim(), "" | "[]") =>
        {
            return Some(HIDDEN_FRIENDS);
        }
        _ => {}
    }
    // The farthest one: those between are not on the page either.
    settingsmanifest::ancestors(entry)
        .into_iter()
        .rfind(|parent| match control(parent.id) {
            Control::Switch { key, inverted } => prefs.bool(key) == inverted,
            _ => false,
        })
        .map(|parent| parent.id)
}
