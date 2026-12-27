//! The schedule and room rule lists: loading, saving and editing.

use chrono::Utc;
use rune::TextEdit;
use serde_json::Value;
use vrcx_0_application_game::PresenceAutomationRuleKind as RuleKind;
use vrcx_0_core::json::RawJson;

use super::frame::words;
use super::presence_model as model;
use crate::state::State;
use crate::store::Load;

/// The text fields of the rule in the editor.
#[derive(Debug, Clone, Default)]
pub(super) struct Fields {
    pub name: TextEdit,
    pub start: TextEdit,
    pub end: TextEdit,
    pub description: TextEdit,
    pub friend_search: TextEdit,
    pub list_search: TextEdit,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Presence {
    pub time: bool,
    pub load: Load,
    pub rules: Vec<Value>,
    pub selected: String,
    pub fields: Fields,
    saving: bool,
    unsaved: bool,
    pub generation: u64,
}

impl Presence {
    pub(super) fn current(&self) -> Option<&Value> {
        self.rules.iter().find(|rule| model::id_of(rule) == self.selected)
    }

    /// Selects a rule and fills the editor's fields from it.
    pub(super) fn select(&mut self, id: &str) {
        self.selected = id.to_owned();
        let Some(rule) = self.current().or_else(|| self.rules.first()).cloned() else {
            self.selected.clear();
            self.fields = Fields::default();
            return;
        };
        self.selected = model::id_of(&rule).to_owned();
        self.fields = Fields {
            name: TextEdit::new(rule["label"].as_str().unwrap_or_default()),
            start: TextEdit::new(model::time_of(&rule, "start")),
            end: TextEdit::new(model::time_of(&rule, "end")),
            description: TextEdit::new(model::description(&rule).unwrap_or_default()),
            friend_search: TextEdit::default(),
            list_search: TextEdit::default(),
        };
    }

    fn kind(&self) -> RuleKind {
        if self.time { RuleKind::Time } else { RuleKind::Context }
    }
}

fn failed(time: bool, saving: bool) -> String {
    words(match (time, saving) {
        (true, false) => "view.tools.social_automation.failed_to_load_schedule_rules",
        (true, true) => "view.tools.social_automation.failed_to_save_schedule_rules",
        (false, false) => "view.tools.social_automation.failed_to_load_room_rules",
        (false, true) => "view.tools.social_automation.failed_to_save_room_rules",
    })
}

pub(super) fn load(s: &mut State, time: bool) {
    let generation = s.features.tooldialogs.presence.generation + 1;
    s.features.tooldialogs.presence =
        Presence { time, load: Load::Loading, generation, ..Presence::default() };
    let kind = s.features.tooldialogs.presence.kind();
    s.backend.blocking(
        "app__presence_automation_rules_get",
        move |host| host.presence_automation_rules(kind).map_err(|error| error.to_string()),
        move |s, result, _tx| {
            let data = &mut s.features.tooldialogs.presence;
            if data.generation != generation {
                return;
            }
            match result {
                Ok(rules) => {
                    data.rules = rules.into_iter().map(RawJson::into_value).collect();
                    data.load = Load::Ready;
                    data.select("");
                }
                Err(error) => data.load = Load::Failed(crate::i18n::labelled(failed(time, false), &error)),
            }
        },
    );
}

/// Writes the list. One write runs at a time, so a later edit is never
/// overtaken by an earlier one.
pub(super) fn save(s: &mut State) {
    let data = &mut s.features.tooldialogs.presence;
    if data.saving {
        data.unsaved = true;
        return;
    }
    data.saving = true;
    let (generation, kind, time) = (data.generation, data.kind(), data.time);
    let rules: Vec<RawJson> = data.rules.iter().cloned().map(RawJson::from).collect();
    s.backend.blocking(
        "app__presence_automation_rules_set",
        move |host| {
            host.set_presence_automation_rules(kind, rules).map_err(|error| error.to_string())
        },
        move |s, result, _tx| {
            let data = &mut s.features.tooldialogs.presence;
            let mine = data.generation == generation;
            if mine {
                data.saving = false;
                if std::mem::take(&mut data.unsaved) {
                    save(s);
                    return;
                }
            }
            match result {
                Ok(rules) if mine => {
                    crate::features::tools::refresh_status(s);
                    s.features.tooldialogs.presence.rules =
                        rules.into_iter().map(RawJson::into_value).collect();
                }
                Ok(_) => {}
                Err(error) => s.ui.toasts.error(crate::i18n::labelled(failed(time, true), &error)),
            }
        },
    );
}

/// Changes the rule in the editor and saves.
pub(super) fn change(s: &mut State, apply: impl FnOnce(&mut Value)) {
    let data = &mut s.features.tooldialogs.presence;
    let selected = data.selected.clone();
    let Some(rule) = data.rules.iter_mut().find(|rule| model::id_of(rule) == selected) else {
        return;
    };
    apply(rule);
    if !data.time {
        model::rebuild(rule);
    }
    save(s);
}

pub(super) fn set_enabled(s: &mut State, id: &str, on: bool) {
    let data = &mut s.features.tooldialogs.presence;
    if let Some(rule) = data.rules.iter_mut().find(|rule| model::id_of(rule) == id) {
        rule["enabled"] = Value::Bool(on);
        save(s);
    }
}

pub(super) fn add(s: &mut State) {
    let now = Utc::now();
    let millis = u64::try_from(now.timestamp_millis()).unwrap_or(0);
    let salt = u64::from(now.timestamp_subsec_nanos());
    let data = &mut s.features.tooldialogs.presence;
    let rule = if data.time {
        model::new_time_rule(
            &words("view.tools.social_automation.scheduled_presence_default"),
            millis,
            salt,
        )
    } else {
        model::new_context_rule(
            &words("view.tools.social_automation.room_rule_default"),
            millis,
            salt,
        )
    };
    let id = model::id_of(&rule).to_owned();
    data.rules.push(rule);
    data.select(&id);
    save(s);
}

pub(super) fn remove(s: &mut State, id: &str) {
    let data = &mut s.features.tooldialogs.presence;
    let Some(index) = data.rules.iter().position(|rule| model::id_of(rule) == id) else {
        return;
    };
    data.rules.remove(index);
    if data.selected == id {
        let next = data.rules.get(index.min(data.rules.len().saturating_sub(1)));
        let next = next.map(|rule| model::id_of(rule).to_owned()).unwrap_or_default();
        data.select(&next);
    }
    save(s);
}
