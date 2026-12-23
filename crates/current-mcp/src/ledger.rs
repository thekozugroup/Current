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
    Core, ErrorCode, ErrorReason, RunRequest, RunState, Simulation, SimulationStatus,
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
#[derive(Clone)]
struct Going {
    /// Tells it from every other run this server started.
    turn: u64,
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
    /// Runs started so far.
    turns: u64,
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

    fn page(&self, total: u32) -> Page {
        Page {
            used: self.used,
            reserved: self.reserved(),
            left: self.left(total),
            going: self.going.clone(),
        }
    }
}

/// The numbers of one moment, to work with after the lock is given back.
struct Page {
    used: u32,
    reserved: u32,
    left: u32,
    going: HashMap<String, Going>,
}

impl Page {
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
            names.push(match now {
                Some(now) if now.end_unsaved => {
                    format!("“{}” (`{id}`, over but not saved yet)", line(&now.name))
                }
                Some(now) => format!("“{}” (`{id}`)", line(&now.name)),
                None => format!("one that cannot be read now (`{id}`)"),
            });
        }
        (names.join(", "), back)
    }
}

/// What a run counts for, once it is over.
fn spent(core: &Core, id: &str, run: &Going) -> Option<u32> {
    match core.simulation(id) {
        Ok(now) if run.at.is_none() || now.started_at == run.at => {
            if now.status == SimulationStatus::Running {
                None
            } else if now.error_reason == Some(ErrorReason::Interrupted) {
                // Another program took it for dead, or it is.
                Some(run.reserved)
            } else {
                Some(now.usage.calls)
            }
        }
        // Changed, deleted or run again by another program, and the number with it. All
        // that was set aside counts, so that nothing is forgotten.
        Ok(_) => Some(run.reserved),
        Err(error) if error.code == ErrorCode::NotFound => Some(run.reserved),
        Err(_) => None,
    }
}

/// The lock on the book is held for arithmetic only, never while the database is read: a
/// test asks it before each request, on a thread that other calls need.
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

    /// Counts runs that are over: what they sent takes the place of what was set aside.
    /// Needed before anything deletes what they used.
    pub(crate) fn settle(&self, core: &Core) {
        self.page(core);
    }

    /// Asks what each run counts for, then writes it down. Returns the numbers after that.
    fn settled(&self, spent: impl Fn(&str, &Going) -> Option<u32>) -> Page {
        let going = self.book().going.clone();
        let over: Vec<_> = going
            .iter()
            .filter(|(_, run)| !run.starting)
            .filter_map(|(id, run)| Some((id, run.turn, spent(id, run)?)))
            .collect();
        let mut book = self.book();
        for (id, turn, calls) in over {
            // Another call may have counted it meanwhile.
            if book.going.get(id).is_some_and(|run| run.turn == turn) {
                book.going.remove(id);
                book.used = book.used.saturating_add(calls);
            }
        }
        book.page(self.limits.total)
    }

    fn page(&self, core: &Core) -> Page {
        self.settled(|id, run| spent(core, id, run))
    }

    /// Requests the server may still send, and those set aside for runs that are going on.
    pub(crate) fn left(&self, core: &Core) -> (u32, u32) {
        let page = self.page(core);
        (page.left, page.reserved)
    }

    /// Why this server would refuse a run now because of the total, and what to do.
    pub(crate) fn shortage(&self, core: &Core, most: u32) -> Option<String> {
        let page = self.page(core);
        (most > page.left).then(|| {
            format!(
                "This run can send up to {most} requests to the endpoint and {} of the {} this server may send in total are left{}, so it will refuse this one now. {}",
                page.left,
                self.limits.total,
                set_aside(page.reserved),
                advice(core, &page, most)
            )
        })
    }

    /// What to do after a test that stopped because nothing was left.
    pub(crate) fn after_stopped_test(&self, core: &Core) -> String {
        let page = self.page(core);
        if page.left > 0 {
            return "A run has given requests back since. Call test_provider again.".to_owned();
        }
        advice(core, &page, 1)
    }

    /// Whether a run is being started right now.
    pub(crate) fn is_starting(&self) -> bool {
        self.book().going.values().any(|run| run.starting)
    }

    /// What an endpoint test asks before each of its requests. An error when nothing is left.
    pub(crate) fn gate(&self, core: &Core) -> Result<Arc<TestGate>, ToolError> {
        let page = self.page(core);
        if page.left == 0 {
            let what = "No request was sent: a test needs at least 1";
            return Err(self.used_up(core, &page, what, 1));
        }
        Ok(Arc::new(TestGate {
            book: Arc::clone(&self.book),
            total: self.limits.total,
            refused: AtomicBool::new(false),
        }))
    }

    fn used_up(&self, core: &Core, page: &Page, what: &str, needed: u32) -> ToolError {
        ToolError::new(format!(
            "{what}, and {} of the {} requests this server may send to endpoints in total are left. {} were sent and {} are set aside for runs that are going on.",
            page.left, self.limits.total, page.used, page.reserved
        ))
        .next(advice(core, page, needed))
    }

    /// Starts a run of the setup in `simulation`, and of no other one. Sets aside the most
    /// requests it can take without retries first, so that runs starting at the same time
    /// cannot pass the total together. The engine ends the run there, so that retries
    /// cannot pass it either.
    pub(crate) fn start(
        &self,
        core: &Arc<Core>,
        simulation: &Simulation,
    ) -> Result<RunState, ToolError> {
        let id = &simulation.id;
        let estimate = core.estimate(simulation.config.clone())?;
        self.settle(core);
        // The numbers of this moment, before this run is one of them.
        let (page, most) = {
            let mut book = self.book();
            let page = book.page(self.limits.total);
            let most = estimate.max_calls.min(self.limits.calls).min(page.left);
            if !page.going.contains_key(id) && page.going.len() < self.limits.runs as usize {
                book.turns += 1;
                let run = Going {
                    turn: book.turns,
                    at: None,
                    reserved: most,
                    starting: true,
                };
                book.going.insert(id.clone(), run);
            }
            (page, most)
        };
        if page.going.contains_key(id) {
            return Err(already_running());
        }
        if page.going.len() >= self.limits.runs as usize {
            return Err(self.too_many(core, &page));
        }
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
        self.book().going.remove(id);
        Err(match error.code {
            ErrorCode::OverLimit if estimate.max_calls > self.limits.calls => {
                ToolError::new(format!(
                    "Nothing was started: this run can send up to {} requests to the endpoint ({} planned, the rest for second questions after unclear answers), and the limit is {} for one run.",
                    estimate.max_calls, estimate.calls, self.limits.calls
                ))
                .next(smaller_run())
            }
            ErrorCode::OverLimit if estimate.max_calls > page.left => {
                let what = format!(
                    "Nothing was started: this run can send up to {} requests to the endpoint ({} planned)",
                    estimate.max_calls, estimate.calls
                );
                self.used_up(core, &page, &what, estimate.max_calls)
            }
            // A start changes the revision too, so what the simulation is now says more than
            // the reason of the engine.
            ErrorCode::Conflict => match core.simulation(id).map(|now| now.status) {
                Ok(SimulationStatus::Running) => already_running(),
                Ok(SimulationStatus::Completed) => already_completed(),
                _ => ToolError::new(
                    "The simulation changed while its run was starting, so nothing was started.",
                )
                .next("Check the setup with get_simulation, then call run_simulation again."),
            },
            _ => error.into(),
        })
    }

    fn too_many(&self, core: &Core, page: &Page) -> ToolError {
        ToolError::new(format!(
            "Nothing was started: {} of {} allowed runs are going on: {}.",
            page.going.len(),
            self.limits.runs,
            page.going_on(core).0
        ))
        .next(format!("Wait for one with get_simulation, or stop one with cancel_simulation. Only the user can raise the limit, with --max-concurrent-runs or CURRENT_MCP_MAX_RUNS {ONLY_THE_USER}"))
    }
}

/// What to do when so many requests are not left: wait, if that can be enough.
fn advice(core: &Core, page: &Page, needed: u32) -> String {
    let raise = format!(
        "the user to raise the limit with --max-total-calls or CURRENT_MCP_MAX_TOTAL_CALLS {ONLY_THE_USER}"
    );
    let (names, back) = page.going_on(core);
    if needed > page.left.saturating_add(back) {
        return format!("Ask {raise}");
    }
    format!(
        "Wait with get_simulation until these are over, then try again: {names}. At most {back} requests come back. The other way is to ask {raise}"
    )
}

/// What to do about a run above the limit for one.
pub(crate) fn smaller_run() -> String {
    format!(
        "Either use fewer people or rounds, or ask the user to raise the limit with --max-calls-per-run or CURRENT_MCP_MAX_CALLS {ONLY_THE_USER}"
    )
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
    ToolError::new("Nothing was started: this simulation is completed.")
        .next("Read its results with get_results. Only if you want another run, copy it with duplicate_simulation and run the copy.")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(turn: u64, reserved: u32) -> Going {
        Going {
            turn,
            at: None,
            reserved,
            starting: false,
        }
    }

    /// Reading the database can take seconds. Nobody waits for the lock meanwhile, and a run
    /// that two calls find over is counted once.
    #[test]
    fn the_lock_is_free_while_the_database_is_read() {
        let ledger = Ledger::new(Limits {
            total: 100,
            ..Limits::default()
        });
        ledger.book().going.insert("a".to_owned(), run(1, 40));
        let page = ledger.settled(|_, _| {
            assert!(ledger.book.try_lock().is_ok());
            assert_eq!(ledger.settled(|_, _| Some(10)).left, 90);
            Some(10)
        });
        assert_eq!((page.used, page.left, page.reserved), (10, 90, 0));
        // The same simulation, started again meanwhile, is another run.
        ledger.book().going.insert("a".to_owned(), run(2, 40));
        let page = ledger.settled(|_, _| {
            ledger.book().going.insert("a".to_owned(), run(3, 50));
            Some(10)
        });
        assert_eq!((page.used, page.reserved), (10, 50));
    }

    /// Two servers can start the same simulation at the same moment. The engine lets one of
    /// them, and the other says what is the case.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_start_that_came_too_late_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(dir.path(), current_core::CoreOptions::default()).unwrap();
        // Takes connections and never answers, so that the run goes on.
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = silent.local_addr().unwrap().port();
        let endpoint = core
            .create_provider(current_core::ProviderDraft {
                name: Some("Silent".to_owned()),
                kind: Some(current_core::ProviderKind::Openai),
                base_url: Some(format!("http://127.0.0.1:{port}/v1")),
                default_model: Some("m".to_owned()),
                ..current_core::ProviderDraft::default()
            })
            .unwrap();
        let sample = core.load_sample().unwrap().simulation_id;
        let copy = core
            .find_or_duplicate_simulation(current_core::SimulationDuplicate {
                id: sample.clone(),
                name: None,
                space_id: None,
                external_key: None,
            })
            .unwrap()
            .simulation;
        let limits = || Limits {
            total: 100_000,
            calls: 50_000,
            ..Limits::default()
        };
        let refused = |simulation: &Simulation| {
            let error = Ledger::new(limits()).start(&core, simulation);
            error.unwrap_err().text()
        };
        let mut copy = copy;
        copy.config.provider_id = Some(endpoint.id);
        let copy = core
            .update_simulation(current_core::SimulationUpdate {
                id: copy.id,
                config: Some(copy.config),
                ..current_core::SimulationUpdate::default()
            })
            .unwrap();
        let mut old = copy.clone();
        old.revision += 1;
        assert!(refused(&old).contains("changed while its run was starting"));
        // The sample comes without an endpoint.
        rusqlite::Connection::open(dir.path().join("current.db"))
            .unwrap()
            .execute(
                "UPDATE simulations SET config =
                 (SELECT config FROM simulations WHERE id = ?1) WHERE id = ?2",
                [&copy.id, &sample],
            )
            .unwrap();
        let done = core.simulation(&sample).unwrap();
        assert_eq!(refused(&done), already_completed().text());
        let first = Ledger::new(limits());
        first.start(&core, &copy).unwrap();
        assert_eq!(refused(&copy), already_running().text());
        core.close();
    }

    /// A run whose name cannot be read is said to be that, and not shown without a name.
    #[test]
    fn a_run_that_cannot_be_read_is_named_by_its_id() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(dir.path(), current_core::CoreOptions::default()).unwrap();
        let mut book = Book::default();
        book.going.insert("gone".to_owned(), run(1, 40));
        let going_on = book.page(100).going_on(&core);
        let said = "one that cannot be read now (`gone`)".to_owned();
        assert_eq!(going_on, (said, 40));
        core.close();
    }

    #[test]
    fn what_is_set_aside_counts_against_the_total() {
        let mut book = Book::default();
        assert_eq!(book.left(100), 100);
        book.used = 30;
        for (id, reserved) in [("a", 20), ("b", 40)] {
            book.going.insert(id.to_owned(), run(0, reserved));
        }
        assert_eq!((book.reserved(), book.left(100)), (60, 10));
        assert_eq!(book.left(50), 0);
    }
}
