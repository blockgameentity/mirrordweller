//! Notification categorisation, lifecycle buckets and drawer grouping, ported
//! 1:1 from `src/shared/utils/notificationCategory.ts`,
//! `src/shared/utils/notificationLifecycle.ts` and
//! `src/features/notifications/drawer/notificationDrawerBuckets.ts`.

use serde_json::Value;

/// `NotificationCategory`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    Friend,
    Group,
    Other,
}

const FRIEND_TYPES: &[&str] = &[
    "friendRequest",
    "ignoredFriendRequest",
    "invite",
    "requestInvite",
    "inviteResponse",
    "requestInviteResponse",
    "boop",
];
const GROUP_TYPE_PREFIXES: &[&str] = &["group.", "moderation."];
const GROUP_EXACT_TYPES: &[&str] = &["groupChange", "event.announcement"];

/// `getNotificationCategory`.
#[must_use]
pub fn category(notification_type: &str) -> Category {
    if notification_type.is_empty() {
        return Category::Other;
    }
    if FRIEND_TYPES.contains(&notification_type) {
        return Category::Friend;
    }
    if GROUP_EXACT_TYPES.contains(&notification_type)
        || GROUP_TYPE_PREFIXES
            .iter()
            .any(|prefix| notification_type.starts_with(prefix))
    {
        return Category::Group;
    }
    Category::Other
}

/// A notification's timestamp fields, as `NotificationLike`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Timestamp<'a> {
    pub created_at: Option<&'a Value>,
    pub created_at_camel: Option<&'a Value>,
}

/// `getNotificationTs`: milliseconds. A numeric value above 1e12 is already in
/// milliseconds, anything else numeric is seconds. Text is parsed as ISO 8601.
#[must_use]
pub fn timestamp(notification: Timestamp<'_>) -> i64 {
    let raw = notification.created_at.or(notification.created_at_camel);
    let Some(raw) = raw else {
        return 0;
    };
    match raw {
        Value::Number(number) => {
            let Some(value) = number.as_f64() else {
                return 0;
            };
            if value > 1e12 {
                value as i64
            } else {
                (value * 1000.0) as i64
            }
        }
        Value::String(text) => {
            if text.is_empty() {
                return 0;
            }
            crate::iso::parse_millis(text).unwrap_or(0)
        }
        Value::Null => 0,
        // Any other shape has no timestamp.
        _ => 0,
    }
}

/// `NotificationLifecycleBucket`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Bucket {
    Action,
    Activity,
    System,
}

/// `NOTIFICATION_LIFECYCLE_ORDER`.
pub const LIFECYCLE_ORDER: [Bucket; 3] = [Bucket::Action, Bucket::Activity, Bucket::System];

impl Bucket {
    /// The bucket's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Action => "action",
            Self::Activity => "activity",
            Self::System => "system",
        }
    }

    /// The bucket's index in `LIFECYCLE_ORDER`.
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Self::Action => 0,
            Self::Activity => 1,
            Self::System => 2,
        }
    }
}

const ACTION_TYPES: &[&str] = &[
    "friendRequest",
    "invite",
    "requestInvite",
    "boop",
    "group.invite",
    "group.joinRequest",
    "group.transfer",
    "group.queueReady",
];
const ACTIVITY_TYPES: &[&str] = &[
    "inviteResponse",
    "requestInviteResponse",
    "message",
    "ignoredFriendRequest",
];
const INVITE_TYPES: &[&str] = &["invite", "requestInvite"];

/// `isInviteNotificationType`.
#[must_use]
pub fn is_invite_type(notification_type: Option<&str>) -> bool {
    INVITE_TYPES.contains(&notification_type.unwrap_or(""))
}

/// `getNotificationLifecycleBucket`.
#[must_use]
pub fn lifecycle_bucket(notification_type: Option<&str>) -> Bucket {
    let normalized = notification_type.unwrap_or("");
    if ACTION_TYPES.contains(&normalized) {
        return Bucket::Action;
    }
    if ACTIVITY_TYPES.contains(&normalized) {
        return Bucket::Activity;
    }
    Bucket::System
}

/// A drawer entry, as `NotificationDrawerEntry`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawerEntry {
    pub notification_type: Option<String>,
    pub is_unseen: bool,
    pub created_at: Option<String>,
}

/// `NotificationDrawerGroups`, flattened into the three ordered lists.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DrawerGroups {
    pub action: Vec<DrawerEntry>,
    pub activity: Vec<DrawerEntry>,
    pub system: Vec<DrawerEntry>,
}

impl DrawerGroups {
    /// The entries for `bucket`.
    #[must_use]
    pub fn bucket(&self, bucket: Bucket) -> &[DrawerEntry] {
        match bucket {
            Bucket::Action => &self.action,
            Bucket::Activity => &self.activity,
            Bucket::System => &self.system,
        }
    }
}

/// `groupDrawerEntries`: buckets by lifecycle, then sorts each by descending
/// timestamp — except that `group.queueReady` sorts first inside `action`.
#[must_use]
pub fn group_drawer_entries(entries: &[DrawerEntry]) -> DrawerGroups {
    let mut groups = DrawerGroups::default();
    for entry in entries {
        match lifecycle_bucket(entry.notification_type.as_deref()) {
            Bucket::Action => groups.action.push(entry.clone()),
            Bucket::Activity => groups.activity.push(entry.clone()),
            Bucket::System => groups.system.push(entry.clone()),
        }
    }

    fn ts(entry: &DrawerEntry) -> i64 {
        let value = entry
            .created_at
            .as_ref()
            .map(|text| Value::String(text.clone()));
        timestamp(Timestamp {
            created_at: value.as_ref(),
            created_at_camel: None,
        })
    }

    // A stable sort keeps equal timestamps in input order, as the JS sort does.
    groups.action.sort_by(|left, right| {
        let left_queue = usize::from(left.notification_type.as_deref() != Some("group.queueReady"));
        let right_queue = usize::from(right.notification_type.as_deref() != Some("group.queueReady"));
        if left_queue != right_queue {
            return left_queue.cmp(&right_queue);
        }
        ts(right).cmp(&ts(left))
    });
    groups.activity.sort_by_key(|entry| std::cmp::Reverse(ts(entry)));
    groups.system.sort_by_key(|entry| std::cmp::Reverse(ts(entry)));
    groups
}

/// `NotificationFold`: one line of the list, either a single row or a run of
/// rows sharing a group key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fold<T> {
    Single(T),
    Group {
        key: String,
        /// The run's identity: the key plus the first row's id.
        run_key: String,
        items: Vec<T>,
    },
}

/// `foldNotifications`: consecutive rows sharing a group key collapse into one
/// line, and a row that gathers across gaps joins the run it belongs to even
/// when other rows sit between them.
///
/// The key is the row's `groupKey`, empty when it has none. Only a run of more
/// than one row folds; a lone row stays a single.
#[must_use]
pub fn fold_notifications<T: Clone>(
    items: &[T],
    group_key: impl Fn(&T) -> String,
    id: impl Fn(&T) -> String,
    gathers_across_gaps: impl Fn(&T) -> bool,
) -> Vec<Fold<T>> {
    struct Run<T> {
        key: String,
        gathered: bool,
        items: Vec<T>,
    }
    let mut runs: Vec<Run<T>> = Vec::new();
    let mut gathered: Vec<(String, usize)> = Vec::new();
    for item in items {
        let key = group_key(item);
        let gathers = !key.is_empty() && gathers_across_gaps(item);
        if gathers {
            if let Some((_, index)) = gathered.iter().find(|(known, _)| *known == key) {
                runs[*index].items.push(item.clone());
                continue;
            }
        }
        let joins_previous = {
            match runs.last() {
                Some(run) => !key.is_empty() && !gathers && run.key == key && !run.gathered,
                None => false,
            }
        };
        if joins_previous {
            if let Some(run) = runs.last_mut() {
                run.items.push(item.clone());
            }
            continue;
        }
        runs.push(Run {
            key,
            gathered: gathers,
            items: vec![item.clone()],
        });
        if gathers {
            gathered.push((runs.last().expect("just pushed").key.clone(), runs.len() - 1));
        }
    }
    runs.into_iter()
        .map(|run| {
            if !run.key.is_empty() && run.items.len() > 1 {
                let run_key = format!("{}:{}", run.key, id(&run.items[0]));
                Fold::Group {
                    key: run.key,
                    run_key,
                    items: run.items,
                }
            } else {
                Fold::Single(run.items.into_iter().next().expect("a run is never empty"))
            }
        })
        .collect()
}

#[path = "notifications_split.rs"]
mod split;
pub use split::*;
