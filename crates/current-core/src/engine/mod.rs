//! The run pipeline: prepare, population, first answers, discussion, final poll,
//! themes and report.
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
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

use self::{
    gate::{TRIES, is_busy},
    progress::elapsed_ms,
    prompts::Scene,
    society::Society,
};
use crate::{
    error::{ApiError, ErrorCode, Failure},
    metrics,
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

    fn segment(&self, agent: &Agent) -> Option<&Segment> {
        let id = agent.segment_id.as_deref()?;
        self.config.population.segments.iter().find(|s| s.id == id)
    }
}
