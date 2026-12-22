//! Choosing whom to invite to an instance.

use rune::{TextEdit, Tx};

use crate::state::State;
use crate::store::Presence;
use crate::ui::Confirm;
use crate::i18n;

use super::{common, send};

/// The open instance invite dialog.
#[derive(Debug, Clone, Default)]
pub(super) struct Dialog {
    pub generation: u64,
    pub location: String,
    /// VRChat's token for the instance, when the launch dialog knows it.
    pub short_name: String,
    pub world_name: String,
    pub selected: Vec<String>,
    pub query: TextEdit,
    pub sending: bool,
    /// Friends the game log has seen in the user's instance.
    pub here: Vec<String>,
}

pub(super) fn open(s: &mut State, location: String, tx: &mut Tx) {
    open_with(s, location, String::new(), String::new(), tx);
}

pub(super) fn open_with(
    s: &mut State,
    location: String,
    short_name: String,
    world_name: String,
    _tx: &mut Tx,
) {
    let generation = s.features.invites.next();
    let world_id = common::concrete(&location).map(|parsed| parsed.world_id).unwrap_or_default();
    let here = common::friends_here(s);
    let need_name = world_name.is_empty();
    s.features.invites.invite = Some(Dialog {
        generation,
        location,
        short_name,
        world_name,
        here,
        ..Dialog::default()
    });
    if need_name {
        s.backend.call(
            "world_get",
            move |host| async move {
                Ok::<_, String>(send::world_name(&host, &world_id).await)
            },
            move |s, result, _tx| {
                let dialog = s.features.invites.invite.as_mut();
                if let (Some(dialog), Ok(name)) = (dialog, result) {
                    if dialog.generation == generation {
                        dialog.world_name = name;
                    }
                }
            },
        );
    }
}

/// Who can be picked: oneself, then everyone online or on the website, by name.
pub(super) fn candidates(s: &State, query: &str) -> Vec<(String, String)> {
    let needle = query.trim().to_lowercase();
    let me = s.store.me();
    let mine = (!me.is_empty()).then(|| me.to_owned());
    let friends = s
        .store
        .roster
        .by_name()
        .into_iter()
        .filter(|friend| friend.presence != Presence::Offline)
        .map(|friend| friend.id.clone());
    mine.into_iter()
        .chain(friends)
        .map(|id| {
            let name = common::name_of(s, &id);
            (id, name)
        })
        .filter(|(id, name)| {
            needle.is_empty()
                || name.to_lowercase().contains(&needle)
                || id.to_lowercase().contains(&needle)
        })
        .collect()
}

/// The favourite groups with someone in the game, as `(label, friend ids)`.
pub(super) fn groups(s: &State) -> Vec<(String, Vec<String>)> {
    let favorites = &s.store.favorites;
    let remote = favorites.friend_groups.iter().map(|group| {
        let label = if group.display_name.is_empty() { &group.key } else { &group.display_name };
        let ids = favorites.friends_by_group.get(&group.key).cloned().unwrap_or_default();
        (label.clone(), ids)
    });
    let local = favorites.local_friends.iter().map(|(name, ids)| (name.clone(), ids.clone()));
    remote
        .chain(local)
        .map(|(label, ids)| {
            let online: Vec<String> = ids
                .into_iter()
                .filter(|id| {
                    s.store
                        .roster
                        .friends
                        .get(id)
                        .is_some_and(|friend| matches!(friend.presence, Presence::InGame(_)))
                })
                .collect();
            (label, online)
        })
        .filter(|(_, ids)| !ids.is_empty())
        .collect()
}

pub(super) fn add(s: &mut State, ids: &[String]) {
    if let Some(dialog) = s.features.invites.invite.as_mut() {
        for id in ids {
            if !dialog.selected.contains(id) {
                dialog.selected.push(id.clone());
            }
        }
    }
}

pub(super) fn toggle(s: &mut State, id: &str) {
    if let Some(dialog) = s.features.invites.invite.as_mut() {
        match dialog.selected.iter().position(|it| it == id) {
            Some(at) => {
                dialog.selected.remove(at);
            }
            None => dialog.selected.push(id.to_owned()),
        }
    }
}

/// Asks before sending.
pub(super) fn confirm(s: &mut State) {
    let Some(dialog) = s.features.invites.invite.as_ref() else { return };
    if dialog.selected.is_empty() {
        s.ui.toasts.error(i18n::display("dialog.invite.action.select_at_least_one_user_to_invite"));
        return;
    }
    let count = dialog.selected.len();
    let key = if count == 1 {
        "dialog.instance_invite.dynamic.send_invite_to_value_user"
    } else {
        "dialog.instance_invite.dynamic.send_invites_to_value_users"
    };
    s.ui.confirm = Some(Confirm::new(
        i18n::display("dialog.instance_invite.modal.send_invite"),
        i18n::display_with(key, &[("value", &count.to_string())]),
        i18n::display("dialog.instance_invite.modal.invite"),
        |s: &mut State, tx: &mut Tx| {
            let Some(dialog) = s.features.invites.invite.as_mut() else { return };
            dialog.sending = true;
            let dialog = dialog.clone();
            send::batch(
                s,
                dialog.location,
                dialog.short_name,
                dialog.world_name,
                dialog.selected,
                tx,
            );
        },
    ));
}

/// Closes the dialog that sent, or leaves selected only those still to invite.
pub(super) fn sent(s: &mut State, generation: Option<u64>, failed: Vec<String>) {
    let slot = &mut s.features.invites.invite;
    let Some(dialog) = slot.as_mut() else { return };
    if Some(dialog.generation) != generation || !dialog.sending {
        return;
    }
    if failed.is_empty() {
        *slot = None;
    } else {
        dialog.sending = false;
        dialog.selected.retain(|id| failed.contains(id));
    }
}

pub(super) fn stopped(s: &mut State, generation: Option<u64>) {
    if let Some(dialog) = s.features.invites.invite.as_mut() {
        if Some(dialog.generation) == generation {
            dialog.sending = false;
        }
    }
}
