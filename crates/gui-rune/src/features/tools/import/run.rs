//! The work the runtime does for the page: looking ids up and importing them.

use rune::Tx;
use serde_json::json;
use vrcx_0_application::favorites::{
    FavoriteImportLocation, FavoriteImportOperation, FavoriteImportStartInput,
    FavoriteImportTarget,
};

use super::{Operation, Row, Run, Status, account, check_account, id_kind, slice};
use crate::backend::events::Event;
use crate::favorites::Kind;
use crate::features::favorites::model::entity_kind;
use crate::i18n;
use crate::state::State;

/// Where the rows would go, when a group is chosen.
fn target(s: &State) -> Option<FavoriteImportTarget> {
    let import = &s.features.tools.import;
    if import.local {
        return import.local_group.map(|id| FavoriteImportTarget {
            location: FavoriteImportLocation::Local,
            group: id.to_string(),
            favorite_type: None,
        });
    }
    let group = remote_groups(s).iter().find(|group| group.name == import.remote_group)?;
    // The key is `type:name`; VRC+ world groups have their own type.
    let prefix = group.key.split(':').next().unwrap_or_default();
    let favorite_type = serde_json::from_value(json!(prefix))
        .or_else(|_| serde_json::from_value(json!(import.kind.key())))
        .ok();
    Some(FavoriteImportTarget {
        location: FavoriteImportLocation::Remote,
        group: group.name.clone(),
        favorite_type,
    })
}

pub fn remote_groups(s: &State) -> &[crate::store::FavoriteGroup] {
    let favorites = &s.store.favorites;
    match s.features.tools.import.kind {
        Kind::Friend => &favorites.friend_groups,
        Kind::World => &favorites.world_groups,
        Kind::Avatar => &favorites.avatar_groups,
    }
}

pub fn can_import(s: &State) -> bool {
    let import = &s.features.tools.import;
    !import.rows.is_empty() && import.run.is_none() && target(s).is_some()
}

/// Looks up the ids in the box.
pub fn process(s: &mut State) {
    let import = slice(s);
    if import.run.is_some() {
        return;
    }
    import.errors.clear();
    let ids = import.pending();
    if !ids.is_empty() {
        start(s, Operation::Hydrate, ids, None);
    }
}

pub fn import(s: &mut State) {
    if !can_import(s) {
        return;
    }
    let target = target(s);
    let ids = slice(s).rows.iter().map(|row| row.id.clone()).collect();
    start(s, Operation::Import, ids, target);
}

fn start(s: &mut State, operation: Operation, ids: Vec<String>, target: Option<FavoriteImportTarget>) {
    let owner = account(s);
    let import = slice(s);
    import.owner = Some(owner);
    let session = import.session;
    let kind = import.kind;
    import.run = Some(Run {
        operation,
        kind,
        id: String::new(),
        applied: 0,
        processed: 0,
        total: u32::try_from(ids.len()).unwrap_or(u32::MAX),
        remote: target
            .as_ref()
            .is_some_and(|target| target.location == FavoriteImportLocation::Remote),
    });
    let input = FavoriteImportStartInput {
        kind: entity_kind(kind),
        operation: match operation {
            Operation::Hydrate => FavoriteImportOperation::Hydrate,
            Operation::Import => FavoriteImportOperation::Import,
        },
        ids,
        target,
    };
    s.backend.blocking(
        "app__favorite_import_start",
        move |host| {
            let status = host.favorite_import_start(input).map_err(|error| error.to_string())?;
            serde_json::to_value(status).map_err(|error| error.to_string())
        },
        move |s, result, tx| {
            if slice(s).session != session {
                return;
            }
            match result.and_then(|value| {
                serde_json::from_value::<Status>(value).map_err(|error| error.to_string())
            }) {
                Ok(status) => apply(s, &status, tx),
                Err(error) => {
                    slice(s).run = None;
                    slice(s).fail("", &error);
                }
            }
        },
    );
}

/// Takes what is new in a status report.
pub fn apply(s: &mut State, status: &Status, tx: &mut Tx) {
    let import = slice(s);
    let Some(run) = import.run.as_mut() else { return };
    // An event can overtake the answer that names the run.
    if run.id.is_empty() {
        let operation = if status.operation == "import" {
            Operation::Import
        } else {
            Operation::Hydrate
        };
        if operation != run.operation || status.kind != run.kind.key() {
            return;
        }
        run.id = status.run_id.clone();
    } else if run.id != status.run_id {
        return;
    }
    run.processed = status.processed;
    run.total = status.total;
    let (operation, from, remote, kind) = (run.operation, run.applied, run.remote, run.kind);
    run.applied = from.max(status.items.len());
    for item in status.items.iter().skip(from) {
        if item.state == "failed" {
            import.fail(&item.id, &item.message);
        } else if operation == Operation::Hydrate {
            if !import.rows.iter().any(|row| row.id == item.id) {
                import.rows.push(Row::read(kind, &item.id, item.entity.as_ref()));
            }
        } else {
            import.rows.retain(|row| row.id != item.id);
        }
    }
    if status.active() {
        return;
    }
    import.run = None;
    if status.status == "error" {
        if let Some(error) = &status.last_error {
            import.fail("", error);
        }
    }
    dismiss(s, status.run_id.clone());
    if operation == Operation::Import && status.succeeded > 0 {
        finished(s, kind, remote, status.succeeded, tx);
    }
}

fn finished(s: &mut State, kind: Kind, remote: bool, count: u32, tx: &mut Tx) {
    let label = id_kind(kind).label();
    let title = i18n::display_with(
        "service.favorite_import_service.dynamic.value_import_complete",
        &[("value", label)],
    );
    let detail = i18n::display_with(
        "service.favorite_import_service.dynamic.value_item_s_imported",
        &[("value", &count.to_string())],
    );
    s.ui.toasts.success(format!("{title}. {detail}"));
    // The runtime does not announce what an import added, so ask for a re-read.
    let payload = json!({
        "ownerUserId": s.store.me(),
        "kind": kind.key(),
        "local": !remote,
        "remote": remote,
        "requiresRefresh": true,
        "changes": [],
    });
    let event = Event { name: "favoritesChanged".to_owned(), payload };
    crate::backend::events::apply(s, &event, tx);
}

fn dismiss(s: &State, run_id: String) {
    s.backend.send("app__favorite_import_dismiss", move |host| async move {
        Ok::<_, String>(host.favorite_import_dismiss(&run_id))
    });
}

/// Stops the work under way, keeping the box and the table.
pub fn cancel(s: &mut State) {
    let import = slice(s);
    if import.run.take().is_none() {
        return;
    }
    import.session += 1;
    s.backend.send("app__favorite_import_cancel", |host| async move {
        let status = host.favorite_import_cancel();
        host.favorite_import_dismiss(&status.run_id);
        Ok::<_, String>(())
    });
}

pub fn on_event(s: &mut State, event: &Event, tx: &mut Tx) {
    check_account(s);
    if event.name == "favoriteImportStatus" && slice(s).run.is_some() {
        if let Some(status) = event.decode::<Status>() {
            apply(s, &status, tx);
        }
    }
}
