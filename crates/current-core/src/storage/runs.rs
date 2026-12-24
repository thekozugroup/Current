//! The life of a run as others see it: its start, a request to stop it, and its end when its
//! process went away. What the run itself writes is in `writer`.

use rusqlite::{Connection, OptionalExtension, Transaction, params};

use super::{
    Store, Wait,
    rows::{from_json, json, word},
    run_data::load,
    simulations::{clear_run, same_revision},
};
use crate::{
    error::{ApiError, ErrorCode, ErrorReason},
    metrics,
    model::{Phase, Progress, SimulationConfig, SimulationStatus, Usage},
    util::{from_unix_seconds, now, unix_seconds},
};

/// A run whose heartbeat is older than this has lost its process.
const STALE_AFTER_SECS: i64 = 90;

/// What is known when a run starts.
#[derive(Debug, Clone)]
pub(crate) struct RunStart<'a> {
    pub id: &'a str,
    pub token: &'a str,
    /// The stored setup, as it was when it was checked.
    pub config: &'a SimulationConfig,
    /// The seed to run with.
    pub seed: u32,
    /// The revision the caller wants to run, if it says.
    pub revision: Option<u32>,
    /// Requests this setup is planned to take, and cannot pass without retries.
    pub calls: (u32, u32),
    /// Most requests the caller allows.
    pub max_calls: Option<u32>,
    pub provider_name: &'a str,
    pub model: &'a str,
}

/// The error of a run whose process was gone, or looked gone to another one.
pub const INTERRUPTED: &str =
    "Current stopped before this run was finished. Run it again to get the full result.";

impl Store {
    /// Moves a simulation to `running` and clears whatever an earlier run left. The setup
    /// has to be the one that was checked: another process may have changed it since. Only
    /// the seed is written to it. Returns the revision it has now.
    pub(crate) fn start_run(&self, start: &RunStart<'_>) -> Result<u32, ApiError> {
        let revision = self.write(|t| {
            let stored: Option<(SimulationStatus, SimulationConfig, u32)> = t
                .query_row(
                    "SELECT status, config, revision FROM simulations WHERE id = ?1",
                    [start.id],
                    |row| {
                        // One that cannot be read counts as failed, see `simulation_row`.
                        let status: String = row.get("status")?;
                        let status = SimulationStatus::parse(&status);
                        Ok((
                            status.unwrap_or(SimulationStatus::Failed),
                            from_json(row, "config")?,
                            row.get("revision")?,
                        ))
                    },
                )
                .optional()?;
            let (status, config, revision) =
                stored.ok_or_else(|| ApiError::not_found("simulation"))?;
            match status {
                SimulationStatus::Running => {
                    return Err(ApiError::conflict("This simulation is already running.")
                        .because(ErrorReason::AlreadyRunning));
                }
                SimulationStatus::Completed => {
                    return Err(ApiError::conflict(
                        "This simulation is finished. Duplicate it to run it again.",
                    )
                    .because(ErrorReason::AlreadyCompleted));
                }
                SimulationStatus::Draft
                | SimulationStatus::Failed
                | SimulationStatus::Cancelled => {}
            }
            same_revision(start.revision, revision)?;
            if config != *start.config {
                return Err(ApiError::conflict(
                    "The setup changed while the run was starting, so it did not start. Check the setup and run it again.",
                )
                .because(ErrorReason::RevisionChanged));
            }
            let (planned, most) = start.calls;
            if let Some(limit) = start.max_calls
                && most > limit
            {
                return Err(ApiError::new(
                    ErrorCode::OverLimit,
                    format!(
                        "This run could send up to {most} requests to the endpoint ({planned} planned), more than the limit of {limit}, so it did not start. Use fewer people or rounds, or raise the limit."
                    ),
                ));
            }
            clear_run(t, start.id)?;
            let progress = Progress {
                phase: Phase::Preparing,
                total_rounds: start.config.rounds,
                message: "Starting".to_owned(),
                ..Progress::default()
            };
            t.execute(
                "UPDATE simulations SET status = 'running', config = json_set(config, '$.seed', ?2),
                    revision = revision + 1, progress = ?3, usage = ?4,
                    error = NULL, error_reason = NULL, remote_text = NULL, headline = NULL, report = NULL, proposition = '', brief = '',
                    provider_name = ?5, model = ?6, run_token = ?7, heartbeat_at = ?8,
                    cancel_requested = 0, started_at = ?9, finished_at = NULL, updated_at = ?9
                 WHERE id = ?1",
                params![
                    start.id,
                    start.seed,
                    json(&progress)?,
                    json(&Usage::default())?,
                    start.provider_name,
                    start.model,
                    start.token,
                    unix_seconds(),
                    now(),
                ],
            )?;
            Ok(revision + 1)
        })?;
        self.run_started(start.id, start.token);
        Ok(revision)
    }

    /// Asks the process that owns a run to stop it. `false` when there is no run, `None`
    /// when `wait` kept it from asking.
    pub(crate) fn request_cancel(&self, id: &str, wait: Wait) -> Result<Option<bool>, ApiError> {
        self.write_waiting(wait, |t| {
            let changed = t.execute(
                "UPDATE simulations SET cancel_requested = 1 WHERE id = ?1 AND status = 'running'",
                [id],
            )?;
            Ok(changed > 0)
        })
    }

    /// Marks runs whose process is gone as failed. `mine` are runs this process is
    /// working on, which are alive even if the computer was asleep. Never waits when `wait`
    /// is [`Wait::Never`]: a list is not worth it, and the next one tries again. The run keeps
    /// its token, because it may be complete and only unable to store that, see
    /// [`super::Writer::finish`].
    pub(crate) fn sweep_stale(&self, mine: &[String], wait: Wait) -> Result<(), ApiError> {
        let limit = unix_seconds() - STALE_AFTER_SECS;
        let mut stale: Vec<(String, Option<i64>)> = self.read(|c| {
            Ok(c.prepare_cached(
                "SELECT id, heartbeat_at FROM simulations
                 WHERE status = 'running' AND coalesce(heartbeat_at, 0) < ?1",
            )?
            .query_map([limit], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?)
        })?;
        stale.retain(|(id, _)| !mine.contains(id));
        if stale.is_empty() {
            return Ok(());
        }
        let mark = |t: &Transaction<'_>| {
            for (id, last_beat) in &stale {
                // The run ended when its process did, not when somebody looked. The beat has
                // whole seconds, so it can seem to lie before the start.
                let ended = last_beat.and_then(from_unix_seconds);
                let marked = t.execute(
                    "UPDATE simulations SET status = 'failed', error = ?4, error_reason = ?5,
                        finished_at = max(coalesce(?6, ?2), coalesce(started_at, '')),
                        updated_at = ?2
                     WHERE id = ?1 AND status = 'running' AND coalesce(heartbeat_at, 0) < ?3",
                    params![
                        id,
                        now(),
                        limit,
                        INTERRUPTED,
                        word(&ErrorReason::Interrupted)?,
                        ended
                    ],
                )?;
                // The run itself does this only when it is over. A list can do without it.
                if marked > 0
                    && let Err(error) = keep_headline(t, id)
                {
                    let doing = "keeping the numbers of an interrupted run";
                    self.trace.dropped(doing, &error);
                }
            }
            Ok(())
        };
        self.write_waiting(wait, mark).map(|_| ())
    }
}

/// Stores the key numbers of a run that was interrupted.
fn keep_headline(c: &Connection, id: &str) -> Result<(), ApiError> {
    if let Some(results) = metrics::compute(id, SimulationStatus::Failed, &load(c, id)?) {
        c.execute(
            "UPDATE simulations SET headline = ?2 WHERE id = ?1",
            params![id, json(&metrics::headline(&results))?],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        statement::Origin,
        storage::{TEST_SPACE, Writer},
    };

    #[test]
    fn a_new_start_and_a_new_setup_forget_the_old_error() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        store.insert_space(&TEST_SPACE).unwrap();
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
        store.insert_space(&TEST_SPACE).unwrap();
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
}
