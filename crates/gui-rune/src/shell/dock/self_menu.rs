//! What can be done with the signed-in user: status, presets and accounts.

use rune::{El, PointerPress};
use rune_kit::{Kit, Menu, MenuEntry, MenuItem};
use serde_json::Value;
use vrcx_0_host_desktop::host_capabilities::current_host_capabilities;

use crate::entitydialog::Kind as Entity;
use crate::i18n;
use crate::shell::slice;
use crate::state::State;
use crate::ui::icons;

const STATUSES: [(&str, &str); 4] = [
    ("join me", "dialog.user.status.join_me"),
    ("active", "dialog.user.status.online"),
    ("ask me", "dialog.user.status.ask_me"),
    ("busy", "dialog.user.status.busy"),
];

const UPDATED: &str = "component.friends_sidebar.success.status_updated";

/// The self menu's entries, on whichever menu was opened.
pub fn fill(s: &State, mut menu: Menu) -> Menu {
    let (me, presets, submenu, history) = slice::read(s, |sh| {
        let me = super::facts::myself(s, sh);
        let history: Vec<String> = me
            .as_ref()
            .and_then(|me| me.extra.get("statusHistory"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|it| it.as_str().map(str::to_owned))
            .take(10)
            .collect();
        (me, super::actions::presets(sh), sh.submenu.clone(), history)
    });
    let Some(me) = me else { return menu };
    let (id, name) = (me.id.clone(), me.name.clone());
    menu = menu
        .item(MenuItem::new(i18n::display("common.actions.view_profile")).icon(&icons::USER).on_select_tx(
            move |s: &mut State, tx| {
                close(s);
                crate::shell::inspect(s, Entity::User, &id, &name, tx);
            },
        ))
        .separator();
    menu = menu.item(account_entry(s)).separator();
    for (value, label) in STATUSES {
        menu = menu.item(
            MenuItem::new(i18n::display(label))
                .lead(dot(value))
                .checked(me.status == value)
                .on_select(move |s: &mut State| {
                    close(s);
                    super::actions::set_status(s, Some(value.to_owned()), None, UPDATED);
                }),
        );
    }
    menu = menu.separator().item(
        MenuItem::new(i18n::display("dialog.user.action.edit_social_status"))
            .icon(&icons::PENCIL)
            .on_select(|s: &mut State| {
                close(s);
                s.ui.open = Some("status".into());
            }),
    );
    if !me.status_text.is_empty() {
        menu = menu.item(
            MenuItem::new(i18n::display("side_panel.status_menu.clear_description"))
                .icon(&icons::X)
                .on_select(|s: &mut State| {
                    close(s);
                    super::actions::set_status(s, None, Some(String::new()), UPDATED);
                }),
        );
    }
    if !history.is_empty() {
        let entries = history
            .into_iter()
            .map(|text| {
                let chosen = text.clone();
                MenuEntry::item(MenuItem::new(crate::searchpage::replace_bio_symbols(&text)).checked(me.status_text == crate::searchpage::replace_bio_symbols(&text)).on_select(
                    move |s: &mut State| {
                        close(s);
                        super::actions::set_status(s, None, Some(chosen.clone()), UPDATED);
                    },
                ))
            })
            .collect();
        menu = menu.item(sub(
            &icons::HISTORY,
            i18n::display("side_panel.status_menu.recently_used"),
            "history",
            entries,
            submenu.as_deref(),
        ));
    }
    if !presets.is_empty() {
        let entries = presets
            .into_iter()
            .map(|(status, text)| {
                let label = text.clone().filter(|t| !t.is_empty()).unwrap_or_else(|| {
                    STATUSES
                        .iter()
                        .find(|(value, _)| *value == status)
                        .map_or_else(|| status.clone(), |(_, key)| i18n::display(key))
                });
                let chosen = status.clone();
                MenuEntry::item(MenuItem::new(label).lead(dot(&status)).on_select(
                    move |s: &mut State| {
                        close(s);
                        super::actions::set_status(s, Some(chosen.clone()), text.clone(), UPDATED);
                    },
                ))
            })
            .collect();
        menu = menu.item(sub(
            &icons::BOOKMARK,
            i18n::display("side_panel.status_menu.presets"),
            "presets",
            entries,
            submenu.as_deref(),
        ));
    }
    if current_host_capabilities().game_process_monitor.available {
        menu = menu.separator().item(
            MenuItem::new(i18n::display("game_isolation.menu_item")).icon(&icons::SHIELD).on_select(|s: &mut State| {
                close(s);
                crate::shell::status::ask_isolation(s);
            }),
        );
    }
    menu
}

/// "VRChat Account", in amber while the account is not in good standing.
fn account_entry(s: &State) -> MenuItem {
    let item = MenuItem::new(i18n::display("dialog.user.actions.vrchat_account")).key("self-account-entry");
    let item = match crate::features::selfprofile::standing_warning(s) {
        Some(warning) => {
            let amber = crate::ui::kit(s).c.warning.icon;
            item.lead(rune::icon(warning.icon, 14.0).color(amber))
        }
        None => item.icon(&icons::CIRCLE_USER),
    };
    item.on_select_tx(|s: &mut State, tx| {
        close(s);
        crate::features::selfprofile::open_account(s, tx);
    })
}

fn dot(status: &str) -> El {
    rune::el().size(8.0, 8.0).radius(4.0).fill(crate::ui::status_color(status))
}

fn sub(icon: &'static rune::Icon, label: String, key: &'static str, entries: Vec<MenuEntry>, open: Option<&str>) -> MenuItem {
    MenuItem::new(label).icon(icon).submenu(entries, open == Some(key)).on_submenu(move |s: &mut State, on| {
        slice::edit(s, |sh| sh.submenu = on.then(|| key.to_owned()));
    })
}

/// Closes whichever shell menu is open.
pub fn close(s: &mut State) {
    s.ui.open = None;
    // A friend's menu also opens from the People list.
    crate::features::people::close_menu(s);
    slice::edit(s, |sh| {
        sh.context = None;
        sh.submenu = None;
    });
}

/// The saved accounts, the lock and signing out.
pub fn accounts(s: &State, mut menu: Menu) -> Menu {
    let me = s.store.me().to_owned();
    let saved = crate::features::login::saved_accounts(s);
    menu = menu.group_label(i18n::display("side_panel.switch_account"));
    for with_password in [true, false] {
        let entries: Vec<_> = saved
            .iter()
            .filter(|entry| {
                (entry.has_login_credentials || entry.user.id == me) == with_password
            })
            .collect();
        if !with_password && !entries.is_empty() {
            menu = menu
                .separator()
                .group_label(i18n::display("view.login.saved_group.switch_requires_login"));
        }
        for entry in entries {
            let user = serde_json::to_value(&entry.user).unwrap_or_default();
            let text = |key: &str| user.get(key).and_then(Value::as_str).unwrap_or_default();
            let label = [text("displayName"), text("username"), entry.user.id.as_str()]
                .into_iter()
                .find(|it| !it.is_empty())
                .unwrap_or_default()
                .to_owned();
            let id = entry.user.id.clone();
            menu = menu.item(
                MenuItem::new(label)
                    .key(format!("account-{id}"))
                    .icon(&icons::CIRCLE_USER)
                    .checked(id == me)
                    .on_select(move |s: &mut State| {
                        close(s);
                        crate::features::login::switch_account(s, &id);
                    }),
            );
        }
    }
    menu.separator()
        .item(
            MenuItem::new(i18n::display("privacy_lock.action.lock"))
                .icon(&icons::LOCK)
                .on_select_tx(|s: &mut State, tx| {
                    close(s);
                    crate::features::lock::request(s, tx);
                }),
        )
        .separator()
        .item(MenuItem::new(i18n::display("view.login.useOtherAccount")).icon(&icons::USER_PLUS).on_select_tx(
            |s: &mut State, tx| {
                close(s);
                crate::features::login::sign_out(s, tx);
            },
        ))
        .item(MenuItem::new(i18n::display("app_menu.logout")).icon(&icons::LOG_OUT).danger(true).on_select(
            |s: &mut State| {
                close(s);
                crate::features::login::request_sign_out(s);
            },
        ))
}

/// A menu at the point that was right clicked.
pub fn at(key: &str, at: PointerPress, k: &Kit, layer: &mut Vec<El>, build: impl FnOnce(Menu) -> Menu) {
    let menu = rune_kit::context_menu(key, rune::el(), Some(at));
    let trigger = build(menu)
        .on_close(|s: &mut State| close(s))
        .build(k, layer);
    layer.push(trigger.pin(Some(0.0), Some(0.0), None, None));
}
