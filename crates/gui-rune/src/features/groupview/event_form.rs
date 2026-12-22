//! Opening, saving and deleting from the event editor.

use chrono::Local;
use serde_json::{Value, json};

pub use super::event_model::Form;
use super::editor::{self, Open};
use super::model::str_of;
use super::{events, image_field};
use crate::i18n;
use crate::state::State;

pub fn open(s: &mut State, event: Option<&Value>) {
    editor::open(s, Open::Event);
    s.features.groupview.forms.event =
        event.map_or_else(|| Form::create(Local::now()), |event| Form::of(event, Local::now()));
    image_field::open(s, event.map_or("", |event| str_of(event, "imageId")));
}

pub fn submit(s: &mut State) {
    let forms = &s.features.groupview.forms;
    if forms.saving || !forms.event.faults(chrono::Utc::now()).is_empty() {
        return;
    }
    let zone = super::event_model::timezone();
    let Some(body) = forms.event.mutation(forms.images.id.text.trim(), &zone) else {
        return;
    };
    let event_id = forms.event.event_id.clone();
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    s.features.groupview.forms.saving = true;
    let group = id.clone();
    let editing = !event_id.is_empty();
    let name = if editing { "app__vrchat_tools_group_event_update" } else { "app__vrchat_tools_group_event_create" };
    s.backend.call(
        name,
        move |host| async move {
            let event = serde_json::from_value(json!(body)).map_err(|error| error.to_string())?;
            let remote = host.vrchat_remote();
            if event_id.is_empty() {
                super::api::unwrap(remote.create_group_event(group, event).await)
            } else {
                super::api::unwrap(remote.update_group_event(group, event_id, event).await)
            }
        },
        move |s, result: Result<Value, String>, _| {
            let done = i18n::display(if editing {
                "dialog.group_event_edit.edit_success"
            } else {
                "dialog.group_event_edit.create_success"
            });
            let failed = i18n::display("dialog.group_event_edit.save_error");
            if editor::done(s, &id, generation, result.map(drop), &done, &failed) {
                events::reload(s);
            }
        },
    );
}
