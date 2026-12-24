//! Runs from their start to their end: `run_simulation`, `simulate`, `cancel_simulation` and
//! `delete_simulation`.

use std::time::Duration;

use current_core::{ErrorReason, Results, RunState, Simulation, SimulationStatus};

use super::{
    Context, Reply, blocking,
    collected::{KEEP, run_again, run_data},
    cost::{cost, cost_text, usage_out},
    follow::{MAY_PAUSE, WAIT_MORE, follow, progress_out, seconds, unsaved},
    once::{earlier, make, undo},
    problems::warning_lines,
    providers::find_provider,
    reply,
    setup::config_from,
    spaces::space_of,
};
use crate::{
    error::ToolError,
    input,
    ledger::{already_completed, already_running},
    output,
    render::{self, line, percent, word},
    server::Server,
};

/// Longest `cancel_simulation` waits for a run to stop.
const STOPPING: u32 = 10;

/// How a call to `run_simulation` or `simulate` came to its run.
struct Followed {
    state: RunState,
    /// Seconds waited at most.
    waited: u32,
    /// An idempotency key led to a simulation that was already there.
    existed: bool,
    /// The space of the simulation is new.
    space_created: bool,
}

/// The reply of `run_simulation` and `simulate`. A run that failed is an error.
fn run_reply(server: &Server, followed: &Followed) -> Result<Reply, ToolError> {
    let simulation = server.core.simulation(&followed.state.id)?;
    let result = run_result(server, &simulation, followed)?;
    let before = if result.existed {
        "This idempotency key was used before, so nothing new was started and the other arguments were ignored.\n"
    } else {
        ""
    };
    let notes = format!(
        "\nIn the {}space “{}”.{}\n{}",
        if result.space_created { "new " } else { "" },
        line(&result.space.name),
        warning_lines(&result.setup_warnings),
        cost_text(&result.estimate, &result.usage)
    );
    if simulation.status == SimulationStatus::Failed {
        return Err(failure(result, before, &notes)?);
    }
    let how_it_stands = how_it_stands(&simulation, &result, followed.waited);
    let next = result
        .next
        .as_ref()
        .map(|next| format!("\n\nNext: {next}"))
        .unwrap_or_default();
    reply(format!("{before}{how_it_stands}{notes}{next}"), &result)
}

fn run_result(
    server: &Server,
    simulation: &Simulation,
    followed: &Followed,
) -> Result<output::RunResult, ToolError> {
    let status = simulation.status;
    let estimate = server.core.estimate(simulation.config.clone())?;
    let results = match status {
        SimulationStatus::Running => None,
        _ => server.core.results(&simulation.id)?,
    };
    let results = results.as_ref();
    Ok(output::RunResult {
        unusable: results.map(render::unusable).unwrap_or_default(),
        id: simulation.id.clone(),
        name: simulation.name.clone(),
        space: space_of(server, simulation)?,
        space_created: followed.space_created,
        status: status.into(),
        finished: !matches!(status, SimulationStatus::Running | SimulationStatus::Draft),
        existed: followed.existed,
        progress: progress_out(&followed.state),
        error: simulation.error.clone(),
        untrusted_endpoint_text: simulation.remote_text.clone(),
        estimate: cost(&estimate),
        usage: usage_out(&simulation.usage),
        setup_warnings: estimate.warnings,
        summary: results.map(|results| render::summary(simulation, results)),
        next: next_step(server, simulation, results),
    })
}

const TEST: &str = "Check the endpoint with test_provider and this simulation’s `model`.";

/// What to call next. Nothing after a completed run, whose results are in the reply.
fn next_step(
    server: &Server,
    simulation: &Simulation,
    results: Option<&Results>,
) -> Option<String> {
    let status = simulation.status;
    match status {
        SimulationStatus::Draft => Some("Call run_simulation to run it.".to_owned()),
        SimulationStatus::Running if simulation.end_unsaved => {
            Some(unsaved(simulation.error_reason))
        }
        SimulationStatus::Running => Some(format!(
            "{WAIT_MORE} {MAY_PAUSE}{}",
            if server.ledger.has(&simulation.id) {
                " The run stops if this server is closed."
            } else {
                ""
            }
        )),
        SimulationStatus::Failed => {
            let first = before_another_try(simulation.error_reason);
            Some(first + &run_again(status, results))
        }
        SimulationStatus::Cancelled => Some(run_again(status, results)),
        SimulationStatus::Completed => None,
    }
}

/// What to do before a failed run is started again, with a space after it.
fn before_another_try(reason: Option<ErrorReason>) -> String {
    match reason {
        // Nothing that anyone could change.
        Some(ErrorReason::Interrupted | ErrorReason::DatabaseBusy | ErrorReason::Internal) => {
            String::new()
        }
        Some(ErrorReason::DiskFull) => {
            "Ask the user to free some space on the disk that holds the data folder first. "
                .to_owned()
        }
        Some(ErrorReason::KeyRejected) => format!("{TEST} "),
        // The sentence of the error names the address and the model.
        Some(ErrorReason::EndpointSetup) => format!(
            "{TEST} Ask the user whether the endpoint is running and its address is right. A wrong model is changed with update_simulation. "
        ),
        _ => format!(
            "If the error asks for another model or question, change that with update_simulation first. Otherwise: {TEST} "
        ),
    }
}

/// The error for a run that failed, with the same facts as a reply.
fn failure(result: output::RunResult, before: &str, notes: &str) -> Result<ToolError, ToolError> {
    let structured = reply("", &result)?.structured;
    let failed = ToolError::new(format!(
        "{before}The run of “{}” (id `{}`) failed. {}{notes}",
        line(&result.name),
        result.id,
        result.error.unwrap_or_default()
    ))
    .next(result.next.unwrap_or_default())
    .structured(structured);
    Ok(match result.untrusted_endpoint_text {
        Some(said) => failed.quote(said),
        None => failed,
    })
}

/// Where a run that did not fail is after `waited` seconds, or what it found.
fn how_it_stands(simulation: &Simulation, result: &output::RunResult, waited: u32) -> String {
    let (name, id) = (line(&result.name), &result.id);
    if simulation.end_unsaved {
        let why = result.error.as_deref().unwrap_or_default();
        return format!("“{name}”, id `{id}`. {why}");
    }
    if simulation.status == SimulationStatus::Running {
        let lead = match waited {
            0 => "Running".to_owned(),
            seconds => format!("Still running after {seconds} s"),
        };
        return format!(
            "{lead}: “{name}”, id `{id}`. {} ({}).",
            result.progress.message,
            percent(result.progress.percent / 100.0)
        );
    }
    match &result.summary {
        Some(summary) => format!(
            "{}\nId `{id}`. get_transcript shows what was said.",
            render::summary_text(simulation, summary, &result.unusable)
        ),
        None => format!(
            "“{name}” (id `{id}`) is {} and has no answers.",
            word(result.status)
        ),
    }
}

/// Starts a run of a simulation that exists. The engine starts it only if it is still the
/// setup that was read here, fits the limits and can run.
fn begin(server: &Server, id: &str, discard: bool) -> Result<RunState, ToolError> {
    let simulation = server.core.simulation(id)?;
    match simulation.status {
        SimulationStatus::Completed => return Err(already_completed()),
        SimulationStatus::Running => return Err(already_running()),
        _ => {}
    }
    let previous = run_data(server, &simulation)?;
    if !discard && let Some(what) = &previous {
        return Err(ToolError::field(
            "discard_previous",
            format!("Running again deletes {what}. Pass true to agree."),
        )
        .next(KEEP));
    }
    server.start(&simulation).map_err(|error| {
        if error.is_about_arguments() {
            error.next(format!(
                "Fix these arguments with update_simulation{}, then call run_simulation again.",
                if previous.is_some() {
                    " and discard_previous: true"
                } else {
                    ""
                }
            ))
        } else {
            error
        }
    })
}

pub(super) async fn run(
    server: &Server,
    args: input::Run,
    wait: input::Wait,
    context: &Context,
) -> Result<Reply, ToolError> {
    let seconds = seconds(wait.wait_seconds)?;
    let discard = args.discard_previous.unwrap_or(false);
    let id = args.id;
    {
        let id = id.clone();
        blocking(server, move |server| begin(server, &id, discard)).await?;
    }
    let followed = Followed {
        state: follow(server, &id, seconds, context).await?,
        waited: seconds,
        existed: false,
        space_created: false,
    };
    blocking(server, move |server| run_reply(server, &followed)).await
}

/// Makes and starts the simulation, or finds the one an earlier call with the same key
/// made. Returns its id, whether it was there and whether its space is new.
fn set_going(
    server: &Server,
    place: &input::Place,
    setup: &input::Setup,
) -> Result<(String, bool, bool), ToolError> {
    let _turn = place.idempotency_key.is_some().then(|| server.creating());
    if let Some(simulation) = earlier(server, place.idempotency_key.as_deref())? {
        return Ok((simulation.id, true, false));
    }
    let provider = find_provider(server, setup.provider.as_deref())?;
    let made = make(server, place, config_from(setup, Some(provider.id)))?;
    let id = made.simulation.id.clone();
    if !made.created {
        // Another process used the same key a moment ago.
        return Ok((id, true, made.space_created));
    }
    if let Err(error) = server.start(&made.simulation) {
        undo(server, &made)?;
        return Err(error);
    }
    Ok((id, false, made.space_created))
}

pub(super) async fn simulate(
    server: &Server,
    place: input::Place,
    setup: input::Setup,
    wait: input::Wait,
    context: &Context,
) -> Result<Reply, ToolError> {
    let seconds = seconds(wait.wait_seconds)?;
    // Cancelled before anything was made: leave no trace.
    if context.ct.is_cancelled() {
        return Err(ToolError::new("The request was cancelled."));
    }
    let (id, existed, space_created) =
        blocking(server, move |server| set_going(server, &place, &setup)).await?;
    let followed = Followed {
        state: follow(server, &id, seconds, context).await?,
        waited: seconds,
        existed,
        space_created,
    };
    blocking(server, move |server| run_reply(server, &followed)).await
}

pub(super) async fn cancel(
    server: &Server,
    args: input::ById,
    context: &Context,
) -> Result<Reply, ToolError> {
    let id = args.id;
    {
        let id = id.clone();
        blocking(server, move |server| {
            Ok(server.core.cancel_simulation(&id)?)
        })
        .await?;
    }
    let state = follow(server, &id, STOPPING, context).await?;
    let text = if state.end_unsaved {
        let why = state.error.as_deref().unwrap_or_default();
        let next = unsaved(state.error_reason);
        format!("There was nothing to stop in `{id}`. {why}\n\nNext: {next}")
    } else if state.status == SimulationStatus::Running {
        format!(
            "Asked the run `{id}` to stop. It has not confirmed yet. If the program that started it is gone, it takes up to 90 seconds until the run counts as failed.\n\nNext: {WAIT_MORE}"
        )
    } else {
        format!(
            "The run is {}. What was collected is kept.",
            word(state.status)
        )
    };
    let result = output::Cancelled {
        status: state.status.into(),
        progress: progress_out(&state),
        id,
    };
    reply(text, &result)
}

/// How often to look whether a run that is to be deleted has stopped, and how many times.
const LOOK: Duration = Duration::from_millis(50);
const LOOKS: u32 = 100;

pub(super) fn delete(server: &Server, args: input::ById) -> Result<Reply, ToolError> {
    let core = &server.core;
    let simulation = core.simulation(&args.id)?;
    if simulation.status == SimulationStatus::Running && server.ledger.has(&args.id) {
        // Stopped first, because what it cost is deleted with it.
        core.cancel_simulation(&args.id)?;
        for _ in 0..LOOKS {
            if core.run_state(&args.id)?.status != SimulationStatus::Running {
                break;
            }
            std::thread::sleep(LOOK);
        }
    }
    server.ledger.settle(core);
    core.delete_simulation(&args.id)?;
    let result = output::Deleted {
        id: simulation.id,
        name: simulation.name,
        deleted: true,
    };
    reply(format!("Deleted “{}”.", line(&result.name)), &result)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only a failure of the endpoint leads to the endpoint.
    #[test]
    fn a_fault_on_this_computer_has_a_step_of_its_own() {
        let step = before_another_try(Some(ErrorReason::DiskFull));
        assert!(step.contains("free some space") && !step.contains("test_provider"));
        for reason in [
            ErrorReason::Interrupted,
            ErrorReason::DatabaseBusy,
            ErrorReason::Internal,
        ] {
            assert_eq!(before_another_try(Some(reason)), "");
        }
        for reason in [
            None,
            Some(ErrorReason::KeyRejected),
            Some(ErrorReason::Timeout),
            Some(ErrorReason::EndpointSetup),
        ] {
            assert!(before_another_try(reason).contains("test_provider"));
        }
    }
}
