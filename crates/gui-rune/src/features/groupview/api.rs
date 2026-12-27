//! Calls to the host, and what to make of their answers.

use std::fmt::Display;

use serde_json::Value;
use vrcx_0_contracts::vrchat_api::VrchatResponse;

use crate::state::State;

/// The body of a successful answer, or the reason VRChat gave.
pub fn unwrap<E: Display>(response: Result<VrchatResponse, E>) -> Result<Value, String> {
    crate::answer::read(response)
}

/// One `DesktopGroupRuntime` method with its input written as JSON, answered
/// with the unwrapped body. The input types take the names React sends.
macro_rules! group_call {
    ($s:expr, $method:ident, $input:expr, $land:expr) => {{
        let input: serde_json::Value = $input;
        $s.backend.call(
            concat!("group_", stringify!($method)),
            move |host| async move {
                let input = serde_json::from_value(input).map_err(|error| error.to_string())?;
                crate::features::groupview::api::unwrap(host.groups().$method(input).await)
            },
            $land,
        )
    }};
}
pub(crate) use group_call;

/// A toast for a change that was made, or why it was not. Returns whether to go
/// on: false too when the user has moved to another group.
pub fn settle(
    s: &mut State,
    id: &str,
    generation: u64,
    result: Result<Value, String>,
    done: &str,
    failed: &str,
) -> bool {
    match result {
        Ok(_) => {
            if !done.is_empty() {
                s.ui.toasts.success(done);
            }
            s.features.groupview.is(id, generation)
        }
        Err(error) => {
            s.ui.toasts.error(crate::i18n::labelled(failed, &error));
            false
        }
    }
}
