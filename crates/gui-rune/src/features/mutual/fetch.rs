//! Asking VRChat for everyone's mutual friends, and one person's again.

use serde_json::Value;
use vrcx_0_application::social::{
    MutualGraphFetchCancelInput, MutualGraphFetchStartInput, MutualGraphFriendRefreshInput,
    MutualGraphFriendRefreshStatus,
};
use vrcx_0_core::OwnerId;

use super::load;
use crate::i18n;
use crate::state::State;

/// Where the running fetch stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress {
    run: (u64, u64),
    state: String,
    pub processed: u64,
    pub total: u64,
    /// Asked for, and not yet confirmed by an event.
    starting: bool,
}

impl Progress {
    pub fn running(&self) -> bool {
        self.starting || matches!(self.state.as_str(), "running" | "cancelling")
    }

    /// The run that last finished, if the newest one has.
    pub fn finished_run(&self) -> Option<u64> {
        (self.state == "completed").then_some(self.run.0)
    }

    pub fn cancelling(&self) -> bool {
        self.state == "cancelling"
    }

    pub fn fraction(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            (self.processed as f32 / self.total as f32).min(1.0)
        }
    }
}

fn owner(s: &State) -> Option<String> {
    let me = s.store.me();
    (!me.is_empty()).then(|| me.to_owned())
}

/// Opens the graph and starts a fetch; for the hint elsewhere that offers it.
pub fn fetch_now(s: &mut State, _tx: &mut rune::Tx) {
    load::enter(s);
    start(s);
}

pub(super) fn start(s: &mut State) {
    let Some(owner) = owner(s) else { return };
    if s.features.mutual.progress.running() {
        return;
    }
    // Both ask VRChat about many people, so only one runs at a time.
    if crate::features::now::players::room_scan_running(s) {
        s.ui.toasts.info(i18n::display("mutual_graph_hint.room_scan_running"));
        return;
    }
    let mut friend_ids: Vec<String> = s.store.roster.friends.keys().cloned().collect();
    friend_ids.sort();
    if friend_ids.is_empty() {
        s.ui.toasts.error(i18n::display("view.charts.empty.no_friends_are_available_for_mutual_graph_fetching"));
        return;
    }
    let endpoint = s.store.session.as_ref().map(|it| it.endpoint.clone()).unwrap_or_default();
    s.features.mutual.progress = Progress {
        total: friend_ids.len() as u64,
        starting: true,
        run: s.features.mutual.progress.run,
        ..Progress::default()
    };
    s.ui.toasts.info(i18n::display("view.charts.mutual_friend.prompt.message"));
    s.backend.call(
        "mutual_graph_fetch_start",
        move |host| async move {
            host.local_data().mutual_graph_fetch_start(MutualGraphFetchStartInput {
                owner_user_id: OwnerId::new(owner),
                endpoint,
                friend_ids,
            })
        },
        |s, result, _| {
            if let Err(error) = result {
                s.features.mutual.progress.starting = false;
                failed(s, &error);
            }
        },
    );
}

fn failed(s: &mut State, detail: &str) {
    let title = i18n::display("view.charts.toast.failed_to_fetch_mutual_friends_graph");
    if detail.is_empty() {
        s.ui.toasts.error(title);
    } else {
        s.ui.toasts.error(i18n::labelled(&title, detail));
    }
}

pub(super) fn cancel(s: &mut State) {
    let Some(owner) = owner(s) else { return };
    s.features.mutual.progress.state = "cancelling".to_owned();
    s.backend.call(
        "mutual_graph_fetch_cancel",
        move |host| async move {
            host.local_data().mutual_graph_fetch_cancel(MutualGraphFetchCancelInput {
                owner_user_id: OwnerId::new(owner),
            })
        },
        |s, result, _| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

/// A `mutualGraphFetchStatus` event.
pub(super) fn status(s: &mut State, payload: &Value) {
    let number = |key: &str| payload[key].as_u64().unwrap_or(0);
    let owner = payload["ownerUserId"].as_str().unwrap_or("");
    let run = (number("runId"), number("revision"));
    if owner != s.store.me() || run <= s.features.mutual.progress.run {
        return;
    }
    let state = payload["status"].as_str().unwrap_or("").to_owned();
    s.features.mutual.progress = Progress {
        run,
        state: state.clone(),
        processed: number("processedFriends"),
        total: number("totalFriends"),
        starting: false,
    };
    match state.as_str() {
        "completed" | "cancelled" => {
            // Read on the next visit if the page has never been opened.
            if s.features.mutual.owner == s.store.me() {
                load::reload(s);
            }
        }
        "error" => {
            let detail = payload["lastError"].as_str().unwrap_or("").to_owned();
            failed(s, &detail);
        }
        _ => {}
    }
}

/// Fetches one person's mutual friends again.
pub(super) fn refresh_one(s: &mut State, id: String) {
    let Some(owner) = owner(s) else { return };
    // The room scan asks VRChat about many people too.
    if crate::features::now::players::room_scan_running(s) {
        s.ui.toasts.info(i18n::display("mutual_graph_hint.room_scan_running"));
        return;
    }
    if s.features.mutual.refreshing.is_some() {
        return;
    }
    s.features.mutual.refreshing = Some(id.clone());
    let name = s
        .features
        .mutual
        .scene
        .index
        .get(&id)
        .map_or_else(|| id.clone(), |i| s.features.mutual.scene.graph.nodes[*i].label.clone());
    let input = MutualGraphFriendRefreshInput { owner_user_id: OwnerId::new(owner), friend_id: id };
    s.backend.call(
        "mutual_graph_friend_refresh",
        move |host| async move { host.local_data().mutual_graph_friend_refresh(input).await },
        move |s, result, _| {
            s.features.mutual.refreshing = None;
            match result {
                Ok(output) => {
                    let value = [("value", name.as_str())];
                    match output.status {
                        MutualGraphFriendRefreshStatus::Refreshed => s.ui.toasts.success(
                            i18n::display_with("view.charts.dynamic.refreshed_mutuals_for_value", &value),
                        ),
                        // They do not share their list.
                        MutualGraphFriendRefreshStatus::OptedOut => {
                            s.ui.toasts.error(i18n::display_with(
                                "view.charts.dynamic.could_not_load_mutuals_for_value",
                                &value,
                            ));
                        }
                    }
                    load::reload(s);
                }
                Err(error) => {
                    let title = i18n::display("view.charts.toast.failed_to_refresh_selected_mutuals");
                    s.ui.toasts.error(i18n::labelled(&title, &error));
                }
            }
        },
    );
}
