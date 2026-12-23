//! LLM endpoints: the saved ones and the one being added or edited.

use rune::{TextEdit, Tx};
use vrcx_0_assistant::{LlmEndpointDetectModelsInput, LlmEndpointDto, LlmEndpointUpsertInput};
use vrcx_0_contracts::llm::LlmModelReasoning;

use super::frame::{with, words};
use super::llm_model as model;
use crate::state::State;
use crate::store::Load;
use crate::ui::Confirm;

#[derive(Debug, Clone, Default)]
pub(super) struct Draft {
    /// `None` while adding.
    pub id: Option<String>,
    pub saved_url: String,
    pub name: TextEdit,
    pub url: TextEdit,
    pub key: TextEdit,
    pub clear_key: bool,
    pub selected: Vec<String>,
    /// Every model on offer: detected, typed or saved.
    pub offered: Vec<String>,
    pub reasoning: Option<Vec<LlmModelReasoning>>,
    pub search: TextEdit,
    pub manual: TextEdit,
}

impl Draft {
    pub(super) fn add() -> Self {
        let mut draft = Self::default();
        draft.apply_preset("openai");
        draft
    }

    pub(super) fn edit(endpoint: &LlmEndpointDto) -> Self {
        Self {
            id: Some(endpoint.id.clone()),
            saved_url: endpoint.base_url.clone(),
            name: TextEdit::new(endpoint.name.clone()),
            url: TextEdit::new(endpoint.base_url.clone()),
            key: TextEdit::new(endpoint.api_key.clone()),
            selected: endpoint.models.clone(),
            offered: model::merge(&[&endpoint.models]),
            ..Self::default()
        }
    }

    pub(super) fn preset(&self) -> &'static str {
        model::preset_of(&self.url.text, &self.name.text)
    }

    /// Fills the fields of a preset, or clears them for a custom endpoint.
    pub(super) fn apply_preset(&mut self, id: &str) {
        let preset = model::PRESETS.iter().find(|(preset, ..)| *preset == id);
        let (name, url) = preset.map_or(("", ""), |(_, name, _, url)| (*name, *url));
        if preset.is_none() || model::base(&self.url.text) != model::base(url) {
            self.key = TextEdit::default();
            self.clear_key = false;
        }
        self.name = TextEdit::new(name);
        self.url = TextEdit::new(url);
        self.forget_models();
    }

    fn forget_models(&mut self) {
        self.selected.clear();
        self.offered.clear();
        self.reasoning = None;
        self.search = TextEdit::default();
        self.manual = TextEdit::default();
    }

    /// A key typed for one server must not go to another.
    pub(super) fn url_changed(&mut self, before: &str) {
        if model::base(before) != model::base(&self.url.text) {
            self.key = TextEdit::default();
            self.clear_key = false;
            self.reasoning = None;
        }
    }

    pub(super) fn visible(&self) -> Vec<String> {
        let wanted = self.search.text.trim().to_lowercase();
        self.offered
            .iter()
            .filter(|model| model.to_lowercase().contains(&wanted))
            .cloned()
            .collect()
    }

    pub(super) fn toggle(&mut self, name: &str) {
        if let Some(index) = self.selected.iter().position(|model| model == name) {
            self.selected.remove(index);
        } else {
            self.selected.push(name.to_owned());
            self.selected = model::merge(&[&self.selected]);
        }
    }

    pub(super) fn remove(&mut self, name: &str) {
        self.selected.retain(|model| model != name);
        self.offered.retain(|model| model != name);
    }

    pub(super) fn add_manual(&mut self) {
        let ids = model::parse_ids(&self.manual.text);
        self.selected = model::merge(&[&self.selected, &ids]);
        self.offered = model::merge(&[&self.offered, &ids]);
        self.manual = TextEdit::default();
        self.search = TextEdit::default();
    }

    /// The saved key is used unless something about the target changed.
    pub(super) fn detect_input(&self) -> LlmEndpointDetectModelsInput {
        let saved = self.id.is_some()
            && !self.clear_key
            && self.key.text.trim().is_empty()
            && model::base(&self.url.text) == model::base(&self.saved_url);
        let typed = |edit: &TextEdit| {
            let text = edit.text.trim();
            (!saved && !text.is_empty()).then(|| text.to_owned())
        };
        LlmEndpointDetectModelsInput {
            id: if saved { self.id.clone() } else { None },
            base_url: typed(&self.url),
            api_key: typed(&self.key),
            persist: Some(false),
        }
    }

    fn target(&self) -> (Option<String>, String, String, bool) {
        (
            self.id.clone(),
            self.url.text.trim().to_owned(),
            self.key.text.trim().to_owned(),
            self.clear_key,
        )
    }

    pub(super) fn upsert(&self) -> LlmEndpointUpsertInput {
        let typed = model::parse_ids(&self.manual.text);
        LlmEndpointUpsertInput {
            id: self.id.clone(),
            name: self.name.text.trim().to_owned(),
            base_url: self.url.text.trim().to_owned(),
            api_key: model::key_input(self.id.is_some(), self.clear_key, &self.key.text),
            models: model::merge(&[&self.selected, &typed]),
            model_reasoning: self.reasoning.clone(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct Llm {
    pub load: Load,
    pub endpoints: Vec<LlmEndpointDto>,
    pub draft: Option<Draft>,
    pub detecting: bool,
    pub saving: bool,
    /// Takes the keystrokes of a field whose editor has closed.
    pub spare: TextEdit,
    generation: u64,
}

pub(super) fn load(s: &mut State) {
    let generation = s.features.tooldialogs.llm.generation + 1;
    s.features.tooldialogs.llm = Llm { load: Load::Loading, generation, ..Llm::default() };
    list(s, generation);
}

fn list(s: &mut State, generation: u64) {
    s.backend.call(
        "app__llm_endpoint_list",
        |host| async move {
            let assistant = host.assistant().await?;
            assistant.endpoint_list().map_err(|error| error.to_string())
        },
        move |s, result, _tx| {
            let data = &mut s.features.tooldialogs.llm;
            if data.generation != generation {
                return;
            }
            match result {
                Ok(endpoints) => {
                    data.endpoints = endpoints;
                    data.load = Load::Ready;
                }
                Err(error) => data.load = Load::Failed(error),
            }
        },
    );
}

fn step(s: &mut State) -> u64 {
    let data = &mut s.features.tooldialogs.llm;
    data.generation += 1;
    data.detecting = false;
    data.generation
}

pub(super) fn open_editor(s: &mut State, draft: Draft) {
    step(s);
    s.features.tooldialogs.llm.draft = Some(draft);
}

pub(super) fn close_editor(s: &mut State) {
    step(s);
    s.features.tooldialogs.llm.draft = None;
}

pub(super) fn detect(s: &mut State, _tx: &mut Tx) {
    let generation = step(s);
    let data = &mut s.features.tooldialogs.llm;
    let Some(draft) = &data.draft else {
        return;
    };
    let target = draft.target();
    let input = draft.detect_input();
    data.detecting = true;
    s.backend.call(
        "app__llm_endpoint_detect_models",
        move |host| async move {
            let assistant = host.assistant().await?;
            assistant.endpoint_detect_models(input).await.map_err(|error| error.to_string())
        },
        move |s, result, _tx| {
            let data = &mut s.features.tooldialogs.llm;
            if data.generation != generation {
                return;
            }
            data.detecting = false;
            // An answer about another address or key says nothing about this one.
            let Some(draft) = data.draft.as_mut().filter(|draft| draft.target() == target) else {
                return;
            };
            match result {
                Ok(found) => {
                    draft.offered = model::merge(&[&found.models, &draft.selected]);
                    draft.reasoning = Some(found.model_reasoning);
                    let count = found.models.len().to_string();
                    s.ui.toasts.success(if found.models.is_empty() {
                        words("view.tools.llm_endpoints.no_models_detected")
                    } else {
                        with("view.tools.llm_endpoints.models_detected", &[("count", &count)])
                    });
                }
                Err(error) => s.ui.toasts.error(format!(
                    "{} {error}",
                    words("view.tools.llm_endpoints.detect_failed")
                )),
            }
        },
    );
}

pub(super) fn save(s: &mut State, _tx: &mut Tx) {
    let data = &mut s.features.tooldialogs.llm;
    let Some(draft) = &data.draft else {
        return;
    };
    if data.saving || !model::valid_url(&draft.url.text) {
        return;
    }
    let input = draft.upsert();
    let usable = !input.models.is_empty();
    data.saving = true;
    let generation = data.generation;
    s.backend.call(
        "app__llm_endpoint_upsert",
        move |host| async move {
            let assistant = host.assistant().await?;
            assistant.endpoint_upsert(input).map_err(|error| error.to_string())
        },
        move |s, result, _tx| {
            s.features.tooldialogs.llm.saving = false;
            match result {
                Ok(_) => {
                    crate::features::tools::refresh_status(s);
                    s.ui.toasts.success(words(if usable {
                        "view.tools.llm_endpoints.saved"
                    } else {
                        "view.tools.llm_endpoints.saved_unusable"
                    }));
                    if s.features.tooldialogs.llm.generation == generation {
                        close_editor(s);
                        let now = s.features.tooldialogs.llm.generation;
                        list(s, now);
                    }
                }
                Err(error) => s.ui.toasts.error(format!(
                    "{} {error}",
                    words("view.tools.llm_endpoints.save_failed")
                )),
            }
        },
    );
}

pub(super) fn ask_delete(s: &mut State, id: String, name: String) {
    let title = words("view.tools.llm_endpoints.delete");
    s.ui.confirm = Some(
        Confirm::new(title.clone(), name, title, move |s: &mut State, _tx: &mut Tx| {
            delete(s, id.clone());
        })
        .danger(),
    );
}

fn delete(s: &mut State, id: String) {
    s.backend.call(
        "app__llm_endpoint_delete",
        move |host| async move {
            let assistant = host.assistant().await?;
            assistant.endpoint_delete(&id).map_err(|error| error.to_string())
        },
        |s, result, _tx| match result {
            Ok(()) => {
                s.ui.toasts.success(words("view.tools.llm_endpoints.deleted"));
                crate::features::tools::refresh_status(s);
                let now = s.features.tooldialogs.llm.generation;
                list(s, now);
            }
            Err(error) => s.ui.toasts.error(format!(
                "{} {error}",
                words("view.tools.llm_endpoints.delete_failed")
            )),
        },
    );
}
