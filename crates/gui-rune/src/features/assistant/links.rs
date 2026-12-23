//! Names in a reply become links that open the person or world.

use super::wire::Entity;
use crate::assistant::{entity_href, linkable_names, EntityKind};

fn kind_of(kind: &str) -> Option<EntityKind> {
    EntityKind::parse(kind)
}

fn linkable(entities: &[Entity]) -> Vec<(String, String)> {
    let known: Vec<crate::assistant::Entity> = entities
        .iter()
        .filter_map(|e| {
            Some(crate::assistant::Entity {
                kind: kind_of(&e.kind)?,
                id: e.id.clone(),
                display_name: e.display_name.clone(),
            })
        })
        .collect();
    let mut names = linkable_names(&known);
    names.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
    names
}

/// Backslashes everything Markdown could read as markup.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A link to an entity, as Markdown.
pub fn link(label: &str, kind: EntityKind, id: &str) -> String {
    format!("[{}]({})", escape(label), entity_href(kind, id))
}

/// How long the stretch at the start of `rest` is that must stay as it is:
/// code, an existing link or an address.
fn verbatim(rest: &str) -> Option<usize> {
    if rest.starts_with('`') {
        let ticks = rest.len() - rest.trim_start_matches('`').len();
        let fence = &rest[..ticks];
        return Some(rest[ticks..].find(fence).map_or(rest.len(), |at| at + 2 * ticks));
    }
    if rest.starts_with('[') || rest.starts_with("![") {
        let close = rest.find("](")?;
        if rest[..close].contains('\n') {
            return None;
        }
        return rest[close..].find(')').map(|at| close + at + 1);
    }
    if rest.starts_with("http://") || rest.starts_with("https://") || rest.starts_with('<') {
        return Some(rest.find(char::is_whitespace).unwrap_or(rest.len()));
    }
    None
}

/// Wraps the first letter-bounded mention of each known name in a link.
pub fn linkify(markdown: &str, entities: &[Entity]) -> String {
    let names = linkable(entities);
    if names.is_empty() {
        return markdown.to_owned();
    }
    let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
    let mut out = String::with_capacity(markdown.len());
    let mut at = 0;
    while at < markdown.len() {
        let rest = &markdown[at..];
        if let Some(len) = verbatim(rest).filter(|len| *len > 0) {
            out.push_str(&rest[..len]);
            at += len;
            continue;
        }
        let before = markdown[..at].chars().next_back();
        let found = names.iter().find(|(name, _)| {
            rest.starts_with(name.as_str())
                && !(word(name.chars().next()) && word(before))
                && !(word(name.chars().next_back()) && word(rest[name.len()..].chars().next()))
        });
        if let Some((name, href)) = found {
            out.push_str(&format!("[{}]({href})", escape(name)));
            at += name.len();
        } else if let Some(c) = rest.chars().next() {
            out.push(c);
            at += c.len_utf8();
        }
    }
    out
}
