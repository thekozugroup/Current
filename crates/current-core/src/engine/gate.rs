//! Counts a run's requests before they are sent, and stops the run at its limit.

use std::sync::{Arc, OnceLock};

use tokio_util::sync::CancellationToken;

use crate::{
    error::Failure,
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
}

impl RunGate {
    fn refuse(&self, message: String) -> String {
        self.failure.get_or_init(|| message.clone().into());
        self.stop.cancel();
        message
    }
}

impl Gate for RunGate {
    fn admit(&self) -> Result<(), String> {
        let stopped = || Err("The run was stopped, so no request was sent.".to_owned());
        if self.stop.is_cancelled() {
            return stopped();
        }
        let writer = Writer {
            store: &self.store,
            id: &self.id,
            token: &self.token,
        };
        match writer.count_request(self.limit) {
            Ok(Admission::Counted) => Ok(()),
            Ok(Admission::Stopped) => {
                self.stop.cancel();
                stopped()
            }
            Ok(Admission::AtLimit(limit)) => Err(self.refuse(format!(
                "The run reached its limit of {limit} requests to the endpoint. Requests that had to be repeated count too, so an endpoint that fails often uses it up. Check the endpoint, then run the simulation again."
            ))),
            // What cannot be counted is not sent.
            Err(error) => Err(self.refuse(error.message)),
        }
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
