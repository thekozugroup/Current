//! SQLite storage. The database is shared by the app and the MCP server, so every
//! write that belongs together is one transaction, and anything a run writes first
//! checks that the run still owns the simulation.

mod migrations;
mod runs;

use std::{
    fs,
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use serde::{Serialize, de::DeserializeOwned};

use crate::{
    error::ApiError,
    metrics::Headline,
    model::{Progress, Provider, Simulation, SimulationConfig, SimulationStatus, Space, Usage},
    util::now,
};

pub(crate) use runs::{ImportMeta, Pulse, RunData, RunStart, StepRecord, Writer};

/// A run whose heartbeat is older than this has lost its process.
pub(crate) const STALE_AFTER_SECS: i64 = 90;

/// Handle to `current.db`.
#[derive(Debug)]
pub(crate) struct Store {
    connection: Mutex<Connection>,
}

/// Provider row as stored: key source is not known here, and headers are the public ones.
pub(crate) type ProviderRow = Provider;

impl Store {
    pub(crate) fn open(data_dir: &Path) -> Result<Self, ApiError> {
        fs::create_dir_all(data_dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            // Best effort: some file systems have no permissions.
            let _ = fs::set_permissions(data_dir, fs::Permissions::from_mode(0o700));
        }
        let path = data_dir.join("current.db");
        let mut connection = Connection::open(&path)?;
        // First, so that switching to WAL waits for another process too.
        connection.busy_timeout(Duration::from_secs(10))?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        migrations::migrate(&mut connection, Some(&path))?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `work` in one write transaction.
    fn write<T>(
        &self,
        work: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<T, ApiError>,
    ) -> Result<T, ApiError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let value = work(&transaction)?;
        transaction.commit()?;
        Ok(value)
    }

    // Spaces

    pub(crate) fn spaces(&self) -> Result<Vec<Space>, ApiError> {
        let connection = self.lock();
        let mut statement =
            connection.prepare_cached(&format!("{SPACE} ORDER BY s.created_at, s.rowid"))?;
        let rows = statement.query_map([], space_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub(crate) fn space(&self, id: &str) -> Result<Space, ApiError> {
        self.lock()
            .query_row(&format!("{SPACE} WHERE s.id = ?1"), [id], space_row)
            .optional()?
            .ok_or_else(|| ApiError::not_found("space"))
    }

    pub(crate) fn insert_space(
        &self,
        id: &str,
        name: &str,
        description: &str,
    ) -> Result<(), ApiError> {
        self.lock().execute(
            "INSERT INTO spaces (id, name, description, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![id, name, description, now()],
        )?;
        Ok(())
    }

    pub(crate) fn update_space(
        &self,
        id: &str,
        name: Option<&str>,
        description: Option<&str>,
    ) -> Result<(), ApiError> {
        let changed = self.lock().execute(
            "UPDATE spaces SET name = coalesce(?2, name), description = coalesce(?3, description), updated_at = ?4 WHERE id = ?1",
            params![id, name, description, now()],
        )?;
        found(changed, "space")
    }

    pub(crate) fn delete_space(&self, id: &str) -> Result<(), ApiError> {
        let changed = self
            .lock()
            .execute("DELETE FROM spaces WHERE id = ?1", [id])?;
        found(changed, "space")
    }

    // Providers

    pub(crate) fn providers(&self) -> Result<Vec<ProviderRow>, ApiError> {
        let connection = self.lock();
        let mut statement =
            connection.prepare_cached("SELECT * FROM providers ORDER BY created_at, rowid")?;
        let rows = statement.query_map([], provider_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub(crate) fn provider(&self, id: &str) -> Result<ProviderRow, ApiError> {
        self.lock()
            .query_row("SELECT * FROM providers WHERE id = ?1", [id], provider_row)
            .optional()?
            .ok_or_else(|| ApiError::not_found("provider"))
    }

    /// Inserts a provider or replaces the one with the same id.
    pub(crate) fn save_provider(&self, provider: &ProviderRow) -> Result<(), ApiError> {
        self.lock().execute(
            "INSERT INTO providers (id, name, kind, base_url, default_model, models, headers, api_key_env, timeout_secs, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT (id) DO UPDATE SET name = excluded.name, kind = excluded.kind, base_url = excluded.base_url,
                default_model = excluded.default_model, models = excluded.models, headers = excluded.headers,
                api_key_env = excluded.api_key_env, timeout_secs = excluded.timeout_secs, updated_at = excluded.updated_at",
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
            ],
        )?;
        Ok(())
    }

    pub(crate) fn delete_provider(&self, id: &str) -> Result<(), ApiError> {
        let changed = self
            .lock()
            .execute("DELETE FROM providers WHERE id = ?1", [id])?;
        found(changed, "provider")
    }

    // Simulations

    pub(crate) fn simulations(&self, space_id: Option<&str>) -> Result<Vec<Simulation>, ApiError> {
        let connection = self.lock();
        let mut statement = connection.prepare_cached(
            "SELECT * FROM simulations WHERE ?1 IS NULL OR space_id = ?1 ORDER BY created_at DESC, rowid DESC",
        )?;
        let rows = statement.query_map([space_id], simulation_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub(crate) fn simulation(&self, id: &str) -> Result<Simulation, ApiError> {
        self.lock()
            .query_row(
                "SELECT * FROM simulations WHERE id = ?1",
                [id],
                simulation_row,
            )
            .optional()?
            .ok_or_else(|| ApiError::not_found("simulation"))
    }

    /// The simulation loaded as sample data, if it is still there.
    pub(crate) fn sample(&self) -> Result<Option<Simulation>, ApiError> {
        Ok(self
            .lock()
            .query_row(
                "SELECT * FROM simulations WHERE sample = 1 ORDER BY created_at LIMIT 1",
                [],
                simulation_row,
            )
            .optional()?)
    }

    pub(crate) fn insert_simulation(
        &self,
        id: &str,
        space_id: &str,
        name: &str,
        config: &SimulationConfig,
    ) -> Result<(), ApiError> {
        let config = json(config)?;
        self.write(|t| {
            let changed = t.execute(
                "INSERT INTO simulations (id, space_id, name, status, config, progress, usage, created_at, updated_at)
                 SELECT ?1, id, ?3, 'draft', ?4, ?5, ?6, ?7, ?7 FROM spaces WHERE id = ?2",
                params![id, space_id, name, config, json(&Progress::default())?, json(&Usage::default())?, now()],
            )?;
            found(changed, "space")
        })
    }

    /// Changes a simulation. A new config needs a simulation that can still be edited.
    pub(crate) fn update_simulation(
        &self,
        id: &str,
        name: Option<&str>,
        space_id: Option<&str>,
        config: Option<&SimulationConfig>,
    ) -> Result<(), ApiError> {
        let config = config.map(json).transpose()?;
        if let Some(space_id) = space_id {
            self.space(space_id)?;
        }
        self.write(|t| {
            let status: Option<String> = t
                .query_row("SELECT status FROM simulations WHERE id = ?1", [id], |row| row.get(0))
                .optional()?;
            let status = status.ok_or_else(|| ApiError::not_found("simulation"))?;
            if config.is_some() && matches!(status.as_str(), "running" | "completed") {
                return Err(ApiError::conflict(if status == "running" {
                    "This simulation is running. Cancel it before changing its setup."
                } else {
                    "This simulation is finished, so its setup is fixed. Duplicate it to change something."
                }));
            }
            t.execute(
                "UPDATE simulations SET name = coalesce(?2, name), space_id = coalesce(?3, space_id),
                    config = coalesce(?4, config), updated_at = ?5 WHERE id = ?1",
                params![id, name, space_id, config, now()],
            )?;
            Ok(())
        })
    }

    pub(crate) fn delete_simulation(&self, id: &str) -> Result<(), ApiError> {
        let changed = self
            .lock()
            .execute("DELETE FROM simulations WHERE id = ?1", [id])?;
        found(changed, "simulation")
    }
}

const SPACE: &str = "SELECT s.*, (SELECT count(*) FROM simulations WHERE space_id = s.id) AS simulation_count FROM spaces s";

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

fn bad_column(error: serde_json::Error) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(error))
}

fn from_json<T: DeserializeOwned>(row: &Row<'_>, column: &str) -> rusqlite::Result<T> {
    let text: String = row.get(column)?;
    serde_json::from_str(&text).map_err(bad_column)
}

fn from_word<T: DeserializeOwned>(row: &Row<'_>, column: &str) -> rusqlite::Result<T> {
    let text: String = row.get(column)?;
    serde_json::from_value(serde_json::Value::String(text)).map_err(bad_column)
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
    Ok(Provider {
        id: row.get("id")?,
        name: row.get("name")?,
        kind: from_word(row, "kind")?,
        base_url: row.get("base_url")?,
        default_model: row.get("default_model")?,
        models: from_json(row, "models")?,
        headers: from_json(row, "headers")?,
        api_key_env: row.get("api_key_env")?,
        key_source: crate::model::KeySource::None,
        timeout_secs: row.get("timeout_secs")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn simulation_row(row: &Row<'_>) -> rusqlite::Result<Simulation> {
    let status: String = row.get("status")?;
    let headline: Option<String> = row.get("headline")?;
    Ok(Simulation {
        id: row.get("id")?,
        space_id: row.get("space_id")?,
        name: row.get("name")?,
        status: SimulationStatus::parse(&status).unwrap_or(SimulationStatus::Failed),
        config: from_json(row, "config")?,
        progress: from_json(row, "progress")?,
        error: row.get("error")?,
        usage: from_json(row, "usage")?,
        // A cached summary: when its shape changes, it is simply absent until the next run.
        headline: headline.and_then(|text| serde_json::from_str::<Headline>(&text).ok()),
        proposition: row.get("proposition")?,
        brief: row.get("brief")?,
        provider_name: row.get("provider_name")?,
        model: row.get("model")?,
        sample: row.get("sample")?,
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
        assert!(!data.states[0].kept_stance);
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

    #[test]
    fn refuses_a_database_from_the_future() {
        let dir = tempfile::tempdir().unwrap();
        Connection::open(dir.path().join("current.db"))
            .unwrap()
            .pragma_update(None, "user_version", 999)
            .unwrap();
        let error = Store::open(dir.path()).unwrap_err();
        assert!(error.message.contains("newer version"));
    }

    #[test]
    fn deleting_a_space_removes_its_simulations() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        store.insert_space("s", "Space", "").unwrap();
        store
            .insert_simulation("a", "s", "One", &SimulationConfig::default())
            .unwrap();
        assert_eq!(store.space("s").unwrap().simulation_count, 1);
        store.delete_space("s").unwrap();
        assert!(store.simulation("a").is_err());
        let missing = store.insert_simulation("b", "s", "Two", &SimulationConfig::default());
        assert_eq!(missing.unwrap_err(), ApiError::not_found("space"));
    }
}
