//! Collections of groups kept on this machine.

use std::collections::BTreeMap;

use rune::TextEdit;
use serde_json::Value;
use vrcx_0_application::social::VrchatGroupProfileInput;
use vrcx_0_contracts::{
    SavedGroupCollectionCreateInput, SavedGroupCollectionDeleteInput,
    SavedGroupFavoriteRemoveInput,
};

use super::host::answer;
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::Confirm;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Collection {
    pub id: String,
    pub name: String,
    pub group_ids: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Saved {
    pub load: Load,
    pub collections: Vec<Collection>,
    pub selected: Option<String>,
    pub search: TextEdit,
    /// The field of the "new collection" dialog, while it is open.
    pub naming: Option<TextEdit>,
    /// Group objects by id; `Null` while a group has not answered.
    pub groups: BTreeMap<String, Value>,
}

impl Saved {
    /// The collection shown: the chosen one, else the first.
    #[must_use]
    pub fn current(&self) -> Option<&Collection> {
        self.collections
            .iter()
            .find(|collection| Some(&collection.id) == self.selected.as_ref())
            .or_else(|| self.collections.first())
    }
}

fn slice(s: &mut State) -> &mut Saved {
    &mut s.features.favorites.saved
}

pub fn load(s: &mut State) {
    let saved = slice(s);
    if saved.load != Load::Ready {
        saved.load = Load::Loading;
    }
    s.backend.blocking(
        "app__saved_group_favorites_get",
        |host| {
            let snapshot = host
                .local_data()
                .saved_group_favorites_snapshot()
                .map_err(|error| error.to_string())?;
            Ok::<_, String>(
                snapshot
                    .collections
                    .into_iter()
                    .map(|it| Collection { id: it.id, name: it.name, group_ids: it.group_ids })
                    .collect::<Vec<_>>(),
            )
        },
        |s, result: Result<Vec<Collection>, String>, _| match result {
            Ok(collections) => {
                let saved = slice(s);
                saved.collections = collections;
                saved.load = Load::Ready;
                profiles(s);
            }
            Err(error) => slice(s).load = Load::Failed(error),
        },
    );
}

/// Asks for the groups of the shown collection that are not known yet.
pub fn profiles(s: &mut State) {
    let saved = slice(s);
    let wanted: Vec<String> = saved
        .current()
        .map(|collection| collection.group_ids.clone())
        .unwrap_or_default()
        .into_iter()
        .filter(|id| !saved.groups.contains_key(id))
        .collect();
    for id in wanted {
        slice(s).groups.insert(id.clone(), Value::Null);
        let input = VrchatGroupProfileInput { group_id: id.clone(), include_roles: false };
        s.backend.call(
            "app__vrchat_group_profile_get",
            move |host| async move { answer(host.groups().get(input).await) },
            move |s, result: Result<Value, String>, _| {
                // Without an answer the card keeps the group's id.
                if let Ok(group) = result {
                    slice(s).groups.insert(id, group);
                }
            },
        );
    }
}

fn changed(s: &mut State, result: Result<(), String>) {
    if let Err(error) = result {
        s.ui.toasts.error(error);
    }
    load(s);
}

pub fn select(s: &mut State, id: &str) {
    let saved = slice(s);
    saved.selected = Some(id.to_owned());
    saved.search = TextEdit::default();
    profiles(s);
}

pub fn submit_new(s: &mut State) {
    let Some(naming) = &slice(s).naming else { return };
    let name = naming.text.trim().to_owned();
    if name.is_empty() {
        return;
    }
    slice(s).naming = None;
    s.backend.blocking(
        "app__saved_group_collection_create",
        move |host| {
            host.local_data()
                .saved_group_collection_create(SavedGroupCollectionCreateInput { name })
                .map(|_| ())
                .map_err(|error| error.to_string())
        },
        |s, result: Result<(), String>, _| changed(s, result),
    );
}

pub fn ask_delete(s: &mut State, id: &str) {
    let Some(found) = slice(s).collections.iter().find(|it| it.id == id).cloned() else {
        return;
    };
    let count = found.group_ids.len().to_string();
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("saved_group_favorites.delete_title"),
            i18n::display_with(
                "saved_group_favorites.delete_description",
                &[("name", &found.name), ("count", &count)],
            ),
            i18n::display("common.actions.delete"),
            move |s: &mut State, _| {
                let input =
                    SavedGroupCollectionDeleteInput { collection_id: found.id.clone() };
                s.backend.blocking(
                    "app__saved_group_collection_delete",
                    move |host| {
                        host.local_data()
                            .saved_group_collection_delete(input)
                            .map(|_| ())
                            .map_err(|error| error.to_string())
                    },
                    |s, result: Result<(), String>, _| changed(s, result),
                );
            },
        )
        .danger(),
    );
}

pub fn remove(s: &mut State, group_id: &str) {
    let input = SavedGroupFavoriteRemoveInput { group_id: group_id.to_owned() };
    s.backend.blocking(
        "app__saved_group_favorite_remove",
        move |host| {
            host.local_data()
                .saved_group_favorite_remove(input)
                .map(|_| ())
                .map_err(|error| error.to_string())
        },
        |s, result: Result<(), String>, _| changed(s, result),
    );
}
