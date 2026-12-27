//! The small dialogs: the author's settings, a room's name and its event.

use rune::{El, ScrollSpec, TextEdit, col, row, spacer};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, TextInput};

use super::edit_event::{Event, event_list};
use super::edit_fields::{details, domains, tags};
use super::owner_model::{Details, Tags, patch};
use super::widgets::note;
use super::{actions, instance_actions};
use crate::i18n;
use crate::state::State;
use crate::store::Load;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Details,
    Tags,
    Domains,
}


/// The dialog open over the panel, with what is typed into it.
#[derive(Debug, Clone)]
pub enum Open {
    Details(Box<Details>),
    Tags(Box<Tags>),
    Domains(Vec<TextEdit>),
    Rename { location: String, name: Box<TextEdit> },
    Calendar { location: String, linked: String, load: Load, events: Vec<Event> },
}

#[derive(Debug, Clone, Default)]
pub struct Forms {
    pub open: Option<Open>,
    /// Where a text box writes when its dialog has just closed.
    pub spare: TextEdit,
}

pub fn open(s: &mut State, kind: Kind) {
    let wv = &mut s.features.worldview;
    let Some(world) = wv.world.as_ref() else {
        return;
    };
    wv.forms.open = Some(match kind {
        Kind::Details => Open::Details(Box::new(Details::of(world))),
        Kind::Tags => Open::Tags(Box::new(Tags::of(world))),
        Kind::Domains => Open::Domains(world.url_list.iter().map(|url| TextEdit::new(url.clone())).collect()),
    });
}

pub fn rename(s: &mut State, location: String) {
    let name = s
        .features
        .worldview
        .rooms
        .details
        .get(&location)
        .map(|detail| detail.text("displayName").to_owned())
        .unwrap_or_default();
    s.features.worldview.forms.open = Some(Open::Rename { location, name: Box::new(TextEdit::new(name)) });
}

pub fn close(s: &mut State) {
    s.features.worldview.forms.open = None;
}

fn rename_box(s: &mut State) -> &mut TextEdit {
    let forms = &mut s.features.worldview.forms;
    match forms.open.as_mut() {
        Some(Open::Rename { name, .. }) => name,
        _ => &mut forms.spare,
    }
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(open) = s.features.worldview.forms.open.as_ref() else {
        return;
    };
    let (title, body, action): (String, El, Option<Button>) = match open {
        Open::Details(draft) => (
            i18n::display("dialog.world.actions.edit_details"),
            details(k, draft),
            Some(save(i18n::display("common.actions.save"), save_details)),
        ),
        Open::Tags(draft) => (
            i18n::display("dialog.world.actions.change_warnings_settings_tags"),
            tags(k, draft),
            Some(save(i18n::display("common.actions.save"), save_tags)),
        ),
        Open::Domains(list) => (
            i18n::display("dialog.world.actions.change_allowed_video_player_domains"),
            domains(k, list),
            Some(save(i18n::display("common.actions.save"), save_domains)),
        ),
        Open::Rename { name, .. } => (
            i18n::display("component.instance_action_bar.rename.header"),
            col()
                .w_full()
                .gap(8.0)
                .child(note(k, &i18n::display("component.instance_action_bar.rename.description")))
                .child(TextInput::new(name).on_edit(rename_box).build(k).key("world-rename").w_full()),
            Some(save(i18n::display("common.actions.save"), save_name)),
        ),
        Open::Calendar { location, linked, load, events } => (
            i18n::display("component.instance_action_bar.calendar_link.header"),
            event_list(k, location, linked, load, events),
            None,
        ),
    };
    let mut footer = row().w_full().gap(8.0).child(spacer()).child(
        Button::new(i18n::display("common.actions.cancel"))
            .variant(ButtonVariant::Neutral)
            .on_press(close)
            .build(k)
            .key("world-edit-cancel"),
    );
    footer = footer.children(action.map(|button| button.build(k).key("world-edit-save")));
    let scroll = col().key("world-edit-scroll").w_full().shrink().min_h(0.0).max_h(crate::ui::DIALOG_BODY).scroll(ScrollSpec::default()).child(body.py(2.0));
    Dialog::new("world-edit", title)
        .open(true)
        .width(440.0)
        .fit()
        .child(col().w_full().shrink().min_h(0.0).gap(12.0).px(16.0).pb(16.0).child(scroll).child(footer))
        .on_close(close)
        .build(k, layer);
}

fn save(label: String, run: fn(&mut State)) -> Button {
    Button::new(label).variant(ButtonVariant::Contrast).on_press(run)
}

fn save_details(s: &mut State) {
    let wv = &s.features.worldview;
    let (Some(world), Some(Open::Details(draft))) = (wv.world.as_ref(), wv.forms.open.as_ref()) else {
        return;
    };
    match draft.request(world) {
        Ok(request) => {
            close(s);
            if let Some(request) = request {
                actions::save_world(s, request, "dialog.world.success.world_details_updated");
            }
        }
        Err(error) => s.ui.toasts.error(error),
    }
}

fn save_tags(s: &mut State) {
    let wv = &mut s.features.worldview;
    let (Some(world), Some(Open::Tags(draft))) = (wv.world.as_ref(), wv.forms.open.as_mut()) else {
        return;
    };
    draft.sync_content(&world.tags);
    let request = draft.request(world);
    close(s);
    actions::save_world(s, request, "dialog.world.success.world_tags_updated");
}

fn save_domains(s: &mut State) {
    let wv = &s.features.worldview;
    let (Some(world), Some(Open::Domains(list))) = (wv.world.as_ref(), wv.forms.open.as_ref()) else {
        return;
    };
    let urls: Vec<String> =
        list.iter().map(|edit| edit.text.trim().to_owned()).filter(|url| !url.is_empty()).collect();
    let mut request = patch(&world.id);
    request.url_list = Some(urls);
    close(s);
    actions::save_world(s, request, "dialog.world.success.allowed_domains_updated");
}

fn save_name(s: &mut State) {
    let Some(Open::Rename { location, name }) = s.features.worldview.forms.open.clone() else {
        return;
    };
    close(s);
    instance_actions::rename(s, location, &name.text);
}


