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
