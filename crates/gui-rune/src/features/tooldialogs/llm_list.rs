//! The saved endpoints, each with what can be done to it.

use rune::{El, Icon, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, Kit};
use vrcx_0_assistant::LlmEndpointDto;

use super::frame::{self, button, note, warning, words};
use super::llm::{self, Draft};
use super::llm_model as model;
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;

fn action(
    k: &Kit,
    key: String,
    picture: &'static Icon,
    label: &str,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let label = words(label);
    IconButton::new(picture).label(label.clone()).help(label).on_press_tx(press).build(k).key(key)
}

fn endpoint_row(k: &Kit, endpoint: &LlmEndpointDto) -> El {
    let id = &endpoint.id;
    let key_state = words(if endpoint.has_key {
        "view.tools.llm_endpoints.key_saved"
    } else {
        "view.tools.llm_endpoints.key_empty"
    });
    let about = col()
        .grow(1.0)
        .shrink()
        .w(0.0)
        .gap(2.0)
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(text(endpoint.name.clone()).font(k.ty.ui_medium).color(k.c.text_base))
                .child(text(key_state).font(k.ty.small).color(k.c.text_faint)),
        )
        .child(note(k, endpoint.base_url.clone()))
        .child(if endpoint.models.is_empty() {
            warning(k, words("view.tools.llm_endpoints.unusable"))
        } else {
            note(k, model::summary(&endpoint.models))
        });

    let (detect, edit, remove) = (endpoint.clone(), endpoint.clone(), endpoint.clone());
    row()
        .w_full()
        .gap(4.0)
        .py(6.0)
        .items_start()
        .child(about)
        .child(action(
            k,
            format!("llm-detect:{id}"),
            &icons::REFRESH_CW,
            "view.tools.llm_endpoints.detect_models",
            move |s, tx| {
                llm::open_editor(s, Draft::edit(&detect));
                llm::detect(s, tx);
            },
        ))
        .child(action(
            k,
            format!("llm-edit:{id}"),
            &icons::PENCIL,
            "view.tools.llm_endpoints.edit",
            move |s, _tx| llm::open_editor(s, Draft::edit(&edit)),
        ))
        .child(action(
            k,
            format!("llm-delete:{id}"),
            &icons::TRASH2,
            "view.tools.llm_endpoints.delete",
            move |s, _tx| llm::ask_delete(s, remove.id.clone(), remove.name.clone()),
        ))
}

pub(super) fn list(s: &State, k: &Kit) -> Vec<El> {
    let data = &s.features.tooldialogs.llm;
    let add = Button::new(words("view.tools.llm_endpoints.add"))
        .icon(&icons::PLUS)
        .variant(ButtonVariant::Contrast)
        .on_press(|s: &mut State| llm::open_editor(s, Draft::add()))
        .build(k)
        .key("llm-add");
    match &data.load {
        Load::Failed(error) => vec![
            warning(k, error.clone()),
            frame::actions([button(
                k,
                "llm-retry",
                &words("common.action.retry"),
                ButtonVariant::Neutral,
                |s, _tx| llm::load(s),
            )]),
        ],
        Load::Idle | Load::Loading => vec![frame::waiting(k, 120.0)],
        Load::Ready if data.endpoints.is_empty() => vec![
            note(k, words("view.tools.llm_endpoints.empty_description")),
            row().w_full().child(add),
        ],
        Load::Ready => {
            let mut rows: Vec<El> =
                data.endpoints.iter().map(|endpoint| endpoint_row(k, endpoint)).collect();
            rows.push(row().w_full().child(add));
            rows
        }
    }
}
