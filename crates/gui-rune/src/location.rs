//! Location parsing, ported 1:1 from `src/shared/utils/location.ts`.
//!
//! A VRChat instance "tag" is `<worldId>:<instanceId>` where the instance id is
//! `~`-separated: the instance name first, then `hidden(id)`, `private(id)`,
//! `friends(id)`, `group(id)`, `groupAccessType(public|plus)`, `region(us)`,
//! `canRequestInvite`, `strict` and `ageGate` flags, plus an optional
//! `&shortName=` suffix.
//!
//! Everything here is pure, so the behaviour is pinned by unit tests rather
//! than by a screenshot.

use std::borrow::Cow;

/// The `&shortName=` marker.
const SHORT_NAME_QUALIFIER: &str = "&shortName=";

#[inline]
fn starts_with_ignore_ascii_case(haystack: &str, prefix: &str) -> bool {
    haystack.get(..prefix.len()).is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

/// `isRealInstance`: a tag that names a world and an instance.
#[must_use]
pub fn is_real_instance(location: &str) -> bool {
    let trimmed = location.trim();
    if trimmed.is_empty() || starts_with_ignore_ascii_case(trimmed, "local") {
        return false;
    }
    !(trimmed == ":"
        || trimmed.eq_ignore_ascii_case("offline")
        || trimmed.eq_ignore_ascii_case("offline:offline")
        || trimmed.eq_ignore_ascii_case("private")
        || trimmed.eq_ignore_ascii_case("private:private")
        || trimmed.eq_ignore_ascii_case("traveling")
        || trimmed.eq_ignore_ascii_case("traveling:traveling"))
}

/// A parsed location, the shape of `ParsedLocation`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedLocation {
    pub tag: String,
    pub is_offline: bool,
    pub is_private: bool,
    pub is_traveling: bool,
    pub is_real_instance: bool,
    pub world_id: String,
    pub instance_id: String,
    pub instance_name: String,
    pub access_type: String,
    pub access_type_name: String,
    pub region: String,
    pub short_name: String,
    pub user_id: Option<String>,
    pub hidden_id: Option<String>,
    pub private_id: Option<String>,
    pub friends_id: Option<String>,
    pub group_id: Option<String>,
    pub group_access_type: Option<String>,
    pub can_request_invite: bool,
    pub strict: bool,
    pub age_gate: bool,
}

/// `normalizeLaunchUrlTag`: rewrites the launch URLs VRChat ships into a tag.
#[must_use]
pub fn normalize_launch_url_tag(tag: &str) -> String {
    normalize_launch_url_cow(tag).into_owned()
}

fn normalize_launch_url_cow(tag: &str) -> Cow<'_, str> {
    let trimmed = tag.trim();
    if !(starts_with_ignore_ascii_case(trimmed, "https://")
        || starts_with_ignore_ascii_case(trimmed, "http://")
        || starts_with_ignore_ascii_case(trimmed, "vrchat://"))
    {
        return Cow::Borrowed(tag);
    }
    // The two shapes the web build understands are handled with the same
    // query parsing a URL would do, kept deliberately small.
    let (scheme, rest) = match trimmed.split_once("://") {
        Some((scheme, rest)) => (scheme.to_ascii_lowercase(), rest),
        None => return Cow::Borrowed(tag),
    };
    // `vrchat://launch?id=...` has no slash at all, so the authority may carry the
    // query itself; `https://host/path?query` splits after the first slash.
    let (authority, path_and_query) = match rest.split_once('/') {
        Some((authority, tail)) => (authority.to_ascii_lowercase(), format!("/{tail}")),
        None => match rest.split_once('?') {
            Some((authority, query)) => (authority.to_ascii_lowercase(), format!("?{query}")),
            None => (rest.to_ascii_lowercase(), String::new()),
        },
    };
    let (path, query) = match path_and_query.split_once('?') {
        Some((path, query)) => (path, query),
        None => (path_and_query.as_str(), ""),
    };
    let params = parse_query(query);
    let param = |name: &str| {
        params
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.trim().to_owned())
            .unwrap_or_default()
    };
    let short_name = param("shortName");

    if (scheme == "https" || scheme == "http")
        && (authority == "vrchat.com" || authority.ends_with(".vrchat.com"))
        && path == "/home/launch"
    {
        let world_id = param("worldId");
        let instance_id = param("instanceId");
        if !world_id.is_empty() && !instance_id.is_empty() {
            return Cow::Owned(append_short_name(&format!("{world_id}:{instance_id}"), &short_name));
        }
        return if world_id.is_empty() { Cow::Borrowed(tag) } else { Cow::Owned(world_id) };
    }

    if scheme == "vrchat" && authority == "launch" {
        let launch_id = param("id");
        let with_short = append_short_name(&launch_id, &short_name);
        return if with_short.is_empty() { Cow::Borrowed(tag) } else { Cow::Owned(with_short) };
    }

    Cow::Borrowed(tag)
}

fn append_short_name(tag: &str, short_name: &str) -> String {
    if tag.is_empty() || short_name.is_empty() || tag.contains(SHORT_NAME_QUALIFIER) {
        return tag.to_owned();
    }
    format!("{tag}{SHORT_NAME_QUALIFIER}{short_name}")
}

fn parse_query(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((key, value)) => (
                url_decode(key),
                url_decode(value),
            ),
            None => (url_decode(pair), String::new()),
        })
        .collect()
}

fn url_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            b'%' if index + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok();
                match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(byte) => {
                        out.push(byte);
                        index += 3;
                    }
                    None => {
                        out.push(bytes[index]);
                        index += 1;
                    }
                }
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `parseLocation`: parses a tag (or an already-parsed object's tag text).
#[must_use]
pub fn parse_location(tag: &str) -> ParsedLocation {
    let normalized = normalize_launch_url_cow(tag);
    parse_tag(normalized.trim())
}

fn parse_tag(tag: &str) -> ParsedLocation {
    let mut ctx = ParsedLocation {
        tag: tag.to_owned(),
        ..ParsedLocation::default()
    };
    let mut rest = tag;
    if rest == "offline" || rest == "offline:offline" {
        ctx.is_offline = true;
    } else if rest == "private" || rest == "private:private" {
        ctx.is_private = true;
    } else if rest == "traveling" || rest == "traveling:traveling" {
        ctx.is_traveling = true;
    } else if is_real_instance(rest) {
        ctx.is_real_instance = true;
        if let Some(index) = rest.find(SHORT_NAME_QUALIFIER) {
            ctx.short_name = rest[index + SHORT_NAME_QUALIFIER.len()..].to_owned();
            rest = &rest[..index];
        }
        match rest.split_once(':') {
            Some((world_id, instance_id)) => {
                ctx.world_id = world_id.to_owned();
                ctx.instance_id = instance_id.to_owned();
                for (index, part) in instance_id.split('~').enumerate() {
                    apply_instance_tag_part(&mut ctx, part, index);
                }
                apply_access_type(&mut ctx);
            }
            None => ctx.world_id = rest.to_owned(),
        }
    }
    ctx
}

fn apply_instance_tag_part(ctx: &mut ParsedLocation, part: &str, index: usize) {
    if index == 0 {
        ctx.instance_name = part.to_owned();
        return;
    }
    let open = part.find('(');
    let close = open.map(|_| part.rfind(')').unwrap_or(0)).unwrap_or(0);
    let (key, value) = match open {
        Some(open) if close >= open && close > 0 => {
            (&part[..open], part.get(open + 1..close).unwrap_or(""))
        }
        Some(open) => (&part[..open], ""),
        None => (part, ""),
    };
    match key {
        "hidden" => ctx.hidden_id = Some(value.to_owned()),
        "private" => ctx.private_id = Some(value.to_owned()),
        "friends" => ctx.friends_id = Some(value.to_owned()),
        "canRequestInvite" => ctx.can_request_invite = true,
        "region" => ctx.region = value.to_owned(),
        "group" => ctx.group_id = Some(value.to_owned()),
        "groupAccessType" => ctx.group_access_type = Some(value.to_owned()),
        "strict" => ctx.strict = true,
        "ageGate" => ctx.age_gate = true,
        _ => {}
    }
}

fn apply_access_type(ctx: &mut ParsedLocation) {
    ctx.access_type = "public".to_owned();
    if let Some(private_id) = &ctx.private_id {
        ctx.access_type = if ctx.can_request_invite { "invite+" } else { "invite" }.to_owned();
        ctx.user_id = Some(private_id.clone());
    } else if let Some(friends_id) = &ctx.friends_id {
        ctx.access_type = "friends".to_owned();
        ctx.user_id = Some(friends_id.clone());
    } else if let Some(hidden_id) = &ctx.hidden_id {
        ctx.access_type = "friends+".to_owned();
        ctx.user_id = Some(hidden_id.clone());
    } else if ctx.group_id.is_some() {
        ctx.access_type = "group".to_owned();
    }
    ctx.access_type_name = ctx.access_type.clone();
    match ctx.group_access_type.as_deref() {
        Some("public") => ctx.access_type_name = "groupPublic".to_owned(),
        Some("plus") => ctx.access_type_name = "groupPlus".to_owned(),
        _ => {}
    }
}

/// `resolveRegion`: the region a real instance runs in, `us` when unstated.
#[must_use]
pub fn resolve_region(parsed: &ParsedLocation) -> &str {
    if parsed.is_offline || parsed.is_private || parsed.is_traveling {
        return "";
    }
    if !parsed.region.is_empty() {
        return &parsed.region;
    }
    if !parsed.instance_id.is_empty() {
        return "us";
    }
    ""
}

/// `displayLocation`: `World AccessType(Group)` for a world with a name.
#[must_use]
pub fn display_location(location: &str, world_name: &str, group_name: &str) -> String {
    let parsed = parse_location(location);
    if parsed.is_offline {
        return crate::i18n::display("location.offline");
    }
    if parsed.is_private {
        return crate::i18n::display("location.private");
    }
    if parsed.is_traveling {
        return crate::i18n::display("location.traveling");
    }
    if parsed.world_id.is_empty() {
        return world_name.to_owned();
    }
    let access = crate::accesstype::name(&parsed.access_type_name);
    if !group_name.is_empty() {
        return format!("{world_name} · {access} · {group_name}");
    }
    if parsed.instance_id.is_empty() {
        return world_name.to_owned();
    }
    format!("{world_name} · {access}")
}

/// `normalizeLocationStatus`: folds the doubled sentinels back to their short form.
#[must_use]
pub fn normalize_location_status(value: &str) -> String {
    match value.trim().to_lowercase().as_str() {
        "offline:offline" => "offline".to_owned(),
        "private:private" => "private".to_owned(),
        "traveling:traveling" => "traveling".to_owned(),
        other => other.to_owned(),
    }
}

/// `getLocationText`: the label the location components render.
#[must_use]
pub fn location_text(
    parsed: &ParsedLocation,
    hint: Option<&str>,
    world_name: Option<&str>,
    access_type_label: &str,
) -> String {
    if parsed.is_offline {
        return "location.offline".to_owned();
    }
    if parsed.is_private {
        return "location.private".to_owned();
    }
    if parsed.is_traveling {
        return "location.traveling".to_owned();
    }
    if let Some(hint) = hint.filter(|h| !h.is_empty()) {
        return if parsed.instance_id.is_empty() {
            hint.to_owned()
        } else {
            format!("{hint} · {access_type_label}")
        };
    }
    if !parsed.world_id.is_empty() {
        let name = world_name.filter(|n| !n.is_empty()).unwrap_or(&parsed.world_id);
        return if parsed.instance_id.is_empty() {
            name.to_owned()
        } else {
            format!("{name} · {access_type_label}")
        };
    }
    String::new()
}

/// `isUsableInstanceLocation`: a real instance with a world and instance id.
#[must_use]
pub fn is_usable_instance(parsed: &ParsedLocation) -> bool {
    parsed.is_real_instance && !parsed.world_id.is_empty() && !parsed.instance_id.is_empty()
}

#[cfg(test)]
#[path = "location_tests.rs"]
mod tests;
