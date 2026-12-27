//! Block, mute, avatar visibility and the other things done about someone.

use rune::Tx;
use serde_json::{Value, json};

use super::head;
use super::host::{change, input, json as to_json, say};
use super::model::{Mods, flag};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;
use crate::ui::Confirm;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Block,
    Mute,
    HideAvatar,
    ShowAvatar,
    ResetAvatar,
    InteractOff,
    MuteChat,
}

/// VRChat staff cannot be blocked or muted.
pub(super) fn is_moderator(user: &Value) -> bool {
    super::model::Trust::of(user).moderator || flag(user, "$isModerator")
}

impl Kind {
    pub(super) fn offered(mods: &Mods, moderator: bool) -> Vec<Self> {
        let mut kinds = Vec::new();
        if !moderator || mods.block {
            kinds.push(Self::Block);
        }
        if !moderator || mods.mute {
            kinds.push(Self::Mute);
        }
        if mods.hide_avatar || mods.show_avatar {
            kinds.push(Self::ResetAvatar);
        } else {
            kinds.extend([Self::HideAvatar, Self::ShowAvatar]);
        }
        kinds.extend([Self::InteractOff, Self::MuteChat]);
        kinds
    }

    /// Whether choosing it turns the thing on.
    fn enabling(self, mods: &Mods) -> bool {
        match self {
            Self::Block => !mods.block,
            Self::Mute => !mods.mute,
            Self::InteractOff => !mods.interact_off,
            Self::MuteChat => !mods.mute_chat,
            Self::HideAvatar | Self::ShowAvatar => true,
            Self::ResetAvatar => false,
        }
    }

    pub(super) fn label(self, mods: &Mods) -> String {
        let on = self.enabling(mods);
        i18n::display(match (self, on) {
            (Self::Block, true) => "dialog.user.actions.moderation_block",
            (Self::Block, false) => "dialog.user.actions.moderation_unblock",
            (Self::Mute, true) => "dialog.user.actions.moderation_mute",
            (Self::Mute, false) => "dialog.user.actions.moderation_unmute",
            (Self::HideAvatar, _) => "dialog.user.actions.moderation_hide_avatar",
            (Self::ShowAvatar, _) => "dialog.user.actions.moderation_show_avatar",
            (Self::ResetAvatar, _) => "dialog.user.actions.reset_avatar_visibility",
            (Self::InteractOff, true) => "dialog.user.actions.moderation_disable_avatar_interaction",
            (Self::InteractOff, false) => "dialog.user.actions.moderation_enable_avatar_interaction",
            (Self::MuteChat, true) => "dialog.user.actions.moderation_disable_chatbox",
            (Self::MuteChat, false) => "dialog.user.actions.moderation_enable_chatbox",
        })
    }

    pub(super) fn icon(self, mods: &Mods) -> &'static rune::Icon {
        match (self, self.enabling(mods)) {
            (Self::Block, true) => &icons::BAN,
            (Self::Block, false) => &icons::USER_CHECK,
            (Self::Mute, true) => &icons::MIC_OFF,
            (Self::Mute, false) => &icons::MIC,
            (Self::HideAvatar, _) => &icons::EYE_OFF,
            (Self::ShowAvatar, _) => &icons::EYE,
            (Self::ResetAvatar, _) => &icons::ROTATE_CCW,
            (Self::InteractOff, _) => &icons::HAND,
            (Self::MuteChat, _) => &icons::MESSAGE_CIRCLE,
        }
    }

    /// The name the moderation list knows it by.
    fn sync_name(self) -> Option<&'static str> {
        match self {
            Self::Block => Some("block"),
            Self::Mute => Some("mute"),
            Self::InteractOff => Some("interactOff"),
            Self::MuteChat => Some("muteChat"),
            _ => None,
        }
    }
}

/// Asks first for what changes how you meet; avatar visibility is immediate.
pub(super) fn ask(s: &mut State, kind: Kind, tx: &mut Tx) {
    let Some(name) = kind.sync_name() else {
        set_avatar(s, kind, tx);
        return;
    };
    let mods = &s.features.profile.mods;
    let (enabled, label) = (kind.enabling(mods), kind.label(mods));
    let id = s.features.profile.id.clone();
    let consequence = format!(
        "dialog.user.consequence.{name}_{}",
        if enabled { "on" } else { "off" }
    );
    let detail = i18n::display_with(&consequence, &[("name", &head::name(s))]);
    let mut confirm = Confirm::new(label.clone(), detail, label.clone(), move |s, _tx| {
        if s.features.profile.id == id {
            apply(s, kind, enabled, label.clone());
        }
    });
    if enabled {
        confirm = confirm.danger();
    }
    s.ui.confirm = Some(confirm);
}

fn set(mods: &mut Mods, kind: Kind, on: bool) {
    match kind {
        Kind::Block => mods.block = on,
        Kind::Mute => mods.mute = on,
        Kind::InteractOff => mods.interact_off = on,
        Kind::MuteChat => mods.mute_chat = on,
        _ => {}
    }
}

fn apply(s: &mut State, kind: Kind, enabled: bool, label: String) {
    let Some(name) = kind.sync_name() else { return };
    let (id, shown) = (s.features.profile.id.clone(), head::name(s));
    let done = i18n::display_with("dialog.user.dynamic.value_request_sent", &[("value", &label)]);
    change(
        s,
        "app__moderation_sync_update",
        done,
        move |host| async move {
            let query = input(json!({
                "targetUserId": id, "targetDisplayName": shown,
                "type": name, "enabled": enabled,
            }))?;
            to_json(host.social().moderation_update(query).await)
        },
        move |s, out: Value, _tx| {
            let mods = &mut s.features.profile.mods;
            set(mods, kind, enabled);
            // Block and mute are saved together; the answer knows both.
            if let Some(local) = out.get("local").filter(|local| local.is_object()) {
                (mods.block, mods.mute) = (flag(local, "block"), flag(local, "mute"));
            }
        },
    );
}

/// Hide or show their avatar, in the game's own moderation file.
fn set_avatar(s: &mut State, kind: Kind, _tx: &mut Tx) {
    let value = match kind {
        Kind::HideAvatar => 4,
        Kind::ShowAvatar => 5,
        _ => 0,
    };
    let (id, mine) = (s.features.profile.id.clone(), s.store.me().to_owned());
    if mine.is_empty() {
        return;
    }
    let done = i18n::display_with(
        "dialog.user.dynamic.value_updated",
        &[("value", &kind.label(&s.features.profile.mods))],
    );
    change(
        s,
        "app__set_vrchat_user_moderation",
        done,
        move |_host| async move {
            let saved = vrcx_0_host_desktop::local_player_moderations::set_vrchat_user_moderation(
                &mine, &id, value,
            )
            .map_err(say)?;
            if saved {
                Ok(())
            } else {
                Err(i18n::display("dialog.user.toast.failed_to_update_avatar_moderation"))
            }
        },
        move |s, (), _tx| super::facts::clear_avatar_override(&mut s.features.profile.mods, value),
    );
}

