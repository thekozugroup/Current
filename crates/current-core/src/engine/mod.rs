//! The run pipeline: prepare, population, first answers, discussion, final poll,
//! themes and report.
//!
//! Each step reads a snapshot, calls the model for many agents at once and stores its
//! output in one transaction, so the result does not depend on the order in which
//! replies arrive. A failed call costs one agent one turn. A run fails only when the
//! endpoint cannot be used.

mod estimate;
mod feed;
mod gate;
mod network;
mod pace;
mod parse;
mod population;
pub(crate) mod prompts;

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    future::Future,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use futures_util::{StreamExt, stream};
use serde_json::Value;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

use self::{
    estimate::active_in_round,
    gate::{TRIES, is_busy},
    population::{BATCH, Skeleton},
    prompts::{Asked, Example, FeedItem, Memory, Prompt, Scene, Turn},
};
use crate::{
    error::{ApiError, ErrorCode, Failure},
    matching, metrics,
    model::{
        Action, Agent, AgentState, Answer, Emotion, Event, Issue, OpenAnswer, Phase, Post,
        PostKind, Progress, Reaction, ReactionKind, Segment, SimulationConfig, SimulationStatus,
        Stage, Usage,
    },
    providers::{
        ChatRequest, ModelClient, ProviderError, Role,
        json::{AskError, Gap, Reading, Wanted, ask, ask_until_clear},
    },
    report::{themes, written},
    storage::{Pulse, StepRecord, Store, Writer},
    util::{Rng, clip, new_id, off_worker, one_line, quoted_last},
};

pub(crate) use estimate::estimate;
pub use estimate::{CallBreakdown, Estimate, SegmentSize};
pub(crate) use gate::RunGate;
pub(crate) use network::follow_network;
pub use pace::Pace;

/// Temperature for preparation, themes and the report.
pub(crate) const STEADY: f64 = 0.3;
/// Reply limit for an answer of one person, with room for reasoning.
const ANSWER: u32 = 2048;
/// How often a run shows that it is alive and checks whether to stop.
const HEARTBEAT: Duration = Duration::from_secs(2);
/// Least time between two progress writes.
const PROGRESS_EVERY: Duration = Duration::from_millis(250);
/// Wait before the end of a run is stored again. Doubles up to the longest one.
const END_AGAIN: Duration = Duration::from_millis(200);
const END_LONGEST: Duration = Duration::from_secs(30);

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
    /// What the client asks before every request.
    pub gate: Arc<RunGate>,
    pub live: Mutex<Live>,
}

/// The parts of a run that change.
#[derive(Debug)]
pub(crate) struct Live {
    started: Instant,
    /// All but `calls`, which only the database counts, see [`RunGate`].
    usage: Usage,
    progress: Progress,
    written: Option<Instant>,
    /// Calls finished, for the overall fraction.
    done: u32,
    expected: u32,
    failures_in_a_row: u32,
    fatal: Option<Failure>,
    /// All answers are in. From here on a broken endpoint costs the write-up, not the run.
    answered: bool,
    /// Why the endpoint is no longer asked, once all answers are in.
    given_up: Option<Failure>,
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
            expected: estimate(config, Vec::new()).calls,
            failures_in_a_row: 0,
            fatal: None,
            answered: false,
            given_up: None,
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
    Failed(Failure),
}

impl From<ApiError> for Stop {
    fn from(error: ApiError) -> Self {
        Self::Failed(error.into())
    }
}

type Step<T> = Result<T, Stop>;

/// Why one call gave nothing.
pub(crate) enum CallError {
    /// The run is stopping, so the call was dropped.
    Stopped,
    /// The call failed for good.
    Failed(Failure),
}

impl Run {
    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn writer(&self) -> Writer<'_> {
        Writer {
            store: &self.store,
            id: &self.id,
            token: &self.token,
        }
    }

    /// Runs the pipeline to its end and records how it ended.
    pub(crate) async fn execute(self: Arc<Self>) {
        // Stops with this function, however that ends. Without a heartbeat another process
        // takes the run for interrupted, so it goes on until the end is stored.
        let mut heart = JoinSet::new();
        heart.spawn(Arc::clone(&self).beat());
        let pipeline = tokio::spawn({
            let run = Arc::clone(&self);
            async move { run.pipeline().await }
        });
        let ended = pipeline.await.unwrap_or_else(|_| {
            let message = "Something went wrong inside Current. Run the simulation again.";
            Err(Stop::Failed(message.to_owned().into()))
        });

        let (status, error) = {
            let live = self.live();
            if live.lost {
                return;
            }
            match (ended, self.gate.failure.get().or(live.fatal.as_ref())) {
                (Ok(()), _) => (SimulationStatus::Completed, None),
                (Err(_), Some(fatal)) => (SimulationStatus::Failed, Some(fatal.clone())),
                (Err(Stop::Cancelled), None) => (SimulationStatus::Cancelled, None),
                (Err(Stop::Failed(failure)), None) => (SimulationStatus::Failed, Some(failure)),
            }
        };
        // The list can do without it, and the results are computed anew.
        let _ = self.store_headline(status).await;
        self.store_end(status, error.as_ref()).await;
    }

    /// Records how the run ended, and keeps trying for as long as it takes: all its answers
    /// are stored and paid for. Until it works, the state of the run says what is wrong.
    async fn store_end(&self, status: SimulationStatus, error: Option<&Failure>) {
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
        let mut pause = END_AGAIN;
        loop {
            match self.writer().finish(status, error, &progress, &usage) {
                // Deleted or ended by another process, so there is no end left to store.
                Err(error) if error.code == ErrorCode::Conflict => break,
                Err(error) => self.store.end_missing(&self.id, Some(&error)),
                Ok(()) => break,
            }
            tokio::time::sleep(pause).await;
            pause = (pause * 2).min(END_LONGEST);
        }
        self.store.end_missing(&self.id, None);
    }

    /// Stores something of the run. Waits while another program keeps the database busy.
    pub(crate) async fn save(
        &self,
        write: impl Fn(Writer<'_>) -> Result<(), ApiError>,
    ) -> Result<(), ApiError> {
        let mut tries = 1;
        loop {
            match write(self.writer()) {
                Err(error) if is_busy(&error) && tries < TRIES => tries += 1,
                done => return done,
            }
            tokio::task::yield_now().await;
        }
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
        let request = self.request(system, user, temperature, max_tokens);
        let mut usage = Usage::default();
        let work = ask(self.client.as_ref(), request, &mut usage, read);
        let result = self.unless_stopped(work).await?;
        self.finish_call(result, &usage)
    }

    /// Like [`Run::call`], and asks once more when a reply leaves something unclear.
    pub(crate) async fn call_until_clear<T: Reading>(
        &self,
        (system, user): Prompt,
        temperature: f64,
        max_tokens: u32,
        read: impl Fn(&Value, Wanted) -> Result<T, String>,
    ) -> Result<T, CallError> {
        let request = self.request(system, user, temperature, max_tokens);
        let mut usage = Usage::default();
        let work = ask_until_clear(self.client.as_ref(), request, &mut usage, read);
        let result = self.unless_stopped(work).await?;
        self.finish_call(result, &usage)
    }

    fn request(
        &self,
        system: String,
        user: String,
        temperature: f64,
        max_tokens: u32,
    ) -> ChatRequest {
        ChatRequest {
            model: self.model.clone(),
            system,
            turns: vec![(Role::User, user)],
            temperature,
            max_tokens,
            json: true,
        }
    }

    /// Waits for a call, or `None` when the run stops first.
    async fn unless_stopped<T>(
        &self,
        work: impl Future<Output = T>,
    ) -> Result<Option<T>, CallError> {
        if let Some(reason) = self.live().given_up.clone() {
            return Err(CallError::Failed(reason));
        }
        Ok(tokio::select! {
            biased;
            () = self.stop.cancelled() => None,
            // Both can happen while `work` holds its thread. A run that was stopped is not one
            // that failed.
            result = work => (!self.stop.is_cancelled()).then_some(result),
        })
    }

    /// Adds up what a call took, also when the run stopped before it was over.
    fn finish_call<T>(
        &self,
        result: Option<Result<T, AskError>>,
        usage: &Usage,
    ) -> Result<T, CallError> {
        let mut live = self.live();
        live.usage.prompt_tokens += usage.prompt_tokens;
        live.usage.completion_tokens += usage.completion_tokens;
        let result = match result {
            // Held back, see [`RunGate`]. The run is stopping.
            None | Some(Err(AskError::Provider(ProviderError::NotSent(_)))) => {
                return Err(CallError::Stopped);
            }
            Some(result) => result,
        };
        live.usage.steps += 1;
        let error = match result {
            Ok(value) => {
                live.failures_in_a_row = 0;
                live.done += 1;
                return Ok(value);
            }
            Err(error) => error,
        };
        live.usage.failed_calls += 1;
        live.failures_in_a_row += 1;
        live.done += 1;
        let hopeless = matches!(&error, AskError::Provider(error) if error.is_fatal());
        // One odd reply is no reason to stop, but nothing except failures is.
        let patience = if self.gate.pace.is_closed() {
            // It was asked often enough already, see [`Pace`].
            1
        } else if hopeless {
            3
        } else {
            (self.config.concurrency * 2).max(8)
        };
        let failure = Failure::from(&error);
        if live.failures_in_a_row >= patience {
            if live.answered {
                live.given_up = Some(failure.clone());
            } else if live.fatal.is_none() {
                live.fatal = Some(failure.clone());
                self.stop.cancel();
            }
        }
        drop(live);
        if let Some(detail) = error.detail() {
            let trace = &self.store.trace;
            trace.write("asking the model", &failure.message, Some(detail));
        }
        Err(CallError::Failed(failure))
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

    pub(crate) fn tick(&self) {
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

    /// Computes the key numbers for the list of simulations. Loads the whole run, so this is
    /// done once, when the run is over.
    async fn store_headline(&self, status: SimulationStatus) -> Result<(), ApiError> {
        let data = self.store.run_data(&self.id)?;
        let headline = off_worker(|| {
            metrics::compute(&self.id, status, &data).map(|results| metrics::headline(&results))
        });
        let Some(headline) = headline else {
            return Ok(());
        };
        self.save(|writer| writer.headline(&headline)).await
    }

    /// Ends the step when the run is stopping. Called after its output is stored.
    fn checkpoint(&self) -> Step<()> {
        if self.stop.is_cancelled() {
            Err(Stop::Cancelled)
        } else {
            Ok(())
        }
    }

    pub(crate) async fn note(&self, phase: Phase, failure: Failure) -> Result<(), ApiError> {
        let record = StepRecord {
            issues: vec![Issue {
                phase,
                round: None,
                agent_id: None,
                message: failure.message,
                remote_text: failure.remote,
            }],
            ..StepRecord::default()
        };
        self.save(|writer| writer.step(&record)).await
    }

    async fn pipeline(&self) -> Step<()> {
        let (proposition, brief) = self.prepare().await?;
        let scene = Scene {
            config: &self.config,
            proposition: &proposition,
            brief: &brief,
        };
        let (agents, issues) = self.populate(&scene).await?;
        let mut society = Society::new(agents, &self.config);
        society.follows = self.connect(&society.agents, issues).await?;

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
        {
            let mut live = self.live();
            live.answered = true;
            live.failures_in_a_row = 0;
        }
        themes::run(self, &proposition).await?;
        written::run(self, &proposition).await
    }

    async fn prepare(&self) -> Step<(String, String)> {
        self.begin(Phase::Preparing, 1, "Preparing the scenario")?;
        let own = one_line(&self.config.proposition);
        let mentions = |statement: &str| {
            self.config
                .factors
                .iter()
                .find(|factor| matching::mentions_value(statement, &factor.value))
                .map(|factor| one_line(&factor.value))
        };
        let read = |value: &Value, _: Wanted| {
            let text = |key: &str| {
                parse::text(&value[key]).ok_or_else(|| format!("the key \"{key}\" is missing"))
            };
            let brief = clip(&text("brief")?, 1200);
            if !own.is_empty() {
                return Ok(Scenario {
                    proposition: own.clone(),
                    brief,
                    value: None,
                });
            }
            let proposition = clip(&one_line(&text("proposition")?), 240);
            Ok(Scenario {
                value: mentions(&proposition),
                proposition,
                brief,
            })
        };
        let prompt = prompts::prepare(&self.config);
        let written = self.call_until_clear(prompt, STEADY, ANSWER, read).await;
        self.tick();
        let Scenario {
            proposition,
            brief,
            value,
        } = match written {
            Ok(scenario) => scenario,
            // With a statement of their own, the user's words are enough to go on.
            Err(CallError::Failed(failure)) if !own.is_empty() => {
                self.note(
                    Phase::Preparing,
                    failure.after(
                        "The summary could not be written, so everyone read your own text instead.",
                    ),
                )
                .await?;
                let background = [&self.config.context, &self.config.question]
                    .into_iter()
                    .find(|text| !text.trim().is_empty())
                    .map_or("", String::as_str);
                Scenario {
                    proposition: own,
                    brief: clip(background, 1200),
                    value: None,
                }
            }
            Err(error) => return Err(error.into_stop()),
        };
        if let Some(value) = value {
            self.note(
                Phase::Preparing,
                format!("The statement contains the value of a factor: {} Write your own statement before you compare runs with other values.", quoted_last(&clip(&value, 80))).into(),
            )
            .await?;
        }
        self.save(|writer| writer.brief(&proposition, &brief))
            .await?;
        Ok((proposition, brief))
    }

    async fn populate(&self, scene: &Scene<'_>) -> Step<(Vec<Agent>, Vec<Issue>)> {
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
        let mut last_error = Failure::default();
        // The second pass asks again for people the first one left out.
        for pass in 0..2 {
            let batches = batch(std::mem::take(&mut open));
            if batches.is_empty() {
                break;
            }
            let message = if pass == 0 {
                "Creating the people"
            } else {
                "Creating the remaining people"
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
                    Err(CallError::Failed(failure)) => {
                        last_error = failure;
                        open.extend(people);
                    }
                }
            }
        }
        if done.len() < 2 {
            return Err(Stop::Failed(
                last_error.after("The model could not create the people."),
            ));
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
            let failure = last_error.after(&format!(
                "{} of {} people could not be written.",
                open.len(),
                self.config.population.size
            ));
            vec![Issue {
                phase: Phase::Population,
                round: None,
                agent_id: None,
                message: failure.message,
                remote_text: failure.remote,
            }]
        };
        Ok((agents, issues))
    }

    /// Stores the people together with who follows whom, so the graph never shows one
    /// without the other.
    async fn connect(
        &self,
        agents: &[Agent],
        issues: Vec<Issue>,
    ) -> Step<HashMap<String, HashSet<String>>> {
        let follows = network::follow_network(agents, self.seed);
        let mut by_follower: HashMap<String, HashSet<String>> = HashMap::new();
        for link in &follows {
            by_follower
                .entry(link.follower_id.clone())
                .or_default()
                .insert(link.followee_id.clone());
        }
        let record = StepRecord {
            agents: agents.to_vec(),
            follows,
            issues,
            ..StepRecord::default()
        };
        self.save(|writer| writer.step(&record)).await?;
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
            Stage::Baseline => (Phase::Baseline, "Collecting first answers"),
            Stage::Stability => (Phase::Stability, "Asking everyone again"),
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
                let Asked {
                    prompt,
                    example,
                    allowed,
                } = prompts::private(
                    scene,
                    (index, agent),
                    self.segment(agent),
                    self.seed,
                    &events,
                    memory.as_ref(),
                    ask_open,
                );
                let read =
                    |value: &Value, wanted| read_private(value, wanted, &self.config, &allowed);
                self.call_until_clear(prompt, self.config.temperature, ANSWER, read)
                    .await
                    .map(|answer| {
                        let copied = answer.repeats(&example);
                        (answer, copied)
                    })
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
            let (answer, copied_example) = match result {
                Ok(answer) => answer,
                Err(CallError::Stopped) => continue,
                Err(CallError::Failed(failure)) => {
                    last_error = Some(failure.clone());
                    record.issues.push(Issue {
                        phase,
                        round: None,
                        agent_id: Some(agent_id),
                        message: failure.message,
                        remote_text: failure.remote,
                    });
                    continue;
                }
            };
            let unclear = answer.open_points();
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
                unclear,
                copied_example,
            });
        }
        self.save(|writer| writer.step(&record)).await?;
        let opened: HashSet<&str> = (record.open_answers.iter())
            .map(|open| open.agent_id.as_str())
            .collect();
        let answered = (record.states.iter())
            .filter(|state| metrics::usable(state, opened.contains(state.agent_id.as_str())))
            .count();
        // Without a discussion the first answers are the result, so the same rule holds.
        if stage == Stage::Final
            || (stage == Stage::Baseline && self.config.rounds == 0 && !record.states.is_empty())
        {
            self.require_majority(stage, answered, society.agents.len(), last_error.as_ref())?;
        }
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

    /// Ends the run when too few people answered the poll that gives the result for it to
    /// stand for the group. A user who cancels gets a cancelled run instead.
    fn require_majority(
        &self,
        stage: Stage,
        answered: usize,
        people: usize,
        error: Option<&Failure>,
    ) -> Step<()> {
        let mut live = self.live();
        if metrics::enough(answered, people) || (self.stop.is_cancelled() && live.fatal.is_none()) {
            return Ok(());
        }
        let who = match answered {
            0 => format!("None of the {people} people"),
            _ => format!("Only {answered} of {people} people"),
        };
        let what = if stage != Stage::Final && answered == 0 {
            "gave a clear answer, so there is no result."
        } else if stage == Stage::Final {
            "gave a clear answer in the final poll, so there is no final result. The numbers below come from the last round of discussion."
        } else {
            "gave a clear answer, so there is no result for the group. The numbers below stand only for those who did."
        };
        let cause = live.fatal.as_ref().or(error).cloned().unwrap_or_default();
        let reason = if cause.message.is_empty() {
            ""
        } else {
            " Reason:"
        };
        let failure = cause.after(&format!("{who} {what}{reason}"));
        live.fatal = Some(failure.clone());
        Err(Stop::Failed(failure))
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
                let marked: Vec<bool> = turn.feed.iter().map(|item| item.marked).collect();
                let Asked {
                    prompt,
                    example,
                    allowed,
                } = prompts::round(scene, (index, agent), self.segment(agent), self.seed, &turn);
                let read = |value: &Value, wanted| read_turn(value, wanted, &marked, &allowed);
                let result = self
                    .call_until_clear(prompt, self.config.temperature, ANSWER, read)
                    .await
                    .map(|turn| {
                        let copied = turn.repeats(&example);
                        (turn, copied)
                    });
                let feed: Vec<String> = posts.iter().map(|post| post.id.clone()).collect();
                (index, feed, result)
            })
            .await;

        let mut record = StepRecord::default();
        let mut heard = Vec::new();
        for (index, feed, result) in results {
            let agent_id = society.agents[index].id.clone();
            let previous = society.states[index].as_ref();
            let (turn, copied_example) = match result {
                Ok(turn) => turn,
                Err(CallError::Stopped) => continue,
                Err(CallError::Failed(failure)) => {
                    record.issues.push(Issue {
                        phase: Phase::Rounds,
                        round: Some(round),
                        agent_id: Some(agent_id),
                        message: failure.message,
                        remote_text: failure.remote,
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
                record.states.push(AgentState {
                    copied_example,
                    ..state
                });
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
        self.save(|writer| writer.step(&record)).await?;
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
        draw_active(agents, count, &mut rng)
    }

    fn segment(&self, agent: &Agent) -> Option<&Segment> {
        let id = agent.segment_id.as_deref()?;
        self.config.population.segments.iter().find(|s| s.id == id)
    }
}

/// Draws who is online. Talkative people come more often, quiet ones still turn up.
fn draw_active(agents: &[Agent], count: usize, rng: &mut Rng) -> Vec<usize> {
    let mut weights: Vec<f64> = agents.iter().map(|a| a.activity.max(0.05)).collect();
    let mut active = Vec::with_capacity(count);
    while active.len() < count {
        let Some(index) = rng.weighted(&weights) else {
            break;
        };
        if let Some(weight) = weights.get_mut(index) {
            *weight = 0.0;
        }
        active.push(index);
    }
    active.sort_unstable();
    active
}

impl CallError {
    fn into_stop(self) -> Stop {
        match self {
            Self::Stopped => Stop::Cancelled,
            Self::Failed(failure) => Stop::Failed(failure),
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
        unclear: Vec::new(),
        copied_example: false,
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
        let me = self.agents.get(reader).map(|agent| agent.id.as_str());
        let answers = post
            .parent_id
            .as_deref()
            .and_then(|id| self.post(id))
            .map(|parent| {
                if Some(parent.agent_id.as_str()) == me {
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
            marked: self
                .reactions
                .iter()
                .any(|r| Some(r.agent_id.as_str()) == me && r.post_id == post.id),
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

/// The scenario in words.
struct Scenario {
    proposition: String,
    brief: String,
    /// A factor's value that the statement states, although it should not.
    value: Option<String>,
}

impl Reading for Scenario {
    fn unclear(&self) -> Option<Gap> {
        self.value.as_ref().map(|value| Gap {
            reason: format!(
                "the proposition states a value from the facts ({}). Say it in words instead, such as \"the proposed fee\"",
                clip(value, 80)
            ),
            keys: Vec::new(),
        })
    }

    fn join(self, second: Self) -> Self {
        second
    }
}

/// What a reply left open: the key and what is allowed there.
type Open = BTreeMap<String, String>;

fn gap(open: &Open) -> Option<Gap> {
    let list: Vec<String> = open
        .iter()
        .map(|(key, allowed)| format!("\"{key}\" must be {allowed}"))
        .collect();
    (!list.is_empty()).then(|| Gap {
        reason: list.join("; "),
        keys: open.keys().cloned().collect(),
    })
}

/// Whether a reply to the second question has any of the keys it asked for.
fn has_any(value: &Value, allowed: &Open) -> bool {
    allowed.keys().any(|key| !value[key.as_str()].is_null())
}

/// Points that both replies left open.
fn still_open(first: Open, second: &Open) -> Open {
    first
        .into_iter()
        .filter(|(key, _)| second.contains_key(key))
        .collect()
}

/// A private answer after reading. What could not be read is `None` or absent.
#[derive(Debug)]
struct PrivateAnswer {
    opinion: String,
    stance: Option<f64>,
    sentiment: Option<f64>,
    emotion: Option<Emotion>,
    confidence: Option<f64>,
    answers: BTreeMap<String, Answer>,
    open: Vec<(String, String)>,
    /// Points left open, and the outcome id behind each `q` key.
    unclear: Open,
    outcomes: BTreeMap<String, String>,
}

/// Reads whatever is clear, each point for itself. Fails only when nothing is.
fn read_private(
    value: &Value,
    wanted: Wanted,
    config: &SimulationConfig,
    allowed: &BTreeMap<String, String>,
) -> Result<PrivateAnswer, String> {
    let mut answer = PrivateAnswer {
        opinion: parse::text(&value["opinion"]).unwrap_or_default(),
        stance: parse::stance(&value["stance"]),
        sentiment: parse::sentiment(&value["sentiment"]),
        emotion: parse::emotion(&value["emotion"]),
        confidence: parse::confidence(&value["confidence"]),
        answers: parse::answers(value, &config.outcomes),
        open: parse::open_answers(value, &config.outcomes),
        unclear: allowed.clone(),
        outcomes: config
            .outcomes
            .iter()
            .enumerate()
            .map(|(index, outcome)| (format!("q{}", index + 1), outcome.id.clone()))
            .collect(),
    };
    let usable = match wanted {
        Wanted::All => {
            !answer.opinion.is_empty()
                || !answer.answers.is_empty()
                || !answer.open.is_empty()
                || answer.stance.is_some()
                || answer.sentiment.is_some()
                || answer.emotion.is_some()
                || answer.confidence.is_some()
        }
        Wanted::Open => has_any(value, allowed),
    };
    if !usable {
        return Err("the keys \"opinion\" and \"stance\" are missing".to_owned());
    }
    for (key, clear) in [
        ("stance", answer.stance.is_some()),
        ("sentiment", answer.sentiment.is_some()),
        ("emotion", answer.emotion.is_some()),
        ("confidence", answer.confidence.is_some()),
    ] {
        if clear {
            answer.unclear.remove(key);
        }
    }
    for (key, outcome) in &answer.outcomes {
        if answer.answers.contains_key(outcome) {
            answer.unclear.remove(key);
        }
    }
    Ok(answer)
}

impl PrivateAnswer {
    /// Names of the points that stayed open, with outcomes by id.
    fn open_points(&self) -> Vec<String> {
        self.unclear
            .keys()
            .map(|key| self.outcomes.get(key).unwrap_or(key).clone())
            .collect()
    }

    /// Whether this is the example from the prompt, sent back.
    fn repeats(&self, example: &Example) -> bool {
        self.opinion == example.text
            || (self.stance == Some(example.stance)
                && self.sentiment == Some(example.sentiment)
                && self.emotion == example.emotion
                && self.confidence == example.confidence
                && self.answers == example.answers)
    }
}

impl Reading for PrivateAnswer {
    fn unclear(&self) -> Option<Gap> {
        gap(&self.unclear)
    }

    fn join(mut self, second: Self) -> Self {
        self.unclear = still_open(self.unclear, &second.unclear);
        if self.opinion.is_empty() {
            self.opinion = second.opinion;
        }
        self.stance = self.stance.or(second.stance);
        self.sentiment = self.sentiment.or(second.sentiment);
        self.emotion = self.emotion.or(second.emotion);
        self.confidence = self.confidence.or(second.confidence);
        for (outcome, answer) in second.answers {
            self.answers.entry(outcome).or_insert(answer);
        }
        for (outcome, text) in second.open {
            if !self.open.iter().any(|(known, _)| *known == outcome) {
                self.open.push((outcome, text));
            }
        }
        self
    }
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
    unclear: Open,
}

/// Reads a turn. `marked` says which posts of the feed the agent reacted to before.
fn read_turn(
    value: &Value,
    wanted: Wanted,
    marked: &[bool],
    allowed: &BTreeMap<String, String>,
) -> Result<TurnAnswer, String> {
    let text = parse::text(&value["text"]).unwrap_or_default();
    let stance = parse::stance(&value["stance"]);
    let sentiment = parse::sentiment(&value["sentiment"]);
    let emotion = parse::emotion(&value["emotion"]);
    let named = value["action"].as_str().map(|a| a.trim().to_lowercase());
    let usable = match wanted {
        Wanted::All => named.is_some() || stance.is_some() || !text.is_empty(),
        Wanted::Open => has_any(value, allowed),
    };
    if !usable {
        return Err("the keys \"action\" and \"stance\" are missing".to_owned());
    }
    let target = target(&value["target"]).filter(|at| *at < marked.len());
    // A post counts one reaction per person.
    let fresh = target
        .and_then(|at| marked.get(at))
        .is_some_and(|marked| !marked);
    let action = match named.as_deref() {
        Some("reply" | "comment" | "answer") if text.is_empty() => Action::Pass,
        // A reply to nothing still says something.
        Some("reply" | "comment" | "answer") if target.is_none() => Action::Post,
        Some("reply" | "comment" | "answer") => Action::Reply,
        Some("agree" | "like") if fresh => Action::Agree,
        Some("disagree" | "dislike") if fresh => Action::Disagree,
        Some("agree" | "like" | "disagree" | "dislike" | "pass") => Action::Pass,
        _ if text.is_empty() => Action::Pass,
        _ => Action::Post,
    };
    let mut unclear = allowed.clone();
    for (key, clear) in [
        ("stance", stance.is_some()),
        ("sentiment", sentiment.is_some()),
        ("emotion", emotion.is_some()),
    ] {
        if clear {
            unclear.remove(key);
        }
    }
    Ok(TurnAnswer {
        action,
        target,
        text,
        stance,
        reason: parse::text(&value["reason"]).unwrap_or_default(),
        sentiment,
        emotion,
        unclear,
    })
}

impl Reading for TurnAnswer {
    fn unclear(&self) -> Option<Gap> {
        gap(&self.unclear)
    }

    fn join(mut self, second: Self) -> Self {
        self.unclear = still_open(self.unclear, &second.unclear);
        self.stance = self.stance.or(second.stance);
        self.sentiment = self.sentiment.or(second.sentiment);
        self.emotion = self.emotion.or(second.emotion);
        if self.reason.is_empty() {
            self.reason = second.reason;
        }
        self
    }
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
    /// Whether this is the example from the prompt, sent back.
    fn repeats(&self, example: &Example) -> bool {
        let closed = self.stance == Some(example.stance)
            && self.sentiment == Some(example.sentiment)
            && self.emotion == example.emotion;
        (!example.text.is_empty() && self.text == example.text)
            || (closed && self.reason == example.reason)
    }

    /// The new view. A changed stance needs a reason, otherwise the old one stands. An
    /// agent without an earlier view gets one only when something of it is clear.
    fn into_state(
        self,
        agent_id: String,
        round: u32,
        previous: Option<&AgentState>,
    ) -> Option<AgentState> {
        let says = self.stance.is_some() || self.sentiment.is_some() || self.emotion.is_some();
        if previous.is_none() && !says {
            return None;
        }
        let before = previous.and_then(|state| state.stance);
        let mut stance = self.stance.or(before);
        let mut kept_stance = false;
        if let (Some(new), Some(old)) = (stance, before)
            && (new - old).abs() > 0.01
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
                .or(previous.and_then(|state| state.sentiment)),
            emotion: self.emotion.or(previous.and_then(|state| state.emotion)),
            confidence: previous.and_then(|state| state.confidence),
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
            unclear: self.unclear.into_keys().collect(),
            copied_example: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(value: Value) -> TurnAnswer {
        read_turn(&value, Wanted::All, &[false; 3], &BTreeMap::new()).unwrap()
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
        assert!(
            read_turn(
                &json!({"thought": "hm"}),
                Wanted::All,
                &[false; 3],
                &BTreeMap::new()
            )
            .is_err()
        );
        assert_eq!(target(&json!("post 3")), Some(2));
        assert_eq!(target(&json!("p0")), None);
    }

    #[test]
    fn a_post_takes_one_reaction_from_each_person() {
        let turn = |value: Value| {
            read_turn(&value, Wanted::All, &[true, false], &BTreeMap::new()).unwrap()
        };
        for kind in ["agree", "disagree"] {
            let again = turn(json!({"action": kind, "target": "p1"}));
            assert_eq!(again.action, Action::Pass);
            let first = turn(json!({"action": kind, "target": "p2"}));
            assert_ne!(first.action, Action::Pass);
        }
        // Answering it again is fine.
        let reply = turn(json!({"action": "reply", "target": "p1", "text": "Still."}));
        assert_eq!(reply.action, Action::Reply);
    }

    #[test]
    fn talkative_people_are_online_more_often() {
        let agents: Vec<Agent> = (0..20)
            .map(|i| Agent {
                id: i.to_string(),
                name: String::new(),
                age: 40,
                occupation: String::new(),
                location: String::new(),
                traits: Vec::new(),
                bio: String::new(),
                influence: 0.5,
                activity: if i < 10 { 0.1 } else { 0.9 },
                segment_id: None,
            })
            .collect();
        let mut quiet = 0;
        for round in 0..300 {
            let active = draw_active(&agents, 6, &mut Rng::new(1, &[7, round]));
            assert_eq!(active.len(), 6);
            quiet += active.iter().filter(|index| **index < 10).count();
        }
        // An even draw would give 900 of 1800.
        assert!((100..400).contains(&quiet), "{quiet}");
    }

    #[test]
    fn stance_moves_only_with_a_reason() {
        let before = read(json!({"stance": "oppose", "reason": "Costs."}))
            .into_state("a".into(), 1, None)
            .unwrap();
        assert_eq!((before.stance, before.kept_stance), (Some(-0.67), false));

        let unexplained = read(json!({"stance": "support", "reason": "", "sentiment": "positive"}))
            .into_state("a".into(), 2, Some(&before))
            .unwrap();
        assert_eq!(
            (unexplained.stance, unexplained.kept_stance),
            (Some(-0.67), true)
        );
        assert_eq!(unexplained.sentiment, Some(0.5));
        assert_eq!(unexplained.reason, "Costs.");

        let explained = read(json!({"stance": "support", "reason": "They dropped the fee."}))
            .into_state("a".into(), 2, Some(&before))
            .unwrap();
        assert_eq!(
            (explained.stance, explained.kept_stance),
            (Some(0.67), false)
        );

        let silent = read(json!({"action": "pass"}))
            .into_state("a".into(), 2, Some(&before))
            .unwrap();
        assert_eq!((silent.stance, silent.kept_stance), (Some(-0.67), false));
        assert!(
            read(json!({"action": "pass"}))
                .into_state("a".into(), 2, None)
                .is_none()
        );
    }

    fn allowed(keys: &[&str]) -> Open {
        keys.iter()
            .map(|key| ((*key).to_owned(), "a word".to_owned()))
            .collect()
    }

    #[test]
    fn a_second_answer_fills_gaps_and_changes_nothing_else() {
        let config = SimulationConfig {
            outcomes: ["a", "b"]
                .map(|id| crate::model::Outcome {
                    id: id.into(),
                    options: vec!["Yes".into(), "No".into()],
                    ..Default::default()
                })
                .to_vec(),
            ..SimulationConfig::default()
        };
        let keys = allowed(&["stance", "sentiment", "emotion", "confidence", "q1", "q2"]);
        let read = |value: &Value, wanted| read_private(value, wanted, &config, &keys);
        let first = read(
            &json!({"opinion": "One.", "stance": "oppose", "sentiment": "positive", "q1": "Yes",
                    "emotion": "purple", "confidence": "?", "q2": "It depends"}),
            Wanted::All,
        )
        .unwrap();
        assert_eq!(
            Reading::unclear(&first).unwrap().keys,
            ["confidence", "emotion", "q2"]
        );
        let second = read(
            &json!({"opinion": "Two.", "stance": "strongly support", "sentiment": "negative",
                    "q1": "No", "emotion": "angry", "q2": "No"}),
            Wanted::Open,
        )
        .unwrap();
        let joined = first.join(second);
        assert_eq!(joined.opinion, "One.");
        assert_eq!((joined.stance, joined.sentiment), (Some(-0.67), Some(0.5)));
        assert_eq!(joined.emotion, Some(Emotion::Angry));
        assert_eq!(joined.answers["a"], Answer::Choice("Yes".into()));
        assert_eq!(joined.answers["b"], Answer::Choice("No".into()));
        assert_eq!(joined.open_points(), ["confidence"]);
        // The second question names single keys, so one of them alone is an answer.
        assert!(read(&json!({"q2": "No"}), Wanted::Open).is_ok());
        assert!(read(&json!({"confidence": "high"}), Wanted::Open).is_ok());
        // What is clear counts, however little it is.
        assert!(read(&json!({"confidence": "high"}), Wanted::All).is_ok());
        assert!(read(&json!({"stance": "it depends"}), Wanted::All).is_err());
        assert!(read(&json!({"opinion": "Three."}), Wanted::Open).is_err());
    }

    #[test]
    fn a_turn_without_a_position_keeps_what_else_was_said() {
        let turn = |value: Value| read(value).into_state("a".into(), 1, None);
        let moody = turn(json!({"action": "pass", "sentiment": "negative"})).unwrap();
        assert_eq!((moody.stance, moody.sentiment), (None, Some(-0.5)));
        assert!(turn(json!({"action": "pass"})).is_none());
        // A first clear position after an unclear one is no change that needs a reason.
        let first = json!({"action": "pass", "stance": "support"});
        let now = read(first).into_state("a".into(), 2, Some(&moody)).unwrap();
        assert_eq!((now.stance, now.kept_stance), (Some(0.67), false));
        assert_eq!(now.sentiment, Some(-0.5));
    }

    #[test]
    fn a_second_turn_fills_gaps_and_changes_nothing_else() {
        let keys = allowed(&["stance", "sentiment", "emotion"]);
        let read = |value: &Value, wanted| read_turn(value, wanted, &[false; 3], &keys);
        let first = read(
            &json!({"action": "reply", "target": "p2", "text": "No.", "stance": "oppose",
                    "reason": "Costs.", "sentiment": "7", "emotion": "angry"}),
            Wanted::All,
        )
        .unwrap();
        assert_eq!(Reading::unclear(&first).unwrap().keys, ["sentiment"]);
        let second = read(
            &json!({"action": "pass", "text": "Other.", "stance": "support", "reason": "New.",
                    "sentiment": "negative", "emotion": "hopeful"}),
            Wanted::Open,
        )
        .unwrap();
        let joined = first.join(second);
        assert_eq!(
            (joined.action, joined.target, joined.text.as_str()),
            (Action::Reply, Some(1), "No.")
        );
        assert_eq!(
            (joined.stance, joined.reason.as_str()),
            (Some(-0.67), "Costs.")
        );
        assert_eq!(joined.sentiment, Some(-0.5));
        assert_eq!(joined.emotion, Some(Emotion::Angry));
        assert!(joined.unclear.is_empty());
        // A mood that was clear stays as well.
        let mood = |value: Value, wanted| read(&value, wanted).unwrap();
        let clear = mood(
            json!({"action": "pass", "stance": "?", "sentiment": "positive"}),
            Wanted::All,
        );
        let other = mood(
            json!({"stance": "oppose", "sentiment": "negative"}),
            Wanted::Open,
        );
        let joined = clear.join(other);
        assert_eq!((joined.stance, joined.sentiment), (Some(-0.67), Some(0.5)));
        assert!(read(&json!({"sentiment": "mixed"}), Wanted::Open).is_ok());
        assert!(read(&json!({"text": "Hi"}), Wanted::Open).is_err());
    }
}
