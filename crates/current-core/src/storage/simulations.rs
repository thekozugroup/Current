//! The simulations as the user sees and changes them: the list, new ones, their setup and the
//! keys that callers give them. What a run does to them is in `runs`.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, Row, params};

use super::{
    Store, found,
    rows::{from_json, json},
};
use crate::{
    error::{ApiError, ErrorReason},
    metrics::Headline,
    model::{CopiedFrom, Progress, Simulation, SimulationConfig, SimulationStatus, Usage},
    statement::{self, Origin},
    util::now,
};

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

impl Store {
    pub(crate) fn simulations(&self, space_id: Option<&str>) -> Result<Vec<Simulation>, ApiError> {
        self.read(|c| {
            let mut statement = c.prepare_cached(
                &format!("{SIMULATION} WHERE ?1 IS NULL OR s.space_id = ?1 ORDER BY s.created_at DESC, s.rowid DESC"),
            )?;
            let rows = statement.query_map([space_id], simulation_row)?;
            Ok(rows
                .map(|row| row.map(|simulation| self.ends.show(simulation)))
                .collect::<Result<_, _>>()?)
        })
    }

    pub(crate) fn simulation(&self, id: &str) -> Result<Simulation, ApiError> {
        self.read(|c| read_simulation(c, id))
            .map(|simulation| self.ends.show(simulation))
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

/// Every simulation, with the name of its original.
pub(super) const SIMULATION: &str = "SELECT s.*, o.name AS original_name FROM simulations s LEFT JOIN simulations o ON o.id = s.copied_from";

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

/// The simulation loaded as sample data, if it is still there.
pub(super) fn find_sample(connection: &Connection) -> Result<Option<Simulation>, ApiError> {
    Ok(connection
        .query_row(
            &format!("{SIMULATION} WHERE s.sample = 1 ORDER BY s.created_at LIMIT 1"),
            [],
            simulation_row,
        )
        .optional()?)
}

pub(super) fn insert_simulation(t: &Connection, new: &NewSimulation<'_>) -> Result<(), ApiError> {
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
pub(super) fn clear_run(t: &Connection, id: &str) -> Result<(), ApiError> {
    // Follows, posts, reactions, states and answers go with the agents.
    for table in ["agents", "themes", "issues"] {
        t.execute(
            &format!("DELETE FROM {table} WHERE simulation_id = ?1"),
            [id],
        )?;
    }
    Ok(())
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

fn origin_row(row: &Row<'_>) -> rusqlite::Result<Origin> {
    Ok(Origin {
        generated: row.get("statement_generated")?,
        factors: from_json(row, "statement_factors")?,
        question: row.get("statement_question")?,
    })
}

pub(super) fn simulation_row(row: &Row<'_>) -> rusqlite::Result<Simulation> {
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
