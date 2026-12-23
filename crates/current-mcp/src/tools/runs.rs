//! Running, waiting for, cancelling and deleting.

use std::time::{Duration, Instant};

use current_core::{ErrorReason, RunState, SimulationStatus};
use rmcp::model::ProgressNotificationParam;

use super::{
    Context, Reply, blocking,
    collected::{KEEP, run_again, run_data},
    cost::cost,
    once::{earlier, make, undo},
    problems::{problem_lines, problems, warning_lines},
    providers::{find_provider, provider_of},
    reply,
    setup::{SHORT, config_from, config_out},
    spaces::space_names,
};
use crate::{
    error::ToolError,
    input::{self, DEFAULT_WAIT, MAX_WAIT},
    ledger::{already_completed, already_running},
    output,
    render::{self, ANSWER, AROUND, CUTS, line, quoted, size, word},
    server::Server,
};

/// How often a waiting call looks at the run.
const POLL: Duration = Duration::from_millis(250);
/// Longest `cancel_simulation` waits for a run to stop.
const STOPPING: u32 = 10;

pub(super) const WAIT_MORE: &str = "Call get_simulation to keep waiting.";
/// Said about a run that is going on.
const MAY_PAUSE: &str = "Its progress can stand still while the endpoint limits requests.";

/// How long to wait for the end of a run that is over to be saved.
const SAVING: Duration = Duration::from_secs(10);

/// What to do about a run that is over and still counts as running, because its end cannot
/// be saved.
pub(super) const UNSAVED: &str = "Tell the user the reason. The answers are kept, so do not start another run. Call get_simulation later to see whether the end was saved. If this server closes first, the run counts as failed.";

/// Whether a run is over although it still counts as running. Its error then says why.
pub(super) fn is_unsaved(status: SimulationStatus, error: Option<&String>) -> bool {
    status == SimulationStatus::Running && error.is_some()
}

fn progress_out(state: &RunState) -> output::Progress {
    let progress = &state.progress;
    output::Progress {
        phase: word(progress.phase),
        round: progress.round,
        total_rounds: progress.total_rounds,
        percent: (progress.fraction * 1000.0).round() / 10.0,
        message: progress.message.clone(),
    }
}

pub(super) fn usage_out(usage: &current_core::Usage) -> output::Usage {
    output::Usage {
        calls: usage.calls,
        failed_calls: usage.failed_calls,
        prompt_tokens: usage.prompt_tokens,
        completion_tokens: usage.completion_tokens,
        duration_ms: usage.duration_ms,
    }
}

pub(super) fn cost_text(estimate: &output::Cost, usage: &output::Usage) -> String {
    format!(
        "Used {} requests to the endpoint ({} steps failed), {} tokens sent and {} received. Estimated: {} requests ({} at most), {} tokens sent, {} received.",
        usage.calls,
        usage.failed_calls,
        usage.prompt_tokens,
        usage.completion_tokens,
        estimate.calls,
        estimate.max_calls,
        estimate.prompt_tokens,
        estimate.completion_tokens
    )
}

fn seconds(wanted: Option<u32>) -> Result<u32, ToolError> {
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
async fn follow(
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
            if !over && is_unsaved(state.status, state.error.as_ref()) {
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

fn space_of(
    server: &Server,
    simulation: &current_core::Simulation,
) -> Result<output::Ref, ToolError> {
    Ok(output::Ref {
        name: space_names(server)?
            .remove(&simulation.space_id)
            .unwrap_or_default(),
        id: simulation.space_id.clone(),
    })
}

/// The result of `run_simulation` and `simulate`.
fn run_reply(server: &Server, followed: &Followed) -> Result<Reply, ToolError> {
    let Followed {
        state,
        waited,
        existed,
        space_created,
    } = followed;
    let simulation = server.core.simulation(&state.id)?;
    let status = simulation.status;
    let running = status == SimulationStatus::Running;
    let estimate = server.core.estimate(simulation.config.clone())?;
    let results = if running {
        None
    } else {
        server.core.results(&state.id)?
    };
    let again = || run_again(status, results.as_ref());
    let summary = results
        .as_ref()
        .map(|results| render::summary(&simulation, results));
    let unsaved = is_unsaved(status, simulation.error.as_ref());
    let next = match status {
        SimulationStatus::Running if unsaved => Some(UNSAVED.to_owned()),
        SimulationStatus::Running => Some(format!(
            "{WAIT_MORE} {MAY_PAUSE}{}",
            if server.ledger.has(&state.id) {
                " The run stops if this server is closed."
            } else {
                ""
            }
        )),
        SimulationStatus::Draft => Some("Call run_simulation to run it.".to_owned()),
        SimulationStatus::Failed if simulation.error_reason == Some(ErrorReason::Interrupted) => {
            Some(again())
        }
        SimulationStatus::Failed => Some(format!(
            "Check the endpoint with test_provider and this simulation’s `model`. {}",
            again()
        )),
        SimulationStatus::Cancelled => Some(again()),
        SimulationStatus::Completed => None,
    };
    let result = output::RunResult {
        unusable: results.as_ref().map(render::unusable).unwrap_or_default(),
        id: state.id.clone(),
        name: simulation.name.clone(),
        space: space_of(server, &simulation)?,
        space_created: *space_created,
        status: status.into(),
        finished: !matches!(status, SimulationStatus::Running | SimulationStatus::Draft),
        existed: *existed,
        progress: progress_out(state),
        error: simulation.error.clone(),
        untrusted_endpoint_text: simulation.remote_text.clone(),
        estimate: cost(&estimate),
        usage: usage_out(&simulation.usage),
        setup_warnings: estimate.warnings,
        summary,
        next,
    };
    let name = line(&result.name);
    let id = &result.id;
    let notes = format!(
        "\nIn the {}space “{}”.{}\n{}",
        if *space_created { "new " } else { "" },
        line(&result.space.name),
        warning_lines(&result.setup_warnings),
        cost_text(&result.estimate, &result.usage)
    );
    let before = if *existed {
        "This idempotency key was used before, so nothing new was started and the other arguments were ignored.\n"
    } else {
        ""
    };
    if status == SimulationStatus::Failed {
        let structured = reply("", &result)?.structured;
        let error = result.error.as_deref().unwrap_or_default();
        let failed = ToolError::new(format!(
            "{before}The run of “{name}” (id `{id}`) failed. {error}{notes}"
        ))
        .next(result.next.unwrap_or_default())
        .structured(structured);
        return Err(match result.untrusted_endpoint_text {
            Some(said) => failed.quote(said),
            None => failed,
        });
    }
    let body = match &result.summary {
        _ if unsaved => format!(
            "“{name}”, id `{id}`. {}",
            result.error.as_deref().unwrap_or_default()
        ),
        _ if running => {
            let lead = match waited {
                0 => "Running".to_owned(),
                seconds => format!("Still running after {seconds} s"),
            };
            format!(
                "{lead}: “{name}”, id `{id}`. {} ({:.0}%).",
                result.progress.message, result.progress.percent
            )
        }
        Some(summary) => format!(
            "{}\nId `{id}`. get_transcript shows what was said.",
            render::summary_text(&simulation, summary, &result.unusable)
        ),
        None => format!(
            "“{name}” (id `{id}`) is {} and has no answers.",
            word(result.status)
        ),
    };
    let next = result
        .next
        .as_ref()
        .map(|next| format!("\n\nNext: {next}"))
        .unwrap_or_default();
    reply(format!("{before}{body}{notes}{next}"), &result)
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

pub(super) async fn get_simulation(
    server: &Server,
    args: input::Get,
    wait: input::Wait,
    context: &Context,
) -> Result<Reply, ToolError> {
    let seconds = seconds(wait.wait_seconds)?;
    let with_setup = args.setup.unwrap_or(false);
    let state = follow(server, &args.id, seconds, context).await?;
    blocking(server, move |server| detail(server, &state, with_setup)).await
}

/// The setup in words, for clients that show only the text.
fn setup_text(config: &output::Config) -> String {
    let mut text = format!(
        "\nQuestion: {}\n{} people, {} rounds.",
        line(&config.question),
        config.population.size,
        config.rounds
    );
    if !config.context.is_empty() {
        text.push_str(&format!("\nBackground: {}", line(&config.context)));
    }
    for factor in &config.factors {
        text.push_str(&format!(
            "\n- Factor {}: {}",
            line(&factor.name),
            line(&factor.value)
        ));
    }
    for segment in &config.population.segments {
        text.push_str(&format!(
            "\n- Segment {} (share {}): {}",
            line(&segment.name),
            segment.share,
            line(&segment.description)
        ));
    }
    for outcome in &config.outcomes {
        let options: Vec<_> = outcome.options.iter().map(|o| line(o)).collect();
        text.push_str(&format!(
            "\n- Outcome ({}): {} {}",
            word(outcome.kind),
            line(&outcome.prompt),
            options.join(" / ")
        ));
    }
    for event in &config.events {
        text.push_str(&format!(
            "\n- Event in round {}: {}",
            event.round,
            line(&event.content)
        ));
    }
    if config.shortened {
        text.push_str("\nLong texts were cut here. The run uses them whole.");
    }
    if !config.untrusted_proposition.is_empty() {
        text.push_str(&format!(
            "\n\nStatement support is measured against. {}",
            quoted([&config.untrusted_proposition])
        ));
    }
    text
}

/// The setup and its text, with long texts cut so far that both fit into one answer.
fn shown_setup(simulation: &current_core::Simulation) -> (output::Config, String) {
    let shown = |most| {
        let config = config_out(simulation, most);
        let text = setup_text(&config);
        (config, text)
    };
    let mut setup = shown(SHORT);
    for most in CUTS {
        if size(&setup) <= ANSWER - 2 * AROUND {
            break;
        }
        setup = shown(most);
    }
    setup
}

/// While a run is going on, whoever polls has seen its setup, so that comes on request only.
fn detail(server: &Server, state: &RunState, with_setup: bool) -> Result<Reply, ToolError> {
    let simulation = server.core.simulation(&state.id)?;
    let provider = provider_of(server, &simulation.config)?;
    let status = simulation.status;
    let estimate = server.core.estimate(simulation.config.clone())?;
    let problems = if simulation.status == SimulationStatus::Draft {
        problems(&estimate)
    } else {
        Vec::new()
    };
    let unsaved = is_unsaved(status, simulation.error.as_ref());
    let next = match simulation.status {
        SimulationStatus::Draft if !problems.is_empty() => {
            "Fix the problems with update_simulation.".to_owned()
        }
        SimulationStatus::Draft => "Call run_simulation to run it.".to_owned(),
        SimulationStatus::Running if unsaved => UNSAVED.to_owned(),
        SimulationStatus::Running => format!("{WAIT_MORE} {MAY_PAUSE}"),
        SimulationStatus::Completed if simulation.copied_from.is_some() => {
            "Call get_results, or compare_simulations with the original.".to_owned()
        }
        SimulationStatus::Completed => "Call get_results.".to_owned(),
        SimulationStatus::Failed | SimulationStatus::Cancelled => format!(
            "get_results shows what was collected. {}",
            run_again(status, server.core.results(&simulation.id)?.as_ref())
        ),
    };
    let progress = progress_out(state);
    let config =
        (with_setup || status != SimulationStatus::Running).then(|| shown_setup(&simulation));
    let estimate = cost(&estimate);
    let usage = usage_out(&simulation.usage);
    let mut text = format!(
        "“{}” is {}. Id `{}`.",
        line(&simulation.name),
        word(status),
        simulation.id,
    );
    if let Some(from) = &simulation.copied_from {
        text.push_str(&format!(
            "\nCopy of “{}”, id `{}`.",
            line(&from.name),
            from.id
        ));
    }
    if status == SimulationStatus::Running && !unsaved {
        text.push_str(&format!(
            "\nProgress: {} ({:.0}%).",
            progress.message, progress.percent
        ));
    }
    if let Some(error) = &simulation.error {
        let failed = if unsaved { "" } else { "It failed. " };
        text.push_str(&format!("\n{failed}{error}"));
    }
    if let Some(said) = &simulation.remote_text {
        text.push_str(&format!("\n\n{}\n", quoted([said])));
    }
    let (config, setup) = config.unzip();
    text.push_str(&setup.unwrap_or_default());
    text.push_str(&format!("\n\n{}", cost_text(&estimate, &usage)));
    if !problems.is_empty() {
        text.push_str(&format!(
            "\n\nIt cannot run yet:{}",
            problem_lines(&problems)
        ));
    }
    text.push_str(&format!("\n\nNext: {next}"));
    let model = simulation.model.clone().or_else(|| {
        let model = super::setup::model_for(&simulation.config, provider.as_ref());
        (!model.is_empty()).then_some(model)
    });
    let result = output::SimulationDetail {
        copied_from: simulation.copied_from.clone().map(output::Ref::from),
        space: space_of(server, &simulation)?,
        status: status.into(),
        finished: !matches!(
            simulation.status,
            SimulationStatus::Running | SimulationStatus::Draft
        ),
        progress,
        config,
        problems,
        estimate,
        usage,
        provider: simulation
            .provider_name
            .clone()
            .or(provider.map(|provider| provider.name)),
        model,
        revision: simulation.revision,
        error: simulation.error,
        untrusted_endpoint_text: simulation.remote_text,
        next: Some(next),
        id: simulation.id,
        name: simulation.name,
    };
    reply(text, &result)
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
    let text = if let Some(error) =
        (state.error.as_ref()).filter(|error| is_unsaved(state.status, Some(error)))
    {
        format!("There was nothing to stop in `{id}`. {error}\n\nNext: {UNSAVED}")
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

    #[test]
    fn a_call_waits_as_long_as_the_instructions_say() {
        assert_eq!(seconds(None).unwrap(), 45);
        assert_eq!(seconds(Some(0)).unwrap(), 0);
        assert_eq!(seconds(Some(600)).unwrap(), 600);
        assert!(seconds(Some(601)).is_err());
    }
}
