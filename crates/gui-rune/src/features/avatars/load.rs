//! Reading the avatar lists.

use serde_json::Value;
use vrcx_0_application::avatars::MyAvatarsInput;

use super::actions::answer;
use super::model::Row;
use super::{Source, current_avatar};
use crate::state::State;
use crate::store::Load;

/// VRChat's largest page.
const PAGE: i32 = 100;

fn swap_time(s: &State) -> f64 {
    s.store
        .session
        .as_ref()
        .and_then(|session| session.user.get("$previousAvatarSwapTime"))
        .and_then(Value::as_f64)
        .filter(|time| time.is_finite())
        .unwrap_or(0.0)
}

/// Reads the shown list again. Rows already there stay until the answer.
pub fn load(s: &mut State) {
    let worn = current_avatar(s).to_owned();
    let previous_avatar_swap_time = swap_time(s);
    let signed_in = !s.store.me().is_empty();
    let slice = &mut s.features.avatars;
    slice.generation += 1;
    if !signed_in {
        slice.rows.clear();
        slice.load = Load::Failed(crate::i18n::display(
            "view.my_avatars.empty.no_authenticated_user_is_available_for_the_avatar_inventory",
        ));
        return;
    }
    slice.load = Load::Loading;
    slice.worn.clone_from(&worn);
    let generation = slice.generation;
    match slice.source {
        Source::Own => s.backend.call(
            "app__my_avatars_get",
            move |host| async move {
                let input = MyAvatarsInput { current_avatar_id: worn, previous_avatar_swap_time };
                host.avatars().my_avatars(input).await
            },
            move |s, result, _| land(s, generation, false, result),
        ),
        Source::Licensed => s.backend.call(
            "app__vrchat_economy_licensed_avatars_get",
            |host| async move {
                let mut all = Vec::new();
                let mut offset = 0;
                loop {
                    let response = host
                        .vrchat_remote()
                        .licensed_avatars(PAGE, offset)
                        .await
                        .map_err(|error| error.to_string())?;
                    let json = answer(response.status, &response.data)?;
                    let page = json.as_array().cloned().unwrap_or_default();
                    let count = page.len();
                    all.extend(page);
                    if count < PAGE as usize {
                        return Ok::<_, String>(all);
                    }
                    offset += PAGE;
                }
            },
            move |s, result, _| land(s, generation, true, result),
        ),
    }
}

fn land(s: &mut State, generation: u64, licensed: bool, result: Result<Vec<Value>, String>) {
    let slice = &mut s.features.avatars;
    if slice.generation != generation {
        return;
    }
    match result {
        Ok(avatars) => {
            slice.rows =
                avatars.iter().filter_map(|value| Row::parse(value, licensed)).collect();
            slice.load = Load::Ready;
            if licensed {
                slice.has_licensed = !slice.rows.is_empty();
            }
        }
        Err(error) => {
            slice.rows.clear();
            slice.load = Load::Failed(error);
        }
    }
    super::refilter(s);
}

/// The "Licensed" switch only shows to people who own such an avatar.
pub fn probe_licensed(s: &mut State) {
    if s.store.me().is_empty() {
        return;
    }
    let owner = s.store.me().to_owned();
    s.backend.call(
        "app__vrchat_economy_licensed_avatars_get",
        |host| async move {
            let response = host
                .vrchat_remote()
                .licensed_avatars(1, 0)
                .await
                .map_err(|error| error.to_string())?;
            answer(response.status, &response.data)
        },
        move |s, result: Result<Value, String>, _| {
            if s.features.avatars.owner != owner {
                return;
            }
            // Not knowing only hides the switch; the failure is in the log.
            if let Ok(json) = result {
                s.features.avatars.has_licensed =
                    json.as_array().is_some_and(|rows| !rows.is_empty());
            }
        },
    );
}
