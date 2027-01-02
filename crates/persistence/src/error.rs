use vrcx_0_store_fjall::StoreError;

pub use vrcx_0_contracts::SqliteErrorCategory;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Database error: {0}")]
    Database(String),

    #[error("Database error: {message}")]
    Sqlite {
        message: String,
        category: Option<SqliteErrorCategory>,
    },

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Invalid data: {0}")]
    InvalidData(String),

    #[error("{0}")]
    Custom(String),
}

impl vrcx_0_contracts::ApplicationErrorSource for Error {
    fn into_application_error(self) -> vrcx_0_contracts::ApplicationErrorPayload {
        use vrcx_0_contracts::ApplicationErrorPayload;

        match self {
            Self::Database(message) => ApplicationErrorPayload::Database(message),
            Self::Sqlite { message, category } => {
                ApplicationErrorPayload::Sqlite { message, category }
            }
            Self::Io(error) => ApplicationErrorPayload::Io(error),
            Self::Json(error) => ApplicationErrorPayload::Json(error),
            Self::InvalidData(message) => ApplicationErrorPayload::PersistenceInvalidData(message),
            Self::Custom(message) => ApplicationErrorPayload::Custom(message),
        }
    }
}

impl From<StoreError> for Error {
    fn from(error: StoreError) -> Self {
        Self::store(error)
    }
}

impl Error {
    pub(crate) fn store(error: StoreError) -> Self {
        match error {
            StoreError::Io(io) => {
                let category = store_io_category(&io);
                if let Some(category) = category {
                    Self::Sqlite {
                        message: io.to_string(),
                        category: Some(category),
                    }
                } else {
                    Self::Io(io)
                }
            }
            StoreError::Json(json) => Self::Json(json),
            StoreError::InvalidData(msg) | StoreError::InvalidKey(msg) => Self::InvalidData(msg),
            StoreError::Binary(err) => Self::Database(err.to_string()),
            StoreError::NotUtf8 { key } => Self::InvalidData(format!(
                "stored value or key for {key:?} is not valid UTF-8"
            )),
            StoreError::Archive(msg) => Self::Database(format!("archive error: {msg}")),
            StoreError::Sqlite(msg) => Self::Sqlite {
                category: classify_sqlite_message(&msg),
                message: msg,
            },
            StoreError::Fjall(err) => {
                let msg = err.to_string();
                let category = classify_io_message(&msg);
                Self::database_message(msg, category)
            }
        }
    }

    pub(crate) fn database_with_context(context: String, error: Self) -> Self {
        let category = error.sqlite_category();
        Self::database_message(format!("{context}: {error}"), category)
    }

    pub(crate) fn database_message(message: String, category: Option<SqliteErrorCategory>) -> Self {
        match category {
            Some(category) => Self::Sqlite {
                message,
                category: Some(category),
            },
            None => Self::Database(message),
        }
    }

    pub fn sqlite_category(&self) -> Option<SqliteErrorCategory> {
        match self {
            Self::Sqlite { category, .. } => *category,
            _ => None,
        }
    }
}

fn store_io_category(error: &std::io::Error) -> Option<SqliteErrorCategory> {
    match error.kind() {
        std::io::ErrorKind::StorageFull => Some(SqliteErrorCategory::DiskFull),
        std::io::ErrorKind::PermissionDenied => Some(SqliteErrorCategory::Locked),
        _ => classify_io_message(&error.to_string()),
    }
}

fn classify_io_message(message: &str) -> Option<SqliteErrorCategory> {
    let lower = message.to_ascii_lowercase();
    if lower.contains("no space left") || lower.contains("disk full") {
        Some(SqliteErrorCategory::DiskFull)
    } else if lower.contains("corrupt") || lower.contains("malformed") {
        Some(SqliteErrorCategory::Malformed)
    } else if lower.contains("locked") || lower.contains("busy") {
        Some(SqliteErrorCategory::Locked)
    } else {
        None
    }
}

fn classify_sqlite_message(message: &str) -> Option<SqliteErrorCategory> {
    let lower = message.to_ascii_lowercase();
    if lower.contains("malformed") || lower.contains("corrupt") || lower.contains("not a database")
    {
        Some(SqliteErrorCategory::Malformed)
    } else if lower.contains("disk is full") || lower.contains("no space left") {
        Some(SqliteErrorCategory::DiskFull)
    } else if lower.contains("locked") || lower.contains("busy") || lower.contains("readonly") {
        Some(SqliteErrorCategory::Locked)
    } else if lower.contains("disk i/o error") || lower.contains("i/o error") {
        Some(SqliteErrorCategory::IoError)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_store_io_and_sqlite_messages() {
        assert_eq!(
            Error::store(StoreError::Sqlite(
                "database disk image is malformed".into()
            ))
            .sqlite_category(),
            Some(SqliteErrorCategory::Malformed)
        );
        assert_eq!(
            Error::store(StoreError::Sqlite("database or disk is full".into())).sqlite_category(),
            Some(SqliteErrorCategory::DiskFull)
        );
        assert_eq!(
            Error::store(StoreError::Sqlite("database is locked".into())).sqlite_category(),
            Some(SqliteErrorCategory::Locked)
        );
        assert_eq!(
            Error::store(StoreError::Sqlite("disk I/O error".into())).sqlite_category(),
            Some(SqliteErrorCategory::IoError)
        );
        assert_eq!(
            Error::store(StoreError::Io(std::io::Error::new(
                std::io::ErrorKind::StorageFull,
                "full"
            )))
            .sqlite_category(),
            Some(SqliteErrorCategory::DiskFull)
        );
    }

    #[test]
    fn preserves_category_when_adding_context() {
        let error = Error::database_with_context(
            "write screenshot index row".into(),
            Error::store(StoreError::Sqlite("database or disk is full".into())),
        );
        assert!(matches!(
            &error,
            Error::Sqlite {
                category: Some(SqliteErrorCategory::DiskFull),
                ..
            }
        ));
        assert!(error
            .to_string()
            .starts_with("Database error: write screenshot index row:"));
    }

    #[test]
    fn preserves_category_through_database_context() {
        let error = Error::database_with_context(
            "Migration 1 failed".into(),
            Error::store(StoreError::Sqlite("file is not a database".into())),
        );
        assert!(matches!(
            error,
            Error::Sqlite {
                category: Some(SqliteErrorCategory::Malformed),
                ..
            }
        ));
        assert!(error
            .to_string()
            .starts_with("Database error: Migration 1 failed:"));
    }
}
