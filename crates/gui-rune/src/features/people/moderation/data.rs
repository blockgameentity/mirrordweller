//! Refreshing the moderation list from VRChat and lifting a moderation.

use rune::Tx;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::features::people::host::{input, value};
use crate::i18n;
use crate::moderation::{Row, row_key};
use crate::state::State;
use crate::store::Load;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Wire {
    id: String,
    r#type: String,
    source_user_id: String,
    source_display_name: String,
    target_user_id: String,
    target_display_name: String,
    created: String,
}

/// The rows of a refresh answer.
pub fn rows(answer: &Value) -> Vec<Row> {
    answer
        .get("rows")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|row| Wire::deserialize(row).ok())
        .map(|row| Row {
            id: row.id,
            moderation_type: row.r#type,
            source_user_id: row.source_user_id,
            source_display_name: row.source_display_name,
            target_user_id: row.target_user_id,
            target_display_name: row.target_display_name,
            created: row.created,
        })
        .collect()
}

pub fn refresh(s: &mut State) {
    let moderation = &mut s.features.people.moderation;
    moderation.request += 1;
    let generation = moderation.request;
    let Some(session) = &s.store.session else {
        moderation.rows.clear();
        moderation.shown.clear();
        moderation.load = Load::Idle;
        return;
    };
    let request = json!({ "userId": session.user_id, "endpoint": session.endpoint });
    moderation.load = Load::Loading;
    s.backend.call(
        "moderation_sync_refresh",
        move |host| async move {
            let output = host
                .social()
                .moderation_refresh(input(request)?)
                .await
                .map_err(|error| error.to_string())?;
            value(output)
        },
        move |s, result, _tx| {
            let moderation = &mut s.features.people.moderation;
            if moderation.request != generation {
                return;
            }
            match result {
                Ok(answer) => {
                    moderation.rows = rows(&answer);
                    moderation.load = Load::Ready;
                }
                Err(error) => {
                    moderation.rows.clear();
                    moderation.load = Load::Failed(error);
                }
            }
            super::refilter(s);
        },
    );
}

fn delete(s: &mut State, row: Row) {
    let me = s.store.me().to_owned();
    if me.is_empty() || row.source_user_id != me {
        return;
    }
    if row.target_user_id.is_empty() || row.moderation_type.is_empty() {
        return;
    }
    let key = row_key(&row);
    s.features.people.moderation.deleting = Some(key.clone());
    let name = if row.target_display_name.is_empty() {
        row.target_user_id.clone()
    } else {
        row.target_display_name.clone()
    };
    let request = json!({
        "targetUserId": row.target_user_id,
        "targetDisplayName": name,
        "type": row.moderation_type,
        "enabled": false,
    });
    let kind = row.moderation_type;
    s.backend.call(
        "moderation_sync_update",
        move |host| async move {
            let output = host
                .social()
                .moderation_update(input(request)?)
                .await
                .map_err(|error| error.to_string())?;
            value(output)
        },
        move |s, result, _tx| {
            if s.store.me() != me {
                return;
            }
            let moderation = &mut s.features.people.moderation;
            if moderation.deleting.as_ref() == Some(&key) {
                moderation.deleting = None;
            }
            match result {
                Ok(_) => {
                    moderation.detail = i18n::display_with(
                        "view.moderation.dynamic.deleted_value_for_value",
                        &[("value", &kind), ("value2", &name)],
                    );
                    refresh(s);
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

/// Asks first, unless Shift is held.
pub fn ask_delete(s: &mut State, key: &str, tx: &mut Tx) {
    let Some(row) = s.features.people.moderation.by_key(key).cloned() else { return };
    if tx.mods().shift {
        delete(s, row);
        return;
    }
    let owner = s.store.me().to_owned();
    s.ui.confirm = Some(
        crate::ui::Confirm::new(
            i18n::display("common.actions.confirm"),
            format!(
                "{}: {}",
                super::page::type_label(&row.moderation_type),
                super::page::target_name(&row)
            ),
            i18n::display("common.actions.delete"),
            move |s: &mut State, _tx| {
                if s.store.me() == owner {
                    delete(s, row.clone());
                }
            },
        )
        .danger(),
    );
}
