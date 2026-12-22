//! One conversation as it is drawn, and what each event does to it.

use super::wire::{Approval, Candidate, Chart, Entity, Screenshots, ToolOutcome};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Pending,
    Done,
    Error,
    Denied,
}

impl Status {
    pub fn of(outcome: &ToolOutcome) -> Self {
        if outcome.denied {
            Self::Denied
        } else if outcome.ok {
            Self::Done
        } else {
            Self::Error
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub args: String,
    pub status: Status,
    pub summary: String,
    pub entities: Vec<Entity>,
    pub charts: Vec<Chart>,
    pub screenshots: Option<Screenshots>,
    /// Set only while the user still has to answer.
    pub approval: Option<Approval>,
}

impl ToolCall {
    pub fn settle(&mut self, outcome: ToolOutcome) {
        self.status = Status::of(&outcome);
        self.summary = outcome.summary;
        self.entities = outcome.entities;
        self.charts = outcome.charts;
        self.screenshots = outcome.screenshots;
    }
}

#[derive(Debug, Clone, Default)]
pub struct Choice {
    pub id: String,
    pub query: String,
    pub candidates: Vec<Candidate>,
    /// `None` while open; `Some(None)` when skipped.
    pub answer: Option<Option<String>>,
    /// The candidate marked but not yet confirmed.
    pub marked: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Message {
    pub id: String,
    pub user: bool,
    pub text: String,
    pub turn_id: String,
    pub streaming: bool,
    pub tools: Vec<ToolCall>,
    pub choices: Vec<Choice>,
    pub error: Option<String>,
}

impl Message {
    pub fn entities(&self) -> Vec<Entity> {
        self.tools.iter().flat_map(|call| call.entities.iter().cloned()).collect()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Transcript {
    pub messages: Vec<Message>,
    pub entities: Vec<Entity>,
    pub panel_open: bool,
    pub endpoint_id: Option<String>,
    pub model: Option<String>,
    pub playbook_mode: String,
    pub(super) next_id: u64,
}

impl Transcript {
    fn fresh_id(&mut self) -> String {
        self.next_id += 1;
        format!("local-{}", self.next_id)
    }

    pub fn push_user(&mut self, text: &str) {
        self.drop_approvals();
        let id = self.fresh_id();
        self.messages.push(Message { id, user: true, text: text.to_owned(), ..Message::default() });
    }

    /// Takes back a prompt the host refused.
    pub fn drop_trailing_user(&mut self) {
        if self.messages.last().is_some_and(|message| message.user) {
            self.messages.pop();
        }
    }

    /// The reply of `turn_id`, started if this is the first news of it.
    pub fn reply(&mut self, turn_id: &str) -> &mut Message {
        let found = self
            .messages
            .iter()
            .position(|message| !message.user && message.turn_id == turn_id);
        let index = match found {
            Some(index) => index,
            None => {
                let id = self.fresh_id();
                self.messages.push(Message {
                    id,
                    turn_id: turn_id.to_owned(),
                    streaming: true,
                    ..Message::default()
                });
                self.messages.len() - 1
            }
        };
        &mut self.messages[index]
    }

    pub fn delta(&mut self, turn_id: &str, text: &str, replace: bool) {
        let reply = self.reply(turn_id);
        if replace {
            reply.text.clear();
        }
        reply.text.push_str(text);
        reply.streaming = true;
    }

    pub fn drop_approvals(&mut self) {
        for call in self.messages.iter_mut().flat_map(|message| &mut message.tools) {
            call.approval = None;
        }
    }

    pub fn done(&mut self, turn_id: &str) {
        self.drop_approvals();
        self.reply(turn_id).streaming = false;
    }

    pub fn fail(&mut self, turn_id: &str, message: &str) {
        self.done(turn_id);
        self.reply(turn_id).error = Some(message.to_owned());
    }

    pub fn choice_mut(&mut self, choice_id: &str) -> Option<&mut Choice> {
        self.messages
            .iter_mut()
            .flat_map(|message| &mut message.choices)
            .find(|choice| choice.id == choice_id)
    }

    pub fn resolve_approval(&mut self, approval_id: &str) {
        for call in self.messages.iter_mut().flat_map(|message| &mut message.tools) {
            if call.approval.as_ref().is_some_and(|approval| approval.id == approval_id) {
                call.approval = None;
            }
        }
    }

    /// The panel opens by itself when an answer names someone, and is never
    /// closed by one that names nobody.
    pub fn surface(&mut self, entities: Vec<Entity>) {
        self.panel_open |= !entities.is_empty();
        self.entities = entities;
    }

    /// The prompt to send again after the last turn failed.
    pub fn retry_prompt(&self) -> Option<String> {
        self.messages.last().filter(|message| message.error.is_some())?;
        self.messages.iter().rev().find(|message| message.user).map(|m| m.text.clone())
    }
}
