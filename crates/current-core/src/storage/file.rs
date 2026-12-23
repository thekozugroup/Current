//! The database file: opening it, keeping it and its copies private, and what to say when it
//! is damaged.

use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

use rusqlite::Connection;

use super::{migrations, space};
use crate::error::{ApiError, ErrorCode};

/// How long to wait for another process that is writing.
pub(super) const BUSY: Duration = Duration::from_secs(10);

/// The two connections of a [`Store`](super::Store).
pub(super) struct Opened {
    pub reader: Connection,
    pub writer: Connection,
}

/// Opens the database in a folder, which it makes if needed, and brings it up to date.
pub(super) fn open(data_dir: &Path) -> Result<Opened, ApiError> {
    make_folder(data_dir)?;
    let path = data_dir.join("current.db");
    make_private(data_dir, &path);
    let mut writer = connect(&path).map_err(|error| {
        if matches!(
            error.sqlite_error_code(),
            Some(rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt)
        ) {
            damaged(data_dir, &path)
        } else {
            error.into()
        }
    })?;
    migrations::migrate(&mut writer, Some(&path))?;
    let reader = connect(&path)?;
    reader.pragma_update(None, "query_only", true)?;
    Ok(Opened { reader, writer })
}

/// Only a folder of our own is made private. One that was there before may be shared on
/// purpose.
fn make_folder(data_dir: &Path) -> std::io::Result<()> {
    let created = !data_dir.exists();
    fs::create_dir_all(data_dir)?;
    #[cfg(not(unix))]
    let _ = created;
    #[cfg(unix)]
    if created {
        use std::os::unix::fs::PermissionsExt;
        // Best effort: some file systems have no permissions.
        let _ = fs::set_permissions(data_dir, fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

/// Opens the database.
fn connect(path: &Path) -> rusqlite::Result<Connection> {
    let connection = Connection::open(path)?;
    connection.busy_timeout(BUSY)?;
    // Has to come before the log. Counts for a new file, and for an old one when it is written
    // anew.
    connection.pragma_update(None, "auto_vacuum", space::INCREMENTAL)?;
    // SQLite does not wait here when two processes switch the same new file to WAL, but
    // reports it as busy at once.
    let started = Instant::now();
    while let Err(error) = connection.pragma_update(None, "journal_mode", "WAL") {
        let busy = matches!(
            error.sqlite_error_code(),
            Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked)
        );
        if !busy || started.elapsed() > BUSY {
            return Err(error);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    connection.pragma_update(None, "synchronous", "NORMAL")?;
    connection.pragma_update(None, "foreign_keys", true)?;
    Ok(connection)
}

/// The error for a database that cannot be read, with what to do about it.
fn damaged(data_dir: &Path, path: &Path) -> ApiError {
    let way_out = match backups(data_dir).last() {
        Some(backup) => format!(
            "To go back to the last backup, rename {backup} to current.db. To start fresh, open Current without it."
        ),
        None => "Current then starts with an empty one.".to_owned(),
    };
    ApiError::new(
        ErrorCode::Storage,
        format!(
            "The database {} is damaged or is not a database. Close Current and move the file to another folder. {way_out}",
            path.display()
        ),
    )
}

/// Lets only the user read the database, which holds questions and background texts, its
/// log and its copies. The folder may be shared on purpose, so it stays as it is.
#[cfg(unix)]
fn make_private(data_dir: &Path, database: &Path) {
    use crate::util::private_file;
    use std::os::unix::fs::PermissionsExt;
    // Best effort, like for the folder. What SQLite cannot open it reports itself. Its log
    // gets the permissions of the database.
    let _ = private_file(database, fs::File::options().append(true).create(true));
    let log = ["current.db", "current.db-wal", "current.db-shm"].map(str::to_owned);
    for name in log.into_iter().chain(backups(data_dir)) {
        let _ = fs::set_permissions(data_dir.join(name), fs::Permissions::from_mode(0o600));
    }
}

#[cfg(not(unix))]
fn make_private(_: &Path, _: &Path) {}

/// Names of everything in the data folder.
pub(super) fn files(data_dir: &Path) -> Vec<String> {
    let entries = fs::read_dir(data_dir).into_iter().flatten().flatten();
    entries
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}

/// Names of the copies that upgrades made, oldest first.
pub(super) fn backups(data_dir: &Path) -> Vec<String> {
    let mut names = files(data_dir);
    names.retain(|name| migrations::is_backup(name));
    // By number: 10 comes after 9.
    names.sort_by_key(|name| (name.len(), name.clone()));
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Store;
    #[cfg(unix)]
    use crate::storage::{TEST_SPACE, migrations::tests::database_of_version};
    #[cfg(unix)]
    use std::collections::BTreeMap;

    #[test]
    fn a_damaged_database_comes_with_a_way_out() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("current.db");
        fs::write(
            &path,
            "This is not a database, whatever its name says.".repeat(50),
        )
        .unwrap();
        let error = Store::open(dir.path()).unwrap_err();
        assert_eq!(error.code, ErrorCode::Storage);
        assert!(error.message.contains(&*path.to_string_lossy()), "{error}");
        assert!(error.message.contains("move the file"), "{error}");
        fs::write(dir.path().join("current.backup-v2.db"), "").unwrap();
        let error = Store::open(dir.path()).unwrap_err();
        assert!(
            error.message.contains("rename current.backup-v2.db"),
            "{error}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn only_a_folder_of_our_own_is_made_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let shared = dir.path().join("shared");
        fs::create_dir(&shared).unwrap();
        fs::set_permissions(&shared, fs::Permissions::from_mode(0o775)).unwrap();
        Store::open(&shared).unwrap();
        assert_eq!(mode(&shared), 0o775);
        let own = dir.path().join("own");
        Store::open(&own).unwrap();
        assert_eq!(mode(&own), 0o700);
    }

    /// Questions and background texts are for the user only, whoever can open the folder.
    #[cfg(unix)]
    #[test]
    fn the_files_of_the_database_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let shared = fs::Permissions::from_mode(0o755);
        fs::set_permissions(dir.path(), shared).unwrap();
        let modes = || -> BTreeMap<String, u32> {
            (fs::read_dir(dir.path()).unwrap().flatten())
                .map(|entry| {
                    let mode = entry.metadata().unwrap().permissions().mode() & 0o777;
                    (entry.file_name().to_string_lossy().into_owned(), mode)
                })
                .filter(|(name, _)| name.contains(".db"))
                .collect()
        };
        {
            let store = Store::open(dir.path()).unwrap();
            store.insert_space(&TEST_SPACE).unwrap();
            let modes = modes();
            assert_eq!(modes.len(), 3, "{modes:?}");
            assert!(modes.values().all(|mode| *mode == 0o600), "{modes:?}");
        }
        // Files of earlier versions, readable by everyone.
        let dir_of_old = tempfile::tempdir().unwrap();
        let old = |name: &str| dir_of_old.path().join(name);
        database_of_version(&old("current.db"), 2);
        fs::write(old("current.backup-v1.db"), "").unwrap();
        let names = ["current.db", "current.backup-v1.db"];
        for name in names {
            fs::set_permissions(old(name), fs::Permissions::from_mode(0o644)).unwrap();
        }
        Store::open(dir_of_old.path()).unwrap();
        for name in names.into_iter().chain(["current.backup-v2.db"]) {
            let mode = fs::metadata(old(name)).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "{name}");
        }
    }
}
