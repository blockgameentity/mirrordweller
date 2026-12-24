//! The endpoints dialog: the list, and the form that replaces it while editing.

use std::borrow::Cow;

use rune::{El, TextEdit, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, IconButton, Kit, TextInput};

use super::frame::{self, Frame, button, button_if, note, warning, with, words};
use super::llm::{self, Draft};
use super::llm_list;
use super::llm_model as model;
use crate::state::State;
use crate::ui::{self, icons};

const MODEL_ROW: f32 = 30.0;

fn draft(s: &mut State) -> Option<&mut Draft> {
    s.features.tooldialogs.llm.draft.as_mut()
}

fn field_of(
    pick: fn(&mut Draft) -> &mut TextEdit,
) -> impl Fn(&mut State) -> &mut TextEdit + 'static {
    move |s| {
        let data = &mut s.features.tooldialogs.llm;
        match data.draft.as_mut() {
            Some(draft) => pick(draft),
            None => &mut data.spare,
        }
    }
}

fn model_row(s: &State, k: &Kit, name: &str) -> El {
    let checked = s
        .features
        .tooldialogs
        .llm
        .draft
        .as_ref()
        .is_some_and(|draft| draft.selected.iter().any(|model| model == name));
    let (toggle, remove) = (name.to_owned(), name.to_owned());
    let label = with("view.tools.llm_endpoints.models_remove", &[("model", name)]);
    row()
        .w_full()
        .h(MODEL_ROW)
        .gap(8.0)
        .items_center()
        .child(
            Checkbox::new(checked)
                .label(name.to_owned())
                .hide_label()
                .on_toggle(move |s: &mut State| {
                    if let Some(draft) = draft(s) {
                        draft.toggle(&toggle);
                    }
                })
                .build(k)
                .key(format!("llm-model:{name}")),
        )
        .child(
            el().grow(1.0)
                .shrink()
                .w(0.0)
                .child(text(name.to_owned()).font(k.ty.ui).color(k.c.text_base).truncate()),
        )
        .child(
            IconButton::new(&icons::TRASH2)
                .label(label.clone())
                .help(label)
                .on_press(move |s: &mut State| {
                    if let Some(draft) = draft(s) {
                        draft.remove(&remove);
                    }
                })
                .build(k)
                .key(format!("llm-model-remove:{name}")),
        )
}

fn models(k: &Kit, data: &llm::Llm, current: &Draft) -> Vec<El> {
    let valid = model::valid_url(&current.url.text);
    let visible = current.visible();
    let selected = current.selected.len().to_string();
    let detect = words("view.tools.llm_endpoints.detect_models");

    let head = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(text(words("view.tools.llm_endpoints.models")).font(k.ty.ui_medium).color(k.c.text_base))
        .child(spacer())
        .child(
            Button::new(detect)
                .icon(&icons::REFRESH_CW)
                .variant(ButtonVariant::Neutral)
                .disabled(!valid || data.detecting)
                .on_press_tx(llm::detect)
                .build(k)
                .key("llm-editor-detect"),
        );
    let search = TextInput::new(&current.search)
        .label(words("view.tools.llm_endpoints.models_search"))
        .placeholder(words("view.tools.llm_endpoints.models_search"))
        .width(None)
        .on_edit(field_of(|draft| &mut draft.search))
        .build(k)
        .key("llm-search");
    let shown = visible.clone();
    let tools = row()
        .w_full()
        .gap(4.0)
        .items_center()
        .child(note_line(
            k,
            with("view.tools.llm_endpoints.models_selected", &[("count", &selected)]),
        ))
        .child(spacer())
        .child(button_if(
            k,
            "llm-select-visible",
            &words("view.tools.llm_endpoints.models_select_visible"),
            ButtonVariant::Neutral,
            !visible.is_empty(),
            move |s, _tx| {
                if let Some(draft) = draft(s) {
                    draft.selected = model::merge(&[&draft.selected, &shown]);
                }
            },
        ))
        .child(button_if(
            k,
            "llm-clear",
            &words("view.tools.llm_endpoints.models_clear"),
            ButtonVariant::Neutral,
            !current.selected.is_empty(),
            |s, _tx| {
                if let Some(draft) = draft(s) {
                    draft.selected.clear();
                }
            },
        ));
    let body = if data.detecting {
        frame::waiting(k, 150.0)
    } else if visible.is_empty() {
        let key = if current.offered.is_empty() {
            "view.tools.llm_endpoints.models_empty"
        } else {
            "view.tools.llm_endpoints.models_no_matches"
        };
        el().w_full().h(150.0).center().child(note_line(k, words(key)))
    } else {
        let count = visible.len();
        let keys = visible.clone();
        el().w_full().h(150.0).child(ui::rows(
            "llm-models",
            count,
            MODEL_ROW,
            move |_s, index| Cow::Owned(keys.get(index).cloned().unwrap_or_default()),
            move |s, index| {
                let k = ui::kit(s);
                visible.get(index).map_or_else(el, |name| model_row(s, &k, name))
            },
        ))
    };
    let box_ = el().w_full().radius(8.0).border(1.0, k.c.border_muted).child(body);

    let manual = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            el().grow(1.0).shrink().w(0.0).child(
                TextInput::new(&current.manual)
                    .label(words("view.tools.llm_endpoints.models_manual"))
                    .placeholder(words("view.tools.llm_endpoints.models_manual"))
                    .width(None)
                    .on_edit(field_of(|draft| &mut draft.manual))
                    .on_submit(|s: &mut State, _tx| {
                        if let Some(draft) = draft(s) {
                            draft.add_manual();
                        }
                    })
                    .build(k)
                    .key("llm-manual"),
            ),
        )
        .child(button_if(
            k,
            "llm-manual-add",
            &words("view.tools.llm_endpoints.models_add"),
            ButtonVariant::Neutral,
            !model::parse_ids(&current.manual.text).is_empty(),
            |s, _tx| {
                if let Some(draft) = draft(s) {
                    draft.add_manual();
                }
            },
        ));
    vec![
        head,
        note(k, words("view.tools.llm_endpoints.models_description")),
        search,
        tools,
        box_,
        manual,
        note(k, words("view.tools.llm_endpoints.models_manual_hint")),
    ]
}

fn note_line(k: &Kit, words: String) -> El {
    text(words).font(k.ty.small).color(k.c.text_muted)
}

fn editor(s: &State, k: &Kit, layer: &mut Vec<El>, current: &Draft) -> Vec<El> {
    let data = &s.features.tooldialogs.llm;
    let mut presets = vec![(
        model::CUSTOM.to_owned(),
        words("view.tools.llm_endpoints.preset_custom"),
    )];
    presets.extend(model::PRESETS.iter().map(|(id, _, label, _)| {
        let label = if *id == "siliconflow" {
            words("view.tools.llm_endpoints.presets.siliconflow")
        } else {
            (*label).to_owned()
        };
        ((*id).to_owned(), label)
    }));
    let preset_label = words("view.tools.llm_endpoints.preset");
    let preset = frame::select(
        s,
        k,
        layer,
        "llm-preset",
        &preset_label,
        240.0,
        presets,
        current.preset(),
        |s, id, _tx| {
            if let Some(draft) = draft(s) {
                draft.apply_preset(&id);
            }
        },
    );

    let name_label = words("view.tools.llm_endpoints.name");
    let name = TextInput::new(&current.name)
        .label(name_label.clone())
        .width(None)
        .on_edit(field_of(|draft| &mut draft.name))
        .build(k)
        .key("llm-name");
    let url_label = words("view.tools.llm_endpoints.base_url");
    let invalid = !current.url.text.is_empty() && !model::valid_url(&current.url.text);
    let before = current.url.text.clone();
    let url = TextInput::new(&current.url)
        .label(url_label.clone())
        .placeholder("https://api.openai.com/v1")
        .width(None)
        .invalid(invalid)
        .on_edit(field_of(|draft| &mut draft.url))
        .on_change(move |s: &mut State, _tx| {
            if let Some(draft) = draft(s) {
                draft.url_changed(&before);
            }
        })
        .build(k)
        .key("llm-url");

    let key_label = words("view.tools.llm_endpoints.api_key");
    let placeholder = if current.id.is_some() {
        words("view.tools.llm_endpoints.key_preserve_placeholder")
    } else {
        "sk-...".to_owned()
    };
    let key = TextInput::new(&current.key)
        .label(key_label.clone())
        .placeholder(placeholder)
        .width(None)
        .secure()
        .disabled(current.clear_key)
        .on_edit(field_of(|draft| &mut draft.key))
        .build(k)
        .key("llm-key");
    let mut key_row = row().w_full().gap(8.0).items_center().child(el().grow(1.0).w(0.0).child(key));
    if current.id.is_some() {
        key_row = key_row.child(ui::chip(
            k,
            "llm-clear-key",
            &words("view.tools.llm_endpoints.clear_key"),
            current.clear_key,
            |s, _tx| {
                if let Some(draft) = draft(s) {
                    draft.clear_key = !draft.clear_key;
                }
            },
        ));
    }

    let mut body = vec![
        frame::field(k, &preset_label, preset),
        frame::field(k, &name_label, name),
        note(k, words("view.tools.llm_endpoints.name_description")),
        frame::field(k, &url_label, url),
    ];
    if invalid {
        body.push(warning(k, words("view.tools.llm_endpoints.base_url_invalid")));
    }
    body.push(frame::field(k, &key_label, key_row));
    body.extend(models(k, data, current));
    body
}

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.tooldialogs.llm;
    let frame = match &data.draft {
        None => Frame {
            key: "llm-endpoints",
            title: words("view.tools.llm_endpoints.title"),
            detail: Some(words("view.tools.llm_endpoints.description")),
            width: 640.0,
            body: llm_list::list(s, k),
            footer: Vec::new(),
        },
        Some(current) => {
            let body = editor(s, k, layer, current);
            let valid = model::valid_url(&current.url.text);
            Frame {
                key: "llm-endpoints",
                title: words(if current.id.is_some() {
                    "view.tools.llm_endpoints.edit"
                } else {
                    "view.tools.llm_endpoints.add"
                }),
                detail: None,
                width: 520.0,
                body,
                footer: vec![
                    button(
                        k,
                        "llm-cancel",
                        &words("common.actions.cancel"),
                        ButtonVariant::Neutral,
                        |s, _tx| llm::close_editor(s),
                    ),
                    button_if(
                        k,
                        "llm-save",
                        &words("common.actions.save"),
                        ButtonVariant::Contrast,
                        valid && !data.saving,
                        llm::save,
                    ),
                ],
            }
        }
    };
    frame.build(k, layer);
}
