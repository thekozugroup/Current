//! The bridge between Current's interface and its Rust core.
//!
//! TSX imports one module from `current-native`: `Current`, whose `request`
//! takes a route and a JSON body and resolves with a JSON answer. The routes
//! are `current-core`'s, listed in `docs/api.md`. `mcpServerPath` finds the MCP
//! server that ships with the app, and `in_flatpak` tells whether other programs
//! have to start it through Flatpak. Everything else native, such as the save
//! dialog, comes from Native Shell itself (`src/api/native.ts`).

use std::path::{Path, PathBuf};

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

    /// The path of the `current-mcp` program beside the app's own, or `null`
    /// when it did not come with this copy of the app.
    pub async fn mcp_server_path() -> Option<String> {
        let app = std::env::current_exe().ok()?;
        mcp_server_beside(&app).map(|path| path.to_string_lossy().into_owned())
    }

    /// Whether this is the app's Flatpak. The paths it sees are then those of
    /// its sandbox, where no other program can start `current-mcp`.
    pub async fn in_flatpak() -> bool {
        let id = std::env::var("FLATPAK_ID").ok();
        let info = std::fs::read_to_string("/.flatpak-info").ok();
        is_own_flatpak(id.as_deref(), info.as_deref())
    }
}

/// The app's id, as `nsh.json` has it.
const APP_ID: &str = "io.github.thekozugroup.Current";

/// Whether the variable `FLATPAK_ID` or the file `/.flatpak-info` names this
/// app. Another app's sandbox, such as an editor's whose terminal started
/// Current, does not count.
fn is_own_flatpak(id: Option<&str>, info: Option<&str>) -> bool {
    id == Some(APP_ID)
        || info.is_some_and(|text| {
            text.lines()
                .any(|line| line.trim().strip_prefix("name=") == Some(APP_ID))
        })
}

/// The `current-mcp` program in the folder of `app`, when there is one.
fn mcp_server_beside(app: &Path) -> Option<PathBuf> {
    let name = format!("current-mcp{}", std::env::consts::EXE_SUFFIX);
    let path = app.parent()?.join(name);
    path.is_file().then_some(path)
}

/// The error as JSON. Its message alone should it not serialize, which the
/// interface shows as it is.
fn to_json(error: &ApiError) -> String {
    serde_json::to_string(error).unwrap_or_else(|_| error.message.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_mcp_server_only_when_it_is_beside_the_app() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let app = folder.path().join("Current");
        assert_eq!(mcp_server_beside(&app), None);
        let server = folder
            .path()
            .join(format!("current-mcp{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(&server, "").expect("a file");
        assert_eq!(mcp_server_beside(&app), Some(server));
    }

    #[test]
    fn knows_its_own_flatpak_by_the_variable_or_the_file() {
        let own = "[Application]\nname=io.github.thekozugroup.Current\nruntime=runtime/org.gnome.Platform\n";
        let other = "[Application]\nname=org.example.Editor\n";
        assert!(!is_own_flatpak(None, None));
        assert!(is_own_flatpak(Some(APP_ID), None));
        assert!(is_own_flatpak(None, Some(own)));
        assert!(!is_own_flatpak(Some("org.example.Editor"), Some(other)));
    }
}
