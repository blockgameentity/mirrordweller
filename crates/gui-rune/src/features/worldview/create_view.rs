//! The new-instance dialog.

use rune::{El, ScrollSpec, col, row, spacer};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, Menu, MenuItem};
use vrcx_0_application::game::InstanceLaunchMode;

use super::create::{self, change};
use super::create_fields::{about, check, group, name, place};
use super::create_model::Form;
use super::widgets::{caption, input, note, select};

use crate::i18n;
use crate::state::State;
use crate::ui::icons;

pub(super) fn word(key: &str) -> String {
    i18n::display(&format!("dialog.new_instance.{key}"))
}

/// The form, for text boxes: they are only drawn while there is one.
pub(super) fn form(s: &mut State) -> &mut Form {
    s.features.worldview.create.get_or_insert_with(Form::default)
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(draft) = s.features.worldview.create.as_ref() else {
        return;
    };
    let title = if draft.self_invite {
        i18n::display(if s.store.connection.game_running {
            "dialog.world.actions.new_instance_and_open_ingame"
        } else {
            "dialog.world.actions.new_instance_and_self_invite"
        })
    } else {
        word("header")
    };
    let mut body = col().key("world-create-form").w_full().gap(10.0);
    let tabs = [(false, "normal"), (true, "legacy")].into_iter().map(|(legacy, key)| {
        crate::ui::chip(k, &format!("create-{key}"), &word(key), draft.legacy == legacy, move |s, _| {
            form(s).legacy = legacy;
        })
    });
    body = body.child(row().gap(4.0).children(tabs));
    if !draft.ready {
        body = body.child(rune_kit::Spinner::new().build(k).key("create-wait"));
    } else if draft.legacy {
        body = body.child(legacy(s, k, layer, draft));
    } else {
        body = body.child(normal(s, k, layer, draft));
    }
    let scroll = col().key("world-create-scroll").w_full().shrink().min_h(0.0).max_h(crate::ui::DIALOG_BODY).scroll(ScrollSpec::default()).child(body.py(2.0));
    let content = col().w_full().shrink().min_h(0.0).gap(10.0).px(16.0).pb(16.0).child(scroll).child(footer(s, k, layer, draft));
    let mut dialog = Dialog::new("world-create", title);
    if let Some(world) = &s.features.worldview.world {
        dialog = dialog.description(world.name.clone());
    }
    dialog
        .open(true)
        .width(480.0)
        .fit()
        .child(content)
        .on_close(create::close)
        .build(k, layer);
}

fn normal(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Form) -> El {
    let mut body = col().key("create-normal").w_full().gap(10.0).child(place(s, k, layer, draft));
    if draft.access == "group" {
        body = body.child(group(s, k, layer, draft));
        let mut options = vec![(String::new(), word("minimum_avatar_performance_none"))];
        for value in ["Poor", "Medium", "Good"] {
            let key = format!("minimum_avatar_performance_{}", value.to_lowercase());
            options.push((value.to_owned(), word(&key)));
        }
        let label = word("minimum_avatar_performance");
        body = body.child(select(s, k, layer, "create-performance", &label, &draft.performance, options, |s, value| {
            change(s, |form| form.performance = value.to_owned());
        }));
        if draft.group_access == "members" {
            body = body.child(input(k, "create-roles", &i18n::display("dialog.world.label.role_ids"), &draft.role_ids, |s| {
                &mut form(s).role_ids
            }));
        }
        let queue = i18n::display("dialog.world.label.queue_enabled");
        body = body.child(check(k, "create-queue", &queue, draft.queue, |s| {
            change(s, |form| form.queue = !form.queue);
        }));
    }
    body.child(name(k, draft)).child(about(s, k, layer, draft))
}

/// The location the legacy tab shows, and whose it is.
fn built(s: &State, draft: &Form) -> String {
    draft.legacy_location(&s.features.worldview.id, s.store.me())
}

fn legacy(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Form) -> El {
    let mut body = col().key("create-legacy").w_full().gap(10.0).child(place(s, k, layer, draft));
    body = body.child(input(k, "create-instance-name", &word("instance_id"), &draft.instance_name, |s| {
        &mut form(s).instance_name
    }));
    if !matches!(draft.access.as_str(), "public" | "group") {
        let label = i18n::display("dialog.world.label.user_id");
        body = body.child(input(k, "create-user-id", &label, &draft.user_id, |s| &mut form(s).user_id));
    }
    if draft.access == "group" {
        body = body.child(group(s, k, layer, draft));
    }
    if matches!(draft.access.as_str(), "invite" | "friends") {
        let label = i18n::display("dialog.world.label.strict");
        body = body.child(check(k, "create-strict", &label, draft.strict, |s| {
            change(s, |form| form.strict = !form.strict);
        }));
    }
    let location = built(s, draft);
    let url = legacy_url(&location);
    body.child(caption(k, &i18n::display("dialog.world.label.location")))
        .child(note(k, &location))
        .child(caption(k, &word("url")))
        .child(
            row().w_full().gap(6.0).items_center().child(note(k, &url).grow(1.0).w(0.0)).child(
                crate::ui::icon_button(
                    k,
                    "create-copy-url",
                    &icons::COPY,
                    &i18n::display("message.external_link.copy_link"),
                    false,
                    move |s, tx| {
                        super::actions::copy(s, tx, &url, "ui.favorites.link_copied");
                    },
                ),
            ),
        )
}

fn legacy_url(location: &str) -> String {
    let parsed = crate::location::parse_location(location);
    crate::vrchatweburls::launch_url(crate::vrchatweburls::LaunchUrl {
        world_id: &parsed.world_id,
        instance_id: &parsed.instance_id,
        short_name: &parsed.short_name,
    })
}

fn footer(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Form) -> El {
    let bar = row().w_full().gap(6.0).items_center();
    if draft.legacy {
        return legacy_actions(s, k, layer, draft, bar.child(spacer()));
    }
    let label = word(if draft.self_invite { "create_and_invite" } else { "create_instance" });
    bar.child(crate::ui::icon_button(
        k,
        "create-reset",
        &icons::ROTATE_CCW,
        &word("reset_defaults"),
        false,
        |s, _| {
            let me = s.store.me().to_owned();
            change(s, |form| form.reset(&me));
        },
    ))
    .child(spacer())
    .child(
        Button::new(i18n::display("common.actions.cancel"))
            .variant(ButtonVariant::Neutral)
            .on_press(create::close)
            .build(k)
            .key("create-cancel"),
    )
    .child(
        Button::new(label)
            .variant(ButtonVariant::Contrast)
            .disabled(!draft.ready || draft.submitting)
            .on_press_tx(create::submit)
            .build(k)
            .key("create-submit"),
    )
}

/// What can be done with a location put together by hand.
fn legacy_actions(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Form, mut bar: El) -> El {
    const MENU: &str = "create-more";
    let location = built(s, draft);
    let entry = |label: &str, icon: &'static rune::Icon, mode: InstanceLaunchMode| {
        let target = location.clone();
        MenuItem::new(i18n::display(label)).icon(icon).on_select(move |s: &mut State| {
            s.ui.open = None;
            create::legacy(s, &target, mode.clone());
        })
    };
    let mut menu = Menu::new(MENU)
        .trigger(crate::ui::more_button(k, "create-more-button", MENU))
        .open(s.ui.is_open(MENU))
        .on_close(|s: &mut State| s.ui.open = None)
        .item(entry("dialog.world.label.self_invite", &icons::LOG_IN, InstanceLaunchMode::SelfInviteOnly));
    if s.store.connection.game_running {
        menu = menu.item(entry(
            "dialog.world.action.open_in_game",
            &icons::GAMEPAD2,
            InstanceLaunchMode::OpenOnly,
        ));
    }
    bar = bar.child(menu.build(k, layer));
    // A friends or invite room in someone else's name is theirs to invite to.
    let owner = draft.user_id.text.trim();
    let theirs = matches!(draft.access.as_str(), "friends" | "invite") && !owner.is_empty() && owner != s.store.me();
    if !theirs {
        let target = location.clone();
        bar = bar.child(
            Button::new(i18n::display("dialog.world.action.invite"))
                .variant(ButtonVariant::Neutral)
                .on_press_tx(move |s: &mut State, tx| {
                    create::remember(s);
                    crate::features::invites::invite_to_instance(s, &target, Vec::new(), tx);
                })
                .build(k)
                .key("create-invite"),
        );
    }
    bar.child(
        Button::new(i18n::display("dialog.world.action.launch"))
            .variant(ButtonVariant::Contrast)
            .on_press_tx(move |s: &mut State, tx| {
                create::remember(s);
                create::close(s);
                crate::features::invites::launch(s, &location, tx);
            })
            .build(k)
            .key("create-launch"),
    )
}
