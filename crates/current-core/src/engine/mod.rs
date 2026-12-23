//! The run pipeline: prepare, population, first answers, discussion, final poll,
//! themes and report.
//!
//! Each step reads a snapshot, calls the model for many agents at once and stores its
//! output in one transaction, so the result does not depend on the order in which
//! replies arrive. A failed call costs one agent one turn. A run fails only when the
//! endpoint cannot be used.

mod estimate;
mod feed;
mod network;
mod parse;
mod population;
pub(crate) mod prompts;

use std::{
    collections::{HashMap, HashSet},
    future::Future,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use futures_util::{StreamExt, stream};
use serde_json::Value;
use tokio_util::sync::CancellationToken;

use self::{
    estimate::active_in_round,
    population::{BATCH, Skeleton},
    prompts::{FeedItem, Memory, Prompt, Scene, Turn},
};
use crate::{
    error::ApiError,
    metrics,
    model::{
        Action, Agent, AgentState, Emotion, Event, Issue, OpenAnswer, Phase, Post, PostKind,
        Progress, Reaction, ReactionKind, Segment, SimulationConfig, SimulationStatus, Stage,
        Usage,
    },
    providers::{
        ChatRequest, ModelClient, Role,
        json::{AskError, ask},
    },
    report::{themes, written},
    storage::{Pulse, StepRecord, Store, Writer},
    util::{Rng, clip, new_id, one_line},
};

pub use estimate::{CallBreakdown, Estimate, SegmentSize, estimate};
pub(crate) use network::follow_network;

/// Temperature for preparation, themes and the report.
pub(crate) const STEADY: f64 = 0.3;
/// How often a run shows that it is alive and checks whether to stop.
const HEARTBEAT: Duration = Duration::from_secs(2);
/// Least time between two progress writes.
const PROGRESS_EVERY: Duration = Duration::from_millis(250);

/// Everything a run needs. Lives until the run ends.
pub(crate) struct Run {
    pub store: Arc<Store>,
    pub client: Arc<dyn ModelClient>,
    pub id: String,
    pub token: String,
    pub config: SimulationConfig,
    pub model: String,
    pub seed: u64,
    /// Cancelled by the user, by the heartbeat, or when the endpoint is unusable.
    pub stop: CancellationToken,
    pub live: Mutex<Live>,
}

/// The parts of a run that change.
#[derive(Debug)]
pub(crate) struct Live {
    started: Instant,
    usage: Usage,
    progress: Progress,
    written: Option<Instant>,
    /// Calls finished, for the overall fraction.
    done: u32,
    expected: u32,
    failures_in_a_row: u32,
    fatal: Option<String>,
    /// The simulation is no longer ours to write to.
    lost: bool,
}

impl Live {
    pub(crate) fn new(config: &SimulationConfig) -> Self {
        Self {
            started: Instant::now(),
            usage: Usage::default(),
            progress: Progress {
                total_rounds: config.rounds,
                ..Progress::default()
            },
            written: None,
            done: 0,
            expected: estimate(config).calls,
            failures_in_a_row: 0,
            fatal: None,
            lost: false,
        }
    }
}

/// Why the pipeline ended early.
#[derive(Debug)]
pub(crate) enum Stop {
    /// Cancelled, or lost to another process.
    Cancelled,
    /// Cannot go on.
    Failed(String),
}

impl From<ApiError> for Stop {
    fn from(error: ApiError) -> Self {
        Self::Failed(error.message)
    }
}

type Step<T> = Result<T, Stop>;

/// Why one call gave nothing.
pub(crate) enum CallError {
    /// The run is stopping, so the call was dropped.
    Stopped,
    /// The call failed for good.
    Failed(String),
}

impl Run {
    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn writer(&self) -> Writer<'_> {
        Writer {
            store: &self.store,
            id: &self.id,
            token: &self.token,
        }
    }

    /// Runs the pipeline to its end and records how it ended.
    pub(crate) async fn execute(self: Arc<Self>) {
        let heart = tokio::spawn(Arc::clone(&self).beat());
        let pipeline = tokio::spawn({
            let run = Arc::clone(&self);
            async move { run.pipeline().await }
        });
        let ended = pipeline.await.unwrap_or_else(|_| {
            Err(Stop::Failed(
                "Something went wrong inside Current. Run the simulation again.".to_owned(),
            ))
        });
        heart.abort();

        let (status, error) = {
            let live = self.live();
            if live.lost {
                return;
            }
            match (ended, &live.fatal) {
                (Ok(()), _) => (SimulationStatus::Completed, None),
                (Err(_), Some(fatal)) => (SimulationStatus::Failed, Some(fatal.clone())),
                (Err(Stop::Cancelled), None) => (SimulationStatus::Cancelled, None),
                (Err(Stop::Failed(message)), None) => (SimulationStatus::Failed, Some(message)),
            }
        };
        // When even this fails, the missing heartbeat marks the run as interrupted.
        let _ = self.refresh_headline(status);
        let (progress, usage) = {
            let mut live = self.live();
            live.usage.duration_ms = elapsed_ms(live.started);
            if status == SimulationStatus::Completed {
                live.progress.phase = Phase::Done;
                live.progress.fraction = 1.0;
                live.progress.message = "Done".to_owned();
            }
            (live.progress.clone(), live.usage.clone())
        };
        let _ = self
            .writer()
            .finish(status, error.as_deref(), &progress, &usage);
    }

    /// Shows that the run is alive, and notices a cancel request from another process.
    async fn beat(self: Arc<Self>) {
        loop {
            match self.writer().heartbeat() {
                Ok(Pulse::Continue) => {}
                Ok(Pulse::CancelRequested) => self.stop.cancel(),
                Ok(Pulse::Lost) => {
                    self.live().lost = true;
                    self.stop.cancel();
                    return;
                }
                // A busy disk is not a reason to stop. The next beat tries again.
                Err(_) => {}
            }
            tokio::time::sleep(HEARTBEAT).await;
        }
    }

    /// Sends one request for JSON. Counts usage, and stops the run when the endpoint
    /// turns out to be unusable.
    pub(crate) async fn call<T>(
        &self,
        (system, user): Prompt,
        temperature: f64,
        max_tokens: u32,
        read: impl Fn(&Value) -> Result<T, String>,
    ) -> Result<T, CallError> {
        let request = ChatRequest {
            model: self.model.clone(),
            system,
            turns: vec![(Role::User, user)],
            temperature,
            max_tokens,
            json: true,
        };
        let mut usage = Usage::default();
        let result = tokio::select! {
            biased;
            () = self.stop.cancelled() => None,
            result = ask(self.client.as_ref(), request, &mut usage, read) => Some(result),
        };

        let mut live = self.live();
        live.usage.calls += usage.calls;
        live.usage.prompt_tokens += usage.prompt_tokens;
        live.usage.completion_tokens += usage.completion_tokens;
        let error = match result {
            None => return Err(CallError::Stopped),
            Some(Ok(value)) => {
                live.failures_in_a_row = 0;
                live.done += 1;
                return Ok(value);
            }
            Some(Err(error)) => error,
        };
        live.usage.failed_calls += 1;
        live.failures_in_a_row += 1;
        live.done += 1;
        let hopeless = matches!(&error, AskError::Provider(error) if error.is_fatal());
        // One odd reply is no reason to stop, but nothing except failures is.
        let patience = if hopeless {
            3
        } else {
            (self.config.concurrency * 2).max(8)
        };
        if live.failures_in_a_row >= patience && live.fatal.is_none() {
            live.fatal = Some(error.to_string());
            self.stop.cancel();
        }
        Err(CallError::Failed(error.to_string()))
    }

    /// Runs one future per item, `concurrency` at a time, and returns the results in the
    /// order of the items.
    pub(crate) async fn each<I, T, F>(&self, items: Vec<I>, work: impl Fn(I) -> F) -> Vec<T>
    where
        F: Future<Output = T>,
    {
        let work = &work;
        let mut results: Vec<(usize, T)> = stream::iter(items.into_iter().enumerate())
            .map(|(index, item)| async move { (index, work(item).await) })
            .buffer_unordered(self.config.concurrency.max(1) as usize)
            .inspect(|_| self.tick())
            .collect()
            .await;
        results.sort_by_key(|(index, _)| *index);
        results.into_iter().map(|(_, result)| result).collect()
    }

    pub(crate) fn begin(&self, phase: Phase, steps: usize, message: &str) -> Step<()> {
        if self.stop.is_cancelled() {
            return Err(Stop::Cancelled);
        }
        let mut live = self.live();
        live.progress.phase = phase;
        live.progress.step_done = 0;
        live.progress.step_total = u32::try_from(steps).unwrap_or(u32::MAX);
        message.clone_into(&mut live.progress.message);
        live.written = None;
        drop(live);
        self.save_progress();
        Ok(())
    }

    fn tick(&self) {
        let mut live = self.live();
        live.progress.step_done = (live.progress.step_done + 1).min(live.progress.step_total);
        drop(live);
        self.save_progress();
    }

    fn save_progress(&self) {
        let (progress, usage) = {
            let mut live = self.live();
            if live.written.is_some_and(|at| at.elapsed() < PROGRESS_EVERY) {
                return;
            }
            live.written = Some(Instant::now());
            live.usage.duration_ms = elapsed_ms(live.started);
            let fraction = f64::from(live.done) / f64::from(live.expected.max(1));
            live.progress.fraction = live
                .progress
                .fraction
                .max(crate::util::round_to(fraction.min(0.99), 3));
            (live.progress.clone(), live.usage.clone())
        };
        // Progress is a courtesy. Losing one update must not end a run.
        let _ = self.writer().progress(&progress, &usage);
    }

    fn refresh_headline(&self, status: SimulationStatus) -> Result<(), ApiError> {
        let data = self.store.run_data(&self.id)?;
        if let Some(results) = metrics::compute(&self.id, status, &data) {
            self.writer().headline(&metrics::headline(&results))?;
        }
        Ok(())
    }

    /// Ends the step when the run is stopping. Called after its output is stored.
    fn checkpoint(&self) -> Step<()> {
        let _ = self.refresh_headline(SimulationStatus::Running);
        if self.stop.is_cancelled() {
            Err(Stop::Cancelled)
        } else {
            Ok(())
        }
    }

    pub(crate) fn note(&self, phase: Phase, message: String) -> Result<(), ApiError> {
        self.writer().step(&StepRecord {
            issues: vec![Issue {
                phase,
                round: None,
                agent_id: None,
                message,
            }],
            ..StepRecord::default()
        })
    }

    async fn pipeline(&self) -> Step<()> {
        let (proposition, brief) = self.prepare().await?;
        let scene = Scene {
            config: &self.config,
            proposition: &proposition,
            brief: &brief,
        };
        let agents = self.populate(&scene).await?;
        let mut society = Society::new(agents, &self.config);
        society.follows = self.connect(&society.agents)?;

        let discussed = self.config.rounds > 0;
        self.poll(&scene, &mut society, Stage::Baseline, !discussed)
            .await?;
        if self.config.stability_check {
            self.poll(&scene, &mut society, Stage::Stability, false)
                .await?;
        }
        for round in 1..=self.config.rounds {
            self.discuss(&scene, &mut society, round).await?;
        }
        if discussed {
            self.poll(&scene, &mut society, Stage::Final, true).await?;
        }
        themes::run(self, &proposition).await?;
        written::run(self, &proposition).await
    }

    async fn prepare(&self) -> Step<(String, String)> {
        self.begin(Phase::Preparing, 1, "Preparing the scenario")?;
        let read = |value: &Value| {
            let text = |key: &str| {
                parse::text(&value[key]).ok_or_else(|| format!("the key \"{key}\" is missing"))
            };
            let proposition = one_line(&text("proposition")?);
            Ok((clip(&proposition, 240), clip(&text("brief")?, 1200)))
        };
        let (written, brief) = self
            .call(prompts::prepare(&self.config), STEADY, 2048, read)
            .await
            .map_err(CallError::into_stop)?;
        self.tick();
        let own = one_line(&self.config.proposition);
        let proposition = if own.is_empty() { written } else { own };
        self.writer().brief(&proposition, &brief)?;
        Ok((proposition, brief))
    }

    async fn populate(&self, scene: &Scene<'_>) -> Step<Vec<Agent>> {
        let skeletons = population::skeletons(&self.config, self.seed);
        let batch = |people: Vec<(usize, Skeleton)>| -> Vec<Vec<(usize, Skeleton)>> {
            people
                .chunk_by(|a, b| a.1.segment == b.1.segment)
                .flat_map(|segment| segment.chunks(BATCH))
                .map(<[_]>::to_vec)
                .collect()
        };
        let mut open: Vec<(usize, Skeleton)> = skeletons.into_iter().enumerate().collect();
        let mut done = Vec::new();
        let mut last_error = String::new();
        // The second pass asks again for people the first one left out.
        for pass in 0..2 {
            let batches = batch(std::mem::take(&mut open));
            if batches.is_empty() {
                break;
            }
            let message = if pass == 0 {
                "Writing personas"
            } else {
                "Writing the remaining personas"
            };
            self.begin(Phase::Population, batches.len(), message)?;
            let results = self
                .each(batches, |people| async move {
                    let prompt = prompts::population(scene, &people);
                    let size = people.len();
                    let read = |value: &Value| population::read_batch(value, size);
                    let tokens = 800 + 250 * size as u32;
                    let result = self
                        .call(prompt, self.config.temperature, tokens.max(2048), read)
                        .await;
                    (people, result)
                })
                .await;
            for (people, result) in results {
                match result {
                    Ok(sketches) => {
                        for (person, sketch) in people.into_iter().zip(sketches) {
                            match sketch {
                                Some(sketch) => done.push((person, sketch)),
                                None => open.push(person),
                            }
                        }
                    }
                    Err(CallError::Stopped) => return Err(Stop::Cancelled),
                    Err(CallError::Failed(message)) => {
                        last_error = message;
                        open.extend(people);
                    }
                }
            }
        }
        if done.len() < 2 {
            return Err(Stop::Failed(format!(
                "The model could not write the personas. {last_error}"
            )));
        }
        done.sort_by_key(|((index, _), _)| *index);
        let people = done
            .into_iter()
            .map(|((_, skeleton), sketch)| (skeleton, sketch))
            .collect();
        let agents = population::assemble(people, &self.config.population.segments, self.seed);
        let issues = if open.is_empty() {
            Vec::new()
        } else {
            vec![Issue {
                phase: Phase::Population,
                round: None,
                agent_id: None,
                message: format!(
                    "{} of {} people could not be written. {last_error}",
                    open.len(),
                    self.config.population.size
                )
                .trim_end()
                .to_owned(),
            }]
        };
        self.writer().step(&StepRecord {
            agents: agents.clone(),
            issues,
            ..StepRecord::default()
        })?;
        Ok(agents)
    }

    fn connect(&self, agents: &[Agent]) -> Step<HashMap<String, HashSet<String>>> {
        let follows = network::follow_network(agents, self.seed);
        let mut by_follower: HashMap<String, HashSet<String>> = HashMap::new();
        for link in &follows {
            by_follower
                .entry(link.follower_id.clone())
                .or_default()
                .insert(link.followee_id.clone());
        }
        self.writer().step(&StepRecord {
            follows,
            ..StepRecord::default()
        })?;
        Ok(by_follower)
    }

    /// Asks every agent in private.
    async fn poll(
        &self,
        scene: &Scene<'_>,
        society: &mut Society,
        stage: Stage,
        ask_open: bool,
    ) -> Step<()> {
        let (phase, message) = match stage {
            Stage::Baseline => (Phase::Baseline, "Collecting first reactions"),
            Stage::Stability => (Phase::Stability, "Asking again to check stability"),
            Stage::Round | Stage::Final => (Phase::Final, "Taking the final poll"),
        };
        self.begin(phase, society.agents.len(), message)?;
        let asked: Vec<usize> = (0..society.agents.len()).collect();
        let people = &*society;
        let results = self
            .each(asked, |index| async move {
                let agent = &people.agents[index];
                let memory = (stage == Stage::Final).then(|| people.memory(index));
                let events: Vec<&Event> = if stage == Stage::Final {
                    self.config.events.iter().collect()
                } else {
                    Vec::new()
                };
                let prompt = prompts::private(
                    scene,
                    (index, agent),
                    self.segment(agent),
                    self.seed,
                    &events,
                    memory.as_ref(),
                    ask_open,
                );
                let read = |value: &Value| read_private(value, &self.config);
                self.call(prompt, self.config.temperature, 2048, read).await
            })
            .await;

        let round = if stage == Stage::Final {
            self.config.rounds
        } else {
            0
        };
        let mut record = StepRecord::default();
        let mut last_error = None;
        for (index, result) in results.into_iter().enumerate() {
            let agent_id = society.agents[index].id.clone();
            let answer = match result {
                Ok(answer) => answer,
                Err(CallError::Stopped) => continue,
                Err(CallError::Failed(message)) => {
                    last_error = Some(message.clone());
                    record.issues.push(Issue {
                        phase,
                        round: None,
                        agent_id: Some(agent_id),
                        message,
                    });
                    continue;
                }
            };
            let mut action = Action::Pass;
            if stage == Stage::Baseline && !answer.opinion.is_empty() {
                action = Action::Post;
                record.posts.push(Post {
                    id: new_id(),
                    seq: (society.posts.len() + record.posts.len() + 1) as u32,
                    round,
                    agent_id: agent_id.clone(),
                    kind: PostKind::Post,
                    parent_id: None,
                    content: answer.opinion.clone(),
                    theme_id: None,
                });
            }
            for (outcome_id, text) in answer.open {
                record.open_answers.push(OpenAnswer {
                    outcome_id,
                    agent_id: agent_id.clone(),
                    text,
                    group: None,
                });
            }
            record.states.push(AgentState {
                agent_id,
                stage,
                round,
                stance: answer.stance,
                sentiment: answer.sentiment,
                emotion: answer.emotion,
                confidence: answer.confidence,
                action,
                answers: answer.answers,
                reason: answer.opinion,
                kept_stance: false,
            });
        }
        self.writer().step(&record)?;
        let nobody = record.states.is_empty();
        if stage == Stage::Baseline {
            society.absorb(&record);
        }
        self.checkpoint()?;
        match (nobody, last_error, stage) {
            // Without first answers there is nothing to discuss or measure.
            (true, Some(error), Stage::Baseline) => Err(Stop::Failed(error)),
            _ => Ok(()),
        }
    }

    /// One discussion round. Everyone acts on the same snapshot.
    async fn discuss(&self, scene: &Scene<'_>, society: &mut Society, round: u32) -> Step<()> {
        let active = self.active_agents(&society.agents, round);
        let message = format!("Round {round} of {}", self.config.rounds);
        self.begin(Phase::Rounds, active.len(), &message)?;

        let data = society.engagement();
        let talk = feed::Conversation {
            posts: &society.posts,
            received: metrics::received(&data),
            round,
        };
        let people = &*society;
        let talk = &talk;
        let results = self
            .each(active.clone(), |index| async move {
                let agent = &people.agents[index];
                let mut rng = Rng::new(self.seed, &[6, u64::from(round), index as u64]);
                let nobody = HashSet::new();
                let posts = feed::build(
                    talk,
                    &feed::Reader {
                        id: &agent.id,
                        follows: people.follows.get(&agent.id).unwrap_or(&nobody),
                        seen: &people.seen[index],
                    },
                    &mut rng,
                );
                let (known, news) = people.events(index, round, &self.config);
                let turn = Turn {
                    round,
                    known,
                    news,
                    state: people.states[index].as_ref(),
                    said: people.said(index, 2),
                    feed: posts.iter().map(|post| people.item(index, post)).collect(),
                };
                let prompt =
                    prompts::round(scene, (index, agent), self.segment(agent), self.seed, &turn);
                let count = posts.len();
                let read = |value: &Value| read_turn(value, count);
                let result = self.call(prompt, self.config.temperature, 2048, read).await;
                let feed: Vec<String> = posts.iter().map(|post| post.id.clone()).collect();
                (index, feed, result)
            })
            .await;

        let mut record = StepRecord::default();
        let mut heard = Vec::new();
        for (index, feed, result) in results {
            let agent_id = society.agents[index].id.clone();
            let previous = society.states[index].as_ref();
            let turn = match result {
                Ok(turn) => turn,
                Err(CallError::Stopped) => continue,
                Err(CallError::Failed(message)) => {
                    record.issues.push(Issue {
                        phase: Phase::Rounds,
                        round: Some(round),
                        agent_id: Some(agent_id),
                        message,
                    });
                    if let Some(previous) = previous {
                        record.states.push(carried(previous, round, Action::Failed));
                    }
                    continue;
                }
            };
            let target = turn.target.and_then(|at| feed.get(at)).cloned();
            match turn.action {
                Action::Post | Action::Reply => record.posts.push(Post {
                    id: new_id(),
                    seq: (society.posts.len() + record.posts.len() + 1) as u32,
                    round,
                    agent_id: agent_id.clone(),
                    kind: if turn.action == Action::Reply {
                        PostKind::Reply
                    } else {
                        PostKind::Post
                    },
                    parent_id: if turn.action == Action::Reply {
                        target
                    } else {
                        None
                    },
                    content: turn.text.clone(),
                    theme_id: None,
                }),
                Action::Agree | Action::Disagree => {
                    if let Some(post_id) = target {
                        record.reactions.push(Reaction {
                            agent_id: agent_id.clone(),
                            post_id,
                            round,
                            kind: if turn.action == Action::Agree {
                                ReactionKind::Agree
                            } else {
                                ReactionKind::Disagree
                            },
                        });
                    }
                }
                Action::Pass | Action::Idle | Action::Failed => {}
            }
            if let Some(state) = turn.into_state(agent_id, round, previous) {
                record.states.push(state);
            }
            heard.push((index, feed));
        }
        // People who were not online keep their view. When the run is stopping, agents
        // that were not reached are left out instead.
        if !self.stop.is_cancelled() {
            for (index, previous) in society.states.iter().enumerate() {
                if let (false, Some(previous)) = (active.contains(&index), previous) {
                    record.states.push(carried(previous, round, Action::Idle));
                }
            }
        }
        self.writer().step(&record)?;
        society.absorb(&record);
        for (index, feed) in heard {
            society.read(index, feed, round, &self.config);
        }
        if !self.stop.is_cancelled() {
            self.live().progress.round = round;
        }
        self.checkpoint()
    }

    /// Who is online: everyone when there is news, otherwise a fixed number drawn by
    /// talkativeness.
    fn active_agents(&self, agents: &[Agent], round: u32) -> Vec<usize> {
        let count = active_in_round(&self.config, round, agents.len());
        if count == agents.len() {
            return (0..count).collect();
        }
        let mut rng = Rng::new(self.seed, &[7, u64::from(round)]);
        let mut weights: Vec<f64> = agents.iter().map(|a| a.activity.max(0.05)).collect();
        let mut active = Vec::with_capacity(count);
        while active.len() < count {
            let Some(index) = rng.weighted(&weights) else {
                break;
            };
            weights[index] = 0.0;
            active.push(index);
        }
        active.sort_unstable();
        active
    }

    fn segment(&self, agent: &Agent) -> Option<&Segment> {
        let id = agent.segment_id.as_deref()?;
        self.config.population.segments.iter().find(|s| s.id == id)
    }
}

impl CallError {
    fn into_stop(self) -> Stop {
        match self {
            Self::Stopped => Stop::Cancelled,
            Self::Failed(message) => Stop::Failed(message),
        }
    }
}

fn elapsed_ms(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn carried(previous: &AgentState, round: u32, action: Action) -> AgentState {
    AgentState {
        stage: Stage::Round,
        round,
        action,
        answers: Default::default(),
        kept_stance: false,
        ..previous.clone()
    }
}

/// The population while the run is going.
struct Society {
    agents: Vec<Agent>,
    names: HashMap<String, usize>,
    follows: HashMap<String, HashSet<String>>,
    /// Current view per agent. `None` until an agent has answered once.
    states: Vec<Option<AgentState>>,
    posts: Vec<Post>,
    reactions: Vec<Reaction>,
    /// Posts each agent has been shown.
    seen: Vec<HashSet<String>>,
    /// The last feed each agent read.
    last_feed: Vec<Vec<String>>,
    /// Which events each agent has heard of.
    heard_events: Vec<Vec<bool>>,
}

impl Society {
    fn new(agents: Vec<Agent>, config: &SimulationConfig) -> Self {
        let count = agents.len();
        Self {
            names: agents
                .iter()
                .enumerate()
                .map(|(index, agent)| (agent.id.clone(), index))
                .collect(),
            agents,
            follows: HashMap::new(),
            states: vec![None; count],
            posts: Vec::new(),
            reactions: Vec::new(),
            seen: vec![HashSet::new(); count],
            last_feed: vec![Vec::new(); count],
            heard_events: vec![vec![false; config.events.len()]; count],
        }
    }

    fn absorb(&mut self, record: &StepRecord) {
        for state in &record.states {
            if let Some(index) = self.names.get(&state.agent_id) {
                self.states[*index] = Some(state.clone());
            }
        }
        self.posts.extend(record.posts.iter().cloned());
        self.reactions.extend(record.reactions.iter().cloned());
    }

    fn read(&mut self, index: usize, feed: Vec<String>, round: u32, config: &SimulationConfig) {
        self.seen[index].extend(feed.iter().cloned());
        self.last_feed[index] = feed;
        for (heard, event) in self.heard_events[index].iter_mut().zip(&config.events) {
            *heard |= event.round <= round;
        }
    }

    /// Events so far: those the agent knows, and those that are news to them, including
    /// any they missed because a call failed.
    fn events<'a>(
        &self,
        index: usize,
        round: u32,
        config: &'a SimulationConfig,
    ) -> (Vec<&'a Event>, Vec<&'a Event>) {
        let (known, news): (Vec<_>, Vec<_>) = config
            .events
            .iter()
            .zip(&self.heard_events[index])
            .filter(|(event, _)| event.round <= round)
            .partition(|(_, heard)| **heard);
        let events = |list: Vec<(&'a Event, &bool)>| list.into_iter().map(|(e, _)| e).collect();
        (events(known), events(news))
    }

    fn said(&self, index: usize, limit: usize) -> Vec<&str> {
        let id = &self.agents[index].id;
        let mut texts: Vec<&str> = self
            .posts
            .iter()
            .rev()
            .filter(|post| post.agent_id == *id)
            .take(limit)
            .map(|post| post.content.as_str())
            .collect();
        texts.reverse();
        texts
    }

    fn name(&self, agent_id: &str) -> &str {
        self.names
            .get(agent_id)
            .map_or("Someone", |index| self.agents[*index].name.as_str())
    }

    fn post(&self, id: &str) -> Option<&Post> {
        self.posts.iter().find(|post| post.id == id)
    }

    fn item<'a>(&'a self, reader: usize, post: &'a Post) -> FeedItem<'a> {
        let author = self.names.get(&post.agent_id).copied();
        let answers = post
            .parent_id
            .as_deref()
            .and_then(|id| self.post(id))
            .map(|parent| {
                if parent.agent_id == self.agents[reader].id {
                    "you"
                } else {
                    self.name(&parent.agent_id)
                }
            });
        FeedItem {
            author: self.name(&post.agent_id),
            occupation: author.map_or("", |index| self.agents[index].occupation.as_str()),
            answers,
            post,
        }
    }

    fn memory(&self, index: usize) -> Memory<'_> {
        Memory {
            state: self.states[index].as_ref(),
            said: self.said(index, 3),
            heard: self.last_feed[index]
                .iter()
                .filter_map(|id| self.post(id))
                .take(5)
                .map(|post| (self.name(&post.agent_id), post.content.as_str()))
                .collect(),
        }
    }

    /// Just enough data to count engagement.
    fn engagement(&self) -> crate::storage::RunData {
        crate::storage::RunData {
            posts: self.posts.clone(),
            reactions: self.reactions.clone(),
            ..Default::default()
        }
    }
}

/// A private answer after reading.
#[derive(Debug)]
struct PrivateAnswer {
    opinion: String,
    stance: f64,
    sentiment: f64,
    emotion: Emotion,
    confidence: f64,
    answers: std::collections::BTreeMap<String, crate::model::Answer>,
    open: Vec<(String, String)>,
}

/// Only the stance is required. Anything else that is missing gets a middle value, so
/// that one forgotten key does not cost an agent.
fn read_private(value: &Value, config: &SimulationConfig) -> Result<PrivateAnswer, String> {
    Ok(PrivateAnswer {
        stance: parse::stance(&value["stance"])
            .ok_or("the key \"stance\" is missing or is not one of the listed values")?,
        opinion: parse::text(&value["opinion"]).unwrap_or_default(),
        sentiment: parse::sentiment(&value["sentiment"]).unwrap_or(0.0),
        emotion: parse::emotion(&value["emotion"]).unwrap_or_default(),
        confidence: parse::confidence(&value["confidence"]).unwrap_or(0.5),
        answers: parse::answers(value, &config.outcomes),
        open: parse::open_answers(value, &config.outcomes),
    })
}

/// What an agent did in a round, after reading.
#[derive(Debug, PartialEq)]
struct TurnAnswer {
    action: Action,
    /// Position in the feed.
    target: Option<usize>,
    text: String,
    stance: Option<f64>,
    reason: String,
    sentiment: Option<f64>,
    emotion: Option<Emotion>,
}

fn read_turn(value: &Value, feed: usize) -> Result<TurnAnswer, String> {
    let text = parse::text(&value["text"]).unwrap_or_default();
    let stance = parse::stance(&value["stance"]);
    let named = value["action"].as_str().map(|a| a.trim().to_lowercase());
    if named.is_none() && stance.is_none() && text.is_empty() {
        return Err("the keys \"action\" and \"stance\" are missing".to_owned());
    }
    let target = target(&value["target"]).filter(|at| *at < feed);
    let action = match named.as_deref() {
        Some("reply" | "comment" | "answer") if text.is_empty() => Action::Pass,
        // A reply to nothing still says something.
        Some("reply" | "comment" | "answer") if target.is_none() => Action::Post,
        Some("reply" | "comment" | "answer") => Action::Reply,
        Some("agree" | "like") if target.is_some() => Action::Agree,
        Some("disagree" | "dislike") if target.is_some() => Action::Disagree,
        Some("agree" | "like" | "disagree" | "dislike" | "pass") => Action::Pass,
        _ if text.is_empty() => Action::Pass,
        _ => Action::Post,
    };
    Ok(TurnAnswer {
        action,
        target,
        text,
        stance,
        reason: parse::text(&value["reason"]).unwrap_or_default(),
        sentiment: parse::sentiment(&value["sentiment"]),
        emotion: parse::emotion(&value["emotion"]),
    })
}

/// Reads `p3`, `"P3"`, `3` or `post 3` as position 2.
fn target(value: &Value) -> Option<usize> {
    let number = value.as_u64().or_else(|| {
        let digits: String = value
            .as_str()?
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse().ok()
    })?;
    usize::try_from(number).ok()?.checked_sub(1)
}

impl TurnAnswer {
    /// The new view. A changed stance needs a reason, otherwise the old one stands. An
    /// agent without an earlier view gets one only when it names a stance.
    fn into_state(
        self,
        agent_id: String,
        round: u32,
        previous: Option<&AgentState>,
    ) -> Option<AgentState> {
        let before = previous.map(|state| state.stance);
        let mut stance = self.stance.or(before)?;
        let mut kept_stance = false;
        if let Some(before) = before
            && (stance - before).abs() > 0.01
            && self.reason.is_empty()
        {
            stance = before;
            kept_stance = true;
        }
        Some(AgentState {
            agent_id,
            stage: Stage::Round,
            round,
            stance,
            sentiment: self
                .sentiment
                .or(previous.map(|state| state.sentiment))
                .unwrap_or(0.0),
            emotion: self
                .emotion
                .or(previous.map(|state| state.emotion))
                .unwrap_or_default(),
            confidence: previous.map_or(0.5, |state| state.confidence),
            action: self.action,
            answers: Default::default(),
            reason: if self.reason.is_empty() {
                previous
                    .map(|state| state.reason.clone())
                    .unwrap_or_default()
            } else {
                self.reason
            },
            kept_stance,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(value: Value) -> TurnAnswer {
        read_turn(&value, 3).unwrap()
    }

    #[test]
    fn turns_fall_back_sensibly() {
        let action = |value: Value| read(value).action;
        assert_eq!(
            action(json!({"action": "Reply", "target": "p2", "text": "No."})),
            Action::Reply
        );
        // A target that was never shown.
        assert_eq!(
            action(json!({"action": "reply", "target": "p9", "text": "No."})),
            Action::Post
        );
        assert_eq!(
            action(json!({"action": "agree", "target": "p9"})),
            Action::Pass
        );
        assert_eq!(
            action(json!({"action": "agree", "target": 3})),
            Action::Agree
        );
        assert_eq!(action(json!({"action": "post", "text": ""})), Action::Pass);
        assert_eq!(
            action(json!({"action": "shout", "text": "Hey"})),
            Action::Post
        );
        assert_eq!(action(json!({"stance": "support"})), Action::Pass);
        assert!(read_turn(&json!({"thought": "hm"}), 3).is_err());
        assert_eq!(target(&json!("post 3")), Some(2));
        assert_eq!(target(&json!("p0")), None);
    }

    #[test]
    fn stance_moves_only_with_a_reason() {
        let before = read(json!({"stance": "oppose", "reason": "Costs."}))
            .into_state("a".into(), 1, None)
            .unwrap();
        assert_eq!((before.stance, before.kept_stance), (-0.67, false));

        let unexplained = read(json!({"stance": "support", "reason": "", "sentiment": "positive"}))
            .into_state("a".into(), 2, Some(&before))
            .unwrap();
        assert_eq!((unexplained.stance, unexplained.kept_stance), (-0.67, true));
        assert_eq!(unexplained.sentiment, 0.5);
        assert_eq!(unexplained.reason, "Costs.");

        let explained = read(json!({"stance": "support", "reason": "They dropped the fee."}))
            .into_state("a".into(), 2, Some(&before))
            .unwrap();
        assert_eq!((explained.stance, explained.kept_stance), (0.67, false));

        let silent = read(json!({"action": "pass"}))
            .into_state("a".into(), 2, Some(&before))
            .unwrap();
        assert_eq!((silent.stance, silent.kept_stance), (-0.67, false));
        assert!(
            read(json!({"action": "pass"}))
                .into_state("a".into(), 2, None)
                .is_none()
        );
    }
}
