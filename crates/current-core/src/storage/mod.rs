//! SQLite storage. The database is shared by the app and the MCP server, so every
//! write that belongs together is one transaction, and anything a run writes first
//! checks that the run still owns the simulation.
//!
//! Here is how the database is reached. What is in it has a file for each subject.

mod changes;
mod endpoints;
mod ends;
mod file;
mod migrations;
mod parts;
mod rows;
mod run_data;
mod runs;
mod samples;
mod simulations;
mod space;
mod spaces;
mod steps;
mod writer;

use std::{
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError, TryLockError, atomic::AtomicUsize},
    time::Duration,
};

use rusqlite::{Connection, Transaction, TransactionBehavior};

use self::ends::MissingEnds;
use crate::{
    error::{ApiError, ErrorCode},
    trace::Trace,
    util::off_worker,
};

pub use migrations::NEWER_DATA;
pub use runs::INTERRUPTED;
pub use simulations::SimulationPageRequest;
#[cfg(test)]
pub(crate) use spaces::TEST_SPACE;
pub(crate) use {
    run_data::RunData,
    runs::RunStart,
    samples::ImportMeta,
    simulations::{NewSimulation, same_revision},
    spaces::NewSpace,
    steps::StepRecord,
    writer::{Admission, Pulse, Writer},
};

/// Whether work on the database may wait for somebody else who is writing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wait {
    /// Leave it for another time.
    Never,
    /// Up to 10 seconds, like any write.
    ForTurn,
}

/// Handle to `current.db`.
///
/// Reads and writes have a connection each. A write can wait up to 10 seconds for another
/// process, and the write-ahead log lets reads go on meanwhile. All access goes through
/// [`Store::read`] and [`Store::write`], which also keep the wait off the async workers.
#[derive(Debug)]
pub(crate) struct Store {
    reader: Mutex<Connection>,
    writer: Mutex<Connection>,
    ends: MissingEnds,
    /// For errors that nobody else gets to see.
    pub(crate) trace: Trace,
    /// How often a whole run was loaded, which takes longest of all.
    pub(crate) loads: AtomicUsize,
}

impl Store {
    pub(crate) fn open(data_dir: &Path) -> Result<Self, ApiError> {
        let file::Opened { reader, writer } = file::open(data_dir)?;
        let trace = Trace::new(data_dir);
        if let Err(error) = migrations::remove_unfinished_backups(data_dir) {
            trace.dropped("removing unfinished copies of the database", &error);
        }
        Ok(Self {
            reader: Mutex::new(reader),
            writer: Mutex::new(writer),
            ends: MissingEnds::default(),
            trace,
            loads: AtomicUsize::default(),
        })
    }

    /// Runs `work` on one consistent state of the database. Never waits for a write.
    fn read<T>(
        &self,
        work: impl FnOnce(&Connection) -> Result<T, ApiError>,
    ) -> Result<T, ApiError> {
        let done = off_worker(|| work(&*lock(&self.reader).transaction()?));
        self.trace.noted("reading the database", done)
    }

    /// Runs `work` in one write transaction. Waits for its turn, here and among processes.
    fn write<T>(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> Result<T, ApiError>,
    ) -> Result<T, ApiError> {
        let done = off_worker(|| transact(&mut lock(&self.writer), work));
        self.trace.noted("writing to the database", done)
    }

    /// Like [`Store::write`], for work that can as well be done later. `None` when somebody
    /// else is writing.
    fn write_if_free<T>(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> Result<T, ApiError>,
    ) -> Result<Option<T>, ApiError> {
        let done = off_worker(|| {
            let mut writer = match self.writer.try_lock() {
                Ok(writer) => writer,
                Err(TryLockError::Poisoned(writer)) => writer.into_inner(),
                Err(TryLockError::WouldBlock) => return Ok(None),
            };
            writer.busy_timeout(Duration::ZERO)?;
            let done = transact(&mut writer, work);
            writer.busy_timeout(file::BUSY)?;
            match done {
                Ok(value) => Ok(Some(value)),
                Err(error) if error.code == ErrorCode::Busy => Ok(None),
                Err(error) => Err(error),
            }
        });
        self.trace.noted("writing to the database", done)
    }

    /// Like [`Store::write`], or like [`Store::write_if_free`] when it may not wait.
    fn write_waiting<T>(
        &self,
        wait: Wait,
        work: impl FnOnce(&Transaction<'_>) -> Result<T, ApiError>,
    ) -> Result<Option<T>, ApiError> {
        match wait {
            Wait::Never => self.write_if_free(work),
            Wait::ForTurn => self.write(work).map(Some),
        }
    }
}

fn lock(connection: &Mutex<Connection>) -> MutexGuard<'_, Connection> {
    connection.lock().unwrap_or_else(PoisonError::into_inner)
}

fn transact<T>(
    connection: &mut Connection,
    work: impl FnOnce(&Transaction<'_>) -> Result<T, ApiError>,
) -> Result<T, ApiError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let value = work(&transaction)?;
    transaction.commit()?;
    Ok(value)
}

fn found(changed: usize, what: &str) -> Result<(), ApiError> {
    if changed == 0 {
        Err(ApiError::not_found(what))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorReason;

    #[test]
    fn a_database_in_use_is_busy_and_not_broken() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        lock(&store.writer)
            .busy_timeout(std::time::Duration::ZERO)
            .unwrap();
        let other = Connection::open(dir.path().join("current.db")).unwrap();
        other.execute_batch("BEGIN IMMEDIATE").unwrap();
        let error = store.insert_space(&TEST_SPACE).unwrap_err();
        assert_eq!(error.code, ErrorCode::Busy, "{error}");
        assert_eq!(error.reason, Some(ErrorReason::DatabaseBusy));
        other.execute_batch("ROLLBACK").unwrap();
        store.insert_space(&TEST_SPACE).unwrap();
    }

    #[test]
    fn a_full_disk_is_explained() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        lock(&store.writer)
            .execute_batch("PRAGMA max_page_count = 1")
            .unwrap();
        let error = store
            .insert_space(&NewSpace {
                description: &"x".repeat(100_000),
                ..TEST_SPACE
            })
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::Storage);
        assert_eq!(error.reason, Some(ErrorReason::DiskFull));
        assert!(error.message.contains("Free some space"), "{error}");
    }
}
