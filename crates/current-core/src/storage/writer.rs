//! What a run writes while it goes on. Each write checks that the run still owns the
//! simulation, so one that was deleted or taken over changes nothing.

use rusqlite::{OptionalExtension, Transaction, params};

use super::{
    Store,
    rows::{json, word},
    steps::{StepRecord, insert_step, insert_themes},
};
use crate::{
    error::{ApiError, Failure},
    metrics::Headline,
    model::{Progress, SimulationStatus, Theme, Usage},
    report::Report,
    util::{now, unix_seconds},
};

/// Write access for one run. Every write fails once the simulation was deleted or
/// taken over, which is how a run finds out that it should stop. None waits for somebody
/// else who is writing: it fails as busy at once, and the run decides what to do meanwhile.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Writer<'a> {
    pub store: &'a Store,
    pub id: &'a str,
    pub token: &'a str,
}

/// Answer to a heartbeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pulse {
    Continue,
    CancelRequested,
    /// Deleted, or marked as interrupted by another process.
    Lost,
}

/// Answer to a request that wants to be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Admission {
    /// It is counted and can go.
    Counted,
    /// The run already sent this many, which is all it may.
    AtLimit(u32),
    /// The run was cancelled, deleted or taken over.
    Stopped,
}

/// A run's usage as given, with the requests counted so far: [`Writer::count_request`] is
/// the only one that counts them.
const KEEP_CALLS: &str = "json_set(?3, '$.calls', json_extract(usage, '$.calls'))";

/// Whether a run may still write.
const GOING_ON: &str = "SELECT EXISTS (SELECT 1 FROM simulations WHERE id = ?1 AND run_token = ?2 AND status = 'running')";
/// The same for a run that is complete. Another process may have taken it for interrupted while
/// its end could not be stored. A new start or a new setup takes the token away.
const COMPLETE: &str = "SELECT EXISTS (SELECT 1 FROM simulations WHERE id = ?1 AND run_token = ?2
    AND (status = 'running' OR (status = 'failed' AND error_reason = 'interrupted')))";

impl Writer<'_> {
    fn write(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> Result<(), ApiError>,
    ) -> Result<(), ApiError> {
        self.write_if(GOING_ON, work)
    }

    fn write_if(
        &self,
        owned: &str,
        work: impl FnOnce(&Transaction<'_>) -> Result<(), ApiError>,
    ) -> Result<(), ApiError> {
        self.at_once(|t| {
            let owned: bool = t.query_row(owned, [self.id, self.token], |row| row.get(0))?;
            if !owned {
                return Err(ApiError::conflict("This run was stopped elsewhere."));
            }
            work(t)
        })
    }

    fn at_once<T>(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> Result<T, ApiError>,
    ) -> Result<T, ApiError> {
        self.store.write_if_free(work)?.ok_or_else(ApiError::busy)
    }

    pub(crate) fn heartbeat(&self) -> Result<Pulse, ApiError> {
        let cancel: Option<bool> = self.at_once(|t| {
            Ok(t.query_row(
                "UPDATE simulations SET heartbeat_at = ?3
                 WHERE id = ?1 AND run_token = ?2 AND status = 'running' RETURNING cancel_requested",
                params![self.id, self.token, unix_seconds()],
                |row| row.get(0),
            )
            .optional()?)
        })?;
        Ok(match cancel {
            None => Pulse::Lost,
            Some(true) => Pulse::CancelRequested,
            Some(false) => Pulse::Continue,
        })
    }

    /// Counts one request that is about to be sent, unless the run may not send it.
    pub(crate) fn count_request(&self, limit: Option<u32>) -> Result<Admission, ApiError> {
        self.at_once(|t| {
            let row: Option<(u32, bool)> = t
                .prepare_cached(
                    "SELECT json_extract(usage, '$.calls'), cancel_requested FROM simulations
                     WHERE id = ?1 AND run_token = ?2 AND status = 'running'",
                )?
                .query_row([self.id, self.token], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?;
            Ok(match (row, limit) {
                (None | Some((_, true)), _) => Admission::Stopped,
                (Some((sent, _)), Some(limit)) if sent >= limit => Admission::AtLimit(limit),
                (Some((sent, _)), _) => {
                    t.prepare_cached(
                        "UPDATE simulations SET usage = json_set(usage, '$.calls', ?2) WHERE id = ?1",
                    )?
                    .execute(params![self.id, sent.saturating_add(1)])?;
                    Admission::Counted
                }
            })
        })
    }

    pub(crate) fn brief(&self, proposition: &str, brief: &str) -> Result<(), ApiError> {
        self.write(|t| {
            t.execute(
                "UPDATE simulations SET proposition = ?2, brief = ?3 WHERE id = ?1",
                [self.id, proposition, brief],
            )?;
            Ok(())
        })
    }

    /// Stores how far the run is. Leaves the number of requests alone.
    pub(crate) fn progress(&self, progress: &Progress, usage: &Usage) -> Result<(), ApiError> {
        self.write(|t| {
            t.execute(
                &format!("UPDATE simulations SET progress = ?2, usage = {KEEP_CALLS}, updated_at = ?4 WHERE id = ?1"),
                params![self.id, json(progress)?, json(usage)?, now()],
            )?;
            Ok(())
        })
    }

    /// Stores the output of one step in one transaction.
    pub(crate) fn step(&self, record: &StepRecord) -> Result<(), ApiError> {
        self.write(|t| insert_step(t, self.id, record))
    }

    /// Stores the key numbers of a run that is over.
    pub(crate) fn headline(&self, headline: &Headline) -> Result<(), ApiError> {
        self.write_if(COMPLETE, |t| {
            t.execute(
                "UPDATE simulations SET headline = ?2 WHERE id = ?1",
                params![self.id, json(headline)?],
            )?;
            Ok(())
        })
    }

    /// Stores themes with the posts sorted into them, as `(post id, theme id)`, and marks
    /// the posts that could not be sorted.
    pub(crate) fn themes(
        &self,
        themes: &[Theme],
        assigned: &[(String, String)],
        unsorted: &[String],
    ) -> Result<(), ApiError> {
        self.write(|t| {
            insert_themes(t, self.id, themes)?;
            let mut statement = t.prepare_cached("UPDATE posts SET theme_id = ?2 WHERE id = ?1")?;
            for (post, theme) in assigned {
                statement.execute([post, theme])?;
            }
            let mut statement = t.prepare_cached("UPDATE posts SET unsorted = 1 WHERE id = ?1")?;
            for post in unsorted {
                statement.execute([post])?;
            }
            Ok(())
        })
    }

    /// Stores which group each open answer belongs to, as `(agent id, group)`, and marks the
    /// answers of the agents in `unsorted`, which could not be grouped.
    pub(crate) fn answer_groups(
        &self,
        outcome_id: &str,
        groups: &[(String, String)],
        unsorted: &[String],
    ) -> Result<(), ApiError> {
        self.write(|t| {
            let mut statement = t.prepare_cached(
                "UPDATE open_answers SET answer_group = ?3 WHERE agent_id = ?1 AND outcome_id = ?2",
            )?;
            for (agent, group) in groups {
                statement.execute([agent, outcome_id, group])?;
            }
            let mut statement = t.prepare_cached(
                "UPDATE open_answers SET unsorted = 1 WHERE agent_id = ?1 AND outcome_id = ?2",
            )?;
            for agent in unsorted {
                statement.execute([agent, outcome_id])?;
            }
            Ok(())
        })
    }

    pub(crate) fn report(&self, report: &Report) -> Result<(), ApiError> {
        self.write(|t| {
            t.execute(
                "UPDATE simulations SET report = ?2 WHERE id = ?1",
                params![self.id, json(report)?],
            )?;
            Ok(())
        })
    }

    /// Ends the run. Leaves the number of requests alone. A complete run ends as completed also
    /// when another process took it for interrupted.
    pub(crate) fn finish(
        &self,
        status: SimulationStatus,
        error: Option<&Failure>,
        progress: &Progress,
        usage: &Usage,
    ) -> Result<(), ApiError> {
        let owned = match status {
            SimulationStatus::Completed => COMPLETE,
            _ => GOING_ON,
        };
        self.write_if(owned, |t| {
            t.execute(
                &format!(
                    "UPDATE simulations SET status = ?2, error = ?5, remote_text = ?7, error_reason = ?8, progress = ?4, usage = {KEEP_CALLS},
                    run_token = NULL, cancel_requested = 0, finished_at = ?6, updated_at = ?6 WHERE id = ?1"
                ),
                params![
                    self.id,
                    status.as_str(),
                    json(usage)?,
                    json(progress)?,
                    error.map(|error| &error.message),
                    now(),
                    error.and_then(|error| error.remote.as_ref()),
                    error.and_then(|error| error.reason).map(|reason| word(&reason)).transpose()?
                ],
            )?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        model::SimulationConfig,
        statement::Origin,
        storage::{RunStart, TEST_SPACE, Wait, lock},
    };

    #[test]
    fn a_run_that_was_taken_over_stops_writing() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        store.insert_space(&TEST_SPACE).unwrap();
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

    /// Requests are counted one by one up to the limit, and nothing else changes the number.
    #[test]
    fn requests_are_counted_up_to_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        store.insert_space(&TEST_SPACE).unwrap();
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
