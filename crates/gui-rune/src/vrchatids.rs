//! VRChat entity ids, ported 1:1 from `src/shared/constants/vrchatIds.ts`.
//!
//! An id is a prefix and a lowercase UUID in canonical 8-4-4-4-12 form, matched
//! case-insensitively after trimming. The prefixed "has" checks are the cheap
//! test the UI uses before it can afford a full match.

use std::sync::OnceLock;

use regex::Regex;

/// `VRCHAT_ID_PREFIX`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entity {
    User,
    World,
    Avatar,
    Group,
    File,
    Instance,
}

impl Entity {
    /// The entity's id prefix.
    #[must_use]
    pub fn prefix(self) -> &'static str {
        match self {
            Self::User => "usr_",
            Self::World => "wrld_",
            Self::Avatar => "avtr_",
            Self::Group => "grp_",
            Self::File => "file_",
            Self::Instance => "inst_",
        }
    }
}

/// `VRCHAT_UUID_PATTERN`, as a regular expression body.
const UUID_PATTERN: &str = "[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}";

fn id_regex(entity: Entity) -> &'static Regex {
    static USER: OnceLock<Regex> = OnceLock::new();
    static WORLD: OnceLock<Regex> = OnceLock::new();
    static AVATAR: OnceLock<Regex> = OnceLock::new();
    static GROUP: OnceLock<Regex> = OnceLock::new();
    static FILE: OnceLock<Regex> = OnceLock::new();
    static INSTANCE: OnceLock<Regex> = OnceLock::new();
    let slot = match entity {
        Entity::User => &USER,
        Entity::World => &WORLD,
        Entity::Avatar => &AVATAR,
        Entity::Group => &GROUP,
        Entity::File => &FILE,
        Entity::Instance => &INSTANCE,
    };
    slot.get_or_init(|| {
        Regex::new(&format!("^{}{UUID_PATTERN}$", regex::escape(entity.prefix())))
            .expect("the id pattern is a literal plus a fixed UUID body")
    })
}

/// `normalizedId`: the trimmed string, or the trimmed string form of anything
/// else. `None` is the empty string, as `String(null)` is `"null"` in the
/// source only because `??` guards it first — the source yields `''` there.
#[must_use]
pub fn normalized(value: Option<&str>) -> String {
    value.unwrap_or("").trim().to_owned()
}

/// `hasVrchatIdPrefix`.
#[must_use]
pub fn has_prefix(value: Option<&str>, entity: Entity) -> bool {
    normalized(value).starts_with(entity.prefix())
}

/// `isVrchatId`: a prefix plus a well-formed UUID, after trimming.
#[must_use]
pub fn is_id(value: Option<&str>, entity: Entity) -> bool {
    id_regex(entity).is_match(&normalized(value))
}

/// `hasUserIdPrefix`.
#[must_use]
pub fn has_user_id_prefix(value: Option<&str>) -> bool {
    has_prefix(value, Entity::User)
}

/// `hasWorldIdPrefix`.
#[must_use]
pub fn has_world_id_prefix(value: Option<&str>) -> bool {
    has_prefix(value, Entity::World)
}

/// `hasAvatarIdPrefix`.
#[must_use]
pub fn has_avatar_id_prefix(value: Option<&str>) -> bool {
    has_prefix(value, Entity::Avatar)
}

/// `hasGroupIdPrefix`.
#[must_use]
pub fn has_group_id_prefix(value: Option<&str>) -> bool {
    has_prefix(value, Entity::Group)
}

/// `isUserId`.
#[must_use]
pub fn is_user_id(value: Option<&str>) -> bool {
    is_id(value, Entity::User)
}

/// `isWorldId`.
#[must_use]
pub fn is_world_id(value: Option<&str>) -> bool {
    is_id(value, Entity::World)
}

/// `isAvatarId`.
#[must_use]
pub fn is_avatar_id(value: Option<&str>) -> bool {
    is_id(value, Entity::Avatar)
}

/// `isGroupId`.
#[must_use]
pub fn is_group_id(value: Option<&str>) -> bool {
    is_id(value, Entity::Group)
}

#[cfg(test)]
#[path = "vrchatids_tests.rs"]
mod tests;

