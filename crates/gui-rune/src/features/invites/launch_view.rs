//! The launch dialog's face.

use rune::{col, el, row, spacer, text, El, ScrollSpec, SurfaceFit, Tx};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, Menu, MenuItem, Spinner, TextInput};

use crate::i18n;
use crate::state::State;
use crate::ui::icons;
use crate::vrcxdeeplinks::{instance_deep_link, InstanceLink};

use super::launch::{self, Action, Details, Launch};
use super::launch_avatars;
use super::common;

const COPY: &str = "launch-copy";

fn copy(s: &mut State, tx: &mut Tx, label: &str, value: String) {
    s.ui.open = None;
    tx.copy(value);
    s.ui.toasts.success(i18n::display_with(
        "host.launch_dialog.dynamic.value_copied",
        &[("value", label)],
    ));
}

/// VRChat lets the user invite others only to some instances.
pub(super) fn may_invite(s: &State, location: &str) -> bool {
    common::can_invite(location, &common::current_location(s), s.store.me())
}

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(state) = &s.features.invites.launch else { return };
    // The invite dialog opened from here takes its place until it closes.
    if s.features.invites.invite.is_some() {
        return;
    }
    let details = state.details.clone().unwrap_or_default();
    let ready = state.details.is_some() && !details.location.is_empty();
    let parsed = common::concrete(&state.tag);
    let access = parsed
        .as_ref()
        .filter(|parsed| !parsed.access_type_name.is_empty())
        .map(|parsed| access_label(&parsed.access_type_name))
        .unwrap_or_default();
    let subtitle: Vec<&str> = [details.world_name.as_str(), access.as_str()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect();
    let subtitle = if subtitle.is_empty() {
        i18n::display("dialog.launch.subtitle_fallback")
    } else {
        subtitle.join(" · ")
    };
    let instance = parsed.map(|parsed| parsed.instance_name).unwrap_or_default();

    let busy = state.busy.is_some();
    let tile = |key: &str, label: &str, icon, action: Action, main: bool| {
        let pending = state.busy == Some(action);
        let button = Button::new(i18n::display(label))
            .variant(if main { ButtonVariant::Contrast } else { ButtonVariant::Neutral })
            .icon(icon)
            .disabled(!ready || busy)
            .on_press(move |s: &mut State| launch::act(s, action))
            .build(k)
            .key(key.to_owned());
        let mut column = col().grow(1.0).w(0.0).items_center().gap(4.0).child(button.w_full());
        if pending {
            column = column.child(Spinner::new().build(k));
        }
        if action == Action::InGame && !state.game_running {
            column = column.child(
                text(i18n::display("dialog.launch.tile.game_not_running"))
                    .font(k.ty.small)
                    .color(k.c.text_faint),
            );
        }
        column
    };
    let running = state.game_running;
    let tiles = row()
        .w_full()
        .gap(8.0)
        .items_start()
        .child(tile("launch-vr", "dialog.launch.tile.vr", &icons::BOX, Action::Vr, !running))
        .child(tile(
            "launch-desktop",
            "dialog.launch.tile.desktop",
            &icons::MONITOR,
            Action::Desktop,
            false,
        ))
        .child(tile(
            "launch-game",
            "dialog.launch.tile.in_game",
            &icons::GAMEPAD2,
            Action::InGame,
            running,
        ));

    let footer = footer(s, k, layer, state, &details, &subtitle, &instance);
    Dialog::new("launch", i18n::display("dialog.launch.header"))
        .open(true)
        .fit()
        .width(480.0)
        .description(subtitle.clone())
        .child(super::dialog_body(col().w_full().gap(10.0).child(tiles).child(avatars(s, k, state)).child(footer)))
        .on_close(|s: &mut State| s.features.invites.launch = None)
        .build(k, layer);
}

fn access_label(name: &str) -> String {
    let key = match name {
        "public" => "dialog.new_instance.access_type_public",
        "invite" => "dialog.new_instance.access_type_invite",
        "invite+" => "dialog.new_instance.access_type_invite_plus",
        "friends" => "dialog.new_instance.access_type_friend",
        "friends+" => "dialog.new_instance.access_type_friend_plus",
        "group" => "dialog.new_instance.access_type_group",
        "groupPublic" => "dialog.new_instance.group_access_type_public",
        "groupPlus" => "dialog.new_instance.group_access_type_plus",
        other => return other.to_owned(),
    };
    i18n::display(key)
}

#[allow(clippy::too_many_arguments)]
fn footer(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    state: &Launch,
    details: &Details,
    subtitle: &str,
    instance: &str,
) -> El {
    let ready = state.details.is_some() && !details.location.is_empty();
    let busy = state.busy.is_some();
    let link = common::concrete(&details.location).map(|parsed| {
        instance_deep_link(&InstanceLink {
            world_id: parsed.world_id,
            instance_id: parsed.instance_id,
            short_name: details.short_name.clone(),
            launch_token: Some(details.token.clone()).filter(|token| !token.is_empty()),
        })
    });
    let link = link.filter(|link| !link.is_empty());

    let mut menu = Menu::new(COPY)
        .trigger(
            Button::new(i18n::display("dialog.launch.more_copy_options"))
                .variant(ButtonVariant::Ghost)
                .icon(&icons::COPY)
                .disabled(!ready)
                .on_press(|s: &mut State| s.ui.toggle(COPY))
                .build(k)
                .key("launch-copy-button"),
        )
        .open(s.ui.is_open(COPY))
        .on_close(|s: &mut State| s.ui.open = None);
    let entries = [
        ("dialog.launch.copy.vrchat_link", &details.url),
        ("dialog.launch.short_url", &details.short_url),
        ("dialog.launch.copy.instance_id", &details.location),
    ];
    for (key, value) in entries {
        if value.is_empty() {
            continue;
        }
        let (label, value) = (i18n::display(key), value.clone());
        let item = i18n::display_with("accessibility.copy_value", &[("value", &label)]);
        menu = menu.item(MenuItem::new(item).on_select_tx(move |s: &mut State, tx| {
            copy(s, tx, &label, value.clone());
        }));
    }

    let mut bar = row().w_full().gap(4.0).items_center().flex_wrap();
    bar = bar
        .child(
            Button::new(i18n::display("dialog.launch.invite"))
                .variant(ButtonVariant::Ghost)
                .icon(&icons::USER_PLUS)
                .disabled(!ready || busy || !may_invite(s, &details.location))
                .on_press_tx(launch::invite_others)
                .build(k)
                .key("launch-invite"),
        )
        .child(
            Button::new(i18n::display("dialog.launch.label.self_invite"))
                .variant(ButtonVariant::Ghost)
                .icon(&icons::MAIL)
                .disabled(!ready || busy)
                .on_press(|s: &mut State| launch::act(s, Action::SelfInvite))
                .build(k)
                .key("launch-self-invite"),
        )
        .child(spacer());
    if let Some(link) = link {
        let share = i18n::display_with(
            "dialog.world.info.vrcx_share_text",
            &[("name", &format!("{subtitle} #{instance}")), ("url", &link)],
        );
        bar = bar.child(
            Button::new(i18n::display("dialog.launch.share"))
                .variant(ButtonVariant::Ghost)
                .icon(&icons::SHARE2)
                .help(i18n::display("dialog.launch.share_description"))
                .on_press_tx(move |s: &mut State, tx| {
                    let label = i18n::display("dialog.world.info.vrcx_url");
                    copy(s, tx, &label, share.clone());
                })
                .build(k)
                .key("launch-share"),
        );
    }
    bar.child(menu.build(k, layer))
}

fn avatars(s: &State, k: &Kit, state: &Launch) -> El {
    let chevron = if state.switching { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
    let head = row().w_full().child(
        Button::new(i18n::display("dialog.launch.avatar_switch.toggle"))
            .variant(ButtonVariant::Ghost)
            .icon(chevron)
            .help(i18n::display("dialog.launch.avatar_switch.hint"))
            .on_press(launch_avatars::toggle_avatars)
            .build(k)
            .key("launch-avatars"),
    );
    let mut block = col().w_full().gap(6.0).child(head);
    if !state.switching {
        return block;
    }
    let needle = state.avatar_query.text.trim().to_lowercase();
    let shown: Vec<_> = state
        .avatars
        .iter()
        .filter(|avatar| needle.is_empty() || avatar.name.to_lowercase().contains(&needle))
        .cloned()
        .collect();
    block = block.child(
        TextInput::new(&state.avatar_query)
            .label(i18n::display("dialog.launch.avatar_switch.search_placeholder"))
            .placeholder(i18n::display("dialog.launch.avatar_switch.search_placeholder"))
            .leading_icon(&icons::SEARCH)
            .on_edit(|s: &mut State| match s.features.invites.launch.as_mut() {
                Some(launch) => &mut launch.avatar_query,
                None => &mut s.side_panel_filter,
            })
            .build(k)
            .key("launch-avatar-search"),
    );
    if shown.is_empty() {
        let message = if state.avatars_loading {
            col().w_full().h(48.0).center().child(Spinner::new().build(k))
        } else {
            col().w_full().h(48.0).center().child(
                text(i18n::display("common.no_matching_records"))
                    .font(k.ty.ui)
                    .color(k.c.text_muted),
            )
        };
        return block.child(message);
    }
    let mut list = col().w_full();
    let mut group = "";
    for avatar in shown {
        if avatar.group != group {
            group = avatar.group;
            list = list.child(
                text(i18n::display(group)).font(k.ty.small_medium).color(k.c.text_faint).padding(6.0),
            );
        }
        let chosen = state.avatar == avatar.id;
        let face = match s.ui.images.get(&s.backend, &avatar.thumbnail, 28.0) {
            Some(pixels) => el().size(28.0, 28.0).radius(6.0).pixels_fit(&pixels, SurfaceFit::Fill),
            None => el().size(28.0, 28.0).radius(6.0).fill(k.c.surface_raised),
        };
        let id = avatar.id.clone();
        let mut line = row()
            .key(format!("launch-avatar-{}", avatar.id))
            .role("button")
            .label(avatar.name.clone())
            .checked(chosen)
            .w_full()
            .h(36.0)
            .px(6.0)
            .gap(8.0)
            .items_center()
            .radius(6.0)
            .hover_fill(k.c.hover)
            .on_press(move |s: &mut State| {
                if let Some(launch) = s.features.invites.launch.as_mut() {
                    launch.avatar = id.clone();
                }
            })
            .child(face)
            .child(text(avatar.name).font(k.ty.ui).color(k.c.text_base).grow(1.0).w(0.0).truncate());
        if chosen {
            line = line.child(rune::icon(&icons::CHECK, 16.0).color(k.c.icon_base));
        }
        list = list.child(line);
    }
    block.child(
        col().key("launch-avatar-list").w_full().max_h(200.0).scroll(ScrollSpec::default()).child(list),
    )
}

