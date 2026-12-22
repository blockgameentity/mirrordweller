//! Calling the runtime from the profile, and reading what VRChat answers.

use std::fmt::Display;
use std::future::Future;
use std::sync::Arc;

use rune::Tx;
use serde::de::DeserializeOwned;
use serde_json::Value;
use vrcx_0_contracts::vrchat_api::VrchatResponse;

use crate::backend::Host;
use crate::state::State;

pub(super) type Answer = Result<Value, String>;

pub(super) fn say(error: impl Display) -> String {
    error.to_string()
}

/// A command's input, built from the JSON the React client sends.
pub(super) fn input<T: DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(say)
}

/// VRChat's answer, or what it said went wrong.
pub(super) fn body<E: Display>(response: Result<VrchatResponse, E>) -> Answer {
    let response = response.map_err(say)?;
    let json: Value = serde_json::from_str(&response.data).unwrap_or(Value::Null);
    if response.status >= 400 {
        let message = json
            .pointer("/error/message")
            .or_else(|| json.get("message"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        return Err(message.unwrap_or_else(|| format!("VRChat answered {}", response.status)));
    }
    Ok(json)
}

/// Any serializable answer as JSON.
pub(super) fn json<T: serde::Serialize, E: Display>(result: Result<T, E>) -> Answer {
    serde_json::to_value(result.map_err(say)?).map_err(say)
}

/// Every page of a list endpoint, up to `limit` rows.
pub(super) async fn pages<F, Fut>(size: i32, limit: usize, fetch: F) -> Result<Vec<Value>, String>
where
    F: Fn(i32, i32) -> Fut,
    Fut: Future<Output = Answer>,
{
    let mut rows = Vec::new();
    let mut offset = 0;
    while rows.len() < limit {
        let page = fetch(size, offset).await?;
        let Some(page) = page.as_array() else { break };
        let got = page.len();
        rows.extend(page.iter().cloned());
        if got < usize::try_from(size).unwrap_or(usize::MAX) {
            break;
        }
        offset += size;
    }
    Ok(rows)
}

/// Asks for something about the person on screen; an answer that arrives after
/// another was opened is dropped.
pub(super) fn load<T, Fut>(
    s: &mut State,
    name: &'static str,
    work: impl FnOnce(Arc<Host>) -> Fut + Send + 'static,
    land: impl FnOnce(&mut State, Result<T, String>, &mut Tx) + Send + 'static,
) where
    T: Send + 'static,
    Fut: Future<Output = Result<T, String>> + Send + 'static,
{
    let generation = s.features.profile.generation;
    s.backend.call(name, work, move |s, result, tx| {
        if s.features.profile.generation == generation {
            land(s, result, tx);
        }
    });
}

/// The same for database and disk reads.
pub(super) fn read<T: Send + 'static>(
    s: &mut State,
    name: &'static str,
    work: impl FnOnce(&Host) -> Result<T, String> + Send + 'static,
    land: impl FnOnce(&mut State, Result<T, String>, &mut Tx) + Send + 'static,
) {
    let generation = s.features.profile.generation;
    s.backend.blocking(name, work, move |s, result, tx| {
        if s.features.profile.generation == generation {
            land(s, result, tx);
        }
    });
}

/// A change to the account: one at a time, a toast either way, and `after` only
/// when it worked and the same person is still shown.
pub(super) fn change<T, Fut>(
    s: &mut State,
    name: &'static str,
    done: String,
    work: impl FnOnce(Arc<Host>) -> Fut + Send + 'static,
    after: impl FnOnce(&mut State, T, &mut Tx) + Send + 'static,
) where
    T: Send + 'static,
    Fut: Future<Output = Result<T, String>> + Send + 'static,
{
    if s.features.profile.busy {
        return;
    }
    s.features.profile.busy = true;
    let generation = s.features.profile.generation;
    s.backend.call(name, work, move |s, result, tx| {
        let current = s.features.profile.generation == generation;
        if current {
            s.features.profile.busy = false;
        }
        match result {
            Ok(value) => {
                if !done.is_empty() {
                    s.ui.toasts.success(done);
                }
                if current {
                    after(s, value, tx);
                }
            }
            Err(error) => s.ui.toasts.error(error),
        }
    });
}
