//! The dialog that adds something to favorite groups, moves it between them or
//! takes it out.

use rune::{TextEdit, Tx};

use super::model::{self, GroupView, Src};
use super::ops;
use crate::favorites::Kind;
use crate::i18n;
use crate::state::State;

#[derive(Debug, Clone, Default)]
pub struct Edit {
    pub kind: Kind,
    pub id: String,
    pub name: String,
    /// A VRChat change is on its way.
    pub busy: bool,
    /// The field for a new local group is shown.
    pub naming: bool,
    pub new_group: TextEdit,
}

pub fn open(s: &mut State, kind: Kind, id: &str, name: &str) {
    if id.is_empty() {
        return;
    }
    s.ui.open = None;
    s.features.favorites.edit = Some(Edit {
        kind,
        id: id.to_owned(),
        name: name.to_owned(),
        ..Edit::default()
    });
    super::data::load_local(s, kind);
}

/// The VRChat groups to offer, with the one holding the thing even when the
/// runtime does not list it.
#[must_use]
pub fn remote_choices(s: &State, kind: Kind, id: &str) -> (Vec<GroupView>, Option<String>) {
    let mut groups = model::remote_groups(s, kind);
    let current = model::remote_entry(s, id)
        .map(model::entry_group)
        .filter(|key| !key.is_empty());
    if let Some(key) = &current {
        if !groups.iter().any(|group| &group.key == key) {
            let tail = key.rsplit(':').next().unwrap_or_default().to_owned();
            groups.push(GroupView {
                src: Src::Remote,
                key: key.clone(),
                api_name: tail.clone(),
                label: tail,
                ..GroupView::default()
            });
        }
    }
    (groups, current)
}

/// Ticking a VRChat group moves the thing there; unticking removes it.
pub fn pick_remote(s: &mut State, key: &str) {
    let Some(edit) = s.features.favorites.edit.as_ref().filter(|edit| !edit.busy) else {
        return;
    };
    let (kind, id) = (edit.kind, edit.id.clone());
    let (groups, current) = remote_choices(s, kind, &id);
    let find = |key: &str| groups.iter().find(|group| group.key == key).cloned();
    let from = current.as_deref().and_then(find);
    let to = if current.as_deref() == Some(key) { None } else { find(key) };
    if from.is_none() && to.is_none() {
        return;
    }
    if let Some(edit) = &mut s.features.favorites.edit {
        edit.busy = true;
    }
    let target = id.clone();
    ops::change_remote(s, kind, id, from, to, move |s, _| {
        if let Some(edit) = &mut s.features.favorites.edit {
            if edit.id == target {
                edit.busy = false;
            }
        }
    });
}

pub fn toggle_local(s: &mut State, group_id: i64) {
    let Some(edit) = &s.features.favorites.edit else { return };
    let (kind, id) = (edit.kind, edit.id.clone());
    let on = !s.features.favorites.local[kind as usize].has(&group_id.to_string(), &id);
    ops::set_local(s, kind, id, group_id, on);
}

/// The default group of someone who has none yet.
pub fn add_to_default(s: &mut State) {
    let Some(edit) = &s.features.favorites.edit else { return };
    ops::add_to_new_group(s, edit.kind, edit.id.clone(), "Favorites".to_owned());
}

pub fn submit_new_group(s: &mut State, _tx: &mut Tx) {
    let Some(edit) = &s.features.favorites.edit else { return };
    let (kind, id) = (edit.kind, edit.id.clone());
    let name = edit.new_group.text.trim().to_owned();
    if name.is_empty() {
        s.ui.toasts.error(i18n::display("view.favorites.modal.enter_the_new_local_group_name"));
        return;
    }
    if let Some(message) = ops::name_taken(s, kind, &name) {
        s.ui.toasts.error(message);
        return;
    }
    if let Some(edit) = &mut s.features.favorites.edit {
        edit.naming = false;
        edit.new_group = TextEdit::default();
    }
    ops::add_to_new_group(s, kind, id, name);
}
