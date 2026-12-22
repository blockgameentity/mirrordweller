//! The two long reads started from the list: every friend's profile details and
//! every friend's mutual friends.

use rune::{El, Tx, col, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, Progress};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::features::people::host::{input, value};
use crate::i18n;
use crate::state::State;

/// The profile load, as the runtime last described it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Status {
    pub run_id: i64,
    pub status: String,
    pub total: i64,
    pub processed: i64,
    pub loaded: i64,
    pub failed: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Profiles {
    pub now: Status,
    pub dialog: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Mutual {
    pub run_id: i64,
    pub revision: i64,
    pub status: String,
    pub owner_user_id: String,
    pub total_friends: i64,
    pub processed_friends: i64,
    pub last_error: Option<String>,
}

pub fn profiles_active(status: &str) -> bool {
    matches!(status, "running" | "cancelling")
}

pub fn mutual_active(s: &State) -> bool {
    let mutual = &s.features.people.list.mutual;
    mutual.owner_user_id == s.store.me() && profiles_active(&mutual.status)
}

pub fn opted_out(s: &State) -> bool {
    s.store
        .session
        .as_ref()
        .and_then(|session| session.user.get("hasSharedConnectionsOptOut"))
        .and_then(Value::as_bool)
        == Some(true)
}

fn phase(status: &str) -> u8 {
    match status {
        "running" => 1,
        "cancelling" => 2,
        "completed" | "cancelled" => 3,
        _ => 0,
    }
}

/// Late or repeated news about an older run must not move the bar backwards.
fn apply(s: &mut State, mut next: Status) {
    let now = &s.features.people.list.profiles.now;
    if next.run_id < now.run_id {
        return;
    }
    if next.run_id == now.run_id {
        if phase(&now.status) == 3 || phase(&next.status) < phase(&now.status) {
            return;
        }
        next.processed = next.processed.max(now.processed);
        next.loaded = next.loaded.max(now.loaded);
        next.failed = next.failed.max(now.failed);
    }
    let status = next.status.clone();
    let loaded = next.loaded;
    s.features.people.list.profiles.now = next;
    match status.as_str() {
        "completed" => {
            if loaded > 0 {
                s.ui.toasts.success(i18n::display_with(
                    "view.friends.dynamic.loaded_value_friend_profiles",
                    &[("value", &loaded.to_string())],
                ));
            }
            super::data::load(s);
        }
        "cancelled" => s
            .ui
            .toasts
            .info(i18n::display("view.friend_list.success.friend_detail_loading_cancelled")),
        _ => {}
    }
}

pub fn profile_load_status(s: &mut State, payload: &Value) {
    if let Ok(next) = Status::deserialize(payload) {
        apply(s, next);
    }
}

/// Starts the load, or shows the one already running.
pub fn start_profiles(s: &mut State) {
    s.features.people.list.profiles.dialog = true;
    if profiles_active(&s.features.people.list.profiles.now.status) {
        return;
    }
    s.backend.call(
        "friend_profile_load_start",
        |host| async move {
            host.start_friend_profile_bulk_load()
                .map_err(|error| error.to_string())
                .and_then(value)
        },
        |s, result, _tx| match result {
            Ok(answer) => {
                if let Ok(next) = Status::deserialize(&answer) {
                    let nothing = next.status == "completed"
                        && next.processed == next.total
                        && next.loaded == 0
                        && next.failed == 0;
                    apply(s, next);
                    if nothing {
                        s.ui.toasts.success(i18n::display(
                            "view.friend_list.label.friend_details_are_already_loaded",
                        ));
                    }
                }
            }
            Err(error) => {
                s.features.people.list.profiles.dialog = false;
                s.ui.toasts.error(format!(
                    "{}: {error}",
                    i18n::display("view.friend_list.error.failed_to_load_friend_details")
                ));
            }
        },
    );
}

fn cancel_profiles(s: &mut State) {
    let profiles = &mut s.features.people.list.profiles;
    if profiles.now.status != "running" {
        return;
    }
    profiles.now.status = "cancelling".to_owned();
    profiles.dialog = false;
    let run = profiles.now.run_id;
    s.backend.call(
        "friend_profile_load_cancel",
        |host| async move {
            host.cancel_friend_profile_bulk_load()
                .map_err(|error| error.to_string())
                .and_then(value)
        },
        move |s, result, _tx| match result {
            Ok(answer) => profile_load_status(s, &answer),
            Err(error) => {
                let profiles = &mut s.features.people.list.profiles;
                if profiles.now.run_id == run && profiles.now.status == "cancelling" {
                    profiles.now.status = "running".to_owned();
                    profiles.dialog = true;
                }
                s.ui.toasts.error(error);
            }
        },
    );
}

fn apply_mutual(s: &mut State, next: Mutual) {
    let now = &s.features.people.list.mutual;
    let newer = next.run_id > now.run_id
        || (next.run_id == now.run_id && next.revision > now.revision);
    if !newer {
        return;
    }
    let mine = next.owner_user_id == s.store.me();
    let finished = mine && next.status == "completed" && now.status != "completed";
    let failure = (mine && next.status == "error").then(|| next.last_error.clone()).flatten();
    s.features.people.list.mutual = next;
    if finished {
        super::data::load(s);
    }
    if let Some(error) = failure {
        s.ui.toasts.error(format!(
            "{}: {error}",
            i18n::display("view.charts.toast.failed_to_fetch_mutual_friends_graph")
        ));
    }
}

pub fn mutual_fetch_status(s: &mut State, payload: &Value) {
    if let Ok(next) = Mutual::deserialize(payload) {
        apply_mutual(s, next);
    }
}

pub fn start_mutual(s: &mut State) {
    let Some(session) = &s.store.session else { return };
    if mutual_active(s) {
        return;
    }
    if opted_out(s) {
        s.ui.toasts.info(i18n::display(
            "view.friend_list.label.shared_connections_are_opted_out_for_the_current_account",
        ));
        return;
    }
    let ids: Vec<&String> = s.store.roster.friends.keys().collect();
    if ids.is_empty() {
        s.ui.toasts.info(i18n::display(
            "view.friend_list.empty.no_friends_are_available_for_mutual_friends_loading",
        ));
        return;
    }
    let request = json!({
        "ownerUserId": session.user_id,
        "endpoint": session.endpoint,
        "friendIds": ids,
    });
    s.backend.call(
        "mutual_graph_fetch_start",
        move |host| async move {
            let output = host
                .local_data()
                .mutual_graph_fetch_start(input(request)?)
                .map_err(|error| error.to_string())?;
            value(output)
        },
        |s, result, _tx| match result {
            Ok(answer) => {
                mutual_fetch_status(s, &answer);
                s.ui.toasts.info(i18n::display("view.charts.mutual_friend.prompt.message"));
            }
            Err(error) => s.ui.toasts.error(format!(
                "{}: {error}",
                i18n::display("view.charts.toast.failed_to_fetch_mutual_friends_graph")
            )),
        },
    );
}

pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let profiles = &s.features.people.list.profiles;
    let now = &profiles.now;
    if !(profiles.dialog && profiles_active(&now.status)) {
        return;
    }
    let fraction = if now.total > 0 {
        (now.processed as f32 / now.total as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cancelling = now.status == "cancelling";
    let cancel_label = if cancelling {
        i18n::display("view.friend_list.description.cancelling")
    } else {
        i18n::display("view.friend_list.load_cancel")
    };
    let buttons = row()
        .w_full()
        .gap(8.0)
        .child(
            Button::new(i18n::display("nativeShell.menu.window.minimize"))
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut State| s.features.people.list.profiles.dialog = false)
                .build(k)
                .key("details-minimize"),
        )
        .child(spacer())
        .child(
            Button::new(cancel_label)
                .variant(ButtonVariant::Neutral)
                .disabled(cancelling)
                .on_press_tx(|s: &mut State, _tx: &mut Tx| cancel_profiles(s))
                .build(k)
                .key("details-cancel"),
        );
    let body = col()
        .w_full()
        .gap(8.0)
        .child(Progress::new(Some(fraction)).build(k))
        .child(
            text(format!("{} / {}", now.processed, now.total))
                .font(k.ty.small)
                .color(k.c.text_muted),
        );
    Dialog::new("friend-details-load", i18n::display("view.friend_list.loading.loading_friend_details"))
        .open(true)
        .width(420.0)
        .child(body)
        .child(buttons)
        .on_close(|s: &mut State| s.features.people.list.profiles.dialog = false)
        .build(k, layer);
}
