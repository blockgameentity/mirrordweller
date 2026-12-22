//! The avatars worn lately.

use serde_json::Value;

use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::Confirm;

pub const CAPACITY: i64 = 100;

#[derive(Debug, Clone, Default)]
pub struct History {
    pub load: Load,
    pub rows: Vec<Value>,
}

pub fn load(s: &mut State) {
    let me = s.store.me().to_owned();
    if me.is_empty() {
        return;
    }
    let history = &mut s.features.favorites.history;
    if history.load != Load::Ready {
        history.load = Load::Loading;
    }
    let user = me.clone();
    s.backend.blocking(
        "app__avatar_history_list",
        move |host| {
            let rows = host
                .local_data()
                .avatar_history_list(user, CAPACITY)
                .map_err(|error| error.to_string())?;
            rows.iter()
                .map(|row| serde_json::to_value(row).map_err(|error| error.to_string()))
                .collect::<Result<Vec<Value>, String>>()
        },
        move |s, result: Result<Vec<Value>, String>, _| {
            if s.store.me() != me {
                return;
            }
            let history = &mut s.features.favorites.history;
            match result {
                Ok(rows) => *history = History { load: Load::Ready, rows },
                Err(error) => {
                    history.load = Load::Failed(error.clone());
                    s.ui.toasts.error(error);
                }
            }
        },
    );
}

pub fn ask_clear(s: &mut State) {
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("view.favorites.modal.clear_avatar_history"),
            i18n::display("view.favorites.modal.clear_local_avatar_history"),
            i18n::display("common.actions.clear"),
            |s: &mut State, _| clear(s),
        )
        .danger(),
    );
}

fn clear(s: &mut State) {
    let me = s.store.me().to_owned();
    s.backend.blocking(
        "app__avatar_history_clear",
        move |host| {
            host.local_data()
                .avatar_history_clear(me)
                .map(|_| ())
                .map_err(|error| error.to_string())
        },
        |s, result: Result<(), String>, _| match result {
            Ok(()) => {
                s.features.favorites.history.rows.clear();
                let said = "view.favorite.success.avatar_history_cleared";
                s.ui.toasts.success(i18n::display(said));
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}
