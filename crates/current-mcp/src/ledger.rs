//! What this server may spend, and what it has spent.
//!
//! Whether a run fits its limits is decided by the engine, in the transaction that starts
//! it. This module works out the numbers it is given and keeps the total.

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use current_core::{Core, ErrorCode, RunRequest, RunState, Simulation, SimulationStatus};

use crate::{error::ToolError, render::line};

/// What an agent may spend. Set by the user when the server starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Limits {
    /// Runs of this server going on at once.
    pub(crate) runs: u32,
    /// Most model calls one run can take.
    pub(crate) calls: u32,
    /// Model calls of all runs and tests together, for as long as the server lives.
    pub(crate) total: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            runs: 2,
            calls: 1500,
            total: 10_000,
        }
    }
}

const ONLY_THE_USER: &str = "in the MCP client's configuration. You cannot raise it yourself.";

/// A run this server started and has not counted yet.
struct Going {
    /// When it started, to tell it from a later run of the same simulation. `None` when
    /// that is not known.
    at: Option<String>,
    /// Calls set aside for it: the most it can take.
    reserved: u32,
    /// The engine has not answered yet.
    starting: bool,
}

#[derive(Default)]
struct Book {
    /// Calls that were made and counted.
    used: u32,
    going: HashMap<String, Going>,
}

impl Book {
    fn reserved(&self) -> u32 {
        self.going
            .values()
            .fold(0, |sum, run| sum.saturating_add(run.reserved))
    }

    fn left(&self, total: u32) -> u32 {
        total
            .saturating_sub(self.used)
            .saturating_sub(self.reserved())
    }

    /// Replaces what was set aside for runs that are over by what they used.
    fn settle(&mut self, core: &Core) {
        let mut used = 0_u32;
        self.going.retain(|id, run| {
            if run.starting {
                return true;
            }
            let calls = match core.simulation(id) {
                Ok(now) if run.at.is_none() || now.started_at == run.at => {
                    if now.status == SimulationStatus::Running {
                        return true;
                    }
                    // A step without a reply may cost something too.
                    now.usage.calls.saturating_add(now.usage.failed_calls)
                }
                // Changed, deleted or run again by another program, and the number with
                // it. All that was set aside counts, so that nothing is forgotten.
                Ok(_) => run.reserved,
                Err(error) if error.code == ErrorCode::NotFound => run.reserved,
                Err(_) => return true,
            };
            used = used.saturating_add(calls);
            false
        });
        self.used = self.used.saturating_add(used);
    }
}

pub(crate) struct Ledger {
    pub(crate) limits: Limits,
    book: Mutex<Book>,
}

impl Ledger {
    pub(crate) fn new(limits: Limits) -> Self {
        Self {
            limits,
            book: Mutex::default(),
        }
    }

    fn book(&self) -> MutexGuard<'_, Book> {
        self.book.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether this server started the latest run of a simulation, as far as it knows.
    pub(crate) fn has(&self, id: &str) -> bool {
        self.book().going.contains_key(id)
    }

    /// Counts runs that are over. Needed before anything deletes what they used.
    pub(crate) fn settle(&self, core: &Core) {
        self.book().settle(core);
    }

    /// Calls the server may still make.
    pub(crate) fn left(&self, core: &Core) -> u32 {
        let mut book = self.book();
        book.settle(core);
        book.left(self.limits.total)
    }

    /// Whether a run is being started right now. Does not wait.
    pub(crate) fn is_starting(&self) -> bool {
        self.book
            .try_lock()
            .map_or(true, |book| book.going.values().any(|run| run.starting))
    }

    /// Counts one request that is not part of a run.
    pub(crate) fn count_one(&self, core: &Core) -> Result<(), ToolError> {
        let mut book = self.book();
        book.settle(core);
        if book.left(self.limits.total) == 0 {
            return Err(self.used_up("No request was sent: 1 model call is needed", 0, &book));
        }
        book.used += 1;
        Ok(())
    }

    fn used_up(&self, what: &str, left: u32, book: &Book) -> ToolError {
        ToolError::new(format!(
            "{what}, and {left} of the {} this server may make in total are left. {} were made and {} are set aside for runs that are going on.",
            self.limits.total,
            book.used,
            book.reserved()
        ))
        .next(format!("Ask the user to raise the limit with --max-total-calls or CURRENT_MCP_MAX_TOTAL_CALLS {ONLY_THE_USER}"))
    }

    /// Starts a run of the setup in `simulation`, and of no other one. Sets aside the most
    /// calls it can take first, so that runs starting at the same time cannot pass the
    /// total together.
    pub(crate) fn start(
        &self,
        core: &std::sync::Arc<Core>,
        simulation: &Simulation,
    ) -> Result<RunState, ToolError> {
        let id = &simulation.id;
        let estimate = core.estimate(simulation.config.clone())?;
        let left = {
            let mut book = self.book();
            book.settle(core);
            if book.going.contains_key(id) {
                return Err(already_running());
            }
            if book.going.len() >= self.limits.runs as usize {
                return Err(self.too_many(core, &book));
            }
            let left = book.left(self.limits.total);
            let run = Going {
                at: None,
                reserved: estimate.max_calls.min(left),
                starting: true,
            };
            book.going.insert(id.clone(), run);
            left
        };
        let started = core.start_run(&RunRequest {
            id: id.clone(),
            expected_revision: Some(simulation.revision),
            max_calls: Some(self.limits.calls.min(left)),
        });
        let error = match started {
            Ok(state) => {
                let at = core.simulation(id).ok().and_then(|now| now.started_at);
                if let Some(run) = self.book().going.get_mut(id) {
                    run.at = at;
                    run.starting = false;
                }
                return Ok(state);
            }
            Err(error) => error,
        };
        let mut book = self.book();
        book.going.remove(id);
        Err(match error.code {
            ErrorCode::OverLimit if estimate.max_calls > self.limits.calls => {
                ToolError::new(format!(
                    "Nothing was started: this run can take up to {} model calls ({} planned, the rest for second questions after unclear answers), and the limit is {} calls for one run.",
                    estimate.max_calls, estimate.calls, self.limits.calls
                ))
                .next(format!("Either use fewer people or rounds, or ask the user to raise the limit with --max-calls-per-run or CURRENT_MCP_MAX_CALLS {ONLY_THE_USER}"))
            }
            ErrorCode::OverLimit => self.used_up(
                &format!(
                    "Nothing was started: this run can take up to {} model calls ({} planned)",
                    estimate.max_calls, estimate.calls
                ),
                left,
                &book,
            ),
            ErrorCode::Conflict => {
                drop(book);
                match core.simulation(id).map(|now| now.status) {
                    Ok(SimulationStatus::Running) => already_running(),
                    Ok(SimulationStatus::Completed) => already_completed(),
                    _ => ToolError::new(
                        "The simulation changed while its run was starting, so nothing was started.",
                    )
                    .next("Check the setup with get_simulation, then call run_simulation again."),
                }
            }
            _ => error.into(),
        })
    }

    fn too_many(&self, core: &Core, book: &Book) -> ToolError {
        let going: Vec<String> = book
            .going
            .keys()
            .map(|id| {
                let name = core.simulation(id).map(|s| s.name).unwrap_or_default();
                format!("\"{}\" (`{id}`)", line(&name))
            })
            .collect();
        ToolError::new(format!(
            "Nothing was started: {} of {} allowed runs are going on: {}.",
            going.len(),
            self.limits.runs,
            going.join(", ")
        ))
        .next(format!("Wait for one with get_simulation, or stop one with cancel_simulation. Only the user can raise the limit, with --max-concurrent-runs or CURRENT_MCP_MAX_RUNS {ONLY_THE_USER}"))
    }
}

pub(crate) fn already_running() -> ToolError {
    ToolError::new("This simulation is already running.")
        .next("Call get_simulation to keep waiting.")
}

pub(crate) fn already_completed() -> ToolError {
    ToolError::new("This simulation is completed and cannot run again.")
        .next("Duplicate it with duplicate_simulation and run the copy.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_set_aside_counts_against_the_total() {
        let mut book = Book::default();
        assert_eq!(book.left(100), 100);
        book.used = 30;
        for (id, reserved) in [("a", 20), ("b", 40)] {
            let run = Going {
                at: None,
                reserved,
                starting: true,
            };
            book.going.insert(id.to_owned(), run);
        }
        assert_eq!((book.reserved(), book.left(100)), (60, 10));
        assert_eq!(book.left(50), 0);
    }
}
