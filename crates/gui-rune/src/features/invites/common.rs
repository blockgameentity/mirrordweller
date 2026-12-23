//! What the invite, launch and history dialogs share.

use serde_json::Value;
use vrcx_0_contracts::vrchat_api::VrchatResponse;

use crate::location::{is_real_instance, parse_location, ParsedLocation};
use crate::state::State;

/// VRChat's answer as JSON, or the message it refused with.
pub fn vrchat_json(response: Result<VrchatResponse, impl std::fmt::Display>) -> Result<Value, String> {
    let response = response.map_err(|error| error.to_string())?;
    let json: Value = serde_json::from_str(&response.data).unwrap_or(Value::Null);
    if (200..300).contains(&response.status) {
        return Ok(json);
    }
    let message = json
        .pointer("/error/message")
        .or_else(|| json.get("error"))
        .and_then(Value::as_str)
        .map(|text| text.trim_matches('"').to_owned());
    Err(message.unwrap_or_else(|| format!("VRChat answered with status {}", response.status)))
}

/// A string field of a JSON object, or empty.
#[must_use]
pub fn field(value: &Value, key: &str) -> String {
    value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

/// Where the signed-in user is: the running game first, then what VRChat says.
#[must_use]
pub fn current_location(s: &State) -> String {
    if let Some(host) = s.backend.host() {
        if host.is_game_running() {
            let location = host.current_player_list_snapshot("").context.location;
            if is_real_instance(&location) {
                return location;
            }
            // While travelling the log already names the destination.
            if let Some(joining) = host.current_log_location_snapshot() {
                if is_real_instance(&joining.location) {
                    return joining.location;
                }
            }
        }
    }
    let user = s.store.session.as_ref().map(|session| &session.user);
    ["$locationTag", "location"]
        .iter()
        .filter_map(|key| user?.get(key)?.as_str())
        .find(|location| is_real_instance(location))
        .unwrap_or_default()
        .to_owned()
}

/// The friends the game log says are in this instance.
#[must_use]
pub fn friends_here(s: &State) -> Vec<String> {
    let Some(host) = s.backend.host() else { return Vec::new() };
    host.current_player_list_snapshot("")
        .players
        .into_iter()
        .map(|player| player.user_id)
        .filter(|id| s.store.roster.friends.contains_key(id))
        .collect()
}

/// A location that names one instance of a world.
#[must_use]
pub fn concrete(location: &str) -> Option<ParsedLocation> {
    let parsed = parse_location(location);
    (!parsed.world_id.is_empty() && !parsed.instance_id.is_empty()).then_some(parsed)
}

/// Whether VRChat lets `me` invite others to `location` while standing in
/// `here` (React's `checkCanInvite`).
#[must_use]
pub fn can_invite(location: &str, here: &str, me: &str) -> bool {
    if !is_real_instance(location) {
        return false;
    }
    let Some(parsed) = concrete(location) else { return false };
    let kind = parsed.access_type.as_str();
    if kind == "public" || kind == "group" || parsed.user_id.as_deref() == Some(me) {
        return true;
    }
    kind != "invite" && kind != "friends" && here == location
}

/// Whether the user can offer `location` to someone from where they are now.
#[must_use]
pub fn may_invite(s: &State, location: &str) -> bool {
    !super::closed::is_closed(s, location)
        && can_invite(location, &current_location(s), s.store.me())
}

/// The name shown for `user_id`: oneself, a friend, or the id.
#[must_use]
pub fn name_of(s: &State, user_id: &str) -> String {
    if user_id == s.store.me() {
        if let Some(session) = &s.store.session {
            if !session.display_name.is_empty() {
                return session.display_name.clone();
            }
        }
    }
    s.store.roster.friends.get(user_id).map_or_else(|| user_id.to_owned(), |f| f.name.clone())
}

/// VRChat's limit on an attached picture.
const MAX_IMAGE_BYTES: usize = 20_000_000;

/// The picture at `path` as base64, refused when it is not one VRChat takes.
pub fn read_image(path: &std::path::Path) -> Result<String, String> {
    let size = std::fs::metadata(path).map_err(|error| error.to_string())?.len();
    if size >= MAX_IMAGE_BYTES as u64 {
        return Err(crate::i18n::display("message.image.error.selected_image_is_too_large"));
    }
    let bytes = std::fs::read(path)
        .map_err(|_| crate::i18n::display("message.image.error.failed_to_read_image"))?;
    if !is_raster(&bytes) {
        return Err(crate::i18n::display("message.image.success.selected_file_is_not_image"));
    }
    Ok(base64(&bytes))
}

fn is_raster(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(&[0xff, 0xd8, 0xff])
        || bytes.starts_with(b"GIF8")
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"))
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut word = [0u8; 3];
        word[..chunk.len()].copy_from_slice(chunk);
        let n = u32::from(word[0]) << 16 | u32::from(word[1]) << 8 | u32::from(word[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(TABLE[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_encoded_the_way_vrchat_expects_it() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert!(is_raster(b"GIF89a"));
        assert!(!is_raster(b"<svg/>"));
    }

    #[test]
    fn only_some_instances_can_be_shared_with_others() {
        let mine = "wrld_1:2~private(usr_me)";
        let theirs = "wrld_1:2~private(usr_you)";
        let friends_plus = "wrld_1:2~hidden(usr_you)";
        assert!(can_invite("wrld_1:2", "", "usr_me"));
        assert!(can_invite(mine, "", "usr_me"));
        assert!(!can_invite(theirs, theirs, "usr_me"));
        assert!(can_invite(friends_plus, friends_plus, "usr_me"));
        assert!(!can_invite(friends_plus, "", "usr_me"));
        assert!(!can_invite("private", "", "usr_me"));
    }
}
