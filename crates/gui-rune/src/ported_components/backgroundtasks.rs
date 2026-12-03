//! The background-task segments, ported from `BackgroundTaskSegments.tsx` and
//! its two helpers. Each segment is reduced to what it shows: whether it is
//! visible, its active/warn tone, and the label, value and tooltip keys.

/// `FriendProfileLoadStatus`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FriendProfileLoadStatus {
    Idle,
    Running,
    Cancelling,
    Completed,
    Cancelled,
    Error,
}

impl FriendProfileLoadStatus {
    /// Whether the segment is on screen: the four statuses the source lists,
    /// so `idle` and `error` are hidden.
    #[must_use]
    pub fn is_visible(self) -> bool {
        matches!(
            self,
            Self::Running | Self::Cancelling | Self::Completed | Self::Cancelled
        )
    }

    /// The segment's label key: `cancelling` says so, everything else reads as
    /// still loading.
    #[must_use]
    pub fn label_key(self) -> &'static str {
        if self == Self::Cancelling {
            "view.friend_list.description.cancelling"
        } else {
            "view.friend_list.loading.loading_friend_details"
        }
    }

    /// The tooltip key: cancelled and cancelling have their own wording.
    #[must_use]
    pub fn tooltip_key(self) -> &'static str {
        match self {
            Self::Cancelled => "view.friend_list.success.friend_detail_loading_cancelled",
            Self::Cancelling => "view.friend_list.description.cancelling",
            _ => "view.friend_list.loading.loading_friend_details",
        }
    }
}

/// `isFriendProfileLoadStatusVisible`.
#[must_use]
pub fn friend_profile_load_visible(status: FriendProfileLoadStatus) -> bool {
    status.is_visible()
}

/// `MutualGraphState['status']`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MutualGraphStatus {
    Idle,
    Running,
    Cancelling,
    Completed,
    Cancelled,
    Error,
}

impl MutualGraphStatus {
    /// The four statuses the segment shows, plus `error`.
    #[must_use]
    pub fn is_listed(self) -> bool {
        matches!(
            self,
            Self::Running | Self::Cancelling | Self::Completed | Self::Cancelled | Self::Error
        )
    }

    /// Whether the graph is being fetched: running, cancelling, or completed
    /// with every friend processed. The last case is what the source treats as
    /// still fetching, which is why the segment reads "fetching" at 100%.
    #[must_use]
    pub fn is_fetching(self, processed: i64, total: i64) -> bool {
        match self {
            Self::Running | Self::Cancelling => true,
            Self::Completed => total > 0 && processed >= total,
            _ => false,
        }
    }
}

/// `isMutualGraphSegmentVisible`: a listed status, and either no owner or the
/// owner is the signed-in user — so another account's run never shows.
#[must_use]
pub fn mutual_graph_visible(
    status: MutualGraphStatus,
    owner_user_id: Option<&str>,
    current_user_id: Option<&str>,
) -> bool {
    status.is_listed()
        && owner_user_id
            .filter(|owner| !owner.is_empty())
            .is_none_or(|owner| Some(owner) == current_user_id)
}

/// The mutual graph segment's label key.
#[must_use]
pub fn mutual_graph_label_key(fetching: bool) -> &'static str {
    if fetching {
        "status_bar.mutual_graph_fetching"
    } else {
        "status_bar.mutual_graph"
    }
}

/// The mutual graph tooltip key, or the raw error when there is one.
#[must_use]
pub fn mutual_graph_tooltip(status: MutualGraphStatus, last_error: Option<&str>) -> String {
    match status {
        MutualGraphStatus::Error => last_error
            .map(str::trim)
            .filter(|error| !error.is_empty())
            .map_or_else(
                || crate::i18n::label("view.charts.toast.failed_to_fetch_mutual_friends_graph").to_owned(),
                str::to_owned,
            ),
        MutualGraphStatus::Cancelled => crate::i18n::label(
            "view.charts.label.mutual_graph_fetch_cancelled_the_cached_graph_was_not_replaced",
        )
        .to_owned(),
        _ => crate::i18n::label("status_bar.mutual_graph_progress").to_owned(),
    }
}

/// The `processed/total` value a progress segment shows, empty while the total
/// is unknown — a zero total would read `0/0`.
#[must_use]
pub fn progress_value(processed: i64, total: i64) -> String {
    if total > 0 {
        format!("{processed}/{total}")
    } else {
        String::new()
    }
}

pub use crate::ported_components::backgroundtasks_tasks::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_four_listed_friend_load_statuses_show() {
        for (status, visible) in [
            (FriendProfileLoadStatus::Idle, false),
            (FriendProfileLoadStatus::Running, true),
            (FriendProfileLoadStatus::Cancelling, true),
            (FriendProfileLoadStatus::Completed, true),
            (FriendProfileLoadStatus::Cancelled, true),
            (FriendProfileLoadStatus::Error, false),
        ] {
            assert_eq!(friend_profile_load_visible(status), visible, "{status:?}");
        }
    }

    #[test]
    fn the_friend_load_label_and_tooltip_diverge_on_cancelling() {
        assert_eq!(
            FriendProfileLoadStatus::Cancelling.label_key(),
            "view.friend_list.description.cancelling"
        );
        assert_eq!(
            FriendProfileLoadStatus::Running.label_key(),
            "view.friend_list.loading.loading_friend_details"
        );
        assert_eq!(
            FriendProfileLoadStatus::Cancelled.tooltip_key(),
            "view.friend_list.success.friend_detail_loading_cancelled"
        );
        assert_eq!(
            FriendProfileLoadStatus::Completed.tooltip_key(),
            "view.friend_list.loading.loading_friend_details"
        );
    }

    #[test]
    fn another_accounts_graph_run_never_shows() {
        assert!(mutual_graph_visible(
            MutualGraphStatus::Running,
            None,
            Some("usr_a")
        ));
        assert!(mutual_graph_visible(
            MutualGraphStatus::Running,
            Some("usr_a"),
            Some("usr_a")
        ));
        assert!(!mutual_graph_visible(
            MutualGraphStatus::Running,
            Some("usr_b"),
            Some("usr_a")
        ));
        // An empty owner is treated as no owner.
        assert!(mutual_graph_visible(
            MutualGraphStatus::Error,
            Some(""),
            Some("usr_a")
        ));
        assert!(!mutual_graph_visible(
            MutualGraphStatus::Idle,
            None,
            Some("usr_a")
        ));
    }

    #[test]
    fn a_completed_run_with_every_friend_reads_as_still_fetching() {
        assert!(MutualGraphStatus::Running.is_fetching(0, 0));
        assert!(MutualGraphStatus::Cancelling.is_fetching(0, 0));
        assert!(MutualGraphStatus::Completed.is_fetching(10, 10));
        assert!(!MutualGraphStatus::Completed.is_fetching(9, 10));
        // A completed run with no known total is not fetching.
        assert!(!MutualGraphStatus::Completed.is_fetching(0, 0));
        assert!(!MutualGraphStatus::Cancelled.is_fetching(10, 10));
        assert_eq!(mutual_graph_label_key(true), "status_bar.mutual_graph_fetching");
        assert_eq!(mutual_graph_label_key(false), "status_bar.mutual_graph");
    }

    #[test]
    fn the_graph_tooltip_prefers_a_trimmed_error_and_ignores_a_blank_one() {
        assert_eq!(
            mutual_graph_tooltip(MutualGraphStatus::Error, Some("  boom  ")),
            "boom"
        );
        assert_eq!(
            mutual_graph_tooltip(MutualGraphStatus::Error, Some("   ")),
            crate::i18n::label("view.charts.toast.failed_to_fetch_mutual_friends_graph")
        );
        assert_eq!(
            mutual_graph_tooltip(MutualGraphStatus::Error, None),
            crate::i18n::label("view.charts.toast.failed_to_fetch_mutual_friends_graph")
        );
        assert_eq!(
            mutual_graph_tooltip(MutualGraphStatus::Running, Some("stale")),
            crate::i18n::label("status_bar.mutual_graph_progress")
        );
    }

    #[test]
    fn a_progress_value_is_blank_until_the_total_is_known() {
        assert_eq!(progress_value(3, 10), "3/10");
        assert_eq!(progress_value(0, 0), "");
        assert_eq!(progress_value(5, 0), "");
    }

    #[test]
    fn the_migration_tone_follows_its_state() {
        assert!(!MigrationState::Idle.is_visible());
        assert!(MigrationState::Error.is_visible());
        assert!(MigrationState::Running.is_active());
        assert!(!MigrationState::Cancelling.is_active());
        assert!(MigrationState::Error.warns());
        assert!(!MigrationState::Running.warns());
    }

    #[test]
    fn the_backup_segment_opens_only_when_it_has_failed() {
        assert!(!ProfileBackupState::Idle.is_visible());
        assert!(ProfileBackupState::Retryable.is_visible());
        assert!(ProfileBackupState::Running.is_active());
        assert!(!ProfileBackupState::Running.is_failed());
        assert!(ProfileBackupState::Retryable.is_failed());
        assert!(ProfileBackupState::Error.is_failed());
        assert_eq!(
            ProfileBackupState::Retryable.label_key(),
            Some("profile_backup.retryable_short")
        );
        // A running backup takes its label from the phase, not this table.
        assert_eq!(ProfileBackupState::Running.label_key(), None);
    }

    #[test]
    fn the_percent_and_import_labels_format_their_numbers() {
        assert_eq!(percent_value(None), None);
        assert_eq!(percent_value(Some(42.0)), Some("42%".to_owned()));
        let label = world_collection_import_label(3, 9);
        assert!(label.contains('3') && label.contains('9'), "{label}");
    }
}

