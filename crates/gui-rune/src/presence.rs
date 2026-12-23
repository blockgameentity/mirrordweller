//! User status and presence, ported 1:1 from `src/shared/utils/friendStatus.ts`,
//! `src/shared/utils/userStatus.ts` and the presence view model in
//! `src/domain/friends/presence.ts`.
//!
//! Everything here is pure: a status string in, a dot class / sort rank / label
//! out. The presence *view* is modelled as data so a friend's place in the
//! roster is decided by the same rules the web build applies.



/// `FRIEND_STATUSES`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Active,
    JoinMe,
    AskMe,
    Busy,
    Offline,
}

impl Status {

    /// `userStatusSortRank`: join me, active, ask me, busy, …, offline.
    #[must_use]
    pub fn sort_rank(self) -> u8 {
        match self {
            Self::JoinMe => 0,
            Self::Active => 1,
            Self::AskMe => 2,
            Self::Busy => 3,
            Self::Offline => 5,
        }
    }

}

/// `normalizeUserStatus`: trims, lowercases, and folds the doubled sentinels.
#[must_use]
pub fn normalize_user_status(value: &str) -> String {
    let status = value.trim().to_lowercase();
    match status.as_str() {
        "joinme" => "join me".to_owned(),
        "askme" => "ask me".to_owned(),
        "offline:offline" => "offline".to_owned(),
        _ if status.starts_with("offline ") => "offline".to_owned(),
        _ => status,
    }
}

/// `userStatusFromValue`: the known status, or `None`.
#[must_use]
pub fn status_from_value(value: &str) -> Option<Status> {
    match normalize_user_status(value).as_str() {
        "join me" => Some(Status::JoinMe),
        "active" => Some(Status::Active),
        "ask me" => Some(Status::AskMe),
        "busy" => Some(Status::Busy),
        "offline" => Some(Status::Offline),
        _ => None,
    }
}

/// `sortStatus`: the comparator the friend list sorts with. Unknown statuses
/// compare equal to everything, as the JS switch falls through to `0`.
#[must_use]
pub fn sort_status(a: &str, b: &str) -> i32 {
    let left = normalize_user_status(a);
    let right = normalize_user_status(b);
    let rank = |s: &str| -> Option<u8> {
        match s {
            "join me" => Some(0),
            "active" => Some(1),
            "ask me" => Some(2),
            "busy" => Some(3),
            "offline" => Some(4),
            _ => None,
        }
    };
    match (rank(&left), rank(&right)) {
        (Some(l), Some(r)) if l != r => {
            if l < r { -1 } else { 1 }
        }
        _ => 0,
    }
}

#[path = "presence_part.rs"]
mod part;
