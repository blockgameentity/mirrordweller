//! VRCX-0's deep links, ported 1:1 from `src/shared/constants/vrcxDeepLinks.ts`.
//!
//! A link is `https://open.vrcx-0.dev/instance/<worldId>?instanceId=…`, and only
//! an instance whose parts are free of whitespace, separators and control
//! characters is allowed to become one — the relay is an outward-facing URL, so
//! the checks are strict on purpose.

use crate::percent::{decode_component, encode_component};
use crate::vrchatids::{is_avatar_id, is_world_id};

/// `VRCX_OPEN_RELAY_ORIGIN`.
pub const VRCX_OPEN_RELAY_ORIGIN: &str = "https://open.vrcx-0.dev";

/// `VrcxInstanceLink`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InstanceLink {
    pub world_id: String,
    pub instance_id: String,
    pub short_name: String,
    pub launch_token: Option<String>,
}

impl InstanceLink {
    /// The token, or the empty string, which is how the source's `||` reads it.
    fn token(&self) -> &str {
        self.launch_token.as_deref().unwrap_or("")
    }
}

/// Whether a string holds a character the relay must not carry: anything below
/// space, and the C1 control range.
fn has_control_characters(value: &str) -> bool {
    value
        .chars()
        .any(|character| (character as u32) < 32 || (127..=159).contains(&(character as u32)))
}

/// Whether a string holds any whitespace at all.
fn has_whitespace(value: &str) -> bool {
    value.chars().any(char::is_whitespace)
}

/// `isVrcxInstanceLink`.
#[must_use]
pub fn is_instance_link(input: &InstanceLink) -> bool {
    is_world_id(Some(&input.world_id))
        && input.world_id == input.world_id.trim()
        && !input.instance_id.is_empty()
        && !input
            .instance_id
            .chars()
            .any(|c| matches!(c, ' ' | ':' | '/' | '?' | '#' | '&') || c.is_whitespace())
        && !has_whitespace(&input.short_name)
        && !has_whitespace(input.token())
        && !has_control_characters(&format!(
            "{}{}{}",
            input.instance_id,
            input.short_name,
            input.token()
        ))
}

/// `vrcxInstanceDeepLink`: the relay URL, or empty when the link is invalid.
#[must_use]
pub fn instance_deep_link(input: &InstanceLink) -> String {
    if !is_instance_link(input) {
        return String::new();
    }
    let mut query = format!("instanceId={}", encode_component(&input.instance_id));
    if !input.short_name.is_empty() {
        query.push_str(&format!("&shortName={}", encode_component(&input.short_name)));
    }
    if let Some(token) = input.launch_token.as_deref().filter(|token| !token.is_empty()) {
        query.push_str(&format!("&launchToken={}", encode_component(token)));
    }
    format!(
        "{VRCX_OPEN_RELAY_ORIGIN}/instance/{}?{query}",
        input.world_id
    )
}

/// The pieces of a URL the parser needs, filled by `split_url`.
struct Parts {
    origin: String,
    has_hash: bool,
    has_credentials: bool,
    path: Vec<String>,
    instance_id: Vec<String>,
    short_name: Vec<String>,
    launch_token: Vec<String>,
}

/// A minimal absolute-URL splitter: scheme and host give the origin, the rest is
/// a path and a query. A string with no `://` is not a URL.
fn split_url(input: &str) -> Option<Parts> {
    let (scheme, rest) = input.split_once("://")?;
    if scheme.is_empty() || has_whitespace(scheme) {
        return None;
    }
    let rest = rest.split_once('#').map_or((rest, false), |(rest, _)| (rest, true));
    let (body, has_hash) = rest;
    let (authority, tail) = body.split_once('/').map_or((body, ""), |(a, t)| (a, t));
    if authority.is_empty() || has_whitespace(authority) {
        return None;
    }
    let has_credentials = authority.contains('@');
    let (path_text, query_text) = tail.split_once('?').map_or((tail, ""), |(p, q)| (p, q));
    let mut path: Vec<String> = vec![String::new()];
    for segment in path_text.split('/') {
        path.push(segment.to_owned());
    }
    let mut instance_id = Vec::new();
    let mut short_name = Vec::new();
    let mut launch_token = Vec::new();
    if !query_text.is_empty() {
        for pair in query_text.split('&') {
            let (name, value) = pair.split_once('=').map_or((pair, ""), |(n, v)| (n, v));
            let value = decode_component(value);
            match name {
                "instanceId" => instance_id.push(value),
                "shortName" => short_name.push(value),
                "launchToken" => launch_token.push(value),
                _ => {}
            }
        }
    }
    Some(Parts {
        origin: format!("{scheme}://{authority}"),
        has_hash,
        has_credentials,
        path,
        instance_id,
        short_name,
        launch_token,
    })
}

/// `parseVrcxInstanceLink`: the link a relay URL names, or `None` for anything
/// that is not one — a foreign origin, a fragment, credentials, a wrong path
/// depth, or a repeated query parameter.
#[must_use]
pub fn parse_instance_link(input: &str) -> Option<InstanceLink> {
    let parts = split_url(input)?;
    if parts.origin != VRCX_OPEN_RELAY_ORIGIN
        || parts.has_hash
        || parts.has_credentials
        || parts.path.len() != 3
        || parts.path[1] != "instance"
        || parts.instance_id.len() != 1
        || parts.short_name.len() > 1
        || parts.launch_token.len() > 1
    {
        return None;
    }
    let link = InstanceLink {
        world_id: parts.path[2].clone(),
        instance_id: parts.instance_id.first().cloned().unwrap_or_default(),
        short_name: parts.short_name.first().cloned().unwrap_or_default(),
        launch_token: parts.launch_token.first().cloned(),
    };
    is_instance_link(&link).then_some(link)
}

/// `entityRelayLink`.
fn entity_relay_link(entity: &str, entity_id: &str) -> String {
    format!("{VRCX_OPEN_RELAY_ORIGIN}/{entity}/{}", entity_id.trim())
}

/// `vrcxWorldDeepLink`.
#[must_use]
pub fn world_deep_link(world_id: &str) -> String {
    if is_world_id(Some(world_id)) {
        entity_relay_link("world", world_id)
    } else {
        String::new()
    }
}

/// `vrcxAvatarDeepLink`.
#[must_use]
pub fn avatar_deep_link(avatar_id: &str) -> String {
    if is_avatar_id(Some(avatar_id)) {
        entity_relay_link("avatar", avatar_id)
    } else {
        String::new()
    }
}

#[cfg(test)]
#[path = "vrcxdeeplinks_tests.rs"]
mod tests;

