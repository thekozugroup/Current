//! The runs that this process has going, which it can stop at once.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use tokio_util::sync::CancellationToken;

/// A run going on or starting in this process.
pub(super) struct ActiveRun {
    pub(super) simulation_id: String,
    pub(super) stop: CancellationToken,
}

/// The runs of this process by their token, which tells a run from a later one of the same
/// simulation. Never locked while waiting for the database.
pub(super) type ActiveRuns = Mutex<HashMap<String, ActiveRun>>;

/// Keeps a run among the active ones until it is dropped, however the run ends.
pub(super) struct Listed {
    runs: Arc<ActiveRuns>,
    token: String,
}

impl Listed {
    pub(super) fn new(runs: &Arc<ActiveRuns>, token: &str, run: ActiveRun) -> Self {
        locked(runs).insert(token.to_owned(), run);
        Self {
            runs: Arc::clone(runs),
            token: token.to_owned(),
        }
    }
}

impl Drop for Listed {
    fn drop(&mut self) {
        locked(&self.runs).remove(&self.token);
    }
}

pub(super) fn locked(runs: &ActiveRuns) -> MutexGuard<'_, HashMap<String, ActiveRun>> {
    runs.lock().unwrap_or_else(PoisonError::into_inner)
}
