//! Sending pictures to Discord webhooks: the channels, sending and history.

use std::sync::Arc;
use std::time::{Duration, Instant};

use rune::TextEdit;
use vrcx_0_core::screenshots::{
    ScreenshotShareFacts, ScreenshotShareFields, ScreenshotShareRecord, ScreenshotShareTarget,
    ScreenshotShareTargetInput,
};

use super::{print, share_messages};
use crate::i18n::{display, display_with};
use crate::state::State;

/// The dialog that sends to one channel.
#[derive(Debug, Clone)]
pub struct Send {
    pub paths: Vec<String>,
    pub target: String,
    pub fields: ScreenshotShareFields,
    pub remember: bool,
    pub facts: Arc<Vec<ScreenshotShareFacts>>,
}

/// A channel being added or changed.
#[derive(Debug, Clone, Default)]
pub struct Draft {
    pub id: Option<String>,
    pub name: TextEdit,
    pub url: TextEdit,
    pub fields: ScreenshotShareFields,
    pub quick: bool,
    pub saving: bool,
    pub error: Option<String>,
}

/// The dialog listing the channels and what was sent.
#[derive(Debug, Clone, Default)]
pub struct Manage {
    pub history_tab: bool,
    pub draft: Option<Draft>,
    pub history: Option<Arc<Vec<ScreenshotShareRecord>>>,
    pub history_failed: bool,
    pub retracting: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Share {
    pub targets: Arc<Vec<ScreenshotShareTarget>>,
    pub loaded: bool,
    pub send: Option<Send>,
    pub manage: Option<Manage>,
    pub sending: bool,
    /// Channel, files done and files in all, once sending takes a while.
    pub progress: Option<(String, u32, u32)>,
}

pub fn load_targets(s: &mut State) {
    if s.features.media.share.loaded {
        return;
    }
    s.backend.blocking(
        "app__get_screenshot_share_targets",
        |host| host.screenshots().share_targets(),
        |s, result, _tx| {
            if let Ok(targets) = result {
                s.features.media.share.targets = Arc::new(targets);
                s.features.media.share.loaded = true;
            }
        },
    );
}

fn upsert(s: &mut State, saved: ScreenshotShareTarget) {
    let targets = Arc::make_mut(&mut s.features.media.share.targets);
    match targets.iter_mut().find(|target| target.id == saved.id) {
        Some(target) => *target = saved,
        None => targets.push(saved),
    }
}

/// Saves a channel; `from_draft` closes the form or shows why it could not.
pub fn save(s: &mut State, input: ScreenshotShareTargetInput, from_draft: bool) {
    s.backend.call(
        "app__save_screenshot_share_target",
        move |host| async move { host.screenshots().save_share_target(input).await },
        move |s, result, _tx| {
            let draft = s.features.media.share.manage.as_mut().filter(|_| from_draft);
            match result {
                Ok(saved) => {
                    if let Some(manage) = draft {
                        manage.draft = None;
                    }
                    upsert(s, saved);
                }
                Err(error) => {
                    let text = share_messages::error_text(&error.to_string());
                    match draft.and_then(|manage| manage.draft.as_mut()) {
                        Some(draft) => {
                            draft.saving = false;
                            draft.error = Some(text);
                        }
                        None => s.ui.toasts.error(text),
                    }
                }
            }
        },
    );
}

pub fn delete_target(s: &mut State, id: String) {
    let gone = id.clone();
    s.backend.blocking(
        "app__delete_screenshot_share_target",
        move |host| host.screenshots().delete_share_target(&id),
        move |s, result, _tx| match result {
            Ok(()) => Arc::make_mut(&mut s.features.media.share.targets)
                .retain(|target| target.id != gone),
            Err(error) => s.ui.toasts.error(share_messages::error_text(&error.to_string())),
        },
    );
}

pub fn load_history(s: &mut State) {
    if let Some(manage) = &mut s.features.media.share.manage {
        manage.history = None;
        manage.history_failed = false;
    }
    s.backend.blocking(
        "app__get_screenshot_share_history",
        |host| host.screenshots().share_history(),
        |s, result, _tx| {
            let Some(manage) = &mut s.features.media.share.manage else { return };
            match result {
                Ok(records) => manage.history = Some(Arc::new(records)),
                Err(_) => manage.history_failed = true,
            }
        },
    );
}

/// Deletes sent messages from Discord.
pub fn retract(s: &mut State, records: Vec<ScreenshotShareRecord>, undo: bool) {
    if let Some(manage) = &mut s.features.media.share.manage {
        manage.retracting = records.first().map(|record| record.id.clone());
    }
    s.backend.call(
        "app__delete_screenshot_share_record",
        move |host| async move {
            let mut gone = Vec::new();
            for record in records {
                match host.screenshots().delete_share_record(&record.id).await {
                    Ok(()) => gone.push(record.id),
                    Err(error) => return Ok((gone, Some(error.to_string()))),
                }
            }
            Ok::<_, String>((gone, None))
        },
        move |s, result, _tx| {
            let (gone, error) = result.unwrap_or_else(|error| (Vec::new(), Some(error)));
            if let Some(manage) = &mut s.features.media.share.manage {
                manage.retracting = None;
                if let Some(history) = &mut manage.history {
                    Arc::make_mut(history).retain(|record| !gone.contains(&record.id));
                }
            }
            match error {
                Some(error) => s.ui.toasts.error(display_with(
                    "view.tools.screenshot_share.undo_failed",
                    &[("reason", &share_messages::error_text(&error))],
                )),
                None if undo => s.ui.toasts.success(display("view.tools.screenshot_share.undone")),
                None => {}
            }
        },
    );
}

struct Sent {
    records: Vec<ScreenshotShareRecord>,
    targets: Vec<String>,
    failures: Vec<(String, String)>,
    invalid: Vec<String>,
    files: usize,
}

/// Sends `paths` to each target, with `fields` or else each target's own.
pub fn send(
    s: &mut State,
    paths: Vec<String>,
    targets: Vec<ScreenshotShareTarget>,
    fields: Option<ScreenshotShareFields>,
) {
    if paths.is_empty() || targets.is_empty() || s.features.media.share.sending {
        return;
    }
    s.features.media.share.sending = true;
    let options = print::options(s);
    s.backend.call(
        "app__share_screenshots",
        move |host| async move {
            let facts = host.screenshots().share_facts(&paths).map_err(|e| e.to_string())?;
            let mut sent = Sent {
                records: Vec::new(),
                targets: Vec::new(),
                failures: Vec::new(),
                invalid: Vec::new(),
                files: facts.len(),
            };
            if facts.is_empty() {
                return Ok::<_, String>(sent);
            }
            let mut captions = None;
            for target in targets {
                let fields = fields.unwrap_or(target.fields);
                let mut messages = share_messages::build(&facts, &fields);
                if fields.print {
                    if captions.is_none() {
                        captions =
                            Some(print::captions(facts.clone(), options, Default::default()).await?);
                    }
                    let captions = captions.as_ref().expect("rendered above");
                    for message in &mut messages {
                        message.print_captions = message
                            .paths
                            .iter()
                            .map(|path| captions.get(path).cloned().unwrap_or_default())
                            .collect();
                    }
                }
                let screenshots = host.screenshots();
                let work = screenshots.share(&target.id, messages);
                tokio::pin!(work);
                let started = Instant::now();
                let result = loop {
                    tokio::select! {
                        result = &mut work => break result,
                        () = tokio::time::sleep(Duration::from_millis(150)) => {
                            let progress = host.screenshots().share_progress();
                            if progress.running && started.elapsed() > Duration::from_millis(400) {
                                let name = target.name.clone();
                                host.app().update(move |s, _tx| {
                                    s.features.media.share.progress = Some((
                                        name,
                                        progress.processed_files,
                                        progress.total_files,
                                    ));
                                });
                            }
                        }
                    }
                };
                match result {
                    Ok(result) => {
                        sent.records.extend(result.records);
                        if result.target_invalid {
                            sent.invalid.push(target.id.clone());
                        }
                        match result.error {
                            Some(error) => sent.failures.push((target.name, error)),
                            None => sent.targets.push(target.name),
                        }
                    }
                    Err(error) => sent.failures.push((target.name, error.to_string())),
                }
            }
            Ok(sent)
        },
        |s, result, _tx| {
            let share = &mut s.features.media.share;
            share.sending = false;
            share.progress = None;
            let sent = match result {
                Ok(sent) => sent,
                Err(error) => return s.ui.toasts.error(share_messages::error_text(&error)),
            };
            for target in Arc::make_mut(&mut share.targets) {
                target.invalid |= sent.invalid.contains(&target.id);
            }
            for (target, error) in sent.failures {
                s.ui.toasts.error(display_with(
                    "view.tools.screenshot_share.failed",
                    &[("target", &target), ("reason", &share_messages::error_text(&error))],
                ));
            }
            if !sent.targets.is_empty() {
                let title = display_with(
                    "view.tools.screenshot_share.sent",
                    &[("count", &sent.files.to_string()), ("target", &sent.targets.join(", "))],
                );
                let records = sent.records;
                s.ui.toasts.action(
                    title,
                    display("view.tools.screenshot_share.undo"),
                    std::time::Duration::from_secs(10),
                    move |s: &mut State, _tx| retract(s, records.clone(), true),
                );
            }
        },
    );
}
