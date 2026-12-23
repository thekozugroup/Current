//! The error type every route and facade method returns.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::providers::ProviderError;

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
    /// Reading or writing local data failed.
    Storage,
    /// Anything else. A bug in Current rather than a user error.
    Internal,
}

/// A validation problem tied to one input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FieldError {
    /// Path of the input in the request, for example `config.outcomes[0].options`.
    pub field: String,
    /// What is wrong and how to fix it.
    pub message: String,
}

/// An error that can be shown to a person as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("{message}")]
pub struct ApiError {
    /// Category for code to branch on.
    pub code: ErrorCode,
    /// Sentence for a person to read.
    pub message: String,
    /// Field-level problems. Empty unless `code` is `invalid`.
    #[serde(default)]
    pub fields: Vec<FieldError>,
}

impl ApiError {
    /// Builds an error without field details.
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            fields: Vec::new(),
        }
    }

    /// A record that does not exist, such as `not_found("simulation")`.
    pub fn not_found(what: &str) -> Self {
        Self::new(
            ErrorCode::NotFound,
            format!("This {what} no longer exists. It may have been deleted."),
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
            code: ErrorCode::Invalid,
            message,
            fields,
        }
    }

    /// A validation error for one field.
    pub fn invalid_field(field: &str, message: impl Into<String>) -> Self {
        Self::invalid(vec![FieldError {
            field: field.to_owned(),
            message: message.into(),
        }])
    }

    /// An unexpected internal failure.
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, message)
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(error: rusqlite::Error) -> Self {
        Self::new(
            ErrorCode::Storage,
            format!("Current could not read or write its database: {error}."),
        )
    }
}

impl From<std::io::Error> for ApiError {
    fn from(error: std::io::Error) -> Self {
        Self::new(
            ErrorCode::Storage,
            format!("Current could not read or write its data folder: {error}."),
        )
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(error: serde_json::Error) -> Self {
        Self::internal(format!("Stored data could not be read: {error}."))
    }
}

impl From<ProviderError> for ApiError {
    fn from(error: ProviderError) -> Self {
        Self::new(ErrorCode::Provider, error.to_string())
    }
}
