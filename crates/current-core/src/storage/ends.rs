//! Runs of this process that are over although the database does not have their end yet.

use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use super::Store;
use crate::{
    error::{ApiError, ErrorCode, ErrorReason, Failure},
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

/// What keeps a run from being saved and what helps, for somebody who has nothing to press:
/// Current tries again by itself. A restart would lose the end.
fn not_saved(error: &ApiError) -> &'static str {
    match (error.reason, error.code) {
        (Some(ErrorReason::DiskFull), _) => {
            "This run is not saved yet because the disk is full. Free some space and Current will save it."
        }
        (_, ErrorCode::Busy) => {
            "This run is not saved yet because another program is using Current’s data. Close that program and Current will save it."
        }
        _ => {
            "This run is not saved yet because Current could not write to its data. Keep Current open while it tries again."
        }
    }
}

impl Store {
    /// Keeps in mind why the end of a run is not stored yet, or that it now is.
    pub(crate) fn end_missing(&self, id: &str, error: Option<&ApiError>) {
        let Some(error) = error else {
            self.ends.all().remove(id);
            return;
        };
        let end = Failure {
            message: not_saved(error).to_owned(),
            reason: error.reason,
            ..Failure::default()
        };
        self.ends.all().insert(id.to_owned(), end);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Current tries again by itself, and a restart would make the run count as failed.
    #[test]
    fn a_run_that_is_not_saved_yet_asks_only_for_what_helps() {
        let full = ApiError::from(std::io::Error::from(std::io::ErrorKind::StorageFull));
        let other = ApiError::from(rusqlite::Error::InvalidQuery);
        for (error, cause, help) in [
            (full, "the disk is full", "Free some space"),
            (ApiError::busy(), "another program", "Close that program"),
            (other, "could not write", "Keep Current open"),
        ] {
            let said = not_saved(&error);
            assert!(said.starts_with("This run is not saved yet because "));
            assert!(said.contains(cause) && said.contains(help), "{said}");
            assert_eq!(said.matches(". ").count(), 1, "{said}");
            assert!(!said.to_lowercase().contains("restart"), "{said}");
            assert!(!said.contains("then try again"), "{said}");
        }
    }
}
