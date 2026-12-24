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

/// The latest run of a simulation in this process.
#[derive(Debug)]
struct Latest {
    token: String,
    /// What keeps its end from being stored.
    missing: Option<Failure>,
}

/// The runs of this process whose end is not stored, by simulation.
#[derive(Debug, Default)]
pub(super) struct MissingEnds(Mutex<BTreeMap<String, Latest>>);

impl MissingEnds {
    fn all(&self) -> MutexGuard<'_, BTreeMap<String, Latest>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn ids(&self) -> Vec<String> {
        let all = self.all();
        let missing = all.iter().filter(|(_, run)| run.missing.is_some());
        missing.map(|(id, _)| id.clone()).collect()
    }

    /// A simulation as read, with what only this process knows about its end.
    pub(super) fn show(&self, mut simulation: Simulation) -> Simulation {
        if simulation.status == SimulationStatus::Running
            && let Some(run) = self.all().get(&simulation.id)
            && let Some(end) = &run.missing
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
            "This run is not saved yet because another program is using Current’s data. Close other programs that use Current, such as an AI agent, and Current will save it."
        }
        _ => {
            "This run is not saved yet because Current could not write to its data. Keep Current open while it tries again."
        }
    }
}

impl Store {
    /// From now on only this run can say that the end of the simulation is not stored.
    pub(super) fn run_started(&self, id: &str, token: &str) {
        let run = Latest {
            token: token.to_owned(),
            missing: None,
        };
        self.ends.all().insert(id.to_owned(), run);
    }

    /// Forgets a run that is over, with what kept its end from being stored.
    pub(crate) fn run_over(&self, id: &str, token: &str) {
        let mut all = self.ends.all();
        if all.get(id).is_some_and(|run| run.token == token) {
            all.remove(id);
        }
    }

    /// Keeps in mind why the end of a run is not stored yet. Another process can end a run that
    /// is still busy here, and then the simulation may have the next one already.
    pub(crate) fn end_missing(&self, id: &str, token: &str, error: &ApiError) {
        if let Some(run) = self.ends.all().get_mut(id)
            && run.token == token
        {
            run.missing = Some(Failure {
                message: not_saved(error).to_owned(),
                reason: error.reason,
                ..Failure::default()
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Another process can take a run for interrupted and somebody start the next one, while the
    /// first is still busy here.
    #[test]
    fn a_run_speaks_only_for_its_own_end() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        store.run_started("a", "first");
        store.run_started("a", "second");
        store.end_missing("a", "first", &ApiError::busy());
        assert!(store.ends.ids().is_empty(), "the second run is not over");
        store.end_missing("a", "second", &ApiError::busy());
        store.run_over("a", "first");
        assert_eq!(store.ends.ids(), ["a"], "the second end is still missing");
        store.run_over("a", "second");
        assert!(store.ends.ids().is_empty());
    }

    /// Current tries again by itself, and a restart would make the run count as failed.
    #[test]
    fn a_run_that_is_not_saved_yet_asks_only_for_what_helps() {
        let full = ApiError::from(std::io::Error::from(std::io::ErrorKind::StorageFull));
        let other = ApiError::from(rusqlite::Error::InvalidQuery);
        for (error, cause, help) in [
            (full, "the disk is full", "Free some space"),
            (
                ApiError::busy(),
                "another program",
                "Close other programs that use Current, such as an AI agent, and",
            ),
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
