//! Changes the dock makes to the signed-in user and the roster.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::i18n;
use crate::shell::slice;
use crate::state::State;

/// How often the friends may be refreshed by hand.
const REFRESH_COOLDOWN: Duration = Duration::from_secs(30);

/// Changes the status, the status text or both.
pub fn set_status(s: &mut State, status: Option<String>, text: Option<String>, done: &'static str) {
    if s.store.me().is_empty() {
        s.ui.toasts.error(i18n::display(
            "side_panel.error.cannot_update_profile_no_current_user_session_is_available",
        ));
        return;
    }
    let mut params = serde_json::Map::new();
    if let Some(status) = status {
        params.insert("status".into(), status.into());
    }
    if let Some(text) = text {
        params.insert("statusDescription".into(), text.into());
    }
    let account = s.store.me().to_owned();
    s.backend.call(
        "app__vrchat_current_user_update",
        move |host| async move {
            let input = serde_json::from_value(json!({ "params": params }))
                .map_err(|e| e.to_string())?;
            let response = host
                .current_user_mutations()
                .update_user(input)
                .await
                .map_err(|e| e.to_string())?;
            let body: Value = serde_json::from_str(&response.data).unwrap_or_default();
            if response.status >= 400 {
                return Err(body
                    .pointer("/error/message")
                    .and_then(Value::as_str)
                    .map_or_else(|| format!("VRChat answered {}", response.status), str::to_owned));
            }
            if let Err(error) = host.refresh_current_user().await {
                tracing::warn!(%error, "could not refresh the current user");
            }
            Ok(body)
        },
        move |s, result: Result<Value, String>, _tx| match result {
            Ok(body) if s.store.me() == account => {
                if body.get("id").is_some() {
                    let base_rev = s.store.session.as_ref().map_or(0, |it| it.user_rev);
                    slice::edit(s, |sh| {
                        sh.self_extra = body;
                        sh.self_base_rev = base_rev;
                        sh.self_extra_rev = sh.self_extra_rev.wrapping_add(1).max(1);
                    });
                }
                s.ui.toasts.success(i18n::display(done));
            }
            Ok(_) => {}
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// The saved status presets.
#[must_use]
pub fn presets(sh: &slice::Shell) -> Vec<(String, Option<String>)> {
    crate::shell::config::get(sh, crate::shell::config::STATUS_PRESETS)
        .and_then(|raw| serde_json::from_str::<Vec<Value>>(raw).ok())
        .unwrap_or_default()
        .iter()
        .filter_map(|preset| {
            let status = preset.get("status")?.as_str().filter(|it| !it.is_empty())?;
            let text = preset.get("statusDescription").and_then(Value::as_str).map(str::to_owned);
            Some((status.to_owned(), text))
        })
        .collect()
}

/// Reads the friends and favourites again.
pub fn refresh_friends(s: &mut State) {
    let (busy, wait) = slice::read(s, |sh| {
        let wait = sh.refreshed_at.and_then(|at| REFRESH_COOLDOWN.checked_sub(at.elapsed()));
        (sh.refreshing, wait)
    });
    if busy {
        return;
    }
    if let Some(wait) = wait {
        let seconds = wait.as_secs().max(1).to_string();
        s.ui.toasts.info(i18n::display_with(
            "side_panel.refresh_available_in_seconds",
            &[("count", &seconds)],
        ));
        return;
    }
    slice::edit(s, |sh| sh.refreshing = true);
    s.backend.call(
        "app__social_baseline_refresh",
        |host| async move { host.refresh_social_baseline().await.map(|_| ()) },
        |s, result, _tx| {
            slice::edit(s, |sh| {
                sh.refreshing = false;
                sh.refreshed_at = result.is_ok().then(Instant::now);
            });
            match result {
                Ok(()) => s.ui.toasts.success(i18n::display(
                    "side_panel.success.friend_and_favorite_snapshots_refreshed",
                )),
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}
