//! The bridge between Current's interface and its Rust core.
//!
//! TSX imports one module from `current-native`: `Current`, whose `request`
//! takes a route and a JSON body and resolves with a JSON answer. The routes
//! are `current-core`'s, listed in `docs/api.md`.

use current_core::ApiError;
use nsh_core::prelude::*;

/// What the crate exports to TSX, imported from `current-native`.
#[native_module("current-native")]
fn native(registry: &mut Registry) {
    registry.module::<Current>();
}

/// The core of the app, reached by route.
#[module]
pub struct Current;

#[module]
impl Current {
    /// Answers `route` for the JSON `body` with JSON. Rejects with
    /// `{ "code", "message", "fields" }` as JSON.
    pub async fn request(route: String, body: String) -> Result<String, String> {
        current_core::dispatch(&route, &body)
            .await
            .map_err(|error| to_json(&error))
    }
}

/// The error as JSON. Its message alone should it not serialize, which the
/// interface shows as it is.
fn to_json(error: &ApiError) -> String {
    serde_json::to_string(error).unwrap_or_else(|_| error.message.clone())
}
