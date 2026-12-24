//! Counts a run's requests before they are sent, and stops the run at its limit.

use std::{
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use tokio_util::sync::CancellationToken;

use super::pace::Pace;
use crate::{
    error::{ApiError, ErrorCode, Failure},
    providers::Gate,
    storage::{Admission, Store, Writer},
};

/// Lets a run's requests out one by one. Each is in the database before it is sent, so the
/// stored count is never too low, whatever happens to the run or to the process.
#[derive(Debug)]
pub(crate) struct RunGate {
    pub store: Arc<Store>,
    pub id: String,
    pub token: String,
    /// Most requests the run may send. `None` for no limit.
    pub limit: Option<u32>,
    pub stop: CancellationToken,
    /// Why the run cannot go on, once a request was held back.
    pub failure: OnceLock<Failure>,
    /// The simulation was no longer the run's to write to before anything else stopped it.
    pub lost: AtomicBool,
    /// How fast the endpoint lets the run go.
    pub pace: Pace,
}

/// How long a run waits for a database that somebody else keeps busy, before it ends.
const PATIENCE: Duration = Duration::from_secs(60);

/// The tries of one write while the database is busy. Whoever waits does so without holding
/// anything, so that a stop is noticed and replies are read meanwhile.
pub(super) struct Turns {
    started: Instant,
    pause: Duration,
}

impl Turns {
    pub(super) fn new() -> Self {
        Self {
            started: Instant::now(),
            pause: Duration::from_millis(2),
        }
    }

    /// How long to wait before the next try, or `None` when that cannot help.
    pub(super) fn next(&mut self, error: &ApiError) -> Option<Duration> {
        if error.code != ErrorCode::Busy || self.started.elapsed() >= PATIENCE {
            return None;
        }
        self.pause = (self.pause * 2).min(Duration::from_millis(50));
        Some(self.pause)
    }
}

impl RunGate {
    /// Stops the run because it was deleted, or ended by another process. One that was stopped
    /// before keeps the end it has.
    pub(super) fn lose(&self) {
        if !self.stop.is_cancelled() {
            self.lost.store(true, Ordering::SeqCst);
        }
        self.stop.cancel();
    }

    fn refuse(&self, failure: Failure) -> String {
        let message = failure.message.clone();
        self.failure.get_or_init(|| failure);
        self.stop.cancel();
        message
    }

    /// Counts a request. A busy database is waited for, unless the run is stopping.
    fn count(&self) -> Result<Admission, ApiError> {
        let writer = Writer {
            store: &self.store,
            id: &self.id,
            token: &self.token,
        };
        let mut turns = Turns::new();
        while !self.stop.is_cancelled() {
            match writer.count_request(self.limit) {
                Err(error) => match turns.next(&error) {
                    Some(pause) => std::thread::sleep(pause),
                    None => return Err(error),
                },
                done => return done,
            }
        }
        Ok(Admission::Stopped)
    }
}

impl Gate for RunGate {
    fn admit(&self) -> Result<(), String> {
        match self.count() {
            Ok(Admission::Counted) => Ok(()),
            Ok(stopped @ (Admission::Stopped | Admission::Lost)) => {
                match stopped {
                    Admission::Lost => self.lose(),
                    _ => self.stop.cancel(),
                }
                Err("The run was stopped, so no request was sent.".to_owned())
            }
            Ok(Admission::AtLimit(limit)) => Err(self.refuse(format!(
                "The run reached its limit of {limit} requests to the endpoint. Check the endpoint, then run the simulation again."
            ).into())),
            // What cannot be counted is not sent.
            Err(error) => Err(self.refuse(error.into())),
        }
    }

    fn pace(&self) -> Option<&Pace> {
        Some(&self.pace)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        model::SimulationConfig,
        statement::Origin,
        storage::{RunStart, TEST_SPACE},
    };

    /// A stopped run counts and sends nothing more, also while the database still has it as
    /// running.
    #[test]
    fn a_stopped_run_counts_nothing_more() {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(Store::open(dir.path()).unwrap());
        store.insert_space(&TEST_SPACE).unwrap();
        let config = SimulationConfig::default();
        store
            .insert_simulation("a", "s", "One", &config, &Origin::default())
            .unwrap();
        store
            .start_run(&RunStart {
                id: "a",
                token: "t",
                config: &store.simulation("a").unwrap().config,
                seed: 1,
                revision: None,
                calls: (1, 3),
                max_calls: None,
                provider_name: "P",
                model: "m",
            })
            .unwrap();
        let gate = RunGate {
            store: Arc::clone(&store),
            id: "a".to_owned(),
            token: "t".to_owned(),
            limit: None,
            stop: CancellationToken::new(),
            failure: OnceLock::new(),
            lost: AtomicBool::new(false),
            pace: Pace::default(),
        };
        let calls = || store.simulation("a").unwrap().usage.calls;
        assert_eq!(gate.admit(), Ok(()));
        assert_eq!(calls(), 1);
        gate.stop.cancel();
        assert!(gate.admit().unwrap_err().contains("was stopped"));
        assert_eq!(calls(), 1);
        assert!(gate.failure.get().is_none());
    }
}
