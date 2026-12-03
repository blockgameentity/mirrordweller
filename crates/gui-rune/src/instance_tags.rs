//! `buildLegacyInstanceTag`, ported 1:1 from `src/shared/utils/instance.ts`.
//!
//! The inverse of [`crate::location::parse_location`]: it assembles the tag
//! VRChat's API still expects for a legacy instance, from the access type and
//! the region the new-instance dialog picks.

/// `regionTagMap`: the display name to the short region code.
#[must_use]
pub fn region_code(region: &str) -> Option<&'static str> {
    match region {
        "US West" => Some("us"),
        "US East" => Some("use"),
        "Europe" => Some("eu"),
        "Japan" => Some("jp"),
        _ => None,
    }
}

/// `LegacyInstanceTagOptions`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LegacyInstanceTag<'a> {
    /// The sanitised instance-name segment; may be empty.
    pub instance_name: &'a str,
    pub user_id: Option<&'a str>,
    pub access_type: &'a str,
    pub group_id: Option<&'a str>,
    pub group_access_type: Option<&'a str>,
    /// The region's display name, as `regionTagMap` keys it.
    pub region: &'a str,
    pub age_gate: bool,
    pub strict: bool,
}

/// `buildLegacyInstanceTag`: the tag, e.g. `12345~hidden(usr_x)~region(us)`.
#[must_use]
pub fn build_legacy_instance_tag(options: &LegacyInstanceTag<'_>) -> String {
    let mut tags = String::new();
    let push = |tags: &mut String, part: &str| tags.push_str(part);
    let user = options.user_id.unwrap_or("");

    if !options.instance_name.is_empty() {
        push(&mut tags, options.instance_name);
    }

    if options.access_type != "public" {
        match options.access_type {
            "friends+" => push(&mut tags, &format!("~hidden({user})")),
            "friends" => push(&mut tags, &format!("~friends({user})")),
            "group" => {
                push(
                    &mut tags,
                    &format!("~group({})", options.group_id.unwrap_or("")),
                );
                push(
                    &mut tags,
                    &format!("~groupAccessType({})", options.group_access_type.unwrap_or("")),
                );
            }
            _ => push(&mut tags, &format!("~private({user})")),
        }
        if options.access_type == "invite+" {
            push(&mut tags, "~canRequestInvite");
        }
    }

    if options.access_type == "group" && options.age_gate {
        push(&mut tags, "~ageGate");
    }

    if let Some(code) = region_code(options.region) {
        push(&mut tags, &format!("~region({code})"));
    }

    if options.strict && matches!(options.access_type, "invite" | "friends") {
        push(&mut tags, "~strict");
    }

    tags
}

#[cfg(test)]
#[path = "instance_tags_tests.rs"]
mod tests;

