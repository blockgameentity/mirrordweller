//! Direct access: what a pasted id, address, code or link points at. Pure, in
//! the order `directAccessService.ts` tries them.

use vrcx_0_runtime_host_desktop::deep_link::{DeepLinkAction, parse_deep_link};

use crate::location::parse_location;
use crate::percent::decode_component;
use crate::vrchatids::{is_avatar_id, is_world_id};
use crate::vrcxdeeplinks::{VRCX_OPEN_RELAY_ORIGIN, parse_instance_link};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    World(String),
    /// A world and one instance of it, ready to launch.
    Instance { world: String, location: String },
    User(String),
    Avatar(String),
    Group(String),
    /// An eight-character instance code, which VRChat has to resolve.
    ShortName(String),
    /// `CODE.1234`, a group's short code.
    GroupCode(String),
    Collection(String),
}

/// The target, and whether the text is unambiguous enough to offer on its own.
/// A bare word of eight or ten characters might be a code, but might be a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub target: Target,
    pub sure: bool,
}

fn sure(target: Target) -> Option<Found> {
    Some(Found { target, sure: true })
}

fn maybe(target: Target) -> Option<Found> {
    Some(Found { target, sure: false })
}

/// Codes are random: a digit or a capital inside tells one from a word.
fn random(value: &str) -> bool {
    value.bytes().any(|b| b.is_ascii_digit()) || value.bytes().skip(1).any(|b| b.is_ascii_uppercase())
}

fn alphanumeric(value: &str, len: usize) -> bool {
    value.len() == len && value.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// A world, or one instance of it, out of anything `parse_location` reads.
fn location(input: &str, short_name: &str) -> Option<Target> {
    let parsed = parse_location(input);
    if !is_world_id(Some(&parsed.world_id)) {
        return None;
    }
    let launchable = parsed.is_real_instance
        && !parsed.instance_name.is_empty()
        && !parsed.instance_id.chars().any(|c| c.is_whitespace() || ":/?#&".contains(c));
    if !launchable {
        return Some(Target::World(parsed.world_id));
    }
    let short = if short_name.is_empty() { parsed.short_name } else { short_name.to_owned() };
    let mut tag = format!("{}:{}", parsed.world_id, parsed.instance_id);
    if !short.is_empty() {
        tag.push_str("&shortName=");
        tag.push_str(&short);
    }
    Some(Target::Instance { world: parsed.world_id, location: tag })
}

/// `scheme://host`, the path's segments and the query of an address.
struct Address<'a> {
    origin: &'a str,
    path: Vec<&'a str>,
    query: &'a str,
}

impl Address<'_> {
    fn param(&self, name: &str) -> String {
        self.query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| decode_component(value))
            .unwrap_or_default()
    }
}

fn address(input: &str) -> Option<Address<'_>> {
    let body = input.split('#').next().unwrap_or(input);
    let (body, query) = body.split_once('?').unwrap_or((body, ""));
    let scheme = body.find("://")? + 3;
    let end = body[scheme..].find('/').map_or(body.len(), |at| scheme + at);
    let path = body[end..].split('/').skip(1).collect();
    Some(Address { origin: &body[..end], path, query })
}

fn deep_link(input: &str) -> Option<Found> {
    match parse_deep_link(input)? {
        DeepLinkAction::OpenWorld { world_id } => sure(Target::World(world_id)),
        DeepLinkAction::OpenAvatar { avatar_id } => sure(Target::Avatar(avatar_id)),
        DeepLinkAction::OpenInstance { world_id, instance_id, .. } => sure(Target::Instance {
            location: format!("{world_id}:{instance_id}"),
            world: world_id,
        }),
        DeepLinkAction::ImportCollection { collection_id } => {
            sure(Target::Collection(collection_id))
        }
    }
}

/// What `input` names, if anything.
#[must_use]
pub fn parse(input: &str) -> Option<Found> {
    let value = input.trim();
    if value.is_empty() || value.len() > 2000 {
        return None;
    }
    if let Some(link) = parse_instance_link(value) {
        let short = if link.short_name.is_empty() {
            link.launch_token.unwrap_or_default()
        } else {
            link.short_name
        };
        return location(&format!("{}:{}", link.world_id, link.instance_id), &short).and_then(sure);
    }
    if let Some(found) = deep_link(value) {
        return Some(found);
    }
    let url = address(value);
    if let Some(url) = url.as_ref().filter(|url| url.origin == VRCX_OPEN_RELAY_ORIGIN) {
        match url.path.as_slice() {
            ["world", id] if is_world_id(Some(id)) => return sure(Target::World((*id).to_owned())),
            ["avatar", id] if is_avatar_id(Some(id)) => {
                return sure(Target::Avatar((*id).to_owned()));
            }
            _ => {}
        }
    }
    if value.contains(char::is_whitespace) {
        return None;
    }
    let value = if value.starts_with("/home/") {
        format!("https://vrchat.com{value}")
    } else {
        value.to_owned()
    };
    web(&value).or_else(|| plain(&value))
}

/// vrchat.com, vrch.at, vrc.group and `vrchat://launch` addresses.
fn web(value: &str) -> Option<Found> {
    if value.starts_with("vrchat://launch") {
        return location(value, "").and_then(sure);
    }
    if let Some(code) = value.strip_prefix("https://vrch.at/") {
        let code = code.split(['?', '#']).next().unwrap_or_default();
        return alphanumeric(code, 8).then(|| Target::ShortName(code.to_owned())).and_then(sure);
    }
    if let Some(code) = value.strip_prefix("https://vrc.group/") {
        let code = code.trim_end_matches('/');
        return (!code.is_empty()).then(|| Target::GroupCode(code.to_owned())).and_then(sure);
    }
    let url = address(value).filter(|url| url.origin.starts_with("https://vrchat."))?;
    let id = url.path.get(2).map(|id| decode_component(id)).filter(|id| !id.is_empty());
    match (url.path.get(1).copied(), id) {
        (Some("launch"), _) if url.path.len() == 2 => {
            let (world, instance) = (url.param("worldId"), url.param("instanceId"));
            let tag = if instance.is_empty() { world } else { format!("{world}:{instance}") };
            location(&tag, &url.param("shortName")).and_then(sure)
        }
        (Some("world"), Some(id)) => sure(Target::World(id)),
        (Some("user"), Some(id)) => sure(Target::User(id)),
        (Some("avatar"), Some(id)) => sure(Target::Avatar(id)),
        (Some("group"), Some(id)) => sure(Target::Group(id)),
        _ => None,
    }
}

/// Ids and codes.
fn plain(value: &str) -> Option<Found> {
    if alphanumeric(value, 8) && random(value) {
        return maybe(Target::ShortName(value.to_owned()));
    }
    if ["wrld_", "wld_", "o_"].iter().any(|prefix| value.starts_with(prefix)) {
        if let Some((world, rest)) = value.split_once("&instanceId=") {
            let instance = rest.split('&').next().unwrap_or_default();
            return location(&format!("{world}:{instance}"), "").and_then(sure);
        }
        if value.starts_with("wrld_") {
            return location(value, "").and_then(sure);
        }
        return sure(Target::World(value.to_owned()));
    }
    if let Some((code, number)) = value.split_once('.') {
        let code_ok = (3..=6).contains(&code.len()) && alphanumeric(code, code.len());
        if code_ok && number.len() == 4 && number.bytes().all(|b| b.is_ascii_digit()) {
            return sure(Target::GroupCode(value.to_owned()));
        }
    }
    if value.starts_with("usr_") {
        return sure(Target::User(value.to_owned()));
    }
    // The oldest accounts have ten-character ids.
    if alphanumeric(value, 10) && random(value) {
        return maybe(Target::User(value.to_owned()));
    }
    if value.starts_with("avtr_") || value.starts_with("b_") {
        return sure(Target::Avatar(value.to_owned()));
    }
    value.starts_with("grp_").then(|| Target::Group(value.to_owned())).and_then(sure)
}

#[cfg(test)]
#[path = "direct_tests.rs"]
mod tests;
