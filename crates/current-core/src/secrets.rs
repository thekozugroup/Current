//! API keys and secret headers, kept out of the database in `secrets.json`.

use std::{
    collections::BTreeMap,
    fmt,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use serde::{Deserialize, Serialize};

use crate::{
    error::{ApiError, ErrorCode},
    trace::Trace,
    util::{FolderLock, private_file},
};

/// Shown in place of a stored secret value.
pub(crate) const HIDDEN: &str = "[hidden]";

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
/// and the MCP server see each other's changes, and a change holds the folder's lock from
/// reading to writing so they do not undo them.
#[derive(Debug)]
pub struct SecretStore {
    path: PathBuf,
    lock: Mutex<()>,
    trace: Trace,
}

impl SecretStore {
    /// A store backed by `secrets.json` in the data directory.
    pub fn new(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join("secrets.json"),
            lock: Mutex::new(()),
            trace: Trace::new(data_dir),
        }
    }

    fn folder(&self) -> &Path {
        self.path.parent().unwrap_or(Path::new("."))
    }

    /// Files that a crash left between writing and renaming. They hold keys.
    fn leftovers(&self) -> impl Iterator<Item = PathBuf> {
        let entries = fs::read_dir(self.folder()).into_iter().flatten().flatten();
        entries.map(|entry| entry.path()).filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with("secrets.") && name.ends_with(".tmp")
        })
    }

    /// Removes files with keys that a crash left behind. Waits for the folder's lock only
    /// when there are any.
    pub(crate) fn clean_up(&self) {
        if self.leftovers().next().is_none() {
            return;
        }
        match FolderLock::acquire(self.folder()) {
            Ok(lock) => self.remove_leftovers(&lock),
            Err(error) => self.trace.dropped("removing old copies of keys", &error),
        }
    }

    /// Whoever holds the lock is the only one writing, so any such file is a leftover.
    fn remove_leftovers(&self, lock: &FolderLock) {
        for path in self.leftovers().filter(|_| lock.holds()) {
            if let Err(error) = fs::remove_file(path) {
                let error = error.into();
                self.trace.dropped("removing old copies of keys", &error);
            }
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
        let new = private_file(&temp, File::options().write(true).create_new(true));
        let result = new.and_then(|mut handle| {
            handle.write_all(&bytes)?;
            handle.sync_all()?;
            drop(handle);
            fs::rename(&temp, &self.path)
        });
        if result.is_err() {
            // The original error is the useful one. The next change removes what is left.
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

    /// Changes the secrets of a provider. `work` gets the current ones and returns the new
    /// ones, then `commit` does what belongs together with the change. When `commit` fails,
    /// the old secrets come back. Empty secrets remove the entry.
    pub(crate) fn change<T>(
        &self,
        provider_id: &str,
        work: impl FnOnce(ProviderSecrets) -> Result<(ProviderSecrets, T), ApiError>,
        commit: impl FnOnce(&T) -> Result<(), ApiError>,
    ) -> Result<T, ApiError> {
        // Waiting for another program comes first, so readers in this one are not held up.
        let lock = FolderLock::acquire(self.folder())?;
        let _guard = self.guard();
        self.remove_leftovers(&lock);
        let before = self
            .read()?
            .providers
            .remove(provider_id)
            .unwrap_or_default();
        let (after, value) = work(before.clone())?;
        let changed = after != before;
        if changed {
            self.put(provider_id, after)?;
        }
        if let Err(error) = commit(&value) {
            // Keep the two files in step. The first error is the one to report.
            if changed && let Err(second) = self.put(provider_id, before) {
                self.trace.dropped("putting the old key back", &second);
            }
            return Err(error);
        }
        Ok(value)
    }

    fn put(&self, provider_id: &str, secrets: ProviderSecrets) -> Result<(), ApiError> {
        let mut file = self.read()?;
        if secrets.is_empty() {
            file.providers.remove(provider_id);
        } else {
            file.providers.insert(provider_id.to_owned(), secrets);
        }
        self.write(file)
    }

    /// Replaces the secrets for a provider. Empty secrets remove the entry.
    pub fn set(&self, provider_id: &str, secrets: ProviderSecrets) -> Result<(), ApiError> {
        self.change(provider_id, |_| Ok((secrets, ())), |()| Ok(()))
    }

    /// Removes the secrets of a provider. A damaged file is left as it is: nothing in it can
    /// be used any more.
    pub(crate) fn forget(&self, provider_id: &str) -> Result<(), ApiError> {
        if self.is_damaged()? {
            return Ok(());
        }
        self.set(provider_id, ProviderSecrets::default())
    }

    /// Whether the file is there but cannot be understood.
    pub(crate) fn is_damaged(&self) -> Result<bool, ApiError> {
        let _guard = self.guard();
        match fs::read(&self.path) {
            Ok(bytes) => Ok(serde_json::from_slice::<SecretFile>(&bytes).is_err()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error.into()),
        }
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

    #[test]
    fn stores_in_one_folder_do_not_undo_each_other() {
        // Each store stands in for a process: they share no memory, only the folder.
        let dir = tempfile::tempdir().unwrap();
        std::thread::scope(|scope| {
            for process in 0..4 {
                let path = dir.path();
                scope.spawn(move || {
                    let store = SecretStore::new(path);
                    for i in 0..25 {
                        store.set(&format!("{process}-{i}"), with_key("k")).unwrap();
                    }
                });
            }
        });
        assert_eq!(SecretStore::new(dir.path()).all().unwrap().len(), 100);
    }

    #[test]
    fn a_failed_commit_brings_the_old_secrets_back() {
        let dir = tempfile::tempdir().unwrap();
        let store = SecretStore::new(dir.path());
        store.set("a", with_key("one")).unwrap();
        let error = store.change(
            "a",
            |_| Ok((with_key("two"), ())),
            |()| Err(ApiError::internal("no")),
        );
        assert!(error.is_err());
        assert_eq!(store.get("a").unwrap(), with_key("one"));
    }

    #[test]
    fn keys_left_behind_by_a_crash_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("secrets.0123.tmp");
        let store = SecretStore::new(dir.path());
        fs::write(&old, "a key").unwrap();
        store.clean_up();
        assert!(!old.exists());
        fs::write(&old, "a key").unwrap();
        store.set("a", with_key("one")).unwrap();
        assert!(!old.exists());
        assert_eq!(store.get("a").unwrap(), with_key("one"));
    }

    #[test]
    fn a_failed_way_back_is_in_the_record_without_the_key() {
        let dir = tempfile::tempdir().unwrap();
        let store = SecretStore::new(dir.path());
        store.set("a", with_key("first-value")).unwrap();
        let result = store.change(
            "a",
            |_| Ok((with_key("second-value"), ())),
            |()| {
                fs::write(
                    dir.path().join("secrets.json"),
                    "{\"providers\": \"second-value",
                )
                .unwrap();
                Err(ApiError::internal("no"))
            },
        );
        assert_eq!(result.unwrap_err().message, "no");
        let text = fs::read_to_string(dir.path().join(crate::trace::FILE)).unwrap();
        assert!(text.contains("putting the old key back: "), "{text}");
        assert!(
            text.contains("damaged") && !text.contains("value"),
            "{text}"
        );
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
        // Only the lock file besides it, no leftovers.
        let mut names: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        names.sort();
        assert_eq!(names, ["current.lock", "secrets.json"]);
        assert_eq!(fs::read(dir.path().join("current.lock")).unwrap(), b"");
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
