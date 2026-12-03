//! VRChat's web URLs, ported 1:1 from `src/shared/constants/vrchatWebUrls.ts`.

use crate::percent::encode_component;

/// `VRCHAT_WEB_BASE`.
pub const VRCHAT_WEB_BASE: &str = "https://vrchat.com";

/// `homeUrl`.
fn home_url(path: &str) -> String {
    format!("{VRCHAT_WEB_BASE}/home/{path}")
}

/// `vrchatWorldUrl`.
#[must_use]
pub fn world_url(world_id: &str) -> String {
    home_url(&format!("world/{}", encode_component(world_id)))
}

/// `vrchatUserUrl`.
#[must_use]
pub fn user_url(user_id: &str) -> String {
    home_url(&format!("user/{}", encode_component(user_id)))
}

/// `vrchatAvatarUrl`.
#[must_use]
pub fn avatar_url(avatar_id: &str) -> String {
    home_url(&format!("avatar/{}", encode_component(avatar_id)))
}

/// `vrchatGroupUrl`.
#[must_use]
pub fn group_url(group_id: &str) -> String {
    home_url(&format!("group/{}", encode_component(group_id)))
}

/// `vrchatGroupCalendarUrl`.
#[must_use]
pub fn group_calendar_url(group_id: &str, event_id: &str) -> String {
    home_url(&format!(
        "group/{}/calendar/{}",
        encode_component(group_id),
        encode_component(event_id)
    ))
}

/// `VrchatLaunchUrlInput`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LaunchUrl<'a> {
    pub world_id: &'a str,
    pub instance_id: &'a str,
    pub short_name: &'a str,
}

/// `vrchatLaunchUrl`: the world first, then the instance and short name only
/// when they are non-empty.
#[must_use]
pub fn launch_url(input: LaunchUrl<'_>) -> String {
    let mut params = vec![format!("worldId={}", encode_component(input.world_id))];
    if !input.instance_id.is_empty() {
        params.push(format!(
            "instanceId={}",
            encode_component(input.instance_id)
        ));
    }
    if !input.short_name.is_empty() {
        params.push(format!("shortName={}", encode_component(input.short_name)));
    }
    home_url(&format!("launch?{}", params.join("&")))
}

/// `vrchatPasswordUrl`.
#[must_use]
pub fn password_url() -> String {
    home_url("password")
}

/// `vrchatRegisterUrl`. Note this one is not under `/home`.
#[must_use]
pub fn register_url() -> String {
    format!("{VRCHAT_WEB_BASE}/register")
}

#[cfg(test)]
#[path = "vrchatweburls_tests.rs"]
mod tests;

