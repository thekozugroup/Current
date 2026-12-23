//! Runs of this process that are over although the database does not have their end yet.

use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use super::Store;
use crate::{
    error::{ApiError, Failure},
    model::{Simulation, SimulationStatus},
};

/// What keeps each of these ends from being stored, by simulation.
#[derive(Debug, Default)]
pub(super) struct MissingEnds(Mutex<BTreeMap<String, Failure>>);

impl MissingEnds {
    fn all(&self) -> MutexGuard<'_, BTreeMap<String, Failure>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn ids(&self) -> Vec<String> {
        self.all().keys().cloned().collect()
    }

    /// A simulation as read, with what only this process knows about its end.
    pub(super) fn show(&self, mut simulation: Simulation) -> Simulation {
        if simulation.status == SimulationStatus::Running
            && let Some(end) = self.all().get(&simulation.id)
        {
            simulation.end_unsaved = true;
            simulation.progress.message.clone_from(&end.message);
            simulation.error = Some(end.message.clone());
            simulation.error_reason = end.reason;
        }
        simulation
    }
}

impl Store {
    /// Keeps in mind why the end of a run is not stored yet, or that it now is.
    pub(crate) fn end_missing(&self, id: &str, error: Option<&ApiError>) {
        let Some(error) = error else {
            self.ends.all().remove(id);
            return;
        };
        let message = format!(
            "The run is over, but its end could not be saved yet. Current keeps trying. Reason: {}",
            error.message
        );
        let end = Failure {
            message,
            reason: error.reason,
            ..Failure::default()
        };
        self.ends.all().insert(id.to_owned(), end);
    }
}
