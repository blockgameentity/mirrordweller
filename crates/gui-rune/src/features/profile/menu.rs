//! The one or two things people come for as buttons, and the rest in "More".

use rune::{El, Tx};
use rune_kit::{Button, ButtonVariant, Kit, Menu, MenuEntry, MenuItem};

use super::actions::{self, Request};
use super::load::{is_friend, is_me, location, refresh};
use super::model::{flag, text as field};
use super::{dialogs, head, moderation};
use crate::i18n;
use crate::location::is_real_instance;
use crate::state::State;
use crate::ui::{icon_button, icons};

fn button(
    k: &Kit,
    key: &str,
    label: String,
    variant: ButtonVariant,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Button::new(label).variant(variant).on_press_tx(press).build(k).key(key.to_owned())
}

/// Whether they are in the game, which is where a request for an invite arrives.
fn reachable(s: &State) -> bool {
    let friend = s.store.roster.friends.get(&s.features.profile.id);
    friend.is_some_and(|friend| matches!(friend.presence, crate::store::Presence::InGame(_)))
}

fn can_boop(s: &State) -> bool {
    s.store.session.as_ref().is_some_and(|me| flag(&me.user, "isBoopingEnabled"))
}

/// Where they can be joined right now, if anywhere.
pub(super) fn joinable(s: &State) -> Option<String> {
    let here = location(s);
    (!is_me(s) && is_real_instance(&here)).then_some(here)
}

/// The main action comes first and is the only bright one: Join whenever they
/// can be joined. A request they sent is answered in the banner above.
pub(super) fn buttons(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let mut all: Vec<El> = Vec::new();
    let join = joinable(s);
    let variant = |main: bool| if main { ButtonVariant::Contrast } else { ButtonVariant::Neutral };
    if is_me(s) {
        let edit = i18n::display("dialog.user.actions.edit_profile");
        all.push(button(k, "edit-profile", edit, ButtonVariant::Contrast, |s, _| {
            s.ui.open = Some("selfprofile".into());
        }));
        let edit = i18n::display("dialog.user.actions.edit_status");
        all.push(button(k, "edit-status", edit, ButtonVariant::Neutral, |s, _| {
            s.ui.open = Some("status".into());
        }));
    }
    if let Some(here) = join.clone() {
        let label = i18n::display("component.instance_action_bar.join");
        all.push(button(k, "join", label, ButtonVariant::Contrast, move |s, tx| {
            crate::features::invites::launch(s, &here, tx);
        }));
    }
    let here = crate::shell::invite_location(s).is_some();
    if is_friend(s) {
        if join.is_none() && reachable(s) {
            let label = marked(s, "dialog.user.actions.request_invite", "Request Invite");
            all.push(button(k, "request-invite", label, ButtonVariant::Contrast, |s, _| {
                actions::ask_request_invite(s);
            }));
        }
        if here {
            let label = marked(s, "dialog.user.actions.invite", "Invite");
            all.push(button(k, "invite", label, ButtonVariant::Neutral, |s, _| {
                actions::ask_invite(s);
            }));
        }
        // Nothing to invite anyone to or from: a boop always arrives.
        if all.is_empty() && can_boop(s) {
            let label = i18n::display("dialog.user.actions.send_boop");
            all.push(button(k, "boop", label, ButtonVariant::Neutral, |s, tx| {
                let (id, name) = (s.features.profile.id.clone(), head::name(s));
                crate::features::invites::boop(s, &id, &name, tx);
            }));
        }
    } else if !is_me(s) {
        let request = actions::request_state(&s.features.profile.user);
        if !request.incoming {
            let (action, main) = if request.outgoing {
                (Request::Cancel, false)
            } else {
                (Request::Send, join.is_none())
            };
            let label = if action == Request::Send {
                sent_mark(s, action.label(), actions::SENT_REQUEST)
            } else {
                action.label()
            };
            all.push(button(k, "friend", label, variant(main), move |s, _| {
                actions::ask_friend_request(s, action);
            }));
        }
    }
    crate::ui::action_bar("actions", all, vec![more(s, k, layer)])
}

fn item(label: String, act: impl Fn(&mut State, &mut Tx) + 'static) -> MenuItem {
    MenuItem::new(label).on_select_tx(move |s: &mut State, tx| {
        s.ui.open = None;
        act(s, tx);
    })
}

/// What leads away from this profile: related things to show, and links to copy.
fn elsewhere(s: &State) -> Vec<MenuItem> {
    let p = &s.features.profile;
    let mut entries = Vec::new();
    if !field(&p.user, "currentAvatar").is_empty() {
        entries.push(key("dialog.user.actions.show_avatar_author", |s, _| {
            actions::show_avatar_author(s);
        }).icon(&icons::USER));
    }
    let fallback = field(&p.user, "fallbackAvatar").to_owned();
    if !fallback.is_empty() {
        entries.push(key("dialog.user.actions.show_fallback_avatar", move |s, tx| {
            crate::shell::inspect(s, crate::entitydialog::Kind::Avatar, &fallback, "", tx);
        }).icon(&icons::SHIELD_CHECK));
    }
    entries.push(key("dialog.user.actions.show_previous_instances", |s, tx| {
        let (id, name) = (s.features.profile.id.clone(), head::name(s));
        let kind = crate::entitydialog::Kind::User;
        crate::features::invites::previous_instances(s, kind, &id, &name, tx);
    }).icon(&icons::HISTORY));
    let url = format!("https://vrchat.com/home/user/{}", p.id);
    let (id, name, open) = (p.id.clone(), head::name(s), url.clone());
    entries.extend([
        key("message.external_link.copy_link", move |s, tx| {
            actions::copy(s, tx, &url);
        }).icon(&icons::LINK),
        key("common.actions.view_on_website", move |s, tx| {
            actions::open_link(s, tx, &open);
        }).icon(&icons::EXTERNAL_LINK),
        key("dialog.user.info.copy_display_name", move |s, tx| {
            actions::copy(s, tx, &name);
        }).icon(&icons::COPY),
        key("dialog.user.info.copy_id", move |s, tx| {
            actions::copy(s, tx, &id);
        }).icon(&icons::COPY),
    ]);
    entries
}

/// A row that opens `entries` beside it, so the whole menu fits a small window.
fn submenu(
    s: &State,
    name: &'static str,
    icon: &'static rune::Icon,
    label: String,
    entries: Vec<MenuItem>,
) -> MenuItem {
    let entries = entries.into_iter().map(MenuEntry::item).collect();
    MenuItem::new(label)
        .icon(icon)
        .key(format!("more-{name}"))
        .submenu(entries, s.features.profile.submenu == Some(name))
        .on_submenu(move |s: &mut State, on| {
            let open = &mut s.features.profile.submenu;
            if on {
                *open = Some(name);
            } else if *open == Some(name) {
                *open = None;
            }
        })
}

fn key(name: &str, act: impl Fn(&mut State, &mut Tx) + 'static) -> MenuItem {
    item(i18n::display(name), act)
}

fn more(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    const MENU: &str = "profile-more";
    let p = &s.features.profile;
    let (me, friend) = (is_me(s), is_friend(s));
    let label = i18n::display("accessibility.more");
    let trigger = icon_button(k, "more-button", &icons::ELLIPSIS, &label, false, |s, _| {
        s.features.profile.submenu = None;
        s.ui.toggle(MENU);
    });
    let mut menu = Menu::new(MENU)
        .trigger(trigger)
        .open(s.ui.is_open(MENU))
        .on_close(|s: &mut State| {
            s.features.profile.submenu = None;
            s.ui.open = None;
        });

    menu = menu
        .item(key("common.actions.refresh", refresh).icon(&icons::REFRESH_CW))
        .item(key("dialog.user.actions.edit_note_memo", |s, _| dialogs::open_memo(s)).icon(&icons::PENCIL));
    if friend {
        menu = menu.item(item(i18n::t("ui.profile.favorite", "Add to favorites…"), |s, tx| {
            let (id, name) = (s.features.profile.id.clone(), head::name(s));
            crate::features::favorites::edit(s, crate::favorites::Kind::Friend, &id, &name, tx);
        }).icon(&icons::STAR));
    }
    let entries = elsewhere(s);
    let label = i18n::t("ui.profile.show_or_copy", "Show or copy");
    menu = menu.item(submenu(s, "show", &icons::LINK, label, entries));

    if me {
        return menu.build(k, layer);
    }
    menu = menu.separator();
    let request = actions::request_state(&p.user);
    if !friend && request.incoming {
        menu = menu.item(item(Request::Accept.label(), |s, _| {
            actions::ask_friend_request(s, Request::Accept);
        }).icon(&icons::USER_CHECK));
    }
    if friend {
        let id = p.id.clone();
        let name = head::name(s);
        let here = crate::shell::invite_location(s).is_some();
        let reach = reachable(s);
        let (i2, n2) = (id.clone(), name.clone());
        let (i3, n3) = (id.clone(), name.clone());
        menu = menu
            .item(item(marked(s, "dialog.user.actions.invite", "Invite"), |s, _| {
                actions::ask_invite(s);
            }).icon(&icons::SEND).disabled(!here))
            .item(item(marked(s, "dialog.invite_message.header", "Invite Message"), move |s, tx| {
                crate::features::invites::invite_with_message(s, &id, &name, tx);
            }).icon(&icons::MESSAGE_CIRCLE).disabled(!here))
            .item(item(marked(s, "dialog.user.actions.request_invite", "Request Invite"), |s, _| {
                actions::ask_request_invite(s);
            }).icon(&icons::MAIL).disabled(!reach))
            .item(item(
                marked(s, "dialog.invite_request_message.header", "Request Invite Message"),
                move |s, tx| {
                    crate::features::invites::request_invite(s, &i2, &n2, true, tx);
                },
            ).icon(&icons::MESSAGE_SQUARE_TEXT).disabled(!reach));
        if can_boop(s) {
            menu = menu.item(key("dialog.user.actions.send_boop", move |s, tx| {
                crate::features::invites::boop(s, &i3, &n3, tx);
            }).icon(&icons::HAND));
        }
    }
    let groups = vec![
        key("dialog.user.actions.invite_to_group", |s, _| dialogs::open_group_invite(s)).icon(&icons::USER_PLUS),
        key("dialog.user.actions.group_moderation", |s, _| dialogs::open_group_moderation(s)).icon(&icons::SHIELD),
    ];
    let label = i18n::t("ui.profile.groups", "Groups");
    menu = menu.separator().item(submenu(s, "groups", &icons::BOXES, label, groups));
    let moderating = moderation::Kind::offered(&p.mods, moderation::is_moderator(&p.user))
        .into_iter()
        .map(|kind| item(kind.label(&p.mods), move |s, tx| moderation::ask(s, kind, tx)).icon(kind.icon(&p.mods)))
        .collect();
    let label = i18n::display("dialog.user.actions.moderation_actions");
    menu = menu.item(submenu(s, "moderation", &icons::SHIELD, label, moderating)).separator();
    if friend {
        menu = menu.item(
            key("dialog.user.actions.unfriend", |s, _| actions::ask_unfriend(s)).icon(&icons::USER_MINUS).danger(true),
        );
    }
    menu.item(key("dialog.user.actions.report_user", |s, _| dialogs::open_report(s)).icon(&icons::FLAG).danger(true))
        .build(k, layer)
}


/// `label`, marked when `action` was aimed at them a short while ago.
fn sent_mark(s: &State, label: String, action: &str) -> String {
    let key = format!("{}:{}:{action}", s.store.me(), s.features.profile.id);
    if s.features.profile.prefs.recent.contains(&key) {
        format!("{label} · {}", i18n::t("ui.profile.sent_recently", "sent recently"))
    } else {
        label
    }
}

fn marked(s: &State, name: &str, action: &str) -> String {
    sent_mark(s, i18n::display(name), action)
}
