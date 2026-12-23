//! Running, waiting for, cancelling and deleting.

use std::time::{Duration, Instant};

use current_core::{RunState, SimulationStatus};
use rmcp::model::ProgressNotificationParam;

use super::{
    Context, Reply, blocking,
    providers::find_provider,
    reply,
    setup::{config_from, config_out, problems},
    simulations::{
        check_cost, cost, earlier, make, problem_lines, provider_of, run_data, undo, warning_lines,
    },
    spaces::space_names,
    word,
};
use crate::{
    error::ToolError,
    input::{self, DEFAULT_WAIT, MAX_WAIT},
    output,
    render::{self, full_error, line, quoted},
    server::Server,
};

/// How often a waiting call looks at the run.
const POLL: Duration = Duration::from_millis(250);
/// Longest `cancel_simulation` waits for a run to stop.
const STOPPING: u32 = 10;

pub(super) const WAIT_MORE: &str = "Call get_simulation to keep waiting.";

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
        "Used {} model calls ({} failed), {} tokens sent and {} received. Estimated: {} calls, {} sent, {} received.",
        usage.calls,
        usage.failed_calls,
        usage.prompt_tokens,
        usage.completion_tokens,
        estimate.calls,
        estimate.prompt_tokens,
        estimate.completion_tokens
    )
}

fn seconds(argument: &str, wanted: Option<u32>) -> Result<u32, ToolError> {
    match wanted {
        None => Ok(DEFAULT_WAIT),
        Some(wanted) if wanted <= MAX_WAIT => Ok(wanted),
        Some(_) => Err(ToolError::field(
            argument,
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
    let deadline = Instant::now() + Duration::from_secs(u64::from(seconds));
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
            let left = deadline.saturating_duration_since(Instant::now());
            if !running || left.is_zero() {
                return Ok(state);
            }
            tokio::time::sleep(POLL.min(left)).await;
        }
    };
    tokio::select! {
        biased;
        () = server.closing.cancelled() => Err(ToolError::new(if server.is_mine(id) {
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
    /// Seconds waited. `None` when the call did not wait.
    waited: Option<u32>,
    /// An idempotency key led to a simulation that was already there.
    existed: bool,
}

/// The result of `run_simulation` and `simulate`.
fn run_reply(server: &Server, followed: &Followed) -> Result<Reply, ToolError> {
    let Followed {
        state,
        waited,
        existed,
    } = followed;
    let simulation = server.core.simulation(&state.id)?;
    let status = simulation.status;
    let running = status == SimulationStatus::Running;
    let estimate = server.core.estimate(simulation.config.clone())?;
    let summary = if running {
        None
    } else {
        server
            .core
            .results(&state.id)?
            .map(|results| render::summary(&simulation, &results))
    };
    let error = full_error(
        simulation.error.as_deref(),
        simulation.remote_text.as_deref(),
    );
    let mut untrusted_text = summary
        .as_ref()
        .map(|_| render::untrusted("summary."))
        .unwrap_or_default();
    if error.is_some() {
        untrusted_text.push("error".to_owned());
    }
    let next = match status {
        SimulationStatus::Running => Some(format!(
            "{WAIT_MORE}{}",
            if server.is_mine(&state.id) {
                " The run stops if this server is closed."
            } else {
                ""
            }
        )),
        SimulationStatus::Draft => Some("Call run_simulation to run it.".to_owned()),
        SimulationStatus::Failed => Some("Check the endpoint with test_provider. get_results shows what was collected; run_simulation starts again from the beginning.".to_owned()),
        SimulationStatus::Cancelled => {
            Some("run_simulation starts again from the beginning.".to_owned())
        }
        SimulationStatus::Completed => None,
    };
    let result = output::RunResult {
        id: state.id.clone(),
        name: simulation.name.clone(),
        status: render::status(status).to_owned(),
        finished: !matches!(status, SimulationStatus::Running | SimulationStatus::Draft),
        existed: *existed,
        progress: progress_out(state),
        error,
        estimate: cost(&estimate),
        usage: usage_out(&simulation.usage),
        setup_warnings: estimate.warnings,
        summary,
        untrusted_text,
        next,
    };
    let name = line(&result.name);
    let id = &result.id;
    let notes = format!(
        "{}\n{}",
        warning_lines(&result.setup_warnings),
        cost_text(&result.estimate, &result.usage)
    );
    let before = if *existed {
        "This idempotency key was used before, so nothing new was started and the other arguments were ignored.\n"
    } else {
        ""
    };
    if status == SimulationStatus::Failed {
        let quote = result.error.clone().unwrap_or_default();
        let structured = reply("", &result)?.structured;
        return Err(ToolError::new(format!(
            "{before}The run of \"{name}\" (id `{id}`) failed.{notes}"
        ))
        .quote(quote)
        .next(result.next.unwrap_or_default())
        .structured(structured));
    }
    let body = match (&result.summary, waited) {
        (_, waited) if running => {
            let lead = match waited {
                Some(seconds) if *seconds > 0 => format!("Still running after {seconds} s"),
                _ => "Running".to_owned(),
            };
            format!(
                "{lead}: \"{name}\", id `{id}`. {} ({:.0}%).",
                result.progress.message, result.progress.percent
            )
        }
        (Some(summary), _) => format!(
            "{}\nId `{id}`. get_transcript shows what was said.",
            render::summary_text(&result.name, status, summary)
        ),
        (None, _) => format!(
            "\"{name}\" (id `{id}`) is {} and has no answers.",
            result.status
        ),
    };
    let next = result
        .next
        .as_ref()
        .map(|next| format!("\n\nNext: {next}"))
        .unwrap_or_default();
    reply(format!("{before}{body}{notes}{next}"), &result)
}

/// Checks and starts a run of a simulation that exists.
fn begin(server: &Server, id: &str, discard: bool) -> Result<RunState, ToolError> {
    let simulation = server.core.simulation(id)?;
    match simulation.status {
        SimulationStatus::Completed => {
            return Err(
                ToolError::new("This simulation is completed and cannot run again.")
                    .next("Duplicate it with duplicate_simulation and run the copy."),
            );
        }
        SimulationStatus::Running => {
            return Err(ToolError::new("This simulation is already running.").next(WAIT_MORE));
        }
        _ => {}
    }
    let provider = provider_of(server, &simulation.config)?;
    let problems = problems(&simulation.config, provider.as_ref());
    if !problems.is_empty() {
        return Err(ToolError::new(format!(
            "This setup cannot run yet:{}",
            problem_lines(&problems)
        ))
        .next(TO_FIX));
    }
    check_cost(
        server,
        &cost(&server.core.estimate(simulation.config.clone())?),
    )?;
    if !discard && let Some(what) = run_data(server, &simulation)? {
        return Err(ToolError::field(
            "discard_previous",
            format!("Running again deletes {what}. Pass true to agree."),
        )
        .next("Read what is there with get_results, or keep it by running a copy made with duplicate_simulation."));
    }
    server.start(id).map_err(|error| {
        if error.is_about_arguments() {
            error.next(TO_FIX)
        } else {
            error
        }
    })
}

const TO_FIX: &str = "Fix these arguments with update_simulation, then call run_simulation again.";

pub(super) async fn run(
    server: &Server,
    args: input::Run,
    context: &Context,
) -> Result<Reply, ToolError> {
    let seconds = seconds("timeout_seconds", args.timeout_seconds)?;
    let discard = args.discard_previous.unwrap_or(false);
    let id = args.id;
    let state = {
        let id = id.clone();
        blocking(server, move |server| begin(server, &id, discard)).await?
    };
    let followed = if args.wait.unwrap_or(true) {
        Followed {
            state: follow(server, &id, seconds, context).await?,
            waited: Some(seconds),
            existed: false,
        }
    } else {
        Followed {
            state,
            waited: None,
            existed: false,
        }
    };
    blocking(server, move |server| run_reply(server, &followed)).await
}

/// Makes and starts the simulation, or finds the one an earlier call with the same key
/// made. Returns its id and whether it was there.
fn set_going(
    server: &Server,
    place: &input::Place,
    setup: &input::Setup,
) -> Result<(String, bool), ToolError> {
    let _turn = place.idempotency_key.is_some().then(|| server.creating());
    if let Some(simulation) = earlier(server, place)? {
        return Ok((simulation.id, true));
    }
    let provider = find_provider(server, setup.provider.as_deref())?;
    let config = config_from(setup, Some(provider.id.clone()));
    let estimate = server.core.estimate(config.clone())?;
    let problems = problems(&config, Some(&provider));
    if !problems.is_empty() {
        return Err(ToolError::fields(
            problems
                .into_iter()
                .map(|problem| (problem.argument, problem.message))
                .collect(),
        ));
    }
    check_cost(server, &cost(&estimate))?;
    let made = make(server, place, config)?;
    let id = made.simulation.id.clone();
    if made.simulation.status != SimulationStatus::Draft {
        // Another process used the same key a moment ago.
        return Ok((id, true));
    }
    if let Err(error) = server.start(&id) {
        let state = server.core.run_state(&id)?;
        if state.status != SimulationStatus::Draft {
            return Ok((id, true));
        }
        undo(server, &made)?;
        return Err(error);
    }
    Ok((id, false))
}

pub(super) async fn simulate(
    server: &Server,
    place: input::Place,
    setup: input::Setup,
    wait: input::Wait,
    context: &Context,
) -> Result<Reply, ToolError> {
    let seconds = seconds("timeout_seconds", wait.timeout_seconds)?;
    // Cancelled before anything was made: leave no trace.
    if context.ct.is_cancelled() {
        return Err(ToolError::new("The request was cancelled."));
    }
    let (id, existed) = blocking(server, move |server| set_going(server, &place, &setup)).await?;
    let followed = Followed {
        state: follow(server, &id, seconds, context).await?,
        waited: Some(seconds),
        existed,
    };
    blocking(server, move |server| run_reply(server, &followed)).await
}

pub(super) async fn get_simulation(
    server: &Server,
    args: input::Get,
    context: &Context,
) -> Result<Reply, ToolError> {
    let seconds = seconds("wait_seconds", args.wait_seconds)?;
    let state = follow(server, &args.id, seconds, context).await?;
    blocking(server, move |server| detail(server, &state)).await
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
    if !config.proposition.is_empty() {
        text.push_str(&format!(
            "\n\nStatement support is measured against. {}",
            quoted([&config.proposition])
        ));
    }
    text
}

fn detail(server: &Server, state: &RunState) -> Result<Reply, ToolError> {
    let simulation = server.core.simulation(&state.id)?;
    let provider = provider_of(server, &simulation.config)?;
    let status = render::status(simulation.status);
    let problems = if simulation.status == SimulationStatus::Draft {
        problems(&simulation.config, provider.as_ref())
    } else {
        Vec::new()
    };
    let next = match simulation.status {
        SimulationStatus::Draft if !problems.is_empty() => {
            "Fix the problems with update_simulation."
        }
        SimulationStatus::Draft => "Call run_simulation to run it.",
        SimulationStatus::Running => WAIT_MORE,
        SimulationStatus::Completed => "Call get_results.",
        SimulationStatus::Failed | SimulationStatus::Cancelled => {
            "get_results shows what was collected. run_simulation starts again from the beginning."
        }
    };
    let progress = progress_out(state);
    let config = config_out(&simulation);
    let error = full_error(
        simulation.error.as_deref(),
        simulation.remote_text.as_deref(),
    );
    let mut untrusted_text = Vec::new();
    // A copy carries the statement a model wrote for the original.
    if !config.proposition.is_empty() {
        untrusted_text.push("config.proposition".to_owned());
    }
    if error.is_some() {
        untrusted_text.push("error".to_owned());
    }
    let estimate = cost(&server.core.estimate(simulation.config.clone())?);
    let usage = usage_out(&simulation.usage);
    let mut text = format!(
        "\"{}\" is {status}. Id `{}`.",
        line(&simulation.name),
        simulation.id,
    );
    if simulation.status == SimulationStatus::Running {
        text.push_str(&format!(
            "\nProgress: {} ({:.0}%).",
            progress.message, progress.percent
        ));
    }
    if let Some(error) = &error {
        text.push_str(&format!("\nIt failed. {}\n", quoted([error])));
    }
    text.push_str(&setup_text(&config));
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
        space: output::Ref {
            name: space_names(server)?
                .remove(&simulation.space_id)
                .unwrap_or_default(),
            id: simulation.space_id.clone(),
        },
        status: status.to_owned(),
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
        error,
        untrusted_text,
        next: Some(next.to_owned()),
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
    let status = render::status(state.status);
    let text = if state.status == SimulationStatus::Running {
        format!(
            "Asked the run `{id}` to stop. It has not confirmed yet. If the program that started it is gone, it takes up to 90 seconds until the run counts as failed.\n\nNext: {WAIT_MORE}"
        )
    } else {
        format!("The run is {status}. What was collected is kept.")
    };
    let result = output::Cancelled {
        status: status.to_owned(),
        progress: progress_out(&state),
        id,
    };
    reply(text, &result)
}

pub(super) fn delete(server: &Server, args: input::ById) -> Result<Reply, ToolError> {
    let simulation = server.core.simulation(&args.id)?;
    server.core.delete_simulation(&args.id)?;
    let result = output::Deleted {
        id: simulation.id,
        name: simulation.name,
        deleted: true,
    };
    reply(format!("Deleted \"{}\".", line(&result.name)), &result)
}
