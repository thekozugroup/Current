//! How values are written to a column and read back. What cannot be read is an error that names
//! the column, never a guess.

use rusqlite::{Connection, Params, Row};
use serde::{Serialize, de::DeserializeOwned};

use crate::error::{ApiError, Unreadable};

pub(super) fn json<T: Serialize>(value: &T) -> Result<String, ApiError> {
    Ok(serde_json::to_string(value)?)
}

/// The bare text of an enum that serialises to a string.
pub(super) fn word<T: Serialize>(value: &T) -> Result<String, ApiError> {
    Ok(json(value)?.trim_matches('"').to_owned())
}

/// Every row that a query finds.
pub(super) fn all<T, R: FromIterator<T>>(
    c: &Connection,
    query: &str,
    values: impl Params,
    read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
) -> Result<R, ApiError> {
    Ok(c.prepare_cached(query)?
        .query_map(values, read)?
        .collect::<Result<_, _>>()?)
}

pub(super) fn from_json<T: DeserializeOwned>(row: &Row<'_>, column: &str) -> rusqlite::Result<T> {
    let text: String = row.get(column)?;
    serde_json::from_str(&text).map_err(|_| unreadable(column))
}

pub(super) fn from_word<T: DeserializeOwned>(row: &Row<'_>, column: &str) -> rusqlite::Result<T> {
    let text: String = row.get(column)?;
    serde_json::from_value(serde_json::Value::String(text)).map_err(|_| unreadable(column))
}

/// Reads a word with the `parse` of its type.
pub(super) fn parsed<T>(
    row: &Row<'_>,
    column: &str,
    parse: impl FnOnce(&str) -> Option<T>,
) -> rusqlite::Result<T> {
    let text: String = row.get(column)?;
    parse(&text).ok_or_else(|| unreadable(column))
}

/// The error for a stored value that Current does not understand. It names the column only:
/// the value can be anything.
pub(super) fn unreadable(column: &str) -> rusqlite::Error {
    let source = Unreadable(column.to_owned());
    rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(source))
}
