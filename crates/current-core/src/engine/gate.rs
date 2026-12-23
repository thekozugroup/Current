//! Counts a run's requests before they are sent, and stops the run at its limit.

use std::sync::{Arc, OnceLock};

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
    /// How fast the endpoint lets the run go.
    pub pace: Pace,
}

/// Times a write is tried while another program keeps the database busy. Each try waits up
/// to 10 seconds for its turn, so a lock has to last a minute to end a run.
pub(super) const TRIES: u32 = 6;

/// Whether trying a write again can help.
pub(super) fn is_busy(error: &ApiError) -> bool {
    error.code == ErrorCode::Busy
}

impl RunGate {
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
        let mut tries = 1;
        loop {
            match writer.count_request(self.limit) {
                Err(error) if is_busy(&error) && tries < TRIES => {
                    if self.stop.is_cancelled() {
                        return Ok(Admission::Stopped);
                    }
                    self.store.trace.dropped("counting a request", &error);
                    tries += 1;
                }
                done => return done,
            }
        }
    }
}

impl Gate for RunGate {
    fn admit(&self) -> Result<(), String> {
        let stopped = || Err("The run was stopped, so no request was sent.".to_owned());
        if self.stop.is_cancelled() {
            return stopped();
        }
        match self.count() {
            Ok(Admission::Counted) => Ok(()),
            Ok(Admission::Stopped) => {
                self.stop.cancel();
                stopped()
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
    use crate::{model::SimulationConfig, statement::Origin, storage::RunStart};

    /// A stopped run counts and sends nothing more, also while the database still has it as
    /// running.
    #[test]
    fn a_stopped_run_counts_nothing_more() {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(Store::open(dir.path()).unwrap());
        store.insert_space("s", "Space", "").unwrap();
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
