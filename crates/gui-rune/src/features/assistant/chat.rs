//! Everything the panel remembers.

use std::collections::{HashMap, HashSet};

use rune::TextEdit;
use rune_kit::ComboboxState;

use super::model::Transcript;
use super::shots::Shots;

/// A conversation in the sidebar.
#[derive(Debug, Clone, Default)]
pub struct Summary {
    pub id: String,
    pub title: String,
    pub pinned: bool,
    pub busy: bool,
    /// RFC 3339.
    pub updated_at: String,
}

#[derive(Debug, Clone, Default)]
pub struct Endpoint {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub models: Vec<String>,
    /// Model and the reasoning efforts it accepts.
    pub efforts: Vec<(String, Vec<String>)>,
}

#[derive(Debug, Clone, Default)]
pub struct Selection {
    pub endpoint_id: Option<String>,
    pub model: Option<String>,
    /// `auto`, `guided` or `open`.
    pub mode: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Health {
    #[default]
    Unconfigured,
    Checking,
    Ok,
    Error,
}

/// Someone or somewhere the composer's text names with `@`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    pub name: String,
    /// `user` or `world`.
    pub kind: &'static str,
    pub id: String,
}

#[derive(Debug, Clone, Default)]
pub struct Chat {
    /// The account everything below belongs to.
    pub owner: String,
    /// Bumped on an account change, so a late answer is dropped.
    pub scope: u64,
    pub sessions: Vec<Summary>,
    pub active: Option<String>,
    pub transcripts: HashMap<String, Transcript>,
    pub busy: HashSet<String>,
    /// Name and arguments of the calls still running, by call id, to report a
    /// failure even in a chat that is not loaded.
    pub calls: HashMap<String, (String, String)>,
    /// Deleted chats that can still be brought back.
    pub deleting: Vec<String>,
    pub renaming: Option<(String, TextEdit)>,
    pub composer: TextEdit,
    pub mentions: Vec<Mention>,
    pub mention_index: usize,
    /// The `@` whose list was dismissed with Escape.
    pub mention_dismissed: Option<usize>,
    /// Set while the composer holds a question about one person, world or the
    /// screenshots; its prompts replace the examples.
    pub draft: Option<super::prompts::Draft>,
    pub endpoints: Vec<Endpoint>,
    pub endpoints_loaded: bool,
    pub defaults: Selection,
    pub effort: String,
    pub health: Health,
    /// The endpoint `health` is about.
    pub probed: Option<String>,
    pub models: ComboboxState,
    /// Messages whose tool steps are unfolded.
    pub unfolded: HashSet<String>,
    /// Messages showing every chart.
    pub all_charts: HashSet<String>,
    pub away_from_end: bool,
    pub shots: Shots,
    /// The window's width, to fit the panel to it.
    pub window: f32,
}

impl Chat {
    pub fn transcript(&self) -> Option<&Transcript> {
        self.transcripts.get(self.active.as_deref()?)
    }

    pub fn is_busy(&self, id: &str) -> bool {
        self.busy.contains(id) || self.sessions.iter().any(|s| s.id == id && s.busy)
    }

    pub fn active_busy(&self) -> bool {
        self.active.as_deref().is_some_and(|id| self.is_busy(id))
    }

    /// The model choice in force: the open chat's, else the one new chats get.
    pub fn selection(&self) -> Selection {
        match self.transcript() {
            Some(t) => Selection {
                endpoint_id: t.endpoint_id.clone(),
                model: t.model.clone(),
                mode: t.playbook_mode.clone(),
            },
            None => self.defaults.clone(),
        }
    }

    pub fn endpoint(&self) -> Option<&Endpoint> {
        let id = self.selection().endpoint_id?;
        self.endpoints.iter().find(|endpoint| endpoint.id == id)
    }

    /// Whether a message can be sent: an endpoint that still exists and a model.
    pub fn has_runtime(&self) -> bool {
        self.endpoint().is_some() && self.selection().model.is_some()
    }

    /// The reasoning efforts to offer; only OpenRouter takes one.
    pub fn efforts(&self) -> &[String] {
        let model = self.selection().model.unwrap_or_default();
        self.endpoint()
            .filter(|e| e.base_url.trim().trim_end_matches('/') == "https://openrouter.ai/api/v1")
            .and_then(|e| e.efforts.iter().find(|(id, _)| *id == model))
            .map_or(&[], |(_, efforts)| efforts)
    }

    /// Forgets everything that belongs to another account.
    pub fn claim(&mut self, owner: &str) {
        if self.owner != owner {
            let scope = self.scope + 1;
            *self = Self { owner: owner.to_owned(), scope, ..Self::default() };
        }
    }

    /// Drops the transcripts that are not being written to.
    pub fn evict_idle(&mut self) {
        let keep: HashSet<String> =
            self.transcripts.keys().filter(|id| self.is_busy(id)).cloned().collect();
        self.transcripts.retain(|id, _| keep.contains(id));
    }
}
