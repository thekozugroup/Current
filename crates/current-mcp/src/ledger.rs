//! What this server may spend, and what it has spent.
//!
//! Whether a run fits its limits is decided by the engine, in the transaction that starts
//! it, and the engine lets a run send no more requests than it was started with. This module
//! works out the numbers it is given and keeps the total. The unit everywhere is one request
//! sent to the endpoint.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

use current_core::{
    Core, ErrorCode, INTERRUPTED, RunRequest, RunState, Simulation, SimulationStatus,
    providers::Gate,
};

use crate::{error::ToolError, render::line};

/// What an agent may spend. Set by the user when the server starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Limits {
    /// Runs of this server going on at once.
    pub(crate) runs: u32,
    /// Most requests one run may send to the endpoint.
    pub(crate) calls: u32,
    /// Requests of all runs and tests together, for as long as the server lives.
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

const ONLY_THE_USER: &str = "in the MCP client’s configuration. You cannot raise it yourself.";

/// A run this server started and has not counted yet.
struct Going {
    /// When it started, to tell it from a later run of the same simulation. `None` when
    /// that is not known.
    at: Option<String>,
    /// Requests set aside for it: the engine ends it when it has sent this many.
    reserved: u32,
    /// The engine has not answered yet.
    starting: bool,
}

#[derive(Default)]
struct Book {
    /// Requests that were sent and counted.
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

    /// The runs that are going on, by name and id, and how many requests they give back at
    /// most: what is set aside for them and not sent yet.
    fn going_on(&self, core: &Core) -> (String, u32) {
        let mut back = 0_u32;
        let mut names = Vec::with_capacity(self.going.len());
        for (id, run) in &self.going {
            let now = core.simulation(id).ok();
            // While a run starts, the number is still that of the one before.
            let sent = now
                .as_ref()
                .filter(|now| !run.starting && now.started_at == run.at)
                .map_or(0, |now| now.usage.calls);
            back = back.saturating_add(run.reserved.saturating_sub(sent));
            let name = now.map(|now| now.name).unwrap_or_default();
            names.push(format!("“{}” (`{id}`)", line(&name)));
        }
        (names.join(", "), back)
    }

    /// Replaces what was set aside for runs that are over by what they sent.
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
                    if now.error.as_deref() == Some(INTERRUPTED) {
                        // Another program took it for dead, or it is.
                        run.reserved
                    } else {
                        now.usage.calls
                    }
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
    book: Arc<Mutex<Book>>,
}

/// Counts the requests of an endpoint test one by one, as far as the total allows.
pub(crate) struct TestGate {
    book: Arc<Mutex<Book>>,
    total: u32,
    refused: AtomicBool,
}

impl TestGate {
    /// Whether the test was stopped because nothing was left.
    pub(crate) fn refused(&self) -> bool {
        self.refused.load(Ordering::Relaxed)
    }
}

impl std::fmt::Debug for TestGate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TestGate").finish_non_exhaustive()
    }
}

impl Gate for TestGate {
    fn admit(&self) -> Result<(), String> {
        let mut book = self.book.lock().unwrap_or_else(PoisonError::into_inner);
        if book.left(self.total) == 0 {
            self.refused.store(true, Ordering::Relaxed);
            return Err(format!(
                "Nothing is left of the {} requests this server may send in total, so the test stopped.",
                self.total
            ));
        }
        book.used += 1;
        Ok(())
    }
}

impl Ledger {
    pub(crate) fn new(limits: Limits) -> Self {
        Self {
            limits,
            book: Arc::default(),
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

    /// Requests the server may still send, and those set aside for runs that are going on.
    pub(crate) fn left(&self, core: &Core) -> (u32, u32) {
        let mut book = self.book();
        book.settle(core);
        (book.left(self.limits.total), book.reserved())
    }

    /// Why this server would refuse a run now because of the total, and what to do.
    pub(crate) fn shortage(&self, core: &Core, most: u32) -> Option<String> {
        let mut book = self.book();
        book.settle(core);
        let left = book.left(self.limits.total);
        (most > left).then(|| {
            format!(
                "This run can send up to {most} requests to the endpoint and {left} of the {} this server may send in total are left{}, so it will refuse this one now. {}",
                self.limits.total,
                set_aside(book.reserved()),
                self.advice(core, &book, most)
            )
        })
    }

    /// What to do when so many requests are not left: wait, if that can be enough.
    fn advice(&self, core: &Core, book: &Book, needed: u32) -> String {
        let raise = format!(
            "the user to raise the limit with --max-total-calls or CURRENT_MCP_MAX_TOTAL_CALLS {ONLY_THE_USER}"
        );
        let (names, back) = book.going_on(core);
        if needed > book.left(self.limits.total).saturating_add(back) {
            return format!("Ask {raise}");
        }
        format!(
            "Wait with get_simulation until these are over, then try again: {names}. At most {back} requests come back. The other way is to ask {raise}"
        )
    }

    /// What to do after a test that stopped because nothing was left.
    pub(crate) fn after_stopped_test(&self, core: &Core) -> String {
        let mut book = self.book();
        book.settle(core);
        if book.left(self.limits.total) > 0 {
            return "A run has given requests back since. Call test_provider again.".to_owned();
        }
        self.advice(core, &book, 1)
    }

    /// Whether a run is being started right now. Does not wait.
    pub(crate) fn is_starting(&self) -> bool {
        self.book
            .try_lock()
            .map_or(true, |book| book.going.values().any(|run| run.starting))
    }

    /// What an endpoint test asks before each of its requests. An error when nothing is left.
    pub(crate) fn gate(&self, core: &Core) -> Result<Arc<TestGate>, ToolError> {
        let mut book = self.book();
        book.settle(core);
        if book.left(self.limits.total) == 0 {
            return Err(self.used_up(
                core,
                &book,
                "No request was sent: a test needs at least 1",
                1,
            ));
        }
        Ok(Arc::new(TestGate {
            book: Arc::clone(&self.book),
            total: self.limits.total,
            refused: AtomicBool::new(false),
        }))
    }

    fn used_up(&self, core: &Core, book: &Book, what: &str, needed: u32) -> ToolError {
        ToolError::new(format!(
            "{what}, and {} of the {} requests this server may send to endpoints in total are left. {} were sent and {} are set aside for runs that are going on.",
            book.left(self.limits.total),
            self.limits.total,
            book.used,
            book.reserved()
        ))
        .next(self.advice(core, book, needed))
    }

    /// Starts a run of the setup in `simulation`, and of no other one. Sets aside the most
    /// requests it can take without retries first, so that runs starting at the same time
    /// cannot pass the total together. The engine ends the run there, so that retries
    /// cannot pass it either.
    pub(crate) fn start(
        &self,
        core: &std::sync::Arc<Core>,
        simulation: &Simulation,
    ) -> Result<RunState, ToolError> {
        let id = &simulation.id;
        let estimate = core.estimate(simulation.config.clone())?;
        let (shortage, most) = {
            let mut book = self.book();
            book.settle(core);
            if book.going.contains_key(id) {
                return Err(already_running());
            }
            if book.going.len() >= self.limits.runs as usize {
                return Err(self.too_many(core, &book));
            }
            let left = book.left(self.limits.total);
            // Said with the numbers of this moment. The engine refuses the run.
            let shortage = (estimate.max_calls > left).then(|| {
                let what = format!(
                    "Nothing was started: this run can send up to {} requests to the endpoint ({} planned)",
                    estimate.max_calls, estimate.calls
                );
                self.used_up(core, &book, &what, estimate.max_calls)
            });
            let most = estimate.max_calls.min(self.limits.calls).min(left);
            let run = Going {
                at: None,
                reserved: most,
                starting: true,
            };
            book.going.insert(id.clone(), run);
            (shortage, most)
        };
        let started = core.start_run(&RunRequest {
            id: id.clone(),
            expected_revision: Some(simulation.revision),
            max_calls: Some(most),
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
                    "Nothing was started: this run can send up to {} requests to the endpoint ({} planned, the rest for second questions after unclear answers), and the limit is {} for one run.",
                    estimate.max_calls, estimate.calls, self.limits.calls
                ))
                .next(format!("Either use fewer people or rounds, or ask the user to raise the limit with --max-calls-per-run or CURRENT_MCP_MAX_CALLS {ONLY_THE_USER}"))
            }
            ErrorCode::OverLimit => shortage.unwrap_or_else(|| error.into()),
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
        ToolError::new(format!(
            "Nothing was started: {} of {} allowed runs are going on: {}.",
            book.going.len(),
            self.limits.runs,
            book.going_on(core).0
        ))
        .next(format!("Wait for one with get_simulation, or stop one with cancel_simulation. Only the user can raise the limit, with --max-concurrent-runs or CURRENT_MCP_MAX_RUNS {ONLY_THE_USER}"))
    }
}

/// What to add to the number of requests that are left.
pub(crate) fn set_aside(requests: u32) -> String {
    match requests {
        0 => String::new(),
        _ => format!(", with {requests} more set aside for runs that are going on"),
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
