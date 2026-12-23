//! Reading and writing what a run produces.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use super::{
    NewSimulation, NewSpace, STALE_AFTER_SECS, Store, found, from_json, from_word, json, parsed,
    unreadable, word,
};
use crate::{
    error::{ApiError, ErrorCode, ErrorReason, Failure},
    metrics::{self, Headline},
    model::{
        Action, Agent, AgentState, Emotion, Follow, Issue, OpenAnswer, Phase, Post, Progress,
        Reaction, Simulation, SimulationConfig, SimulationStatus, Stage, Theme, Usage,
    },
    report::Report,
    statement::Origin,
    util::{from_unix_seconds, now, unix_seconds},
};

/// Everything stored about one run. Metrics are computed from this and nothing else.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RunData {
    pub config: SimulationConfig,
    pub usage: Usage,
    /// In creation order.
    pub agents: Vec<Agent>,
    pub follows: Vec<Follow>,
    /// Ordered by stage, round, then agent.
    pub states: Vec<AgentState>,
    /// Ordered by `seq`.
    pub posts: Vec<Post>,
    pub reactions: Vec<Reaction>,
    pub themes: Vec<Theme>,
    pub open_answers: Vec<OpenAnswer>,
    /// Posts that could not be sorted into themes, by id. Those that fit none are not here.
    pub unsorted_posts: HashSet<String>,
    /// The same for answers and groups, as `(outcome id, agent id)`.
    pub unsorted_answers: HashSet<(String, String)>,
    pub issues: Vec<Issue>,
    pub report: Option<Report>,
}

/// What a step of a run adds.
#[derive(Debug, Clone, Default)]
pub(crate) struct StepRecord {
    pub agents: Vec<Agent>,
    pub follows: Vec<Follow>,
    pub states: Vec<AgentState>,
    pub posts: Vec<Post>,
    pub reactions: Vec<Reaction>,
    pub open_answers: Vec<OpenAnswer>,
    pub issues: Vec<Issue>,
}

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

/// Whether work on the database may wait for somebody else who is writing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wait {
    /// Leave it for another time.
    Never,
    /// Up to 10 seconds, like any write.
    ForTurn,
}

/// The error of a run whose process was gone, or looked gone to another one.
pub const INTERRUPTED: &str =
    "Current stopped before this run was finished. Run it again to get the full result.";

impl Store {
    /// Moves a simulation to `running` and clears whatever an earlier run left. The setup
    /// has to be the one that was checked: another process may have changed it since. Only
    /// the seed is written to it. Returns the revision it has now.
    pub(crate) fn start_run(&self, start: &RunStart<'_>) -> Result<u32, ApiError> {
        self.write(|t| {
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
            super::same_revision(start.revision, revision)?;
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
            super::clear_run(t, start.id)?;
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
        })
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
    /// is [`Wait::Never`]: a list is not worth it, and the next one tries again.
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
                        run_token = NULL, finished_at = max(coalesce(?6, ?2), coalesce(started_at, '')),
                        updated_at = ?2
                     WHERE id = ?1 AND status = 'running' AND coalesce(heartbeat_at, 0) < ?3",
                    params![
                        id,
                        now(),
                        limit,
                        INTERRUPTED,
                        ErrorReason::Interrupted.as_str(),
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

    /// Loads everything a run stored, as one consistent snapshot.
    pub(crate) fn run_data(&self, id: &str) -> Result<RunData, ApiError> {
        self.loads
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.read(|c| load(c, id))
    }

    /// Adds a finished example in a space of its own, or finds the one that is there.
    /// One transaction, so asking twice at the same time still makes one.
    pub(crate) fn import_sample(
        &self,
        space: &NewSpace<'_>,
        id: &str,
        name: &str,
        data: &RunData,
        meta: &ImportMeta<'_>,
    ) -> Result<Option<Simulation>, ApiError> {
        self.write(|t| {
            if let Some(sample) = super::find_sample(t)? {
                return Ok(Some(sample));
            }
            super::insert_space(t, space)?;
            let new = NewSimulation {
                id,
                space_id: space.id,
                name,
                config: &data.config,
                origin: &Origin::of(&data.config, false),
                copied_from: None,
            };
            super::insert_simulation(t, &new)?;
            insert_themes(t, id, &data.themes)?;
            insert_step(
                t,
                id,
                &StepRecord {
                    agents: data.agents.clone(),
                    follows: data.follows.clone(),
                    states: data.states.clone(),
                    posts: data.posts.clone(),
                    reactions: data.reactions.clone(),
                    open_answers: data.open_answers.clone(),
                    issues: data.issues.clone(),
                },
            )?;
            let progress = Progress {
                phase: Phase::Done,
                round: data.config.rounds,
                total_rounds: data.config.rounds,
                fraction: 1.0,
                message: "Done".to_owned(),
                ..Progress::default()
            };
            let changed = t.execute(
                "UPDATE simulations SET status = 'completed', sample = 1, progress = ?2, usage = ?3,
                    headline = ?4, report = ?5, proposition = ?6, brief = ?7, provider_name = ?8,
                    model = ?9, started_at = ?10, finished_at = ?11, updated_at = ?11 WHERE id = ?1",
                params![
                    id,
                    json(&progress)?,
                    json(&data.usage)?,
                    json(meta.headline)?,
                    json(&data.report)?,
                    meta.proposition,
                    meta.brief,
                    meta.provider_name,
                    meta.model,
                    meta.started_at,
                    meta.finished_at,
                ],
            )?;
            found(changed, "simulation")?;
            Ok(None)
        })
    }
}

/// Fields of an imported run that live on the simulation itself.
#[derive(Debug, Clone)]
pub(crate) struct ImportMeta<'a> {
    pub headline: &'a Headline,
    pub proposition: &'a str,
    pub brief: &'a str,
    pub provider_name: &'a str,
    pub model: &'a str,
    pub started_at: &'a str,
    pub finished_at: &'a str,
}

impl Writer<'_> {
    fn write(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> Result<(), ApiError>,
    ) -> Result<(), ApiError> {
        self.at_once(|t| {
            let owned: bool = t.query_row(
                "SELECT EXISTS (SELECT 1 FROM simulations WHERE id = ?1 AND run_token = ?2 AND status = 'running')",
                [self.id, self.token],
                |row| row.get(0),
            )?;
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

    pub(crate) fn headline(&self, headline: &Headline) -> Result<(), ApiError> {
        self.write(|t| {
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

    /// Ends the run. Leaves the number of requests alone.
    pub(crate) fn finish(
        &self,
        status: SimulationStatus,
        error: Option<&Failure>,
        progress: &Progress,
        usage: &Usage,
    ) -> Result<(), ApiError> {
        self.write(|t| {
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
                    error.and_then(|error| error.reason).map(ErrorReason::as_str)
                ],
            )?;
            Ok(())
        })
    }
}

fn insert_themes(t: &Transaction<'_>, id: &str, themes: &[Theme]) -> Result<(), ApiError> {
    for (position, theme) in themes.iter().enumerate() {
        t.execute(
            "INSERT INTO themes (id, simulation_id, position, title, summary) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![theme.id, id, position as i64, theme.title, theme.summary],
        )?;
    }
    Ok(())
}

fn insert_step(t: &Transaction<'_>, id: &str, record: &StepRecord) -> Result<(), ApiError> {
    if !record.agents.is_empty() {
        let present: i64 = t.query_row(
            "SELECT count(*) FROM agents WHERE simulation_id = ?1",
            [id],
            |row| row.get(0),
        )?;
        let mut statement = t.prepare_cached(
            "INSERT INTO agents (id, simulation_id, position, name, age, occupation, location, traits, bio, influence, activity, segment_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        )?;
        for (position, agent) in (present..).zip(&record.agents) {
            statement.execute(params![
                agent.id,
                id,
                position,
                agent.name,
                agent.age,
                agent.occupation,
                agent.location,
                json(&agent.traits)?,
                agent.bio,
                agent.influence,
                agent.activity,
                agent.segment_id,
            ])?;
        }
    }
    let mut follow =
        t.prepare_cached("INSERT INTO follows (follower_id, followee_id) VALUES (?1, ?2)")?;
    for link in &record.follows {
        follow.execute([&link.follower_id, &link.followee_id])?;
    }
    let mut post = t.prepare_cached(
        "INSERT INTO posts (id, simulation_id, seq, round, agent_id, kind, parent_id, content, theme_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )?;
    for item in &record.posts {
        post.execute(params![
            item.id,
            id,
            item.seq,
            item.round,
            item.agent_id,
            word(&item.kind)?,
            item.parent_id,
            item.content,
            item.theme_id,
        ])?;
    }
    // The first reaction to a post counts. Replacing it would rewrite an earlier round.
    let mut reaction = t.prepare_cached(
        "INSERT INTO reactions (agent_id, post_id, round, kind) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT DO NOTHING",
    )?;
    for item in &record.reactions {
        reaction.execute(params![
            item.agent_id,
            item.post_id,
            item.round,
            word(&item.kind)?
        ])?;
    }
    let mut state = t.prepare_cached(
        "INSERT INTO agent_states (agent_id, stage, round, stance, sentiment, emotion, confidence, action, answers, reason, kept_stance, unclear, copied_example)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
    )?;
    for item in &record.states {
        state.execute(params![
            item.agent_id,
            item.stage.as_str(),
            item.round,
            item.stance,
            item.sentiment,
            item.emotion.map(Emotion::as_str),
            item.confidence,
            item.action.as_str(),
            json(&item.answers)?,
            item.reason,
            item.kept_stance,
            json(&item.unclear)?,
            item.copied_example,
        ])?;
    }
    let mut answer = t.prepare_cached(
        "INSERT INTO open_answers (agent_id, outcome_id, text, answer_group) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for item in &record.open_answers {
        answer.execute(params![
            item.agent_id,
            item.outcome_id,
            item.text,
            item.group
        ])?;
    }
    let mut issue = t.prepare_cached(
        "INSERT INTO issues (simulation_id, phase, round, agent_id, message, remote_text) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for item in &record.issues {
        issue.execute(params![
            id,
            word(&item.phase)?,
            item.round,
            item.agent_id,
            item.message,
            item.remote_text
        ])?;
    }
    Ok(())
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

fn load(c: &Connection, id: &str) -> Result<RunData, ApiError> {
    let (config, usage, report) = c
        .query_row(
            "SELECT config, usage, report FROM simulations WHERE id = ?1",
            [id],
            |row| {
                Ok((
                    from_json(row, "config")?,
                    from_json(row, "usage")?,
                    row.get::<_, Option<String>>("report")?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found("simulation"))?;

    let agents = c
        .prepare_cached("SELECT * FROM agents WHERE simulation_id = ?1 ORDER BY position")?
        .query_map([id], agent_row)?
        .collect::<Result<_, _>>()?;
    let follows = c
        .prepare_cached(
            "SELECT f.* FROM follows f JOIN agents a ON a.id = f.follower_id
             WHERE a.simulation_id = ?1 ORDER BY f.follower_id, f.followee_id",
        )?
        .query_map([id], follow_row)?
        .collect::<Result<_, _>>()?;
    let mut states: Vec<AgentState> = c
        .prepare_cached(
            "SELECT s.* FROM agent_states s JOIN agents a ON a.id = s.agent_id
             WHERE a.simulation_id = ?1 ORDER BY s.round, a.position",
        )?
        .query_map([id], state_row)?
        .collect::<Result<_, _>>()?;
    // Stable, so agents keep their order.
    states.sort_by_key(|state| (state.stage, state.round));
    let posts = c
        .prepare_cached("SELECT * FROM posts WHERE simulation_id = ?1 ORDER BY seq")?
        .query_map([id], post_row)?
        .collect::<Result<_, _>>()?;
    let reactions = c
        .prepare_cached(
            "SELECT r.* FROM reactions r JOIN agents a ON a.id = r.agent_id
             WHERE a.simulation_id = ?1 ORDER BY r.round, a.position",
        )?
        .query_map([id], reaction_row)?
        .collect::<Result<_, _>>()?;
    let themes = c
        .prepare_cached("SELECT * FROM themes WHERE simulation_id = ?1 ORDER BY position")?
        .query_map([id], theme_row)?
        .collect::<Result<_, _>>()?;
    let open_answers = c
        .prepare_cached(
            "SELECT o.* FROM open_answers o JOIN agents a ON a.id = o.agent_id
             WHERE a.simulation_id = ?1 ORDER BY o.outcome_id, a.position",
        )?
        .query_map([id], |row| {
            Ok(OpenAnswer {
                outcome_id: row.get("outcome_id")?,
                agent_id: row.get("agent_id")?,
                text: row.get("text")?,
                group: row.get("answer_group")?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let unsorted_posts = c
        .prepare_cached("SELECT id FROM posts WHERE simulation_id = ?1 AND unsorted")?
        .query_map([id], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    let unsorted_answers = c
        .prepare_cached(
            "SELECT o.outcome_id, o.agent_id FROM open_answers o JOIN agents a ON a.id = o.agent_id
             WHERE a.simulation_id = ?1 AND o.unsorted",
        )?
        .query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut issues: Vec<Issue> = c
        .prepare_cached("SELECT * FROM issues WHERE simulation_id = ?1 ORDER BY id")?
        .query_map([id], |row| {
            Ok(Issue {
                phase: from_word(row, "phase")?,
                round: row.get("round")?,
                agent_id: row.get("agent_id")?,
                message: row.get("message")?,
                remote_text: row.get("remote_text")?,
            })
        })?
        .collect::<Result<_, _>>()?;
    // The numbers do not depend on the report, so they stay. That it is gone is said.
    let report = match report.map(|text| serde_json::from_str(&text)).transpose() {
        Ok(report) => report.flatten(),
        Err(_) => {
            issues.push(Issue {
                phase: Phase::Report,
                round: None,
                agent_id: None,
                message: "The written report could not be read, so it is left out.".to_owned(),
                remote_text: None,
            });
            None
        }
    };
    Ok(RunData {
        config,
        usage,
        agents,
        follows,
        states,
        posts,
        reactions,
        themes,
        open_answers,
        unsorted_posts,
        unsorted_answers,
        issues,
        report,
    })
}

pub(super) fn agent_row(row: &Row<'_>) -> rusqlite::Result<Agent> {
    Ok(Agent {
        id: row.get("id")?,
        name: row.get("name")?,
        age: row.get("age")?,
        occupation: row.get("occupation")?,
        location: row.get("location")?,
        traits: from_json(row, "traits")?,
        bio: row.get("bio")?,
        influence: row.get("influence")?,
        activity: row.get("activity")?,
        segment_id: row.get("segment_id")?,
    })
}

pub(super) fn follow_row(row: &Row<'_>) -> rusqlite::Result<Follow> {
    Ok(Follow {
        follower_id: row.get("follower_id")?,
        followee_id: row.get("followee_id")?,
    })
}

pub(super) fn state_row(row: &Row<'_>) -> rusqlite::Result<AgentState> {
    let emotion: Option<String> = row.get("emotion")?;
    let emotion = emotion.map(|word| Emotion::parse(&word).ok_or(unreadable("emotion")));
    Ok(AgentState {
        agent_id: row.get("agent_id")?,
        stage: parsed(row, "stage", Stage::parse)?,
        round: row.get("round")?,
        stance: row.get("stance")?,
        sentiment: row.get("sentiment")?,
        emotion: emotion.transpose()?,
        confidence: row.get("confidence")?,
        action: parsed(row, "action", Action::parse)?,
        answers: from_json(row, "answers")?,
        reason: row.get("reason")?,
        kept_stance: row.get("kept_stance")?,
        unclear: from_json(row, "unclear")?,
        copied_example: row.get("copied_example")?,
    })
}

pub(super) fn post_row(row: &Row<'_>) -> rusqlite::Result<Post> {
    Ok(Post {
        id: row.get("id")?,
        seq: row.get("seq")?,
        round: row.get("round")?,
        agent_id: row.get("agent_id")?,
        kind: from_word(row, "kind")?,
        parent_id: row.get("parent_id")?,
        content: row.get("content")?,
        theme_id: row.get("theme_id")?,
    })
}

pub(super) fn reaction_row(row: &Row<'_>) -> rusqlite::Result<Reaction> {
    Ok(Reaction {
        agent_id: row.get("agent_id")?,
        post_id: row.get("post_id")?,
        round: row.get("round")?,
        kind: from_word(row, "kind")?,
    })
}

pub(super) fn theme_row(row: &Row<'_>) -> rusqlite::Result<Theme> {
    Ok(Theme {
        id: row.get("id")?,
        title: row.get("title")?,
        summary: row.get("summary")?,
    })
}
