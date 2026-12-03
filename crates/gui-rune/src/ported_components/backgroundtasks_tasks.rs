//! The migration, backup and import segments' states, split from
//! [`crate::ported_components::backgroundtasks`] so each file stays well under
//! the size cap.

/// The data-directory migration's states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationState {
    Idle,
    Running,
    Cancelling,
    Error,
}

impl MigrationState {
    /// `running`, `cancelling` and `error` show; `idle` and success do not.
    #[must_use]
    pub fn is_visible(self) -> bool {
        matches!(self, Self::Running | Self::Cancelling | Self::Error)
    }

    /// Only a running migration draws as active.
    #[must_use]
    pub fn is_active(self) -> bool {
        self == Self::Running
    }

    /// Only an error warns.
    #[must_use]
    pub fn warns(self) -> bool {
        self == Self::Error
    }
}

/// `DataDirMigrationSegment`'s label: the error short label, otherwise the
/// phase's own key.
#[must_use]
pub fn migration_label(state: MigrationState, phase_key: &str) -> &str {
    if state == MigrationState::Error {
        crate::i18n::label("data_dir_migration.error_short")
    } else {
        crate::i18n::label(phase_key)
    }
}

/// The percentage a segment shows, if it has one.
#[must_use]
pub fn percent_value(percent: Option<f64>) -> Option<String> {
    percent.map(|percent| format!("{percent}%"))
}

/// The profile-backup states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileBackupState {
    Idle,
    Running,
    Retryable,
    Error,
}

impl ProfileBackupState {
    /// Everything but `idle` shows.
    #[must_use]
    pub fn is_visible(self) -> bool {
        self != Self::Idle
    }

    /// Only a running backup draws as active.
    #[must_use]
    pub fn is_active(self) -> bool {
        self == Self::Running
    }

    /// A retryable or hard error warns, and is the only case that responds to a
    /// click by opening the backup panel.
    #[must_use]
    pub fn is_failed(self) -> bool {
        matches!(self, Self::Retryable | Self::Error)
    }

    /// The label key: the phase while running, then the retry or error short
    /// label.
    #[must_use]
    pub fn label_key(self) -> Option<&'static str> {
        match self {
            Self::Running => None,
            Self::Retryable => Some("profile_backup.retryable_short"),
            Self::Error => Some("profile_backup.error_short"),
            Self::Idle => None,
        }
    }
}

/// The world-collection import's label with its counts filled in.
#[must_use]
pub fn world_collection_import_label(progress: i64, total: i64) -> String {
    crate::i18n::translate("status_bar.world_collection_importing").map_or_else(
        || crate::i18n::label("status_bar.world_collection_importing").to_owned(),
        |template| {
            template
                .replace("{progress}", &progress.to_string())
                .replace("{total}", &total.to_string())
        },
    )
}

