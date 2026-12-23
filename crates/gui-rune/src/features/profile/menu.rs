//! The one or two things people come for as buttons, and the rest in "More".

use rune::{El, Tx, row};
use rune_kit::{Button, ButtonVariant, Kit, Menu, MenuEntry, MenuItem};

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
    if is_friend(s) {
        if join.is_none() {
            let label = marked(s, "dialog.user.actions.request_invite", "Request Invite");
            all.push(button(k, "request-invite", label, ButtonVariant::Contrast, |s, _| {
                actions::ask_request_invite(s);
            }));
        }
        let label = marked(s, "dialog.user.actions.invite", "Invite");
        all.push(button(k, "invite", label, ButtonVariant::Neutral, |s, _| {
            actions::ask_invite(s);
        }));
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
    all.push(more(s, k, layer));
    row().key("actions").w_full().flex_wrap().gap(6.0).items_center().children(all)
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
        }));
    }
    let fallback = field(&p.user, "fallbackAvatar").to_owned();
    if !fallback.is_empty() {
        entries.push(key("dialog.user.actions.show_fallback_avatar", move |s, tx| {
            crate::shell::inspect(s, crate::entitydialog::Kind::Avatar, &fallback, "", tx);
        }));
    }
    entries.push(key("dialog.user.actions.show_previous_instances", |s, tx| {
        let (id, name) = (s.features.profile.id.clone(), head::name(s));
        let kind = crate::entitydialog::Kind::User;
        crate::features::invites::previous_instances(s, kind, &id, &name, tx);
    }));
    let url = format!("https://vrchat.com/home/user/{}", p.id);
    let (id, name, open) = (p.id.clone(), head::name(s), url.clone());
    entries.extend([
        item(i18n::t("ui.profile.copy_name", "Copy display name"), move |s, tx| {
            actions::copy(s, tx, &name);
        }),
        item(i18n::t("ui.profile.copy_id", "Copy user ID"), move |s, tx| {
            actions::copy(s, tx, &id);
        }),
        item(i18n::t("ui.profile.copy_url", "Copy profile link"), move |s, tx| {
            actions::copy(s, tx, &url);
        }),
        item(i18n::t("ui.profile.open_web", "Open on the web"), move |s, tx| {
            actions::open_link(s, tx, &open);
        }),
    ]);
    entries
}

/// A row that opens `entries` beside it, so the whole menu fits a small window.
fn submenu(s: &State, name: &'static str, label: String, entries: Vec<MenuItem>) -> MenuItem {
    let entries = entries.into_iter().map(MenuEntry::item).collect();
    MenuItem::new(label)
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
    let trigger = Button::new(i18n::display("accessibility.more"))
        .variant(ButtonVariant::Ghost)
        .icon(&icons::ELLIPSIS)
        .on_press(|s: &mut State| {
            s.features.profile.submenu = None;
            s.ui.toggle(MENU);
        })
        .build(k)
        .key("more-button");
    let mut menu = Menu::new(MENU)
        .trigger(trigger)
        .open(s.ui.is_open(MENU))
        .on_close(|s: &mut State| {
            s.features.profile.submenu = None;
            s.ui.open = None;
        });

    menu = menu
        .item(key("common.actions.refresh", refresh))
        .item(key("dialog.user.actions.edit_note_memo", |s, _| dialogs::open_memo(s)));
    if !me {
        menu = menu.item(item(i18n::t("ui.profile.ask_assistant", "Ask the assistant"), |s, tx| {
            let (id, name) = (s.features.profile.id.clone(), head::name(s));
            let kind = crate::entitydialog::Kind::User;
            crate::features::assistant::ask_about(s, kind, &id, &name, tx);
        }));
    }
    if friend {
        menu = menu.item(item(i18n::t("ui.profile.favorite", "Add to favorites…"), |s, tx| {
            let (id, name) = (s.features.profile.id.clone(), head::name(s));
            crate::features::favorites::edit(s, crate::favorites::Kind::Friend, &id, &name, tx);
        }));
    }
    let entries = elsewhere(s);
    let label = i18n::t("ui.profile.show_or_copy", "Show or copy");
    menu = menu.item(submenu(s, "show", label, entries));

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
    let groups = vec![
        key("dialog.user.actions.invite_to_group", |s, _| dialogs::open_group_invite(s)),
        key("dialog.user.actions.group_moderation", |s, _| dialogs::open_group_moderation(s)),
    ];
    let label = i18n::t("ui.profile.groups", "Groups");
    menu = menu.separator().item(submenu(s, "groups", label, groups));
    let moderating = moderation::Kind::offered(&p.mods, moderation::is_moderator(&p.user))
        .into_iter()
        .map(|kind| item(kind.label(&p.mods), move |s, tx| moderation::ask(s, kind, tx)))
        .collect();
    let label = i18n::display("dialog.user.actions.moderation_actions");
    menu = menu.item(submenu(s, "moderation", label, moderating)).separator();
    if friend {
        menu = menu.item(
            key("dialog.user.actions.unfriend", |s, _| actions::ask_unfriend(s)).danger(true),
        );
    }
    menu.item(key("dialog.user.actions.report_user", |s, _| dialogs::open_report(s)).danger(true))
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
