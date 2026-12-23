//! Changing the configuration, and the text boxes that do it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use rune::{TextEdit, Tx};
use vrcx_0_application_game::chatbox::{
    ChatboxConfig, ChatboxFormats, ChatboxPage, ChatboxPageLine, CHATBOX_LIMITS,
};

use super::model::Preset;
use super::Chatbox;
use crate::i18n;
use crate::state::State;

/// Text boxes holding a value until it is committed. A box is reset when the
/// value behind it changes.
#[derive(Debug, Clone, Default)]
pub struct Drafts {
    edits: HashMap<String, TextEdit>,
    sources: HashMap<String, String>,
}

impl Drafts {
    pub fn get(&self, key: &str) -> Option<&TextEdit> {
        self.edits.get(key)
    }

    pub fn edit(&mut self, key: &str) -> &mut TextEdit {
        self.edits.entry(key.to_owned()).or_default()
    }

    pub fn text(&self, key: &str) -> &str {
        self.edits.get(key).map_or("", |edit| edit.text.as_str())
    }

    /// Forgets what a box was last set from, so the next sync resets it.
    pub fn forget(&mut self, key: &str) {
        self.sources.remove(key);
    }

    pub fn sync(&mut self, config: &ChatboxConfig) {
        let mut wanted = vec![
            ("afk".to_owned(), config.afk.text.clone()),
            ("host".to_owned(), config.osc_host.clone()),
            ("port".to_owned(), config.osc_port.to_string()),
        ];
        for page in &config.pages {
            wanted.push((seconds_key(&page.id), page.seconds.to_string()));
            for line in &page.lines {
                wanted.push((line_key(&page.id, &line.id), line.template.clone()));
                let limit = line.formats.media_max_chars;
                let limit = if limit == 0 { String::new() } else { limit.to_string() };
                wanted.push((limit_key(&page.id, &line.id), limit));
            }
        }
        for (key, value) in wanted {
            if self.sources.get(&key) == Some(&value) {
                continue;
            }
            self.edits.insert(key.clone(), TextEdit::new(value.clone()));
            self.sources.insert(key, value);
        }
    }
}

pub fn line_key(page: &str, line: &str) -> String {
    format!("line:{page}/{line}")
}

pub fn limit_key(page: &str, line: &str) -> String {
    format!("limit:{page}/{line}")
}

pub fn seconds_key(page: &str) -> String {
    format!("seconds:{page}")
}

fn new_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let time = chrono::Utc::now().timestamp_micros();
    format!("{time:x}-{:x}", NEXT.fetch_add(1, Ordering::Relaxed))
}

fn slice(s: &mut State) -> &mut Chatbox {
    &mut s.features.tools.chatbox
}

/// Applies `change` to the configuration, shows it at once and saves it. The
/// saved answer wins unless a newer change is already on its way.
pub fn update(s: &mut State, change: impl FnOnce(&mut ChatboxConfig)) {
    let chatbox = slice(s);
    let Some(current) = chatbox.config.as_ref() else { return };
    let mut next = current.clone();
    change(&mut next);
    if next == *current {
        chatbox.drafts.sync(&next);
        return;
    }
    chatbox.drafts.sync(&next);
    chatbox.config = Some(next.clone());
    chatbox.save_sequence += 1;
    chatbox.pending_saves += 1;
    let sequence = chatbox.save_sequence;
    s.backend.blocking(
        "app__chatbox_config_set",
        move |host| host.chatbox().set_config(next),
        move |s, result, _tx| saved(s, sequence, result),
    );
}

fn saved(s: &mut State, sequence: u64, result: Result<ChatboxConfig, String>) {
    let chatbox = slice(s);
    chatbox.pending_saves = chatbox.pending_saves.saturating_sub(1);
    match result {
        Ok(config) if sequence == chatbox.save_sequence => {
            chatbox.drafts.sync(&config);
            chatbox.config = Some(config);
        }
        Ok(_) => {}
        Err(error) => s.ui.toasts.error(format!(
            "{}: {error}",
            i18n::display("view.tools.chatbox.save_failed")
        )),
    }
}

fn page_mut<'a>(config: &'a mut ChatboxConfig, id: &str) -> Option<&'a mut ChatboxPage> {
    config.pages.iter_mut().find(|page| page.id == id)
}

pub fn line_mut<'a>(
    config: &'a mut ChatboxConfig,
    page: &str,
    line: &str,
) -> Option<&'a mut ChatboxPageLine> {
    page_mut(config, page)?.lines.iter_mut().find(|it| it.id == line)
}

pub fn set_page(s: &mut State, id: &str, change: impl FnOnce(&mut ChatboxPage)) {
    update(s, |config| {
        if let Some(page) = page_mut(config, id) {
            change(page);
        }
    });
}

pub fn set_formats(s: &mut State, page: &str, line: &str, change: impl FnOnce(&mut ChatboxFormats)) {
    update(s, |config| {
        if let Some(line) = line_mut(config, page, line) {
            change(&mut line.formats);
        }
    });
}

pub fn add_page(s: &mut State) {
    update(s, |config| {
        if config.pages.len() < CHATBOX_LIMITS.max_pages as usize {
            config.pages.push(ChatboxPage {
                id: new_id(),
                enabled: true,
                seconds: 8,
                lines: Vec::new(),
            });
        }
    });
}

pub fn remove_page(s: &mut State, id: &str) {
    update(s, |config| config.pages.retain(|page| page.id != id));
}

/// Adds a line, blank or from a preset.
pub fn add_line(s: &mut State, page: &str, preset: Option<&Preset>) {
    let template = preset.map(Preset::template).unwrap_or_default();
    let defaults = ChatboxFormats::default();
    let formats = preset.map_or(defaults, |preset| preset.formats(defaults));
    set_page(s, page, |page| {
        if page.lines.len() < CHATBOX_LIMITS.max_lines_per_page as usize {
            page.lines.push(ChatboxPageLine { id: new_id(), template, formats });
        }
    });
}

pub fn remove_line(s: &mut State, page: &str, line: &str) {
    set_page(s, page, |page| page.lines.retain(|it| it.id != line));
}

/// Replaces a line's text with a preset's, keeping the other formats.
pub fn apply_preset(s: &mut State, page: &str, line: &str, preset: &Preset) {
    let template = preset.template();
    update(s, |config| {
        if let Some(line) = line_mut(config, page, line) {
            line.template = template;
            line.formats = preset.formats(line.formats);
        }
    });
}

fn shifted<T: Clone>(items: &[T], id_of: impl Fn(&T) -> &str, id: &str, by: isize) -> Option<Vec<T>> {
    let from = items.iter().position(|item| id_of(item) == id)?;
    let to = from.checked_add_signed(by).filter(|to| *to < items.len())?;
    let over = id_of(&items[to]).to_owned();
    crate::chatbox::move_by_id(items, id_of, id, &over)
}

pub fn move_page(s: &mut State, id: &str, by: isize) {
    update(s, |config| {
        if let Some(pages) = shifted(&config.pages, |page| page.id.as_str(), id, by) {
            config.pages = pages;
        }
    });
}

pub fn move_line(s: &mut State, page: &str, line: &str, by: isize) {
    set_page(s, page, |page| {
        if let Some(lines) = shifted(&page.lines, |line| line.id.as_str(), line, by) {
            page.lines = lines;
        }
    });
}

/// Keeps what a box holds within `max` characters as it is typed: VRChat cuts
/// off the rest. Text still being composed is left until it is committed.
pub fn cap(edit: &mut TextEdit, max: u32) {
    if edit.is_composing() {
        return;
    }
    if let Some((end, _)) = edit.text.char_indices().nth(max as usize) {
        let caret = edit.range().1.min(end);
        let text = edit.text[..end].to_owned();
        edit.replace_text(text);
        edit.set_caret(caret);
    }
}

pub fn cap_line(s: &mut State, page: &str, line: &str) {
    let edit = slice(s).drafts.edit(&line_key(page, line));
    cap(edit, CHATBOX_LIMITS.max_template_chars);
}

pub fn cap_afk_text(s: &mut State) {
    cap(slice(s).drafts.edit("afk"), CHATBOX_LIMITS.max_afk_text_chars);
}

pub fn commit_line(s: &mut State, page: &str, line: &str) {
    let max = CHATBOX_LIMITS.max_template_chars as usize;
    let text: String = slice(s).drafts.text(&line_key(page, line)).chars().take(max).collect();
    update(s, |config| {
        if let Some(line) = line_mut(config, page, line) {
            line.template = text;
        }
    });
}

/// Puts `insertion` where the caret of a line's box is, and saves.
pub fn insert(s: &mut State, page: &str, line: &str, insertion: &str, tx: &mut Tx) {
    let key = line_key(page, line);
    let edit = slice(s).drafts.edit(&key);
    let (from, to) = edit.range();
    let chars = |byte: usize| edit.text.get(..byte).map_or(0, |head| head.chars().count());
    let (text, caret) =
        crate::chatbox::insert_at_cursor(&edit.text, insertion, chars(from), chars(to));
    if text.chars().count() > CHATBOX_LIMITS.max_template_chars as usize {
        return;
    }
    let byte = text.char_indices().nth(caret).map_or(text.len(), |(index, _)| index);
    edit.replace_text(text);
    edit.set_caret(byte);
    tx.focus(key.as_str(), false);
    commit_line(s, page, line);
}

pub fn commit_seconds(s: &mut State, page: &str) {
    let key = seconds_key(page);
    let parsed = slice(s).drafts.text(&key).trim().parse::<u32>().ok();
    slice(s).drafts.forget(&key);
    set_page(s, page, |page| {
        if let Some(seconds) = parsed {
            page.seconds =
                seconds.clamp(CHATBOX_LIMITS.min_page_seconds, CHATBOX_LIMITS.max_page_seconds);
        }
    });
}

pub fn commit_limit(s: &mut State, page: &str, line: &str) {
    let key = limit_key(page, line);
    let value = slice(s)
        .drafts
        .text(&key)
        .trim()
        .parse::<u32>()
        .map_or(0, |value| value.min(CHATBOX_LIMITS.max_chars));
    slice(s).drafts.forget(&key);
    set_formats(s, page, line, |formats| formats.media_max_chars = value);
}

pub fn commit_afk_text(s: &mut State) {
    let text: String = slice(s)
        .drafts
        .text("afk")
        .trim()
        .chars()
        .take(CHATBOX_LIMITS.max_afk_text_chars as usize)
        .collect();
    slice(s).drafts.forget("afk");
    update(s, |config| config.afk.text = text);
}

pub fn commit_host(s: &mut State) {
    let host = slice(s).drafts.text("host").trim().to_owned();
    slice(s).drafts.forget("host");
    update(s, |config| {
        if !host.is_empty() {
            config.osc_host = host;
        }
    });
}

pub fn commit_port(s: &mut State) {
    let port = slice(s).drafts.text("port").trim().parse::<u16>().ok().filter(|port| *port > 0);
    slice(s).drafts.forget("port");
    update(s, |config| {
        if let Some(port) = port {
            config.osc_port = port;
        }
    });
}
