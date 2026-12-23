//! What choosing a row does.

use rune::Tx;

use super::model::{Command, Item, Target};
use crate::entitydialog::Kind;
use crate::features::{invites, lock, login, settings};
use crate::i18n;
use crate::quicksearch::{EntityType, HistoryEntry};
use crate::state::{Route, State};
use crate::{shell, store};

/// What Ctrl+Enter does on a row, if anything.
#[must_use]
pub fn second(item: &Item) -> Option<String> {
    let Target::Entity(kind, _) = &item.target else { return None };
    Some(if *kind == Kind::User && item.join.is_some() {
        i18n::display("component.instance_action_bar.join")
    } else if *kind == Kind::User && item.status.is_some() {
        i18n::display("dialog.user.actions.request_invite")
    } else {
        i18n::t("ui.command.full_page", "Open full page")
    })
}

/// Enter, or with `other` Ctrl+Enter.
pub fn run(s: &mut State, item: &Item, other: bool, tx: &mut Tx) {
    if other && second(item).is_none() {
        return;
    }
    match &item.target {
        Target::Entity(kind, id) => entity(s, item, *kind, id, other, tx),
        Target::Direct(target) => super::open::direct(s, target.clone(), tx),
        Target::Page(route) => {
            super::close(s);
            shell::go(s, *route, tx);
        }
        Target::Setting(id) => {
            super::close(s);
            shell::go(s, Route::Settings, tx);
            settings::jump(s, id, tx);
        }
        Target::Tool(key) => {
            super::close(s);
            super::tool::open(s, key, tx);
        }
        Target::Command(command) => {
            super::close(s);
            act(s, *command, tx);
        }
        Target::Discover(query) => {
            super::close(s);
            // The Discover page takes its first query from this field.
            query.clone_into(&mut s.search_query.text);
            shell::go(s, Route::Search, tx);
        }
    }
}

fn entity(s: &mut State, item: &Item, kind: Kind, id: &str, other: bool, tx: &mut Tx) {
    remember(s, item, kind, id);
    super::close(s);
    if other && kind == Kind::User {
        if let Some(location) = &item.join {
            invites::launch(s, location, tx);
            return;
        }
        if item.status.is_some() {
            invites::request_invite(s, id, &item.name, false, tx);
            return;
        }
    }
    shell::inspect(s, kind, id, &item.name, tx);
    if other {
        s.ui.detail_wide = true;
    }
}

fn remember(s: &mut State, item: &Item, kind: Kind, id: &str) {
    let kind = match kind {
        Kind::User => EntityType::Friend,
        Kind::Avatar => EntityType::Avatar,
        Kind::World => EntityType::World,
        Kind::Group => EntityType::Group,
    };
    // Favourite groups are folders, not things that can be opened again.
    if id.starts_with("fvrt_") {
        return;
    }
    let entry = HistoryEntry {
        id: id.to_owned(),
        kind,
        name: item.name.clone(),
        image_url: item.image.clone(),
    };
    super::history::record(s, entry);
}

fn act(s: &mut State, command: Command, tx: &mut Tx) {
    let dialog = |s: &mut State, name: &str| s.ui.open = Some(name.to_owned());
    match command {
        Command::Status => dialog(s, "status"),
        Command::Profile => dialog(s, "selfprofile"),
        Command::Updates => dialog(s, "maintenance:updater"),
        Command::Changelog => dialog(s, "maintenance:changelog"),
        Command::About => dialog(s, "maintenance:notices"),
        Command::RefreshFriends => refresh_friends(s),
        Command::Theme => toggle_theme(s),
        Command::Lock => lock::request(s, tx),
        Command::Assistant => s.assistant.open = true,
        Command::Shortcuts => s.shortcuts_open = true,
        Command::Restart => crate::features::login::restart(s, tx),
        Command::SignOut => login::request_sign_out(s),
        Command::Quit => {
            if crate::features::maintenance::may_exit(s) {
                tx.quit();
            }
        }
    }
}

fn refresh_friends(s: &mut State) {
    if s.store.roster.load == store::Load::Loading {
        return;
    }
    s.backend.call(
        "app__social_baseline_refresh",
        |host| async move { host.refresh_social_baseline().await.map(|_| ()) },
        |s, result, _tx| match result {
            Ok(()) => s.ui.toasts.success(i18n::display("side_panel.success.friend_and_favorite_snapshots_refreshed")),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn toggle_theme(s: &mut State) {
    s.dark = !s.dark;
    let value = if s.dark { "dark" } else { "light" }.to_owned();
    crate::features::themes::chose_mode(s, &value);
    s.backend.send("config_set_values", move |host| async move {
        let key = vrcx_0_contracts::resolve_config_key("ThemeMode");
        host.config_set_values(vec![vrcx_0_contracts::ConfigWriteEntry { key, value }])
    });
}
