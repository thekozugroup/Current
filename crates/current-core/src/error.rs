//! The error type every route and facade method returns.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::providers::{ProviderError, json::AskError};

/// Stable, machine-readable error categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// The request body failed validation. See `fields`.
    Invalid,
    /// The route or the record does not exist.
    NotFound,
    /// The record is in a state that does not allow the operation.
    Conflict,
    /// The model endpoint returned an error or could not be reached.
    Provider,
    /// Another program holds the data folder. Trying again later helps.
    Busy,
    /// The run could take more model calls than the caller allows.
    OverLimit,
    /// Reading or writing local data failed.
    Storage,
    /// Anything else. A bug in Current rather than a user error.
    Internal,
}

/// What exactly went wrong, where a program does something about it. The sentences beside it
/// are for people and may be reworded at any time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ErrorReason {
    /// The data was saved by a newer version of Current. Nothing was changed.
    NewerData,
    /// There is no room left where the data is.
    DiskFull,
    /// Another program was writing to the database for too long.
    DatabaseBusy,
    /// A text that looks like a key is in a place that is not kept secret.
    LooksLikeKey,
    /// The base URL has a user name, a password, parameters or a fragment.
    PartsInUrl,
    /// A stored key or header value would go to another host, or to the same one without
    /// encryption. See `host` of the error.
    StoredKeyNewHost,
    /// The endpoint rejected the key.
    KeyRejected,
    /// The endpoint did not reply in time.
    Timeout,
    /// No request can work with the address, the model or another setting of the endpoint, or
    /// nothing answers at the address.
    EndpointSetup,
    /// Current could not use its own data, or something went wrong inside it. The endpoint has
    /// nothing to do with it.
    Internal,
    /// The run lost its process, or looked like it to another one.
    Interrupted,
    /// The simulation has another revision than the one the request was made for.
    RevisionChanged,
    /// The simulation is running.
    AlreadyRunning,
    /// The simulation has run to completion.
    AlreadyCompleted,
}

/// What was saved for one host and is kept from another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum HeldBack {
    /// The key.
    Key,
    /// Values of secret headers.
    Headers,
    /// The key and values of secret headers.
    Both,
}

impl ErrorReason {
    /// Reads the word that stands for it in the API and in the database.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        serde_json::from_value(text.into()).ok()
    }
}

/// A validation problem tied to one input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FieldError {
    /// Path of the input in the request, for example `config.outcomes[0].options`.
    pub field: String,
    /// What is wrong and how to fix it.
    pub message: String,
    /// For code to branch on, where `message` alone is not enough. Null for most problems.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub reason: Option<ErrorReason>,
}

/// An error that can be shown to a person as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("{message}")]
pub struct ApiError {
    /// Category for code to branch on.
    pub code: ErrorCode,
    /// Sentence for a person to read, in Current's words only. Complete on its own.
    pub message: String,
    /// What exactly went wrong, for code to branch on. For `invalid`, the first reason that
    /// a field gives. Null when `code` says it all.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub reason: Option<ErrorReason>,
    /// With `stored_key_new_host`, the host that would get what is saved, with its port if it has
    /// one, and with `http://` before it when nothing sent there is encrypted. Send it back as
    /// `sendKeyTo` to allow that. Null otherwise.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub host: Option<String>,
    /// With `host`, what `sendKeyTo` would send there. Null otherwise.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub held_back: Option<HeldBack>,
    /// Field-level problems. Empty unless `code` is `invalid`.
    #[serde(default)]
    pub fields: Vec<FieldError>,
    /// What the model endpoint said, in its own words, up to 300 characters. Null when it
    /// said nothing. Show it as a quote: anyone who runs an endpoint decides what is in it.
    #[serde(default)]
    pub remote_text: Option<String>,
    /// What the system reported, for the record in the data folder. Not for the person who
    /// reads `message`, so it is not sent.
    #[serde(skip)]
    #[ts(skip)]
    pub detail: Option<Box<str>>,
}

/// Why something went wrong: Current's words, and the endpoint's own apart from them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Failure {
    pub message: String,
    pub remote: Option<String>,
    pub reason: Option<ErrorReason>,
}

impl Failure {
    /// Puts a sentence in front, to say what the failure led to.
    pub(crate) fn after(self, sentence: &str) -> Self {
        Self {
            message: format!("{sentence} {}", self.message).trim().to_owned(),
            ..self
        }
    }
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self {
            message,
            ..Self::default()
        }
    }
}

impl From<&AskError> for Failure {
    fn from(error: &AskError) -> Self {
        Self {
            message: error.to_string(),
            remote: match error {
                AskError::Provider(error) => error.remote_text(),
                AskError::Unusable { .. } => None,
            },
            reason: match error {
                AskError::Provider(error) => error.reason(),
                AskError::Unusable { .. } => None,
            },
        }
    }
}

impl From<ApiError> for Failure {
    fn from(error: ApiError) -> Self {
        Self {
            message: error.message,
            remote: error.remote_text,
            // A failure has no code, which says this in an error.
            reason: error.reason.or(match error.code {
                ErrorCode::Storage | ErrorCode::Internal => Some(ErrorReason::Internal),
                _ => None,
            }),
        }
    }
}

impl ApiError {
    /// Builds an error without field details.
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            reason: None,
            host: None,
            held_back: None,
            fields: Vec::new(),
            remote_text: None,
            detail: None,
        }
    }

    /// The error for a database that somebody else is writing to.
    pub(crate) fn busy() -> Self {
        Self::new(
            ErrorCode::Busy,
            "Another program is using Current’s data. Try again in a moment.",
        )
        .because(ErrorReason::DatabaseBusy)
    }

    /// Adds what the system reported.
    pub(crate) fn with_detail(mut self, detail: impl std::fmt::Display) -> Self {
        self.detail = Some(detail.to_string().into());
        self
    }

    /// Adds what exactly went wrong.
    pub(crate) fn because(mut self, reason: impl Into<Option<ErrorReason>>) -> Self {
        self.reason = reason.into();
        self
    }

    /// A record that does not exist, such as `not_found("simulation")`.
    pub fn not_found(what: &str) -> Self {
        Self::new(
            ErrorCode::NotFound,
            format!("This {what} no longer exists. Choose another one."),
        )
    }

    /// An operation the current state does not allow.
    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Conflict, message)
    }

    /// A validation error built from field problems. The first one becomes the message.
    pub fn invalid(fields: Vec<FieldError>) -> Self {
        let message = match fields.as_slice() {
            [] => "The request is not valid.".to_owned(),
            [only] => only.message.clone(),
            [first, rest @ ..] => format!(
                "{} {} more {} attention.",
                first.message,
                rest.len(),
                if rest.len() == 1 {
                    "field needs"
                } else {
                    "fields need"
                }
            ),
        };
        Self {
            reason: fields.iter().find_map(|field| field.reason),
            fields,
            ..Self::new(ErrorCode::Invalid, message)
        }
    }

    /// A validation error for one field.
    pub fn invalid_field(field: &str, message: impl Into<String>) -> Self {
        Self::invalid(vec![FieldError {
            field: field.to_owned(),
            message: message.into(),
            reason: None,
        }])
    }

    /// An unexpected internal failure.
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, message)
    }
}

/// A stored value that Current does not understand, by its column. The value itself is not
/// repeated: it can be anything.
#[derive(Debug, thiserror::Error)]
#[error("the column “{0}” cannot be read")]
pub(crate) struct Unreadable(pub String);

/// `detail` must not quote the data: it can hold anything.
fn damaged(detail: impl std::fmt::Display) -> ApiError {
    ApiError::new(
        ErrorCode::Storage,
        "Some saved data is damaged and cannot be read. If you have a backup of the data folder, restore it.",
    )
    .with_detail(detail)
}

fn disk_full() -> ApiError {
    ApiError::new(
        ErrorCode::Storage,
        "The disk is full, so Current could not save. Free some space, then try again.",
    )
    .because(ErrorReason::DiskFull)
}

impl From<rusqlite::Error> for ApiError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked) => {
                return Self::busy();
            }
            Some(rusqlite::ErrorCode::DiskFull) => return disk_full(),
            Some(rusqlite::ErrorCode::DatabaseCorrupt) => return damaged(error),
            _ => {}
        }
        if let rusqlite::Error::FromSqlConversionFailure(_, _, source) = &error
            && let Some(unreadable) = source.downcast_ref::<Unreadable>()
        {
            return damaged(unreadable);
        }
        Self::new(
            ErrorCode::Storage,
            "Current could not read or save its data. Restart Current, then try again.",
        )
        .with_detail(error)
    }
}

impl From<std::io::Error> for ApiError {
    fn from(error: std::io::Error) -> Self {
        use std::io::ErrorKind;
        if matches!(
            error.kind(),
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded
        ) {
            return disk_full();
        }
        Self::new(
            ErrorCode::Storage,
            "Current could not use its data folder. Check that you can open it and save files there, then try again.",
        )
        .with_detail(error)
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(error: serde_json::Error) -> Self {
        // The full text can quote the data.
        let (kind, column) = (error.classify(), error.column());
        Self {
            code: ErrorCode::Internal,
            ..damaged(format!("{kind:?} error in JSON at column {column}"))
        }
    }
}

impl From<ProviderError> for ApiError {
    fn from(error: ProviderError) -> Self {
        Self {
            remote_text: error.remote_text(),
            reason: error.reason(),
            detail: error.detail().map(Into::into),
            ..Self::new(ErrorCode::Provider, error.to_string())
        }
    }
}

impl From<AskError> for ApiError {
    fn from(error: AskError) -> Self {
        let failure = Failure::from(&error);
        Self {
            remote_text: failure.remote,
            reason: failure.reason,
            detail: error.detail().map(Into::into),
            ..Self::new(ErrorCode::Provider, failure.message)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reason_is_stored_and_sent_as_the_same_word() {
        let all = [
            ErrorReason::NewerData,
            ErrorReason::DiskFull,
            ErrorReason::DatabaseBusy,
            ErrorReason::LooksLikeKey,
            ErrorReason::PartsInUrl,
            ErrorReason::StoredKeyNewHost,
            ErrorReason::KeyRejected,
            ErrorReason::Timeout,
            ErrorReason::EndpointSetup,
            ErrorReason::Internal,
            ErrorReason::Interrupted,
            ErrorReason::RevisionChanged,
            ErrorReason::AlreadyRunning,
            ErrorReason::AlreadyCompleted,
        ];
        for reason in all {
            let word = serde_json::to_value(reason).unwrap();
            assert_eq!(ErrorReason::parse(word.as_str().unwrap()), Some(reason));
        }
        assert_eq!(ErrorReason::parse("something else"), None);
    }

    /// People get what happened and what to do. What the system said is kept apart.
    #[test]
    fn what_the_system_reports_is_not_in_the_sentence() {
        let folder = ApiError::from(std::io::Error::other("os error 5"));
        let database = rusqlite::Connection::open_in_memory().unwrap();
        let database = ApiError::from(database.execute("SELECT nothing", []).unwrap_err());
        let json = serde_json::from_str::<u8>("\"a secret\"").unwrap_err();
        let json = ApiError::from(json);
        for (error, said) in [
            (&folder, "os error 5"),
            (&database, "nothing"),
            (&json, "Data error"),
        ] {
            assert!(error.detail.as_ref().unwrap().contains(said), "{error:?}");
            assert!(!error.message.contains(said), "{error}");
            assert!(!serde_json::to_string(error).unwrap().contains(said));
        }
        assert!(!format!("{json:?}").contains("a secret"));
    }

    #[test]
    fn a_full_disk_is_named_with_what_to_do() {
        let folder = ApiError::from(std::io::Error::from(std::io::ErrorKind::StorageFull));
        let database = rusqlite::Connection::open_in_memory().unwrap();
        database
            .execute_batch("PRAGMA max_page_count = 2; CREATE TABLE t (a);")
            .unwrap();
        let full = database
            .execute("INSERT INTO t VALUES (zeroblob(100000))", [])
            .unwrap_err();
        for error in [folder, ApiError::from(full)] {
            assert_eq!(error.code, ErrorCode::Storage);
            assert_eq!(error.reason, Some(ErrorReason::DiskFull));
            assert!(error.message.contains("Free some space"), "{error}");
        }
    }
}
