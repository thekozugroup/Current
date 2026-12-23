//! SQLite storage. The database is shared by the app and the MCP server, so every
//! write that belongs together is one transaction, and anything a run writes first
//! checks that the run still owns the simulation.

mod changes;
mod migrations;
mod parts;
mod runs;
mod space;

use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError, TryLockError},
    time::{Duration, Instant},
};

use rusqlite::{Connection, OptionalExtension, Row, Transaction, TransactionBehavior, params};
use serde::{Serialize, de::DeserializeOwned};

use crate::{
    error::{ApiError, ErrorCode, ErrorReason, Failure, Unreadable},
    metrics::Headline,
    model::{
        CopiedFrom, Progress, Provider, Simulation, SimulationConfig, SimulationStatus, Space,
        Usage,
    },
    statement::{self, Origin},
    trace::Trace,
    util::{now, off_worker, quoted_last},
};

pub use migrations::NEWER_DATA;
pub use runs::INTERRUPTED;
pub(crate) use runs::{Admission, ImportMeta, Pulse, RunData, RunStart, StepRecord, Wait, Writer};

/// A run whose heartbeat is older than this has lost its process.
pub(crate) const STALE_AFTER_SECS: i64 = 90;

/// Handle to `current.db`.
///
/// Reads and writes have a connection each. A write can wait up to 10 seconds for another
/// process, and the write-ahead log lets reads go on meanwhile. All access goes through
/// [`Store::read`] and [`Store::write`], which also keep the wait off the async workers.
#[derive(Debug)]
pub(crate) struct Store {
    reader: Mutex<Connection>,
    writer: Mutex<Connection>,
    /// Runs of this process that are over although the database does not know it yet, with
    /// what keeps their end from being stored.
    missing_ends: Mutex<BTreeMap<String, Failure>>,
    /// For errors that nobody else gets to see.
    pub(crate) trace: Trace,
    /// How often a whole run was loaded, which takes longest of all.
    pub(crate) loads: std::sync::atomic::AtomicUsize,
}

/// The parts of a new simulation.
#[derive(Debug, Clone, Copy)]
pub(crate) struct NewSimulation<'a> {
    pub id: &'a str,
    pub space_id: &'a str,
    pub name: &'a str,
    pub config: &'a SimulationConfig,
    /// Where the statement in the setup comes from.
    pub origin: &'a Origin,
    /// Id of the simulation it is a copy of.
    pub copied_from: Option<&'a str>,
}

/// The parts of a new space.
#[derive(Debug, Clone, Copy)]
pub(crate) struct NewSpace<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub description: &'a str,
}

/// Provider row as stored: key source and warning are not known here, and secret header
/// values are placeholders.
pub(crate) type ProviderRow = Provider;

impl Store {
    pub(crate) fn open(data_dir: &Path) -> Result<Self, ApiError> {
        // Only a folder of our own is made private. One that was there before may be
        // shared on purpose.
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
        let path = data_dir.join("current.db");
        make_private(data_dir, &path);
        let mut connection = connect(&path).map_err(|error| {
            if matches!(
                error.sqlite_error_code(),
                Some(rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt)
            ) {
                damaged(data_dir, &path)
            } else {
                error.into()
            }
        })?;
        migrations::migrate(&mut connection, Some(&path))?;
        let reader = connect(&path)?;
        reader.pragma_update(None, "query_only", true)?;
        Ok(Self {
            reader: Mutex::new(reader),
            writer: Mutex::new(connection),
            missing_ends: Mutex::default(),
            trace: Trace::new(data_dir),
            loads: std::sync::atomic::AtomicUsize::default(),
        })
    }

    /// Keeps in mind why the end of a run is not stored yet, or that it now is.
    pub(crate) fn end_missing(&self, id: &str, error: Option<&ApiError>) {
        let mut ends = (self.missing_ends.lock()).unwrap_or_else(PoisonError::into_inner);
        match error {
            None => ends.remove(id),
            Some(error) => {
                let message = format!(
                    "The run is over, but its end could not be saved yet. Current keeps trying. Reason: {}",
                    error.message
                );
                let end = Failure {
                    message,
                    reason: error.reason,
                    ..Failure::default()
                };
                ends.insert(id.to_owned(), end)
            }
        };
    }

    /// A simulation as read, with what only this process knows about its end.
    fn with_end(&self, mut simulation: Simulation) -> Simulation {
        let ends = (self.missing_ends.lock()).unwrap_or_else(PoisonError::into_inner);
        if simulation.status == SimulationStatus::Running
            && let Some(end) = ends.get(&simulation.id)
        {
            simulation.progress.message.clone_from(&end.message);
            simulation.end_unsaved = true;
            simulation.error = Some(end.message.clone());
            simulation.error_reason = end.reason;
        }
        simulation
    }

    /// Moves header values that count as credentials out of the database. `keep` gets
    /// them by provider id and must store them before they are removed here.
    pub(crate) fn move_headers(
        &self,
        data_dir: &Path,
        mut keep: impl FnMut(&str, BTreeMap<String, String>) -> Result<(), ApiError>,
    ) -> Result<(), ApiError> {
        let mut moved = false;
        for mut provider in self.providers()? {
            let found = migrations::hide(&mut provider.headers);
            if found.is_empty() {
                continue;
            }
            keep(&provider.id, found)?;
            let headers = json(&provider.headers)?;
            self.write(|t| {
                Ok(t.execute(
                    "UPDATE providers SET headers = ?2 WHERE id = ?1",
                    [&provider.id, &headers],
                )?)
            })?;
            moved = true;
        }
        if moved {
            // The old text is still in free pages, in the log and in copies made by an
            // earlier upgrade. Another process may be reading, so this is best effort.
            let old = "removing old header values";
            let cleaned = off_worker(|| {
                lock(&self.writer).execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")
            });
            if let Err(error) = cleaned {
                self.trace.dropped(old, &error.into());
            }
            for backup in backups(data_dir) {
                if let Err(error) = migrations::hide_headers(&data_dir.join(backup)) {
                    self.trace.dropped(old, &error);
                }
            }
        }
        Ok(())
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
            writer.busy_timeout(BUSY)?;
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

    // Spaces

    pub(crate) fn spaces(&self) -> Result<Vec<Space>, ApiError> {
        self.read(read_spaces)
    }

    pub(crate) fn space(&self, id: &str) -> Result<Space, ApiError> {
        self.read(|c| {
            c.query_row(&format!("{SPACE} WHERE s.id = ?1"), [id], space_row)
                .optional()?
                .ok_or_else(|| ApiError::not_found("space"))
        })
    }

    pub(crate) fn insert_space(
        &self,
        id: &str,
        name: &str,
        description: &str,
    ) -> Result<(), ApiError> {
        let space = NewSpace {
            id,
            name,
            description,
        };
        self.write(|t| insert_space(t, &space))
    }

    /// The space with this name, created when there is none, and whether it is new. One
    /// write transaction, so callers that ask at the same time get the same space.
    pub(crate) fn find_or_insert_space(
        &self,
        id: &str,
        name: &str,
    ) -> Result<(String, bool), ApiError> {
        self.write(|t| {
            let known: Vec<String> = t
                .prepare_cached("SELECT id FROM spaces WHERE name = ?1 LIMIT 2")?
                .query_map([name], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            match known.as_slice() {
                [] => {
                    let space = NewSpace {
                        id,
                        name,
                        description: "",
                    };
                    insert_space(t, &space).map(|()| (id.to_owned(), true))
                }
                [only] => Ok((only.clone(), false)),
                _ => Err(ApiError::conflict(format!(
                    "Several spaces are named {} Use the id of the one you mean.",
                    quoted_last(name)
                ))),
            }
        })
    }

    pub(crate) fn update_space(
        &self,
        id: &str,
        name: Option<&str>,
        description: Option<&str>,
    ) -> Result<(), ApiError> {
        self.write(|t| {
            let changed = t.execute(
                "UPDATE spaces SET name = coalesce(?2, name), description = coalesce(?3, description), updated_at = ?4 WHERE id = ?1",
                params![id, name, description, now()],
            )?;
            found(changed, "space")
        })
    }

    pub(crate) fn delete_space(&self, id: &str) -> Result<(), ApiError> {
        self.write(|t| {
            let changed = t.execute("DELETE FROM spaces WHERE id = ?1", [id])?;
            found(changed, "space")
        })
    }

    pub(crate) fn delete_empty_space(&self, id: &str) -> Result<bool, ApiError> {
        self.write(|t| {
            let changed = t.execute(
                "DELETE FROM spaces WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM simulations WHERE space_id = ?1)",
                [id],
            )?;
            Ok(changed > 0)
        })
    }

    // Providers

    pub(crate) fn providers(&self) -> Result<Vec<ProviderRow>, ApiError> {
        self.read(|c| {
            let mut statement =
                c.prepare_cached("SELECT * FROM providers ORDER BY created_at, rowid")?;
            let rows = statement.query_map([], provider_row)?;
            Ok(rows.collect::<Result<_, _>>()?)
        })
    }

    pub(crate) fn provider(&self, id: &str) -> Result<ProviderRow, ApiError> {
        self.read(|c| {
            c.query_row("SELECT * FROM providers WHERE id = ?1", [id], provider_row)
                .optional()?
                .ok_or_else(|| ApiError::not_found("endpoint"))
        })
    }

    /// Inserts a provider or replaces the one with the same id.
    pub(crate) fn save_provider(&self, provider: &ProviderRow) -> Result<(), ApiError> {
        self.write(|t| {
        t.execute(
            "INSERT INTO providers (id, name, kind, base_url, default_model, models, headers, api_key_env, timeout_secs, created_at, updated_at, tested_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT (id) DO UPDATE SET name = excluded.name, kind = excluded.kind, base_url = excluded.base_url,
                default_model = excluded.default_model, models = excluded.models, headers = excluded.headers,
                api_key_env = excluded.api_key_env, timeout_secs = excluded.timeout_secs, updated_at = excluded.updated_at,
                tested_at = excluded.tested_at",
            params![
                provider.id,
                provider.name,
                word(&provider.kind)?,
                provider.base_url,
                provider.default_model,
                json(&provider.models)?,
                json(&provider.headers)?,
                provider.api_key_env,
                provider.timeout_secs,
                provider.created_at,
                provider.updated_at,
                provider.tested_at,
            ],
        )?;
        Ok(())
        })
    }

    /// Keeps when a provider was tested, unless somebody changed it since it was read. Says
    /// whether it could: with [`Wait::Never`], not while somebody else is writing.
    pub(crate) fn set_tested(
        &self,
        provider: &ProviderRow,
        at: Option<&str>,
        wait: Wait,
    ) -> Result<bool, ApiError> {
        let kept = self.write_waiting(wait, |t| {
            Ok(t.execute(
                "UPDATE providers SET tested_at = ?3 WHERE id = ?1 AND updated_at = ?2",
                params![provider.id, provider.updated_at, at],
            )?)
        })?;
        Ok(kept.is_some())
    }

    pub(crate) fn delete_provider(&self, id: &str) -> Result<(), ApiError> {
        self.write(|t| {
            let changed = t.execute("DELETE FROM providers WHERE id = ?1", [id])?;
            found(changed, "endpoint")
        })
    }

    // Simulations

    pub(crate) fn simulations(&self, space_id: Option<&str>) -> Result<Vec<Simulation>, ApiError> {
        self.read(|c| {
            let mut statement = c.prepare_cached(
                &format!("{SIMULATION} WHERE ?1 IS NULL OR s.space_id = ?1 ORDER BY s.created_at DESC, s.rowid DESC"),
            )?;
            let rows = statement.query_map([space_id], simulation_row)?;
            Ok(rows
                .map(|row| row.map(|simulation| self.with_end(simulation)))
                .collect::<Result<_, _>>()?)
        })
    }

    pub(crate) fn simulation(&self, id: &str) -> Result<Simulation, ApiError> {
        self.read(|c| read_simulation(c, id))
            .map(|simulation| self.with_end(simulation))
    }

    /// The simulation loaded as sample data, if it is still there.
    pub(crate) fn sample(&self) -> Result<Option<Simulation>, ApiError> {
        self.read(find_sample)
    }

    /// Adds a draft without a key.
    #[cfg(test)]
    pub(crate) fn insert_simulation(
        &self,
        id: &str,
        space_id: &str,
        name: &str,
        config: &SimulationConfig,
        origin: &Origin,
    ) -> Result<(), ApiError> {
        let new = NewSimulation {
            id,
            space_id,
            name,
            config,
            origin,
            copied_from: None,
        };
        self.write(|t| insert_simulation(t, &new))
    }

    /// Adds a draft. With a key of the caller's choice, finds the simulation that has it
    /// first. One write transaction, so of two processes that try at once one creates it and
    /// the other finds it. Returns the id and whether it is new.
    pub(crate) fn insert_draft(
        &self,
        key: Option<&str>,
        new: &NewSimulation<'_>,
    ) -> Result<(String, bool), ApiError> {
        self.write(|t| {
            if let Some(key) = key
                && let Some(existing) = hand_out(t, key)?
            {
                return Ok((existing, false));
            }
            insert_simulation(t, new)?;
            t.execute(
                "UPDATE simulations SET external_key = ?2 WHERE id = ?1",
                params![new.id, key],
            )?;
            Ok((new.id.to_owned(), true))
        })
    }

    /// Id of the simulation with an external key. From now on the caller counts on it.
    pub(crate) fn simulation_id_by_key(&self, key: &str) -> Result<Option<String>, ApiError> {
        if self.read(|c| find_key(c, key))?.is_none() {
            return Ok(None);
        }
        self.write(|t| hand_out(t, key))
    }

    /// The names of all simulations.
    pub(crate) fn simulation_names(&self) -> Result<HashSet<String>, ApiError> {
        self.read(|c| {
            Ok(c.prepare_cached("SELECT name FROM simulations")?
                .query_map([], |row| row.get(0))?
                .collect::<Result<_, _>>()?)
        })
    }

    /// Where the statement in a simulation's setup comes from.
    pub(crate) fn statement_origin(&self, id: &str) -> Result<Origin, ApiError> {
        self.read(|c| {
            c.query_row(
                "SELECT statement_generated, statement_factors, statement_question FROM simulations WHERE id = ?1",
                [id],
                origin_row,
            )
            .optional()?
            .ok_or_else(|| ApiError::not_found("simulation"))
        })
    }

    /// Changes a simulation and returns it as this change left it, not as another one that
    /// came right after did. A new setup needs a simulation that can still be edited.
    /// When it differs from the one of a failed or cancelled run, everything that run
    /// collected goes, because it answers another question now. With `expected`, nothing is
    /// written unless the simulation still has that revision.
    pub(crate) fn update_simulation(
        &self,
        id: &str,
        name: Option<&str>,
        space_id: Option<&str>,
        config: Option<SimulationConfig>,
        expected: Option<u32>,
    ) -> Result<Simulation, ApiError> {
        if let Some(space_id) = space_id {
            self.space(space_id)?;
        }
        self.write(|t| {
            let before = t
                .query_row(
                    &format!("{SIMULATION} WHERE s.id = ?1"),
                    [id],
                    |row| Ok((simulation_row(row)?, origin_row(row)?)),
                )
                .optional()?;
            let (simulation, origin) = before.ok_or_else(|| ApiError::not_found("simulation"))?;
            same_revision(expected, simulation.revision)?;
            let changed = name.is_some_and(|name| name != simulation.name)
                || space_id.is_some_and(|space_id| space_id != simulation.space_id);
            t.execute(
                "UPDATE simulations SET name = coalesce(?2, name), space_id = coalesce(?3, space_id),
                    updated_at = ?4, revision = revision + ?5 WHERE id = ?1",
                params![id, name, space_id, now(), changed],
            )?;
            let Some(mut config) = config else {
                return read_simulation(t, id);
            };
            match simulation.status {
                SimulationStatus::Running => {
                    return Err(ApiError::conflict(
                        "This simulation is running. Stop it before changing its setup.",
                    )
                    .because(ErrorReason::AlreadyRunning));
                }
                SimulationStatus::Completed => {
                    return Err(ApiError::conflict(
                        "This simulation is finished, so its setup is fixed. Duplicate it to change something.",
                    )
                    .because(ErrorReason::AlreadyCompleted));
                }
                SimulationStatus::Draft
                | SimulationStatus::Failed
                | SimulationStatus::Cancelled => {}
            }
            let origin = statement::carry_over(&simulation.config, &origin, &mut config);
            if config == simulation.config {
                return read_simulation(t, id);
            }
            if simulation.status != SimulationStatus::Draft {
                clear_run(t, id)?;
                t.execute(
                    "UPDATE simulations SET status = 'draft', progress = ?2, usage = ?3,
                        error = NULL, error_reason = NULL, remote_text = NULL, headline = NULL, report = NULL,
                        proposition = '', brief = '', provider_name = NULL, model = NULL, run_token = NULL, heartbeat_at = NULL,
                        cancel_requested = 0, started_at = NULL, finished_at = NULL
                     WHERE id = ?1",
                    params![id, json(&Progress::default())?, json(&Usage::default())?],
                )?;
            }
            t.execute(
                "UPDATE simulations SET config = ?2, statement_generated = ?3, statement_factors = ?4,
                    statement_question = ?5, revision = ?6 WHERE id = ?1",
                params![
                    id,
                    json(&config)?,
                    origin.generated,
                    json(&origin.factors)?,
                    origin.question,
                    simulation.revision + 1
                ],
            )?;
            read_simulation(t, id)
        })
    }

    pub(crate) fn delete_simulation(&self, id: &str) -> Result<(), ApiError> {
        self.write(|t| {
            let changed = t.execute("DELETE FROM simulations WHERE id = ?1", [id])?;
            found(changed, "simulation")
        })
    }

    /// Deletes a draft that is still as given and that no other caller got by its key.
    pub(crate) fn delete_unused_draft(&self, made: &Simulation) -> Result<bool, ApiError> {
        self.write(|t| {
            let changed = t.execute(
                "DELETE FROM simulations WHERE id = ?1 AND status = 'draft' AND revision = ?2
                    AND space_id = ?3 AND handed_out = 0",
                params![made.id, made.revision, made.space_id],
            )?;
            Ok(changed > 0)
        })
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

fn read_simulation(connection: &Connection, id: &str) -> Result<Simulation, ApiError> {
    connection
        .query_row(
            &format!("{SIMULATION} WHERE s.id = ?1"),
            [id],
            simulation_row,
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found("simulation"))
}

/// How long to wait for another process that is writing.
const BUSY: Duration = Duration::from_secs(10);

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

/// Names of the copies that upgrades made, oldest first.
fn backups(data_dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(data_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| migrations::is_backup(name))
        .collect();
    // By number: 10 comes after 9.
    names.sort_by_key(|name| (name.len(), name.clone()));
    names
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

const SPACE: &str = "SELECT s.*, (SELECT count(*) FROM simulations WHERE space_id = s.id) AS simulation_count FROM spaces s";

/// Every space, oldest first.
fn read_spaces(connection: &Connection) -> Result<Vec<Space>, ApiError> {
    let mut statement =
        connection.prepare_cached(&format!("{SPACE} ORDER BY s.created_at, s.rowid"))?;
    let rows = statement.query_map([], space_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Every simulation, with the name of its original.
const SIMULATION: &str = "SELECT s.*, o.name AS original_name FROM simulations s LEFT JOIN simulations o ON o.id = s.copied_from";

fn insert_space(t: &Connection, space: &NewSpace<'_>) -> Result<(), ApiError> {
    t.execute(
        "INSERT INTO spaces (id, name, description, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
        params![space.id, space.name, space.description, now()],
    )?;
    Ok(())
}

fn insert_simulation(t: &Connection, new: &NewSimulation<'_>) -> Result<(), ApiError> {
    let changed = t.execute(
        "INSERT INTO simulations (id, space_id, name, status, config, progress, usage, statement_generated,
            statement_factors, statement_question, created_at, updated_at, copied_from)
         SELECT ?1, id, ?3, 'draft', ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10,
            (SELECT id FROM simulations WHERE id = ?11) FROM spaces WHERE id = ?2",
        params![
            new.id,
            new.space_id,
            new.name,
            json(new.config)?,
            json(&Progress::default())?,
            json(&Usage::default())?,
            new.origin.generated,
            json(&new.origin.factors)?,
            new.origin.question,
            now(),
            new.copied_from
        ],
    )?;
    found(changed, "space")
}

fn find_key(connection: &Connection, key: &str) -> Result<Option<String>, ApiError> {
    Ok(connection
        .query_row(
            "SELECT id FROM simulations WHERE external_key = ?1",
            [key],
            |row| row.get(0),
        )
        .optional()?)
}

/// Finds a simulation by its key for a caller that did not make it, and remembers that.
fn hand_out(t: &Connection, key: &str) -> Result<Option<String>, ApiError> {
    t.execute(
        "UPDATE simulations SET handed_out = 1 WHERE external_key = ?1 AND handed_out = 0",
        [key],
    )?;
    find_key(t, key)
}

/// Deletes what a run collected.
fn clear_run(t: &Connection, id: &str) -> Result<(), ApiError> {
    // Follows, posts, reactions, states and answers go with the agents.
    for table in ["agents", "themes", "issues"] {
        t.execute(
            &format!("DELETE FROM {table} WHERE simulation_id = ?1"),
            [id],
        )?;
    }
    Ok(())
}

/// The simulation loaded as sample data, if it is still there.
fn find_sample(connection: &Connection) -> Result<Option<Simulation>, ApiError> {
    Ok(connection
        .query_row(
            &format!("{SIMULATION} WHERE s.sample = 1 ORDER BY s.created_at LIMIT 1"),
            [],
            simulation_row,
        )
        .optional()?)
}

fn origin_row(row: &Row<'_>) -> rusqlite::Result<Origin> {
    Ok(Origin {
        generated: row.get("statement_generated")?,
        factors: from_json(row, "statement_factors")?,
        question: row.get("statement_question")?,
    })
}

/// Refuses a change that was made for an earlier state of a simulation.
pub(crate) fn same_revision(expected: Option<u32>, stored: u32) -> Result<(), ApiError> {
    if expected.is_none_or(|expected| expected == stored) {
        return Ok(());
    }
    Err(ApiError::conflict(
        "This simulation changed since it was read, so nothing was done. Load it again and repeat your change.",
    )
    .because(ErrorReason::RevisionChanged))
}

fn found(changed: usize, what: &str) -> Result<(), ApiError> {
    if changed == 0 {
        Err(ApiError::not_found(what))
    } else {
        Ok(())
    }
}

fn json<T: Serialize>(value: &T) -> Result<String, ApiError> {
    Ok(serde_json::to_string(value)?)
}

/// The bare text of an enum that serialises to a string.
fn word<T: Serialize>(value: &T) -> Result<String, ApiError> {
    Ok(json(value)?.trim_matches('"').to_owned())
}

/// The error for a stored value that Current does not understand. It names the column only:
/// the value can be anything.
fn unreadable(column: &str) -> rusqlite::Error {
    let source = Unreadable(column.to_owned());
    rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(source))
}

fn from_json<T: DeserializeOwned>(row: &Row<'_>, column: &str) -> rusqlite::Result<T> {
    let text: String = row.get(column)?;
    serde_json::from_str(&text).map_err(|_| unreadable(column))
}

fn from_word<T: DeserializeOwned>(row: &Row<'_>, column: &str) -> rusqlite::Result<T> {
    let text: String = row.get(column)?;
    serde_json::from_value(serde_json::Value::String(text)).map_err(|_| unreadable(column))
}

/// Reads a word with the `parse` of its type.
fn parsed<T>(
    row: &Row<'_>,
    column: &str,
    parse: impl FnOnce(&str) -> Option<T>,
) -> rusqlite::Result<T> {
    let text: String = row.get(column)?;
    parse(&text).ok_or_else(|| unreadable(column))
}

fn space_row(row: &Row<'_>) -> rusqlite::Result<Space> {
    Ok(Space {
        id: row.get("id")?,
        name: row.get("name")?,
        description: row.get("description")?,
        simulation_count: row.get("simulation_count")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn provider_row(row: &Row<'_>) -> rusqlite::Result<ProviderRow> {
    let blank = Provider::blank(
        row.get("id")?,
        from_word(row, "kind")?,
        row.get("created_at")?,
    );
    Ok(Provider {
        name: row.get("name")?,
        base_url: row.get("base_url")?,
        default_model: row.get("default_model")?,
        models: from_json(row, "models")?,
        headers: from_json(row, "headers")?,
        api_key_env: row.get("api_key_env")?,
        timeout_secs: row.get("timeout_secs")?,
        updated_at: row.get("updated_at")?,
        tested_at: row.get("tested_at")?,
        ..blank
    })
}

fn simulation_row(row: &Row<'_>) -> rusqlite::Result<Simulation> {
    let status: String = row.get("status")?;
    // Counts as failed, so that it can be opened, run again and deleted. The error says so,
    // and no number depends on which of the two it was.
    let known = SimulationStatus::parse(&status);
    let error: Option<String> = row.get("error")?;
    let reason: Option<String> = row.get("error_reason")?;
    let headline: Option<String> = row.get("headline")?;
    let original: (Option<String>, Option<String>) =
        (row.get("copied_from")?, row.get("original_name")?);
    Ok(Simulation {
        id: row.get("id")?,
        space_id: row.get("space_id")?,
        name: row.get("name")?,
        revision: row.get("revision")?,
        status: known.unwrap_or(SimulationStatus::Failed),
        config: from_json(row, "config")?,
        progress: from_json(row, "progress")?,
        end_unsaved: false,
        error: match known {
            Some(_) => error,
            None => Some("The saved state of this simulation could not be read.".to_owned()),
        },
        error_reason: reason.as_deref().and_then(ErrorReason::parse),
        remote_text: row.get("remote_text")?,
        usage: from_json(row, "usage")?,
        // A cached summary: when its shape changes, it is simply absent until the next run.
        headline: headline.and_then(|text| Headline::stored(&text)),
        proposition: row.get("proposition")?,
        brief: row.get("brief")?,
        provider_name: row.get("provider_name")?,
        model: row.get("model")?,
        copied_from: match original {
            (Some(id), Some(name)) => Some(CopiedFrom { id, name }),
            _ => None,
        },
        sample: row.get("sample")?,
        external_key: row.get("external_key")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        started_at: row.get("started_at")?,
        finished_at: row.get("finished_at")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrades_an_older_database_and_keeps_its_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("current.db");
        {
            let old = Connection::open(&path).unwrap();
            old.execute_batch(migrations::MIGRATIONS[0]).unwrap();
            old.pragma_update(None, "user_version", 1).unwrap();
            old.execute_batch(include_str!("../../tests/fixtures/schema-v1.sql"))
                .unwrap();
        }

        let store = Store::open(dir.path()).unwrap();
        assert_eq!(store.spaces().unwrap()[0].name, "Old space");
        let provider = store.provider("p1").unwrap();
        assert_eq!((provider.timeout_secs, provider.models.len()), (120, 2));
        let simulation = store.simulation("sim1").unwrap();
        assert_eq!(simulation.status, SimulationStatus::Completed);
        // Settings added since then take their defaults.
        assert!(simulation.config.stability_check);
        assert_eq!(simulation.config.question, "Will it land?");
        let data = store.run_data("sim1").unwrap();
        assert_eq!(
            (data.agents.len(), data.posts.len(), data.states.len()),
            (2, 2, 2)
        );
        assert!(!data.states[0].kept_stance && data.states[0].unclear.is_empty());
        // Values survive the move to a table that allows missing ones.
        assert!(
            data.states
                .iter()
                .all(|s| s.sentiment.is_some() && s.confidence.is_some())
        );
        assert_eq!(data.posts[1].parent_id.as_deref(), Some("post1"));

        let backup = Connection::open(dir.path().join("current.backup-v1.db")).unwrap();
        let names: i64 = backup
            .query_row("SELECT count(*) FROM agents", [], |row| row.get(0))
            .unwrap();
        assert_eq!(names, 2);

        // Opening again changes nothing.
        drop(store);
        assert_eq!(Store::open(dir.path()).unwrap().spaces().unwrap().len(), 1);
    }

    /// A database as an earlier version left it, with a row in every table that matters.
    fn database_of_version(path: &Path, version: usize) {
        let old = Connection::open(path).unwrap();
        old.execute_batch(migrations::MIGRATIONS[0]).unwrap();
        old.execute_batch(include_str!("../../tests/fixtures/schema-v1.sql"))
            .unwrap();
        for step in &migrations::MIGRATIONS[1..version] {
            old.execute_batch(step).unwrap();
        }
        if version > 2 {
            old.execute(
                "UPDATE agent_states SET unclear = '[\"stance\",\"o1\"]', copied_example = 1 WHERE agent_id = 'a1'",
                [],
            )
            .unwrap();
        }
        if version > 1 {
            old.execute(
                "INSERT INTO issues (simulation_id, phase, message) VALUES ('sim1', 'rounds', 'Old trouble')",
                [],
            )
            .unwrap();
        }
        old.pragma_update(None, "user_version", version as i64)
            .unwrap();
    }

    #[test]
    fn every_earlier_version_is_copied_before_it_is_upgraded() {
        for version in 1..migrations::MIGRATIONS.len() {
            let dir = tempfile::tempdir().unwrap();
            database_of_version(&dir.path().join("current.db"), version);
            let store = Store::open(dir.path()).unwrap();
            let simulation = store.simulation("sim1").unwrap();
            assert_eq!(
                (simulation.revision, simulation.remote_text),
                (1, None),
                "{version}"
            );
            assert_eq!(simulation.config.question, "Will it land?");
            let data = store.run_data("sim1").unwrap();
            assert_eq!((data.agents.len(), data.states.len()), (2, 2));
            assert!(data.states.iter().all(|state| state.stance.is_some()));
            // What stayed unclear comes along from the version that first kept it.
            let mark = |id: &str| {
                let state = data.states.iter().find(|s| s.agent_id == id).unwrap();
                (state.unclear.join(" "), state.copied_example)
            };
            let kept = version > 2;
            let marked = if kept { "stance o1" } else { "" };
            assert_eq!(mark("a1"), (marked.to_owned(), kept), "{version}");
            assert_eq!(mark("a2"), (String::new(), false));
            assert_eq!(data.issues.len(), usize::from(version > 1));
            // Everything the results have now is computed from what was stored then.
            let results = crate::metrics::compute("sim1", simulation.status, &data).unwrap();
            assert!(results.sentiment.positive.is_some());
            assert!(results.opinion.iter().all(|p| p.consensus.score.is_some()));
            let notable: Vec<_> = (results.notable_posts.iter())
                .map(|post| (post.post_id.as_str(), post.replies))
                .collect();
            assert_eq!(notable, [("post1", 1)]);
            assert_eq!(results.voices.top[0].share, 1.0);
            assert!(data.issues.iter().all(|issue| issue.remote_text.is_none()));
            // A statement from before counts as written for the question it was saved with.
            let origin = store.statement_origin("sim1").unwrap();
            assert!(!origin.asks_something_else("Will it land?"));

            let copies: Vec<String> = fs::read_dir(dir.path())
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|name| name.contains("backup"))
                .collect();
            assert_eq!(copies, [format!("current.backup-v{version}.db")]);
            let copy = Connection::open(dir.path().join(&copies[0])).unwrap();
            let number = |sql: &str| -> i64 { copy.query_row(sql, [], |r| r.get(0)).unwrap() };
            assert_eq!(number("PRAGMA user_version"), version as i64);
            assert_eq!(number("SELECT count(*) FROM agent_states"), 2);
            let columns = "SELECT count(*) FROM pragma_table_info('simulations') WHERE name = ";
            assert_eq!(
                number(&format!("{columns}'revision'")),
                i64::from(version > 3)
            );
            assert_eq!(
                number(&format!("{columns}'external_key'")),
                i64::from(version > 2)
            );
        }
    }

    /// Runs that were cut off under an earlier version say the same as those of today.
    #[test]
    fn an_old_word_for_a_run_that_was_cut_off_becomes_a_sentence() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("current.db");
        database_of_version(&path, 7);
        let old = Connection::open(&path).unwrap();
        old.execute_batch("UPDATE simulations SET status = 'failed', error = 'Interrupted'")
            .unwrap();
        drop(old);
        let simulation = Store::open(dir.path()).unwrap().simulation("sim1").unwrap();
        assert_eq!(simulation.error.as_deref(), Some(INTERRUPTED));
        assert_eq!(simulation.error_reason, Some(ErrorReason::Interrupted));
    }

    /// An endpoint that worked before there was a note of it needs no test after an update.
    #[test]
    fn an_endpoint_that_completed_a_run_counts_as_tested() {
        for (started, tested) in [("2026-02-01", Some("2026-02-02")), ("2025-12-01", None)] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("current.db");
            database_of_version(&path, 7);
            let old = Connection::open(&path).unwrap();
            old.execute(
                "UPDATE simulations SET started_at = ?1, finished_at = '2026-02-02',
                    config = json_set(config, '$.providerId', 'p1')",
                [started],
            )
            .unwrap();
            drop(old);
            let provider = Store::open(dir.path()).unwrap().provider("p1").unwrap();
            assert_eq!(provider.tested_at.as_deref(), tested);
        }
    }

    #[test]
    fn a_database_in_use_is_busy_and_not_broken() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        lock(&store.writer)
            .busy_timeout(std::time::Duration::ZERO)
            .unwrap();
        let other = Connection::open(dir.path().join("current.db")).unwrap();
        other.execute_batch("BEGIN IMMEDIATE").unwrap();
        let error = store.insert_space("s", "Space", "").unwrap_err();
        assert_eq!(error.code, ErrorCode::Busy, "{error}");
        assert_eq!(error.reason, Some(ErrorReason::DatabaseBusy));
        other.execute_batch("ROLLBACK").unwrap();
        store.insert_space("s", "Space", "").unwrap();
    }

    #[test]
    fn a_new_start_and_a_new_setup_forget_the_old_error() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        store.insert_space("s", "Space", "").unwrap();
        let config = SimulationConfig {
            seed: Some(7),
            ..SimulationConfig::default()
        };
        store
            .insert_simulation("a", "s", "One", &config, &Origin::default())
            .unwrap();
        let start = || {
            store
                .start_run(&RunStart {
                    id: "a",
                    token: "t",
                    config: &config,
                    seed: 7,
                    revision: None,
                    calls: (1, 1),
                    max_calls: None,
                    provider_name: "P",
                    model: "m",
                })
                .unwrap();
        };
        let error = || {
            let now = store.simulation("a").unwrap();
            (now.error, now.remote_text, now.error_reason)
        };
        let fail = || {
            let failure = crate::error::Failure {
                message: "It failed.".into(),
                remote: Some("No".into()),
                reason: Some(ErrorReason::DiskFull),
            };
            let (progress, usage) = (Progress::default(), Usage::default());
            Writer {
                store: &store,
                id: "a",
                token: "t",
            }
            .finish(SimulationStatus::Failed, Some(&failure), &progress, &usage)
            .unwrap();
            let reason = Some(ErrorReason::DiskFull);
            assert_eq!(
                error(),
                (Some("It failed.".into()), Some("No".into()), reason)
            );
        };
        start();
        fail();
        start();
        assert_eq!(error(), (None, None, None));
        fail();
        let newer = SimulationConfig {
            question: "New?".into(),
            ..config.clone()
        };
        store
            .update_simulation("a", None, None, Some(newer), None)
            .unwrap();
        assert_eq!(error(), (None, None, None));
    }

    #[test]
    fn a_run_starts_only_on_the_setup_that_was_checked() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        store.insert_space("s", "Space", "").unwrap();
        let checked = SimulationConfig {
            question: "Old?".into(),
            ..SimulationConfig::default()
        };
        store
            .insert_simulation("a", "s", "One", &checked, &Origin::default())
            .unwrap();
        let start = |config: &SimulationConfig, revision, max_calls| {
            store.start_run(&RunStart {
                id: "a",
                token: "t",
                config,
                seed: 7,
                revision,
                calls: (100, 200),
                max_calls,
                provider_name: "P",
                model: "m",
            })
        };
        // Another process saves between the check and the start.
        let newer = SimulationConfig {
            question: "New?".into(),
            ..checked.clone()
        };
        store
            .update_simulation("a", None, None, Some(newer.clone()), Some(1))
            .unwrap();
        let untouched = |code| {
            let now = store.simulation("a").unwrap();
            assert_eq!(now.status, SimulationStatus::Draft);
            assert_eq!((now.revision, &now.config), (2, &newer));
            code
        };
        let error = start(&checked, None, None).unwrap_err();
        assert_eq!(untouched(error.code), ErrorCode::Conflict);
        assert!(error.message.contains("changed while the run was starting"));
        let error = start(&newer, Some(1), None).unwrap_err();
        assert_eq!(untouched(error.code), ErrorCode::Conflict);
        let error = start(&newer, Some(2), Some(199)).unwrap_err();
        assert_eq!(untouched(error.code), ErrorCode::OverLimit);
        assert!(
            error.message.contains("200") && error.message.contains("199"),
            "{error}"
        );
        start(&newer, Some(2), Some(200)).unwrap();
        let now = store.simulation("a").unwrap();
        assert_eq!(now.status, SimulationStatus::Running);
        // Only the seed is new, and that is a change to the setup.
        assert_eq!(now.revision, 3);
        assert_eq!(
            now.config,
            SimulationConfig {
                seed: Some(7),
                ..newer
            }
        );
    }

    #[test]
    fn processes_that_upgrade_at_once_make_one_good_backup() {
        for _ in 0..5 {
            let dir = tempfile::tempdir().unwrap();
            {
                let old = Connection::open(dir.path().join("current.db")).unwrap();
                old.execute_batch(migrations::MIGRATIONS[0]).unwrap();
                old.pragma_update(None, "user_version", 1).unwrap();
                old.execute_batch(include_str!("../../tests/fixtures/schema-v1.sql"))
                    .unwrap();
                old.execute(
                    "UPDATE providers SET headers = '{\"X-Gateway\":\"plain-secret\"}'",
                    [],
                )
                .unwrap();
            }
            let start = std::sync::Barrier::new(6);
            std::thread::scope(|scope| {
                for _ in 0..6 {
                    scope.spawn(|| {
                        start.wait();
                        let store = Store::open(dir.path()).unwrap();
                        assert_eq!(store.run_data("sim1").unwrap().states.len(), 2);
                    });
                }
            });
            let backup = dir.path().join("current.backup-v1.db");
            let bytes = fs::read(&backup).unwrap();
            assert!(!String::from_utf8_lossy(&bytes).contains("plain-secret"));
            let version: i64 = Connection::open(&backup)
                .unwrap()
                .query_row("PRAGMA user_version", [], |row| row.get(0))
                .unwrap();
            assert_eq!(version, 1, "the copy is of the old state");
            let leftovers = fs::read_dir(dir.path())
                .unwrap()
                .filter(|e| {
                    e.as_ref()
                        .unwrap()
                        .file_name()
                        .to_string_lossy()
                        .contains(".tmp")
                })
                .count();
            assert_eq!(leftovers, 0);
        }
    }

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
            store.insert_space("s", "Space", "").unwrap();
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

    #[test]
    fn a_full_disk_is_explained() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        lock(&store.writer)
            .execute_batch("PRAGMA max_page_count = 1")
            .unwrap();
        let error = store
            .insert_space("s", "Space", &"x".repeat(100_000))
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::Storage);
        assert_eq!(error.reason, Some(ErrorReason::DiskFull));
        assert!(error.message.contains("Free some space"), "{error}");
    }

    /// Damage is never read as an answer that somebody gave.
    #[test]
    fn damaged_values_are_reported_and_not_guessed() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let id = crate::sample::load(&store).unwrap().simulation_id;
        let change = |sql: &str| {
            lock(&store.writer).execute(sql, []).unwrap();
        };
        let good = store.run_data(&id).unwrap();
        for column in ["stage", "action", "emotion"] {
            let only = "WHERE (agent_id, stage, round) IN
                (SELECT agent_id, stage, round FROM agent_states LIMIT 1)";
            // Undone each time: the next column is damaged alone.
            change("CREATE TABLE copy AS SELECT * FROM agent_states");
            change(&format!(
                "UPDATE agent_states SET {column} = 'a secret' {only}"
            ));
            let error = store.run_data(&id).unwrap_err();
            assert_eq!(error.code, ErrorCode::Storage);
            assert!(error.message.contains("is damaged"), "{error}");
            let text = fs::read_to_string(dir.path().join(crate::trace::FILE)).unwrap();
            assert!(text.contains(&format!("“{column}”")), "{text}");
            assert!(!text.contains("a secret"), "{text}");
            change("DELETE FROM agent_states");
            change("INSERT INTO agent_states SELECT * FROM copy");
            change("DROP TABLE copy");
        }
        // The report is words about the numbers. They stay, and the loss is named.
        change("UPDATE simulations SET report = '{'");
        let data = store.run_data(&id).unwrap();
        assert!(data.report.is_none());
        let issue = data.issues.last().unwrap();
        assert!(issue.message.contains("report could not be read"));
        assert_eq!(data.issues.len(), good.issues.len() + 1);
        assert_eq!(data.states.len(), good.states.len());
        // A simulation in an unknown state can still be opened, and says why it is there.
        change("UPDATE simulations SET status = 'paused'");
        let simulation = store.simulation(&id).unwrap();
        assert_eq!(simulation.status, SimulationStatus::Failed);
        assert!(simulation.error.unwrap().contains("could not be read"));
    }

    #[test]
    fn what_goes_wrong_in_cleaning_up_is_in_the_record() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        lock(&store.writer)
            .execute(
                "INSERT INTO providers (id, name, kind, base_url, headers, created_at, updated_at)
                 VALUES ('p', 'P', 'openai', 'http://h', '{\"X-Gateway\":\"plain-secret\"}', '', '')",
                [],
            )
            .unwrap();
        fs::write(dir.path().join("current.backup-v3.db"), "plain-secret").unwrap();
        store.move_headers(dir.path(), |_, _| Ok(())).unwrap();
        let text = fs::read_to_string(dir.path().join(crate::trace::FILE)).unwrap();
        assert!(text.contains("removing old header values: "), "{text}");
        assert!(!text.contains("plain-secret"), "{text}");
    }

    #[test]
    fn a_run_that_was_taken_over_stops_writing() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        store.insert_space("s", "Space", "").unwrap();
        let config = SimulationConfig::default();
        store
            .insert_simulation("a", "s", "One", &config, &Origin::default())
            .unwrap();
        let start = |token| {
            store.start_run(&RunStart {
                id: "a",
                token,
                config: &store.simulation("a").unwrap().config,
                seed: 1,
                revision: None,
                calls: (1, 2),
                max_calls: None,
                provider_name: "P",
                model: "m",
            })
        };
        start("first").unwrap();
        let first = Writer {
            store: &store,
            id: "a",
            token: "first",
        };
        first.brief("Mine", "").unwrap();
        // Another process takes the run for lost and starts it again.
        lock(&store.writer)
            .execute("UPDATE simulations SET status = 'failed'", [])
            .unwrap();
        start("second").unwrap();
        let progress = Progress::default();
        let usage = Usage::default();
        assert!(first.brief("Stale", "").is_err());
        assert!(first.step(&StepRecord::default()).is_err());
        assert!(first.progress(&progress, &usage).is_err());
        assert!(
            first
                .finish(SimulationStatus::Completed, None, &progress, &usage)
                .is_err()
        );
        assert_eq!(first.heartbeat().unwrap(), Pulse::Lost);
        assert_eq!(first.count_request(None).unwrap(), Admission::Stopped);
        let now = store.simulation("a").unwrap();
        assert_eq!(
            (now.status, now.proposition.as_str()),
            (SimulationStatus::Running, "")
        );
        let second = Writer {
            token: "second",
            ..first
        };
        second.brief("Current", "").unwrap();
    }

    #[test]
    fn the_first_reaction_to_a_post_counts() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let sample = crate::sample::load(&store).unwrap();
        let id = sample.simulation_id.as_str();
        let first = store.run_data(id).unwrap().reactions;
        let earlier = &first[0];
        let mut again = earlier.clone();
        again.round += 5;
        lock(&store.writer)
            .execute(
                "UPDATE simulations SET status = 'running', run_token = 'me' WHERE id = ?1",
                [id],
            )
            .unwrap();
        let writer = Writer {
            store: &store,
            id,
            token: "me",
        };
        writer
            .step(&StepRecord {
                reactions: vec![again],
                ..StepRecord::default()
            })
            .unwrap();
        let now = store.run_data(id).unwrap().reactions;
        assert_eq!(json(&now).unwrap(), json(&first).unwrap());
    }

    #[test]
    fn refuses_a_database_from_the_future() {
        let dir = tempfile::tempdir().unwrap();
        Connection::open(dir.path().join("current.db"))
            .unwrap()
            .pragma_update(None, "user_version", 999)
            .unwrap();
        let error = Store::open(dir.path()).unwrap_err();
        assert!(error.message.contains("newer version"));
        assert_eq!(error.reason, Some(ErrorReason::NewerData));
    }

    #[test]
    fn deleting_a_space_removes_its_simulations() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        store.insert_space("s", "Space", "").unwrap();
        store
            .insert_simulation(
                "a",
                "s",
                "One",
                &SimulationConfig::default(),
                &Origin::default(),
            )
            .unwrap();
        assert_eq!(store.space("s").unwrap().simulation_count, 1);
        store.delete_space("s").unwrap();
        assert!(store.simulation("a").is_err());
        let missing = store.insert_simulation(
            "b",
            "s",
            "Two",
            &SimulationConfig::default(),
            &Origin::default(),
        );
        assert_eq!(missing.unwrap_err(), ApiError::not_found("space"));
    }

    /// Requests are counted one by one up to the limit, and nothing else changes the number.
    #[test]
    fn requests_are_counted_up_to_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        store.insert_space("s", "Space", "").unwrap();
        let config = SimulationConfig::default();
        store
            .insert_simulation("a", "s", "One", &config, &Origin::default())
            .unwrap();
        let start = || {
            store
                .start_run(&RunStart {
                    id: "a",
                    token: "t",
                    config: &store.simulation("a").unwrap().config,
                    seed: 1,
                    revision: None,
                    calls: (1, 3),
                    max_calls: Some(3),
                    provider_name: "P",
                    model: "m",
                })
                .unwrap();
        };
        start();
        let writer = Writer {
            store: &store,
            id: "a",
            token: "t",
        };
        let calls = || store.simulation("a").unwrap().usage.calls;
        let (progress, older) = (Progress::default(), Usage::default());
        assert_eq!(writer.count_request(Some(3)).unwrap(), Admission::Counted);
        assert_eq!(writer.count_request(None).unwrap(), Admission::Counted);
        writer.progress(&progress, &older).unwrap();
        assert_eq!(calls(), 2);
        assert_eq!(writer.count_request(Some(3)).unwrap(), Admission::Counted);
        assert_eq!(
            writer.count_request(Some(3)).unwrap(),
            Admission::AtLimit(3)
        );
        assert_eq!(calls(), 3);
        store.request_cancel("a", Wait::ForTurn).unwrap();
        assert_eq!(writer.count_request(None).unwrap(), Admission::Stopped);
        let tokens = Usage {
            prompt_tokens: 9,
            ..older
        };
        writer
            .finish(SimulationStatus::Cancelled, None, &progress, &tokens)
            .unwrap();
        let usage = store.simulation("a").unwrap().usage;
        assert_eq!((usage.calls, usage.prompt_tokens), (3, 9));
        assert_eq!(writer.count_request(None).unwrap(), Admission::Stopped);
        // A new run starts at 0.
        start();
        assert_eq!(calls(), 0);
    }
}
