//! A run from its start to its stored end: prepare, population, first answers,
//! discussion, final poll, themes and report. The steps have files of their own.
//!
//! Each step reads a snapshot, calls the model for many agents at once and stores its
//! output in one transaction, so the result does not depend on the order in which
//! replies arrive. A failed call costs one agent one turn. A run fails only when the
//! endpoint cannot be used.

mod calls;
mod estimate;
mod feed;
mod gate;
mod network;
mod pace;
mod parse;
mod people;
mod poll;
mod population;
mod prepare;
mod progress;
pub(crate) mod prompts;
mod reading;
mod round;
mod society;

use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError, atomic::Ordering},
    time::{Duration, Instant},
};

use tokio::task::{JoinError, JoinSet};
use tokio_util::sync::CancellationToken;

use self::{gate::Turns, progress::elapsed_ms, prompts::Scene, society::Society};
use crate::{
    error::{ApiError, ErrorCode, ErrorReason, Failure},
    metrics::{self, Headline},
    model::{
        Agent, Issue, Phase, Progress, Segment, SimulationConfig, SimulationStatus, Stage, Usage,
    },
    providers::ModelClient,
    report::{themes, written},
    storage::{Pulse, StepRecord, Store, Writer},
    util::off_worker,
};

pub(crate) use calls::CallError;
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
/// Wait before the end of a run is stored again. Doubles up to the longest one, which is
/// short: a program that is about to quit waits only a few seconds.
const END_AGAIN: Duration = Duration::from_millis(200);
const END_LONGEST: Duration = HEARTBEAT;
/// How long a busy database is no news about the end of a run.
const END_SOON: Duration = Duration::from_millis(500);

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
    /// Told what the run found out about its endpoint, if anything, before the end is stored.
    pub proof: Box<dyn Fn(Proof) + Send + Sync>,
}

/// What a run shows about the settings of its endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Proof {
    /// It answered.
    Answered,
    /// It rejected the key in the end, whatever it did before.
    KeyRejected,
}

/// The parts of a run that change.
#[derive(Debug)]
pub(crate) struct Live {
    started: Instant,
    /// All but `calls`, which only the database counts, see [`RunGate`].
    usage: Usage,
    progress: Progress,
    written: Option<Instant>,
    /// The database was busy when the progress was last saved.
    held_up: bool,
    /// Calls finished, for the overall fraction.
    done: u32,
    expected: u32,
    failures_in_a_row: u32,
    fatal: Option<Failure>,
    /// All answers are in. From here on a broken endpoint costs the write-up, not the run.
    answered: bool,
    /// Why the endpoint is no longer asked, once all answers are in.
    given_up: Option<Failure>,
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
            held_up: false,
            done: 0,
            expected: estimate(config, Vec::new()).calls,
            failures_in_a_row: 0,
            fatal: None,
            answered: false,
            given_up: None,
        }
    }
}

/// Why the pipeline ended early.
#[derive(Debug)]
pub(crate) enum Stop {
    /// Cancelled, or the heartbeat found the run lost.
    Cancelled,
    /// Deleted, or ended by another process, as a write found out.
    Lost,
    /// Cannot go on.
    Failed(Failure),
}

impl From<ApiError> for Stop {
    fn from(error: ApiError) -> Self {
        // The answer of [`Writer`] to a run that may not write any more.
        if error.code == ErrorCode::Conflict {
            return Self::Lost;
        }
        Self::Failed(error.into())
    }
}

type Step<T> = Result<T, Stop>;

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

    /// Runs the pipeline to its end and records how it ended. Returns when the end is
    /// stored, or when the run is no longer ours. Once [`Run::stop`] is cancelled, that takes
    /// no longer than storing what there is: nothing waits for a reply or for a pause.
    pub(crate) async fn execute(self: Arc<Self>) {
        self.run_and_store().await;
        self.store.run_over(&self.id, &self.token);
    }

    async fn run_and_store(self: &Arc<Self>) {
        // Stops with this function, however that ends. Without a heartbeat another process
        // takes the run for interrupted, so it goes on until the end is stored.
        let mut heart = JoinSet::new();
        heart.spawn(Arc::clone(self).beat());
        let pipeline = tokio::spawn({
            let run = Arc::clone(self);
            async move { run.pipeline().await }
        });
        let ended = pipeline.await.unwrap_or_else(|error| {
            self.trace_panic(error);
            Err(Stop::Failed(Failure {
                message: "Something went wrong inside Current. Run the simulation again."
                    .to_owned(),
                reason: Some(ErrorReason::Internal),
                ..Failure::default()
            }))
        });

        let fatal = {
            // One that is complete, or stopped or failed before, can still say so, unless it
            // was deleted or started again.
            if matches!(ended, Err(Stop::Lost)) {
                self.gate.lose();
            }
            if ended.is_err() && self.gate.lost.load(Ordering::SeqCst) {
                return;
            }
            let live = self.live();
            self.gate.failure.get().or(live.fatal.as_ref()).cloned()
        };
        let (status, error) = match (ended, fatal) {
            (Ok(()), _) => (SimulationStatus::Completed, None),
            (Err(ended), Some(fatal)) => {
                if let Stop::Failed(other) = ended
                    && other.message != fatal.message
                {
                    let trace = &self.store.trace;
                    trace.write("a run that had failed before", &other.message, None);
                }
                (SimulationStatus::Failed, Some(fatal))
            }
            (Err(Stop::Cancelled | Stop::Lost), None) => (SimulationStatus::Cancelled, None),
            (Err(Stop::Failed(failure)), None) => (SimulationStatus::Failed, Some(failure)),
        };
        if let Some(proof) = self.endpoint_proof(error.as_ref()) {
            // Reads files, and can wait for whoever saves a key.
            off_worker(|| (self.proof)(proof));
        }
        self.store_end(status, error.as_ref()).await;
    }

    /// See [`Run::proof`]. `error` is why the run failed, if it did.
    fn endpoint_proof(&self, error: Option<&Failure>) -> Option<Proof> {
        let live = self.live();
        let rejected = (error.into_iter().chain(&live.given_up))
            .any(|failure| failure.reason == Some(ErrorReason::KeyRejected));
        let answered = live.usage.steps > live.usage.failed_calls;
        match (rejected, answered) {
            (true, _) => Some(Proof::KeyRejected),
            (false, true) => Some(Proof::Answered),
            (false, false) => None,
        }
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
        let mut headline = self.headline(status).unwrap_or_else(|error| {
            self.no_headline(&error);
            None
        });
        let begun = Instant::now();
        let mut pause = END_AGAIN;
        loop {
            let stored = self.try_headline(&mut headline);
            match stored.and_then(|()| self.writer().finish(status, error, &progress, &usage)) {
                // Deleted or ended by another process, so there is no end left to store.
                Err(error) if error.code == ErrorCode::Conflict => break,
                // Somebody else is writing, which takes a moment as a rule.
                Err(error) if error.code == ErrorCode::Busy && begun.elapsed() < END_SOON => {}
                Err(error) => self.mark_unsaved(&error),
                Ok(()) => break,
            }
            tokio::time::sleep(pause).await;
            pause = (pause * 2).min(END_LONGEST);
        }
    }

    /// Keeps in mind that this run is over but its end not stored, and why.
    fn mark_unsaved(&self, error: &ApiError) {
        self.store.end_missing(&self.id, &self.token, error);
    }

    /// Stores the key numbers, once. Only a busy database is an error: the list can do without
    /// them, and the results are computed anew.
    fn try_headline(&self, headline: &mut Option<Headline>) -> Result<(), ApiError> {
        if let Some(numbers) = headline {
            match self.writer().headline(numbers) {
                Err(error) if error.code == ErrorCode::Busy => return Err(error),
                Err(error) => self.no_headline(&error),
                Ok(()) => {}
            }
        }
        *headline = None;
        Ok(())
    }

    fn no_headline(&self, error: &ApiError) {
        self.dropped("keeping the key numbers of a run", error);
    }

    /// Stores something of the run. Waits while another program keeps the database busy.
    pub(crate) async fn save(
        &self,
        write: impl Fn(Writer<'_>) -> Result<(), ApiError>,
    ) -> Result<(), ApiError> {
        let begun = Instant::now();
        let mut turns = Turns::new();
        loop {
            let Err(error) = write(self.writer()) else {
                return Ok(());
            };
            let Some(pause) = turns.next(&error) else {
                return Err(error);
            };
            // Nothing but this keeps the run from ending.
            if self.stop.is_cancelled() && begun.elapsed() >= END_SOON {
                self.mark_unsaved(&error);
            }
            tokio::time::sleep(pause).await;
        }
    }

    /// Records an error that does not stop the run. One is no error: the run was deleted,
    /// or ended by another process, so it has nothing to store any more.
    fn dropped(&self, doing: &str, error: &ApiError) {
        if error.code != ErrorCode::Conflict {
            self.store.trace.dropped(doing, error);
        }
    }

    /// Records why the pipeline broke off, and in which phase.
    fn trace_panic(&self, error: JoinError) {
        let cause = match error.try_into_panic() {
            Ok(cause) => cause,
            Err(error) => Box::new(error.to_string()),
        };
        let cause = (cause.downcast_ref::<String>().map(String::as_str))
            .or_else(|| cause.downcast_ref::<&str>().copied())
            .unwrap_or("no message");
        let doing = format!("a run, in the phase {:?}", self.live().progress.phase);
        let trace = &self.store.trace;
        trace.write(&doing, "It broke off.", Some(before_quote(cause)));
    }

    /// Shows that the run is alive, and notices a cancel request from another process.
    async fn beat(self: Arc<Self>) {
        loop {
            self.retry_progress();
            let mut pulse = self.writer().heartbeat();
            let mut turns = Turns::new();
            while let Err(error) = &pulse
                && let Some(pause) = turns.next(error)
            {
                tokio::time::sleep(pause).await;
                pulse = self.writer().heartbeat();
            }
            match pulse {
                Ok(Pulse::Continue) => {}
                Ok(Pulse::CancelRequested) => self.stop.cancel(),
                Ok(Pulse::Lost) => {
                    self.gate.lose();
                    return;
                }
                // A busy disk is not a reason to stop. The next beat tries again.
                Err(error) => self.dropped("showing that a run is alive", &error),
            }
            tokio::time::sleep(HEARTBEAT).await;
        }
    }

    /// Computes the key numbers for the list of simulations. Loads the whole run, so this is
    /// done once, when the run is over.
    fn headline(&self, status: SimulationStatus) -> Result<Option<Headline>, ApiError> {
        let data = self.store.run_data(&self.id)?;
        Ok(off_worker(|| {
            metrics::compute(&self.id, status, &data).map(|results| metrics::headline(&results))
        }))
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

    fn segment(&self, agent: &Agent) -> Option<&Segment> {
        let id = agent.segment_id.as_deref()?;
        self.config.population.segments.iter().find(|s| s.id == id)
    }
}

/// The start of a panic's message. Those of the standard library quote the text they stumbled
/// over, which can be a person's.
fn before_quote(message: &str) -> &str {
    let end = message.find(['`', '"', '\'', '“', '\n']);
    message[..end.unwrap_or(message.len())].trim_end()
}

#[cfg(test)]
mod tests;
