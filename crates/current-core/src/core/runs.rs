//! Runs: starting, stopping and following them.

use std::{
    sync::{Arc, Mutex, OnceLock, TryLockError, atomic::AtomicBool},
    time::{Duration, Instant},
};

use super::{
    Core,
    active::{ActiveRun, Listed, locked},
    runtime::runtime,
    setup::Prepared,
};
use crate::{
    api::{
        types::{RunRequest, RunState},
        validate, views,
    },
    engine::{self, Live, Run, RunGate},
    error::ApiError,
    model::SimulationStatus,
    providers::Gate,
    storage::{RunStart, Wait, same_revision},
    util::new_id,
};

impl Core {
    /// Starts a run in the background and returns at once.
    pub fn run_simulation(self: &Arc<Self>, id: &str) -> Result<RunState, ApiError> {
        self.start_run(&RunRequest {
            id: id.to_owned(),
            ..RunRequest::default()
        })
    }

    /// Like [`Core::run_simulation`], and starts nothing when the simulation has another
    /// revision or its run could take more calls than allowed.
    pub fn start_run(self: &Arc<Self>, request: &RunRequest) -> Result<RunState, ApiError> {
        let id = request.id.as_str();
        // A run that lost its process must not pass for one that is still going.
        self.sweep(Wait::ForTurn)?;
        let mut simulation = self.store.simulation(id)?;
        let mut revision = request.expected_revision;
        same_revision(revision, simulation.revision)?;
        let mut tidy = simulation.config.clone();
        validate::normalize(&mut tidy);
        let token = new_id();
        let stop = self.closing.child_token();
        let gate = Arc::new(RunGate {
            store: Arc::clone(&self.store),
            id: id.to_owned(),
            token: token.clone(),
            limit: request.max_calls,
            stop: stop.clone(),
            failure: OnceLock::new(),
            lost: AtomicBool::new(false),
            pace: engine::Pace::default(),
        });
        let learned = self.proven.count();
        let Prepared {
            client,
            provider,
            secrets,
            model,
        } = self.prepare(&tidy, Some(Arc::clone(&gate) as Arc<dyn Gate>))?;
        if tidy != simulation.config {
            // Saved before setups were tidied. The run goes by what is stored, so store it
            // first, unless somebody changed it meanwhile.
            let known = Some(simulation.revision);
            self.store
                .update_simulation(id, None, None, Some(tidy), known)?;
            simulation = self.store.simulation(id)?;
            revision = Some(simulation.revision);
        }
        let mut config = simulation.config.clone();
        let seed = *config
            .seed
            .get_or_insert_with(|| uuid::Uuid::new_v4().as_u128() as u32);
        let estimate = engine::estimate(&config, Vec::new());
        let runtime = runtime()?;

        // Listed before it is stored, so that a program about to end sees it at any time.
        let active = ActiveRun {
            simulation_id: id.to_owned(),
            stop: stop.clone(),
        };
        let listed = Listed::new(&self.runs, &token, active);
        let revision = self.store.start_run(&RunStart {
            id,
            token: &token,
            config: &simulation.config,
            seed,
            revision,
            calls: (estimate.calls, estimate.max_calls),
            max_calls: request.max_calls,
            provider_name: &provider.name,
            model: &model,
        })?;
        let core = Arc::downgrade(self);
        let run = Arc::new(Run {
            store: Arc::clone(&self.store),
            client,
            id: id.to_owned(),
            token,
            live: Mutex::new(Live::new(&config)),
            config,
            model,
            seed: u64::from(seed),
            stop,
            gate,
            proof: Box::new(move |proof| {
                if let Some(core) = core.upgrade() {
                    core.keep_run(&provider, &secrets, proof, learned);
                }
            }),
        });
        // Read before the run goes on, so that the answer is about the start.
        let state = self.run_state(id);
        runtime.spawn(async move {
            let _listed = listed;
            run.execute().await;
        });
        // Somebody else may have renamed it since, which the caller has not seen.
        Ok(RunState { revision, ..state? })
    }

    /// Asks a run to stop, in this process or another.
    pub fn cancel_simulation(&self, id: &str) -> Result<RunState, ApiError> {
        self.sweep(Wait::ForTurn)?;
        let status = self.store.simulation(id)?.status;
        // A run of our own hears it at once, however long the database is busy.
        let own = status == SimulationStatus::Running && self.stop_runs(id);
        let wait = if own { Wait::Never } else { Wait::ForTurn };
        let asked = self.store.request_cancel(id, wait)?;
        if !own && asked == Some(false) {
            return Err(ApiError::conflict("This simulation is not running."));
        }
        self.run_state(id)
    }

    /// Stops every run of this process at once and for good: one that starts later ends
    /// before its first request. Waits for nothing, so the runs end even while the database
    /// is busy. Each records by itself that it was cancelled, see [`Core::is_idle`].
    pub fn close(&self) {
        self.closing.cancel();
    }

    /// Stops every run of this process as [`Core::cancel_simulation`] does, and waits until
    /// each has stored how it ended, for a program that is about to quit. After `limit` it
    /// returns the simulations whose runs have not: something keeps the database from being
    /// written. Those are found later, like any run that was cut off. Runs that start
    /// afterwards go on, in case the program does not quit after all.
    pub async fn stop_all_runs(&self, limit: Duration) -> Result<Vec<String>, ApiError> {
        let end = Instant::now() + limit;
        loop {
            let left = self.own_runs();
            for id in &left {
                self.stop_runs(id);
            }
            if left.is_empty() || Instant::now() >= end {
                return Ok(left);
            }
            pause(Duration::from_millis(50)).await?;
        }
    }

    /// Simulations with a run of this process, which ends when the process does.
    pub(super) fn own_runs(&self) -> Vec<String> {
        (locked(&self.runs).values())
            .map(|run| run.simulation_id.clone())
            .collect()
    }

    /// Whether this process has no run going on or starting. Does not wait either.
    pub fn is_idle(&self) -> bool {
        match self.runs.try_lock() {
            Ok(runs) => runs.is_empty(),
            Err(TryLockError::Poisoned(runs)) => runs.into_inner().is_empty(),
            Err(TryLockError::WouldBlock) => false,
        }
    }

    /// Status, progress and cost of a run.
    pub fn run_state(&self, id: &str) -> Result<RunState, ApiError> {
        Ok(views::run_state(self.simulation(id)?))
    }

    /// Waits until a run is over, wherever it is running. Calls `on_change` whenever
    /// its progress changes.
    pub async fn wait(
        self: &Arc<Self>,
        id: &str,
        mut on_change: impl FnMut(&RunState) + Send,
    ) -> Result<RunState, ApiError> {
        let mut last = None;
        loop {
            let state = self.run_state(id)?;
            if state.status != SimulationStatus::Running {
                return Ok(state);
            }
            if last.as_ref() != Some(&state.progress) {
                on_change(&state);
                last = Some(state.progress);
            }
            pause(Duration::from_millis(400)).await?;
        }
    }

    /// Stops the runs of a simulation that this process has going. Says whether it has any.
    pub(super) fn stop_runs(&self, simulation_id: &str) -> bool {
        let mut any = false;
        for run in locked(&self.runs).values() {
            if run.simulation_id == simulation_id {
                run.stop.cancel();
                any = true;
            }
        }
        any
    }

    /// Marks runs that lost their process, so no list shows them as running forever.
    pub(super) fn sweep(&self, wait: Wait) -> Result<(), ApiError> {
        self.store.sweep_stale(&self.own_runs(), wait)
    }
}

/// Waits on our own runtime, so callers do not need one with a timer.
async fn pause(time: Duration) -> Result<(), ApiError> {
    let _ = runtime()?.spawn(tokio::time::sleep(time)).await;
    Ok(())
}
