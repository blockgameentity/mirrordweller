//! The one or two things people come for as buttons, and the rest in "More".

use rune::{El, Tx, row};
use rune_kit::{Button, ButtonVariant, Kit, Menu, MenuItem};

use super::actions::{self, Request};
use super::load::{is_friend, is_me, location, refresh};
use super::model::{flag, text as field};
use super::{dialogs, head, moderation};
use crate::i18n;
use crate::location::is_real_instance;
use crate::state::State;
use crate::ui::icons;

fn button(
    k: &Kit,
    key: &str,
    label: String,
    variant: ButtonVariant,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Button::new(label).variant(variant).on_press_tx(press).build(k).key(key.to_owned())
}

pub(super) fn buttons(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let mut all: Vec<El> = Vec::new();
    if is_me(s) {
        all.push(button(
            k,
            "edit-profile",
            i18n::display("dialog.user.actions.edit_profile"),
            ButtonVariant::Contrast,
            |s, _| s.ui.open = Some("selfprofile".into()),
        ));
        all.push(button(
            k,
            "edit-status",
            i18n::display("dialog.user.actions.edit_status"),
            ButtonVariant::Neutral,
            |s, _| s.ui.open = Some("status".into()),
        ));
    } else if is_friend(s) {
        let here = location(s);
        if is_real_instance(&here) {
            all.push(button(
                k,
                "join",
                i18n::t("ui.profile.join", "Join"),
                ButtonVariant::Contrast,
                move |s, tx| crate::features::invites::launch(s, &here, tx),
            ));
        } else {
            all.push(button(
                k,
                "request-invite",
                i18n::display("dialog.user.actions.request_invite"),
                ButtonVariant::Contrast,
                |s, _| actions::ask_request_invite(s),
            ));
        }
        all.push(button(
            k,
            "invite",
            i18n::display("dialog.user.actions.invite"),
            ButtonVariant::Neutral,
            |s, _| actions::ask_invite(s),
        ));
    } else {
        let request = actions::request_state(&s.features.profile.user);
        let (action, variant) = if request.incoming {
            (Request::Accept, ButtonVariant::Contrast)
        } else if request.outgoing {
            (Request::Cancel, ButtonVariant::Neutral)
        } else {
            (Request::Send, ButtonVariant::Contrast)
        };
        all.push(button(k, "friend", action.label(), variant, move |s, _| {
            actions::ask_friend_request(s, action);
        }));
        if request.incoming {
            all.push(button(
                k,
                "decline",
                Request::Decline.label(),
                ButtonVariant::Ghost,
                |s, _| actions::ask_friend_request(s, Request::Decline),
            ));
        }
    }
    all.push(more(s, k, layer));
    row().key("actions").w_full().flex_wrap().gap(6.0).items_center().children(all)
}

fn item(label: String, act: impl Fn(&mut State, &mut Tx) + 'static) -> MenuItem {
    MenuItem::new(label).on_select_tx(move |s: &mut State, tx| {
        s.ui.open = None;
        act(s, tx);
    })
}

fn key(name: &str, act: impl Fn(&mut State, &mut Tx) + 'static) -> MenuItem {
    item(i18n::display(name), act)
}

fn more(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    const MENU: &str = "profile-more";
    let p = &s.features.profile;
    let (me, friend) = (is_me(s), is_friend(s));
    let trigger = Button::new(i18n::t("ui.profile.more", "More"))
        .variant(ButtonVariant::Ghost)
        .icon(&icons::ELLIPSIS)
        .on_press(|s: &mut State| s.ui.toggle(MENU))
        .build(k)
        .key("more-button");
    let mut menu = Menu::new(MENU)
        .trigger(trigger)
        .open(s.ui.is_open(MENU))
        .on_close(|s: &mut State| s.ui.open = None);

    menu = menu
        .item(key("common.actions.refresh", |s, tx| refresh(s, tx)))
        .item(key("dialog.user.actions.edit_note_memo", |s, _| dialogs::open_memo(s)));
    if friend {
        menu = menu.item(item(i18n::t("ui.profile.favorite", "Add to favorites…"), |s, tx| {
            let (id, name) = (s.features.profile.id.clone(), head::name(s));
            crate::features::favorites::edit(s, crate::favorites::Kind::Friend, &id, &name, tx);
        }));
    }
    if !field(&p.user, "currentAvatar").is_empty() {
        menu = menu.item(key("dialog.user.actions.show_avatar_author", |s, _| {
            actions::show_avatar_author(s);
        }));
    }
    let fallback = field(&p.user, "fallbackAvatar").to_owned();
    if !fallback.is_empty() {
        menu = menu.item(key("dialog.user.actions.show_fallback_avatar", move |s, tx| {
            crate::shell::inspect(s, crate::entitydialog::Kind::Avatar, &fallback, "", tx);
        }));
    }
    menu = menu.item(key("dialog.user.actions.show_previous_instances", |s, tx| {
        let (id, name) = (s.features.profile.id.clone(), head::name(s));
        crate::features::invites::previous_instances(
            s,
            crate::entitydialog::Kind::User,
            &id,
            &name,
            tx,
        );
    }));

    let url = format!("https://vrchat.com/home/user/{}", p.id);
    let (id, name, open) = (p.id.clone(), head::name(s), url.clone());
    menu = menu
        .separator()
        .item(item(i18n::t("ui.profile.copy_name", "Copy display name"), move |s, tx| {
            actions::copy(s, tx, &name);
        }))
        .item(item(i18n::t("ui.profile.copy_id", "Copy user ID"), move |s, tx| {
            actions::copy(s, tx, &id);
        }))
        .item(item(i18n::t("ui.profile.copy_url", "Copy profile link"), move |s, tx| {
            actions::copy(s, tx, &url);
        }))
        .item(item(i18n::t("ui.profile.open_web", "Open on the web"), move |s, tx| {
            actions::open_link(s, tx, &open);
        }));

    if me {
        return menu.build(k, layer);
    }
    menu = menu.separator();
    let request = actions::request_state(&p.user);
    if !friend && request.incoming {
        menu = menu.item(item(Request::Accept.label(), |s, _| {
            actions::ask_friend_request(s, Request::Accept);
        }));
    }
    if friend {
        let id = p.id.clone();
        let name = head::name(s);
        let (i2, n2) = (id.clone(), name.clone());
        let (i3, n3) = (id.clone(), name.clone());
        menu = menu
            .item(item(marked(s, "dialog.user.actions.invite", "Invite"), |s, _| {
                actions::ask_invite(s);
            }))
            .item(item(marked(s, "dialog.invite_message.header", "Invite Message"), move |s, tx| {
                crate::features::invites::invite_with_message(s, &id, &name, tx);
            }))
            .item(item(marked(s, "dialog.user.actions.request_invite", "Request Invite"), |s, _| {
                actions::ask_request_invite(s);
            }))
            .item(item(
                marked(s, "dialog.invite_request_message.header", "Request Invite Message"),
                move |s, tx| {
                    crate::features::invites::request_invite(s, &i2, &n2, true, tx);
                },
            ));
        if s.store.session.as_ref().is_some_and(|me| flag(&me.user, "isBoopingEnabled")) {
            menu = menu.item(key("dialog.user.actions.send_boop", move |s, tx| {
                crate::features::invites::boop(s, &i3, &n3, tx);
            }));
        }
    }
    menu = menu
        .separator()
        .item(key("dialog.user.actions.invite_to_group", |s, _| dialogs::open_group_invite(s)))
        .item(key("dialog.user.actions.group_moderation", |s, _| {
            dialogs::open_group_moderation(s);
        }))
        .separator()
        .group_label(i18n::display("dialog.user.actions.moderation_actions"));
    for kind in moderation::Kind::offered(&p.mods, moderation::is_moderator(&p.user)) {
        menu = menu.item(item(kind.label(&p.mods), move |s, tx| moderation::ask(s, kind, tx)));
    }
    menu = menu.separator();
    if friend {
        menu = menu.item(
            key("dialog.user.actions.unfriend", |s, _| actions::ask_unfriend(s)).danger(true),
        );
    }
    menu.item(key("dialog.user.actions.report_user", |s, _| dialogs::open_report(s)).danger(true))
        .build(k, layer)
}


/// `name`, marked when `action` was aimed at them a short while ago.
fn marked(s: &State, name: &str, action: &str) -> String {
    let key = format!("{}:{}:{action}", s.store.me(), s.features.profile.id);
    let label = i18n::display(name);
    if s.features.profile.prefs.recent.contains(&key) {
        format!("{label} · {}", i18n::t("ui.profile.sent_recently", "sent recently"))
    } else {
        label
    }
}
