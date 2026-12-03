//! The assistant dialog, ported from `src/features/assistant/`.
//!
//! Covers the pieces the dialog owns without a backend: the session sidebar and
//! its date buckets (`sessionGroups.ts`), the entity link and `@mention`
//! encoding (`entityLinks.ts`, `mentions.ts`), the endpoint health the header
//! dot shows (`useAssistantHealth.ts`) and the composer.

use rune::tok::{radius, space, type_};
use rune::{El, TextEdit, col, el, row, text, text_input};
use rune::TextStyle;

use crate::theme::Palette;

/// `DAY_MS`.
pub const DAY_MS: i64 = 86_400_000;
/// `MENTION_QUERY_LIMIT`.
pub const MENTION_QUERY_LIMIT: usize = 32;

/// `AssistantHealth`: what the header's dot says about the endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Health {
    /// No endpoint is selected.
    #[default]
    Unconfigured,
    /// A model probe is in flight.
    Checking,
    /// The endpoint answered.
    Ok,
    /// The probe failed.
    Error,
}

impl Health {
    /// The health's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Unconfigured => "unconfigured",
            Self::Checking => "checking",
            Self::Ok => "ok",
            Self::Error => "error",
        }
    }

    /// `useAssistantHealth`'s last line: no endpoint is always unconfigured.
    #[must_use]
    pub fn resolve(self, has_endpoint: bool) -> Self {
        if has_endpoint {
            self
        } else {
            Self::Unconfigured
        }
    }
}

/// A linkable entity, as `Entity` carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entity {
    pub kind: EntityKind,
    pub id: String,
    pub display_name: String,
}

/// `EntityLinkKind`: only users and worlds are linked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityKind {
    User,
    World,
}

impl EntityKind {
    /// The kind's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::World => "world",
        }
    }

    /// Parses a kind, refusing anything else.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "user" => Some(Self::User),
            "world" => Some(Self::World),
            _ => None,
        }
    }
}

/// `entityHref`.
#[must_use]
pub fn entity_href(kind: EntityKind, id: &str) -> String {
    format!("vrcx-0://{}/open?id={id}", kind.key())
}

/// `parseEntityHref`: the kind and id, or `None` when the href is anything else.
///
/// The id stops at `&`, `#` or whitespace, as the web regex does.
#[must_use]
pub fn parse_entity_href(href: &str) -> Option<(EntityKind, String)> {
    let rest = href.strip_prefix("vrcx-0://")?;
    let (kind, query) = rest.split_once("/open?id=")?;
    let kind = EntityKind::parse(kind)?;
    let id: String = query
        .chars()
        .take_while(|c| *c != '&' && *c != '#' && !c.is_whitespace())
        .collect();
    if id.is_empty() {
        return None;
    }
    Some((kind, id))
}

/// `linkableNames`: the names long enough to link, dropping any that two
/// different entities share.
#[must_use]
pub fn linkable_names(entities: &[Entity]) -> Vec<(String, String)> {
    let mut seen: Vec<(String, Option<String>)> = Vec::new();
    for entity in entities {
        let name = entity.display_name.trim();
        if name.chars().count() < 2 {
            continue;
        }
        let href = entity_href(entity.kind, &entity.id);
        match seen.iter_mut().find(|(known, _)| known == name) {
            Some((_, slot)) => {
                if slot.as_deref() != Some(href.as_str()) {
                    *slot = None;
                }
            }
            None => seen.push((name.to_owned(), Some(href))),
        }
    }
    seen.into_iter()
        .filter_map(|(name, href)| href.map(|href| (name, href)))
        .collect()
}

/// `mentionToken`: the markdown token a mention becomes.
#[must_use]
pub fn mention_token(kind: EntityKind, id: &str, name: &str) -> String {
    let escaped: String = name
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '[' | ']' | '(' | ')') {
                format!("\\{c}")
            } else {
                c.to_string()
            }
        })
        .collect();
    format!("[@{}]({})", escaped, entity_href(kind, id))
}

/// `encodeMentions`: every `@name` the table knows becomes its token, longest
/// names first so a prefix never wins.
#[must_use]
pub fn encode_mentions(text: &str, mentions: &[(String, EntityKind, String)]) -> String {
    let mut names: Vec<&(String, EntityKind, String)> = mentions
        .iter()
        .filter(|(name, _, _)| !name.is_empty())
        .collect();
    names.sort_by_key(|(name, _, _)| std::cmp::Reverse(name.chars().count()));
    if names.is_empty() {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let bytes: Vec<char> = text.chars().collect();
    let mut index = 0;
    'outer: while index < bytes.len() {
        if bytes[index] == '@' {
            let rest: String = bytes[index + 1..].iter().collect();
            for (name, kind, id) in &names {
                if rest.starts_with(name.as_str()) {
                    out.push_str(&mention_token(*kind, id, name));
                    index += 1 + name.chars().count();
                    continue 'outer;
                }
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    out
}

/// One segment of a message: plain text or a mention.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    Text(String),
    Mention { kind: EntityKind, id: String, name: String },
}

const MENTION_MARKER: &str = "](vrcx-0://user/open?id=";
const MENTION_MARKER_WORLD: &str = "](vrcx-0://world/open?id=";

/// `splitMentions`: the message broken back into text and mentions.
///
/// A marker with no opening `[@` or no closing `)` before it stays as text, as
/// the web scan does rather than throwing.
#[must_use]
pub fn split_mentions(text: &str) -> Vec<Segment> {
    let mut segments: Vec<Segment> = Vec::new();
    let mut rest = text;
    let mut pending = String::new();
    loop {
        let next = [MENTION_MARKER, MENTION_MARKER_WORLD]
            .iter()
            .filter_map(|marker| rest.find(marker).map(|at| (at, *marker)))
            .min_by_key(|(at, _)| *at);
        let Some((marker, token)) = next else {
            break;
        };
        let after = &rest[marker + token.len()..];
        let Some(open) = rest[..marker].rfind("[@") else {
            pending.push_str(&rest[..marker + token.len()]);
            rest = after;
            continue;
        };
        let Some(close) = after.find(')') else {
            pending.push_str(&rest[..marker + token.len()]);
            rest = after;
            continue;
        };
        pending.push_str(&rest[..open]);
        if !pending.is_empty() {
            segments.push(Segment::Text(std::mem::take(&mut pending)));
        }
        let name = rest[open + 2..marker]
            .replace("\\[", "[")
            .replace("\\]", "]")
            .replace("\\(", "(")
            .replace("\\)", ")")
            .replace("\\\\", "\\");
        let kind = if token == MENTION_MARKER_WORLD {
            EntityKind::World
        } else {
            EntityKind::User
        };
        segments.push(Segment::Mention {
            kind,
            id: after[..close].to_owned(),
            name,
        });
        rest = &after[close + 1..];
    }
    pending.push_str(rest);
    if !pending.is_empty() {
        segments.push(Segment::Text(pending));
    }
    segments
}

/// `findMentionQuery`: the `@word` being typed at the caret, if any.
#[must_use]
pub fn find_mention_query(text: &str, caret: usize) -> Option<(usize, String)> {
    let caret = caret.min(text.len());
    let before = &text[..caret];
    let start = before.rfind('@')?;
    if start > 0 {
        let previous = before[..start].chars().next_back();
        if !previous.is_some_and(char::is_whitespace) {
            return None;
        }
    }
    let query = &before[start + 1..];
    if query.chars().count() > MENTION_QUERY_LIMIT
        || query.contains('\n')
        || query.contains('@')
    {
        return None;
    }
    Some((start, query.to_owned()))
}

/// `SessionGroupKey`: the sidebar's date buckets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GroupKey {
    Pinned,
    Today,
    Yesterday,
    Week,
    Older,
}

impl GroupKey {
    /// The bucket's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Pinned => "pinned",
            Self::Today => "today",
            Self::Yesterday => "yesterday",
            Self::Week => "week",
            Self::Older => "older",
        }
    }

    /// `GROUP_ORDER`.
    pub const ORDER: [GroupKey; 5] = [
        GroupKey::Pinned,
        GroupKey::Today,
        GroupKey::Yesterday,
        GroupKey::Week,
        GroupKey::Older,
    ];
}

/// A session summary, as the sidebar lists it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Session {
    pub id: String,
    pub title: String,
    pub pinned: bool,
    /// The update time in milliseconds since the epoch.
    pub updated_at: i64,
}

/// `groupOf`: the bucket a session falls in.
pub fn group_of(session: &Session, today_start: i64) -> GroupKey {
    if session.pinned {
        return GroupKey::Pinned;
    }
    if session.updated_at >= today_start {
        GroupKey::Today
    } else if session.updated_at >= today_start - DAY_MS {
        GroupKey::Yesterday
    } else if session.updated_at >= today_start - 6 * DAY_MS {
        GroupKey::Week
    } else {
        GroupKey::Older
    }
}

/// `groupSessions`: the buckets in order, empty ones left out.
#[must_use]
pub fn group_sessions(sessions: &[Session], today_start: i64) -> Vec<(GroupKey, Vec<Session>)> {
    let mut out: Vec<(GroupKey, Vec<Session>)> = Vec::new();
    for key in GroupKey::ORDER {
        let members: Vec<Session> = sessions
            .iter()
            .filter(|session| group_of(session, today_start) == key)
            .cloned()
            .collect();
        if !members.is_empty() {
            out.push((key, members));
        }
    }
    out
}

/// The dialog's state.
#[derive(Clone, Debug)]
pub struct Chat {
    pub open: bool,
    pub sessions: Vec<Session>,
    /// The open session's id.
    pub active: String,
    pub draft: TextEdit,
    pub health: Health,
    /// An endpoint is selected, so the health can be probed.
    pub has_endpoint: bool,
    /// The entity panel beside the transcript is showing.
    pub entity_panel_open: bool,
    /// The milliseconds the sidebar's "today" starts at.
    pub today_start: i64,
    /// A turn is running.
    pub busy: bool,
    /// The transcript of the active session.
    pub transcript: Vec<(bool, String)>,
}

impl Default for Chat {
    fn default() -> Self {
        Self {
            open: false,
            sessions: Vec::new(),
            active: String::new(),
            draft: TextEdit::default(),
            health: Health::Unconfigured,
            has_endpoint: false,
            entity_panel_open: false,
            today_start: 0,
            busy: false,
            transcript: Vec::new(),
        }
    }
}

#[path = "assistant_part.rs"]
mod part;
pub use part::*;
