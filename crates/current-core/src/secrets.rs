//! API keys and secret headers, kept out of the database in `secrets.json`.

use std::{
    collections::BTreeMap,
    fmt, fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use serde::{Deserialize, Serialize};

use crate::error::{ApiError, ErrorCode};

/// A value that must not be printed. `Debug` never shows the content.
#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    /// Wraps a secret value.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The raw value. Only for building an outgoing request.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(hidden)")
    }
}

/// Everything secret about one provider.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderSecrets {
    /// The API key typed into the app.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<Secret>,
    /// Values of custom headers that carry credentials.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, Secret>,
}

impl ProviderSecrets {
    fn is_empty(&self) -> bool {
        self.api_key.is_none() && self.headers.is_empty()
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct SecretFile {
    version: u32,
    providers: BTreeMap<String, ProviderSecrets>,
}

/// Reads and writes `secrets.json`. The file is re-read on every access so the app
/// and the MCP server see each other's changes.
#[derive(Debug)]
pub struct SecretStore {
    path: PathBuf,
    lock: Mutex<()>,
}

impl SecretStore {
    /// A store backed by `secrets.json` in the data directory.
    pub fn new(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join("secrets.json"),
            lock: Mutex::new(()),
        }
    }

    fn guard(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read(&self) -> Result<SecretFile, ApiError> {
        match fs::read(&self.path) {
            // The parse error is dropped on purpose: it can quote part of the file.
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| {
                ApiError::new(
                    ErrorCode::Storage,
                    "The saved keys file (secrets.json) is damaged. Move it out of the data folder, then add your API keys again.",
                )
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(SecretFile::default()),
            Err(error) => Err(error.into()),
        }
    }

    /// Writes to a private temporary file, then renames, so a crash cannot leave a
    /// half-written file and the content is never readable by other users.
    fn write(&self, mut file: SecretFile) -> Result<(), ApiError> {
        file.version = 1;
        let bytes = serde_json::to_vec_pretty(&file)?;
        let temp = self
            .path
            .with_extension(format!("{}.tmp", uuid::Uuid::new_v4().simple()));
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let result = options.open(&temp).and_then(|mut handle| {
            handle.write_all(&bytes)?;
            handle.sync_all()?;
            drop(handle);
            fs::rename(&temp, &self.path)
        });
        if result.is_err() {
            // The original error is the useful one; a leftover temp file is harmless.
            let _ = fs::remove_file(&temp);
        }
        result.map_err(ApiError::from)
    }

    /// The secrets saved for a provider. Empty when there are none.
    pub fn get(&self, provider_id: &str) -> Result<ProviderSecrets, ApiError> {
        let _guard = self.guard();
        Ok(self
            .read()?
            .providers
            .remove(provider_id)
            .unwrap_or_default())
    }

    /// Secrets for every provider, keyed by provider id.
    pub fn all(&self) -> Result<BTreeMap<String, ProviderSecrets>, ApiError> {
        let _guard = self.guard();
        Ok(self.read()?.providers)
    }

    /// Replaces the secrets for a provider. Empty secrets remove the entry.
    pub fn set(&self, provider_id: &str, secrets: ProviderSecrets) -> Result<(), ApiError> {
        let _guard = self.guard();
        let mut file = self.read()?;
        if secrets.is_empty() {
            if file.providers.remove(provider_id).is_none() {
                return Ok(());
            }
        } else {
            file.providers.insert(provider_id.to_owned(), secrets);
        }
        self.write(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_key(key: &str) -> ProviderSecrets {
        ProviderSecrets {
            api_key: Some(Secret::new(key)),
            headers: BTreeMap::new(),
        }
    }

    #[test]
    fn stores_and_removes_keys() {
        let dir = tempfile::tempdir().unwrap();
        let store = SecretStore::new(dir.path());
        assert_eq!(store.get("a").unwrap(), ProviderSecrets::default());
        store.set("a", with_key("one")).unwrap();
        store.set("b", with_key("two")).unwrap();
        // A second store stands in for another process.
        let other = SecretStore::new(dir.path());
        assert_eq!(other.get("a").unwrap(), with_key("one"));
        other.set("a", ProviderSecrets::default()).unwrap();
        assert_eq!(store.get("a").unwrap(), ProviderSecrets::default());
        assert_eq!(store.get("b").unwrap(), with_key("two"));
    }

    #[cfg(unix)]
    #[test]
    fn file_is_private_to_the_user() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let store = SecretStore::new(dir.path());
        store.set("a", with_key("one")).unwrap();
        store.set("a", with_key("two")).unwrap();
        let mode = fs::metadata(dir.path().join("secrets.json"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn debug_and_damage_errors_hide_the_value() {
        let dir = tempfile::tempdir().unwrap();
        let shown = format!("{:?}", with_key("sk-very-secret"));
        assert!(!shown.contains("very"), "{shown}");
        fs::write(
            dir.path().join("secrets.json"),
            r#"{"providers":{"a":{"apiKey":["sk-very-secret"]}}}"#,
        )
        .unwrap();
        let error = SecretStore::new(dir.path()).get("a").unwrap_err();
        assert!(!format!("{error:?}").contains("very"));
    }
}
