//! Waiting for a run: how long, what is told meanwhile, and what to say of one that goes on.

use std::time::{Duration, Instant};

use current_core::{ErrorReason, RunState, SimulationStatus};
use rmcp::model::ProgressNotificationParam;

use super::{Context, blocking};
use crate::{
    error::ToolError,
    input::{DEFAULT_WAIT, MAX_WAIT},
    output,
    render::word,
    server::Server,
};

/// How often a waiting call looks at the run.
const POLL: Duration = Duration::from_millis(250);
pub(super) const WAIT_MORE: &str = "Call get_simulation to keep waiting.";
/// Said about a run that is going on.
pub(super) const MAY_PAUSE: &str =
    "Its progress can stand still while the endpoint limits requests.";

/// How long to wait for the end of a run that is over to be saved.
const SAVING: Duration = Duration::from_secs(10);

/// What to do about a run that is over and still counts as running, because its end cannot
/// be saved. The engine's reason is written for the app. When it asks to close programs such as
/// an agent, whoever reads this can be the agent that holds the run.
pub(super) fn unsaved(reason: Option<ErrorReason>) -> String {
    let others = match reason {
        Some(ErrorReason::DatabaseBusy) => {
            " The programs to close are the others that use Current, not this agent."
        }
        _ => "",
    };
    format!(
        "Tell the user the reason, and to keep this agent open until the run is saved: if this server closes first, the run counts as failed.{others} The answers are kept, so do not start another run. Call get_simulation later to see whether the end was saved."
    )
}

pub(super) fn progress_out(state: &RunState) -> output::Progress {
    let progress = &state.progress;
    output::Progress {
        phase: word(progress.phase),
        round: progress.round,
        total_rounds: progress.total_rounds,
        percent: (progress.fraction * 1000.0).round() / 10.0,
        message: progress.message.clone(),
    }
}

/// Seconds to wait for: those that were asked for, if they are allowed.
pub(super) fn seconds(wanted: Option<u32>) -> Result<u32, ToolError> {
    match wanted {
        None => Ok(DEFAULT_WAIT),
        Some(wanted) if wanted <= MAX_WAIT => Ok(wanted),
        Some(_) => Err(ToolError::field(
            "wait_seconds",
            format!("Wait at most {MAX_WAIT} seconds. Call get_simulation to wait longer."),
        )),
    }
}

/// Waits up to `seconds` for a run to end and returns where it then is. Sends progress
/// when the request asked for it. A cancelled request ends the wait, not the run.
pub(super) async fn follow(
    server: &Server,
    id: &str,
    seconds: u32,
    context: &Context,
) -> Result<RunState, ToolError> {
    let mut deadline = Instant::now() + Duration::from_secs(u64::from(seconds));
    let mut over = false;
    let token = context.meta.get_progress_token();
    let mut sent = None;
    let step = async {
        loop {
            let state = {
                let id = id.to_owned();
                blocking(server, move |server| Ok(server.core.run_state(&id)?)).await?
            };
            let running = state.status == SimulationStatus::Running;
            let percent = (state.progress.fraction * 100.0).clamp(0.0, 100.0);
            if let Some(token) = token.as_ref().filter(|_| seconds > 0)
                && (running || state.status == SimulationStatus::Completed)
                && sent.is_none_or(|sent| percent > sent)
            {
                // The first message names the run, so that a client that gives up can
                // find it again.
                let message = match sent {
                    None => format!("Simulation {id}: {}", state.progress.message),
                    Some(_) => state.progress.message.clone(),
                };
                sent = Some(percent);
                let update = ProgressNotificationParam::new(token.clone(), percent)
                    .with_total(100.0)
                    .with_message(message);
                if let Err(error) = context.peer.notify_progress(update).await {
                    tracing::debug!("Progress was not delivered: {error}");
                }
            }
            // Nothing more happens in such a run, and what is wrong can last.
            if !over && state.end_unsaved {
                over = true;
                deadline = deadline.min(Instant::now() + SAVING);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if !running || left.is_zero() {
                return Ok(state);
            }
            tokio::time::sleep(POLL.min(left)).await;
        }
    };
    tokio::select! {
        biased;
        () = server.closing.cancelled() => Err(ToolError::new(if server.ledger.has(id) {
            "This server is closing, so it stopped the run. What was collected is kept."
        } else {
            "This server is closing. The run goes on in the program that started it."
        })),
        () = context.ct.cancelled() => {
            Err(ToolError::new("The request was cancelled. The run continues."))
        }
        state = step => state,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_waits_as_long_as_the_instructions_say() {
        assert_eq!(seconds(None).unwrap(), 45);
        assert_eq!(seconds(Some(0)).unwrap(), 0);
        assert_eq!(seconds(Some(600)).unwrap(), 600);
        assert!(seconds(Some(601)).is_err());
    }
}
