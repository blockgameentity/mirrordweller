//! Reporting someone to VRChat.

use rune::{El, Tx, col};
use rune_kit::{Dialog, Kit, Select};
use serde_json::Value;

use super::dialogs::{Modal, Report, close, footer};
use super::head;
use super::host::{body, load};
use super::model::{number, text as field};
use crate::i18n;
use crate::state::State;
use crate::store::Load;

pub(super) fn open_report(s: &mut State) {
    s.features.profile.modal =
        Some(Modal::Report(Box::new(Report { load: Load::Loading, ..Report::default() })));
    load(
        s,
        "app__vrchat_auth_config_get",
        |host| async move { body(host.vrchat_config().get().await) },
        |s, result, _tx| {
            if let Some(Modal::Report(report)) = s.features.profile.modal.as_mut() {
                match result {
                    Ok(config) => {
                        report.config = config;
                        report.load = Load::Ready;
                    }
                    Err(error) => report.load = Load::Failed(error),
                }
            }
        },
    );
}

pub(super) struct Choice {
    pub value: String,
    pub label: String,
    pub tooltip: String,
    pub reasons: Vec<Choice>,
}

fn choice(value: &str, definitions: &Value) -> Choice {
    let definition = definitions.get(value).unwrap_or(&Value::Null);
    let label = field(definition, "text");
    Choice {
        value: value.to_owned(),
        label: if label.is_empty() { value.to_owned() } else { label.to_owned() },
        tooltip: field(definition, "tooltip").to_owned(),
        reasons: Vec::new(),
    }
}

/// VRChat's own list of what can be reported about a person, in its order.
pub(super) fn categories(config: &Value) -> Vec<Choice> {
    let options = config.pointer("/reportOptions/user").and_then(Value::as_object);
    let categories = config.get("reportCategories").unwrap_or(&Value::Null);
    let reasons = config.get("reportReasons").unwrap_or(&Value::Null);
    let mut found: Vec<(i64, Choice)> = options
        .into_iter()
        .flatten()
        .map(|(category, keys)| {
            let order = categories.get(category).map_or(i64::MAX, |d| {
                if d.get("order").is_some() { number(d, "order") } else { i64::MAX }
            });
            let mut entry = choice(category, categories);
            entry.reasons = keys
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|key| !key.trim().is_empty())
                .map(|key| choice(key, reasons))
                .collect();
            (order, entry)
        })
        .filter(|(_, entry)| !entry.reasons.is_empty())
        .collect();
    found.sort_by_key(|(order, _)| *order);
    found.into_iter().map(|(_, entry)| entry).collect()
}

fn send_report(s: &mut State, _tx: &mut Tx) {
    let Some(Modal::Report(report)) = s.features.profile.modal.as_mut() else { return };
    if report.sending || report.category.is_empty() || report.reason.is_empty() {
        return;
    }
    report.sending = true;
    let (category, reason) = (report.category.clone(), report.reason.clone());
    let description = report.description.text.to_owned();
    let id = s.features.profile.id.clone();
    load(
        s,
        "app__vrchat_tools_user_report",
        move |host| async move {
            let remote = host.vrchat_remote();
            body(remote.report_user(id, category, reason, description).await)
        },
        |s, result, _tx| match result {
            Ok(_) => {
                close(s);
                s.ui.toasts.success(i18n::display("dialog.user.success.report_sent"));
            }
            Err(error) => {
                if let Some(Modal::Report(report)) = s.features.profile.modal.as_mut() {
                    report.sending = false;
                }
                s.ui.toasts.error(error);
            }
        },
    );
}

fn report_select(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    (key, placeholder): (&'static str, String),
    options: &[Choice],
    chosen: &str,
    pick: impl Fn(&mut Report, String) + Clone + 'static,
) -> El {
    let labels: Vec<String> = options.iter().map(|o| o.label.clone()).collect();
    let pairs: Vec<(String, String)> =
        options.iter().map(|o| (o.label.clone(), o.value.clone())).collect();
    let current = options.iter().find(|o| o.value == chosen).map(|o| o.label.as_str());
    Select::new(key, &labels)
        .match_trigger_width()
        .menu_min_width(crate::ui::kit::menu_width(&labels))
        .appearance(rune_kit::SelectAppearance::Field)
        .fill()
        .placeholder(placeholder)
        .current(current)
        .open(s.ui.is_open(key))
        .on_toggle(move |s: &mut State| s.ui.toggle(key))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(move |s: &mut State, label, _tx| {
            s.ui.open = None;
            let found = pairs.iter().find(|(known, _)| known == label);
            if let (Some((_, value)), Some(Modal::Report(report))) =
                (found, s.features.profile.modal.as_mut())
            {
                pick(report, value.clone());
            }
        })
        .build(k, layer)
}

pub(super) fn report_dialog(s: &State, k: &Kit, layer: &mut Vec<El>, report: &Report) {
    let categories = categories(&report.config);
    let selected = categories.iter().find(|c| c.value == report.category);
    let mut content = col().w_full().gap(8.0);
    match &report.load {
        Load::Failed(error) => content = content.child(super::tabs::note(k, error)),
        Load::Loading | Load::Idle => {
            content = content.child(rune_kit::Spinner::new().build(k));
        }
        Load::Ready if categories.is_empty() => {
            content = content.child(super::tabs::note(k, &i18n::display("common.no_data")));
        }
        Load::Ready => {
            content = content.child(report_select(
                s,
                k,
                layer,
                ("report-category", i18n::display("dialog.user.report.category")),
                &categories,
                &report.category,
                |report, value| {
                    report.category = value;
                    report.reason.clear();
                },
            ));
            if let Some(category) = selected {
                if !category.tooltip.is_empty() {
                    content = content.child(super::tabs::note(k, &category.tooltip));
                }
                content = content.child(report_select(
                    s,
                    k,
                    layer,
                    ("report-reason", i18n::display("dialog.user.report.reason")),
                    &category.reasons,
                    &report.reason,
                    |report, value| report.reason = value,
                ));
                if let Some(reason) = category.reasons.iter().find(|r| r.value == report.reason) {
                    if !reason.tooltip.is_empty() {
                        content = content.child(super::tabs::note(k, &reason.tooltip));
                    }
                }
            }
            content = content.child(
                crate::ui::text_area(
                    k,
                    "report-description",
                    &i18n::display("dialog.avatar.info.sections.details"),
                    &report.description,
                    4,
                    |s| match s.features.profile.modal.as_mut() {
                        Some(Modal::Report(report)) => &mut report.description,
                        _ => &mut s.features.profile.json_search,
                    },
                ),
            );
        }
    }
    let ready = !report.sending && !report.reason.is_empty();
    // The menu entry ends in dots because it asks first; this one does it.
    let action = i18n::display("dialog.user.actions.report_user");
    let action = action.trim_end_matches(['…', '.']).to_owned();
    content = content.child(footer(k, action, ready, send_report));
    Dialog::new("profile-report", i18n::display("dialog.user.report.header"))
        .open(true)
        .description(head::name(s))
        .width(440.0)
        .fit()
        .child(super::dialogs::padded(content))
        .on_close(close)
        .build(k, layer);
}
