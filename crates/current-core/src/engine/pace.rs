//! How fast a run may send: one pace for all its calls, learned from an endpoint that
//! refuses requests for their rate.
//!
//! Until the first refusal nothing is held back. From then on the run goes in stretches:
//!
//! 1. A refusal stops everybody for one shared pause: as long as the endpoint asks for in
//!    `Retry-After`, otherwise longer each time.
//! 2. After it a single request goes first. When it is refused too, the pause starts over.
//! 3. When it is not, the others follow, spaced by what got through in the last stretch,
//!    its pause included. That is the rate the endpoint allows, whether it counts by the
//!    second or by the minute.
//! 4. Each accepted request brings the next ones a little closer together, so a run finds
//!    its speed again when the endpoint allows more.
//!
//! A refused call gets back in line. It costs a request, but not one of the few repeats that
//! other errors have, so nobody loses an answer because the run was too fast.

use std::{
    future::Future,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use tokio::{sync::Notify, time::Instant};

use crate::{
    providers::{ProviderError, RetryPolicy},
    util::Rng,
};

/// Refusals in a row after which the endpoint counts as closed. With the usual delays that
/// is more than a minute, and limits by the minute are the slowest ones that are worth
/// waiting for. Also the most times that one call gets back in line.
const PATIENCE: u32 = 10;

/// How much closer each accepted request brings the next ones, until the pace was too fast
/// once. The first estimate can be far too slow: it counts what came before the rush.
const CATCH_UP: f64 = 0.9;
/// The same from then on. Each time too fast costs a request.
const CREEP: f64 = 0.97;
/// Most that one refusal can stretch the time between two requests.
const SLOW_DOWN: f64 = 1.25;
/// The slowest pace, as a multiple of the first estimate. Some endpoints refuse whatever the
/// rate is, and slowing down more and more would not help with those.
const SLOWEST: u32 = 4;
/// Requests closer together than this are not held back at all.
const NO_GAP: Duration = Duration::from_millis(1);

/// What a request came back with, and the wait its answer asked for.
type Sent<T> = Result<T, (ProviderError, Option<Duration>)>;

/// The shared pace of one run.
#[derive(Debug, Default)]
pub struct Pace {
    /// Whoever holds it leaves next. First come, first served.
    door: tokio::sync::Mutex<()>,
    state: Mutex<State>,
    /// The request that goes first after a pause has an answer.
    tested: Notify,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Mode {
    /// Requests leave, `gap` apart.
    #[default]
    Open,
    /// Nobody leaves before `next`.
    Paused,
    /// One request has left after a pause. The others wait for what becomes of it.
    Testing { left: Instant },
}

#[derive(Debug, Default)]
struct State {
    mode: Mode,
    /// Number of the stretch that is going on. A new one starts after each pause.
    stretch: u64,
    /// When the stretch started, how many requests left in it and how many were refused.
    since: Option<Instant>,
    sent: u32,
    refused: u32,
    /// Time between two requests. Zero as long as nothing is held back.
    gap: Duration,
    /// The longest gap allowed. Set with the first one.
    longest: Option<Duration>,
    /// The next request leaves no earlier than this.
    next: Option<Instant>,
    /// Refusals since a request was last accepted. Those that belong together count once.
    in_a_row: u32,
    /// Why nothing is sent any more.
    closed: Option<ProviderError>,
}

/// A request that may leave now.
#[derive(Debug, Clone, Copy)]
struct Ticket {
    /// The stretch it belongs to. For a test, the one that starts if it is accepted.
    stretch: u64,
    tests: bool,
}

/// What to do before the next request can leave.
enum Hold {
    Go(Ticket),
    Until(Instant),
    /// Until the test has an answer, but no longer than this.
    Test(Instant),
}

impl Pace {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the endpoint refused so often in a row that the run stopped asking.
    pub(crate) fn is_closed(&self) -> bool {
        self.state().closed.is_some()
    }

    /// Sends a request when its turn has come, and again for as long as it is refused for
    /// its rate. Any other outcome is returned at once.
    pub(crate) async fn send<T, F: Future<Output = Sent<T>>>(
        &self,
        policy: RetryPolicy,
        once: impl Fn() -> F,
    ) -> Sent<T> {
        let mut tries = 0;
        loop {
            tries += 1;
            let ticket = self
                .turn(policy.base_delay)
                .await
                .map_err(|closed| (closed, None))?;
            let result = once().await;
            let Err((error @ ProviderError::RateLimited { .. }, asked)) = &result else {
                self.accepted(ticket);
                return result;
            };
            self.refused(ticket, tries, error, *asked, policy);
            if tries >= PATIENCE {
                return result;
            }
        }
    }

    /// Waits until the next request may leave. An error when none may any more.
    ///
    /// A test whose call is dropped leaves the others waiting for `test_time` at most.
    async fn turn(&self, test_time: Duration) -> Result<Ticket, ProviderError> {
        let _door = self.door.lock().await;
        loop {
            let hold = self.state().hold(Instant::now(), test_time)?;
            match hold {
                Hold::Go(ticket) => return Ok(ticket),
                Hold::Until(next) => tokio::time::sleep_until(next).await,
                Hold::Test(end) => {
                    // Either way the state says what comes next.
                    let _ = tokio::time::timeout_at(end, self.tested.notified()).await;
                }
            }
        }
    }

    fn accepted(&self, ticket: Ticket) {
        let mut state = self.state();
        match state.mode {
            Mode::Testing { left } if ticket.tests => {
                state.open(left);
                state.in_a_row = 0;
                self.tested.notify_one();
            }
            Mode::Open if ticket.stretch == state.stretch => {
                state.in_a_row = 0;
                state.speed_up();
            }
            // It left before the last refusal, so it says nothing about now.
            _ => {}
        }
    }

    fn refused(
        &self,
        ticket: Ticket,
        tries: u32,
        error: &ProviderError,
        asked: Option<Duration>,
        policy: RetryPolicy,
    ) {
        let mut state = self.state();
        let now = Instant::now();
        let testing = ticket.tests && matches!(state.mode, Mode::Testing { .. });
        if testing || ticket.stretch == state.stretch {
            state.refused += 1;
        }
        if testing || (state.mode == Mode::Open && ticket.stretch == state.stretch) {
            state.in_a_row += 1;
            let wait = state.pause(policy).max(asked.unwrap_or_default());
            state.next = Some(now + wait.min(policy.max_delay));
            state.mode = Mode::Paused;
            // One call that is refused over and over may be at fault itself.
            if state.in_a_row >= PATIENCE && tries < state.in_a_row {
                state.closed = Some(error.clone());
            }
            self.tested.notify_one();
        } else if state.mode == Mode::Paused
            && let Some(asked) = asked
        {
            // Sent together with the one that started the pause.
            let until = now + asked.min(policy.max_delay);
            state.next = state.next.max(Some(until));
        }
    }
}

impl State {
    fn hold(&mut self, now: Instant, test_time: Duration) -> Result<Hold, ProviderError> {
        if let Some(closed) = &self.closed {
            return Err(closed.clone());
        }
        if let Mode::Testing { left } = self.mode {
            // Refusals come quickly and answers do not, so silence is a good sign.
            let end = left + test_time;
            if now < end {
                return Ok(Hold::Test(end));
            }
            self.open(left);
        }
        if let Some(next) = self.next.filter(|next| *next > now) {
            return Ok(Hold::Until(next));
        }
        self.since.get_or_insert(now);
        self.sent += 1;
        let tests = self.mode == Mode::Paused;
        if tests {
            self.mode = Mode::Testing { left: now };
        } else {
            self.next = Some(now + self.gap);
        }
        Ok(Hold::Go(Ticket {
            stretch: self.stretch + u64::from(tests),
            tests,
        }))
    }

    /// Starts a new stretch with the test that left at `left`, at the pace the last stretch
    /// had with its pauses.
    fn open(&mut self, left: Instant) {
        let took = left - self.since.unwrap_or(left);
        // The test is one of those sent.
        let passed = self.sent.saturating_sub(self.refused + 1).max(1);
        let found = took / passed;
        let longest = *self.longest.get_or_insert(found * SLOWEST);
        self.gap = if self.gap.is_zero() {
            found
        } else {
            found.clamp(self.gap, self.gap.mul_f64(SLOW_DOWN))
        }
        .min(longest);
        self.mode = Mode::Open;
        self.stretch += 1;
        (self.since, self.sent, self.refused) = (Some(left), 1, 0);
        self.next = Some(left + self.gap);
    }

    fn speed_up(&mut self) {
        // The first gap came with stretch 1, and the next refusal ends that.
        let step = if self.stretch <= 1 { CATCH_UP } else { CREEP };
        self.gap = self.gap.mul_f64(step);
        if self.gap < NO_GAP {
            self.gap = Duration::ZERO;
        }
    }

    /// How long to wait when the endpoint does not say.
    fn pause(&self, policy: RetryPolicy) -> Duration {
        let doubled = |times: u32| policy.base_delay.saturating_mul(1 << times.min(16));
        let wait = match self.in_a_row {
            // At a learned pace the run is only a little too fast.
            0 | 1 if !self.gap.is_zero() => (self.gap * 2).min(policy.base_delay),
            0 | 1 => policy.base_delay,
            more => doubled(more - 1),
        };
        // Half fixed, half random, so several runs do not come back together.
        wait.mul_f64(0.5 + Rng::from_entropy().unit() * 0.5)
    }
}

#[cfg(test)]
mod tests;
