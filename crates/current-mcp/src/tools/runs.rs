//! Running, waiting for, cancelling and deleting.

use std::time::Duration;

use current_core::{RunState, Simulation, SimulationStatus};
use rmcp::model::ProgressNotificationParam;
use tokio::sync::mpsc;

use super::{
    Context, Reply,
    providers::word,
    reply,
    simulations::{set_up, undo},
    spaces::space_names,
};
use crate::{
    error::ToolError,
    input, output,
    render::{self, clip, line},
    server::Server,
};

const DEFAULT_TIMEOUT: u32 = 300;
const MAX_WAIT: u32 = 3600;
/// Longest background returned by `get_simulation`.
const CONTEXT_SHOWN: usize = 4000;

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

/// Waits up to `seconds` for a run to end and returns where it then is. Sends progress
/// when the request asked for it. A cancelled request ends the wait, not the run.
pub(super) async fn follow(
    server: &Server,
    id: &str,
    seconds: u32,
    context: &Context,
) -> Result<RunState, ToolError> {
    let state = server.core.run_state(id)?;
    if state.status != SimulationStatus::Running || seconds == 0 {
        return Ok(state);
    }
    let token = context.meta.get_progress_token();
    let (sender, mut updates) = mpsc::unbounded_channel();
    let wait = server.core.wait(id, move |state| {
        // The receiver lives as long as the wait.
        let _ = sender.send((state.progress.fraction, state.progress.message.clone()));
    });
    tokio::pin!(wait);
    let timeout = tokio::time::sleep(Duration::from_secs(u64::from(seconds.min(MAX_WAIT))));
    tokio::pin!(timeout);
    let mut sent = -1.0;
    let notify = async |fraction: f64, message: String, sent: &mut f64| {
        let percent = (fraction * 100.0).clamp(0.0, 100.0);
        if let Some(token) = &token
            && percent > *sent
        {
            *sent = percent;
            let update = ProgressNotificationParam::new(token.clone(), percent)
                .with_total(100.0)
                .with_message(message);
            if let Err(error) = context.peer.notify_progress(update).await {
                tracing::debug!("Progress was not delivered: {error}");
            }
        }
    };
    loop {
        tokio::select! {
            biased;
            () = context.ct.cancelled() => {
                return Err(ToolError::new("The request was cancelled. The run continues."));
            }
            Some((fraction, message)) = updates.recv() => {
                notify(fraction, message, &mut sent).await;
            }
            state = &mut wait => {
                let state = state?;
                if state.status == SimulationStatus::Completed {
                    notify(1.0, state.progress.message.clone(), &mut sent).await;
                }
                return Ok(state);
            }
            () = &mut timeout => return Ok(server.core.run_state(id)?),
        }
    }
}

pub(super) const WAIT_MORE: &str = "Call get_simulation with wait_seconds to keep waiting.";

/// The result of `run_simulation` and `simulate`.
fn run_reply(server: &Server, state: &RunState, waited: Option<u32>) -> Result<Reply, ToolError> {
    let simulation = server.core.simulation(&state.id)?;
    if state.status == SimulationStatus::Failed {
        return Err(ToolError::new(format!(
            "The run of \"{}\" (id {}) failed: {}",
            line(&simulation.name),
            state.id,
            state.error.as_deref().unwrap_or("no reason was recorded.")
        ))
        .next("Check the provider and model. get_results shows what was collected; run_simulation starts it again."));
    }
    let running = state.status == SimulationStatus::Running;
    let summary = if running {
        None
    } else {
        server
            .core
            .results(&state.id)?
            .map(|results| render::summary(&simulation, &results))
    };
    let progress = progress_out(state);
    let next = running.then(|| WAIT_MORE.to_owned());
    let text = if running {
        let lead = match waited {
            Some(seconds) => format!("Still running after {seconds} s"),
            None => "Started".to_owned(),
        };
        format!(
            "{lead}: \"{}\", id `{}`. {} ({:.0}%).\n\nNext: {WAIT_MORE} The run stops if this server is closed.",
            line(&simulation.name),
            state.id,
            progress.message,
            progress.percent
        )
    } else {
        match &summary {
            Some(summary) => format!(
                "{}\nId `{}`. get_transcript shows what was said.",
                render::summary_text(&simulation.name, state.status, summary),
                state.id
            ),
            None => format!(
                "\"{}\" (id `{}`) is {} and collected no answers.",
                line(&simulation.name),
                state.id,
                render::status(state.status)
            ),
        }
    };
    let result = output::RunResult {
        id: state.id.clone(),
        name: simulation.name,
        status: render::status(state.status).to_owned(),
        finished: !running,
        progress,
        summary,
        next,
    };
    reply(text, &result)
}

fn start(server: &Server, id: &str) -> Result<RunState, ToolError> {
    let state = server.core.run_simulation(id)?;
    server.remember(id);
    Ok(state)
}

pub(super) async fn run(
    server: &Server,
    args: input::Run,
    context: &Context,
) -> Result<Reply, ToolError> {
    let state = start(server, &args.id)?;
    if !args.wait.unwrap_or(true) {
        return run_reply(server, &state, None);
    }
    let seconds = args
        .timeout_seconds
        .unwrap_or(DEFAULT_TIMEOUT)
        .min(MAX_WAIT);
    let state = follow(server, &args.id, seconds, context).await?;
    run_reply(server, &state, Some(seconds))
}

pub(super) async fn simulate(
    server: &Server,
    args: input::NewSimulation,
    timeout: Option<u32>,
    context: &Context,
) -> Result<Reply, ToolError> {
    // Cancelled before anything was made: leave no trace.
    if context.ct.is_cancelled() {
        return Err(ToolError::new("The request was cancelled."));
    }
    let created = set_up(server, &args)?;
    if let Err(error) = start(server, &created.id) {
        undo(server, &created)?;
        return Err(error);
    }
    let seconds = timeout.unwrap_or(DEFAULT_TIMEOUT).min(MAX_WAIT);
    let state = follow(server, &created.id, seconds, context).await?;
    run_reply(server, &state, Some(seconds))
}

fn config_out(simulation: &Simulation) -> output::Config {
    let config = &simulation.config;
    output::Config {
        question: config.question.clone(),
        proposition: if simulation.proposition.is_empty() {
            config.proposition.clone()
        } else {
            simulation.proposition.clone()
        },
        context: clip(&config.context, CONTEXT_SHOWN),
        factors: config
            .factors
            .iter()
            .map(|f| input::Factor {
                name: f.name.clone(),
                value: f.value.clone(),
                note: f.note.clone(),
            })
            .collect(),
        population_size: config.population.size,
        segments: config
            .population
            .segments
            .iter()
            .map(|s| input::Segment {
                name: s.name.clone(),
                description: s.description.clone(),
                share: s.share,
            })
            .collect(),
        outcomes: config
            .outcomes
            .iter()
            .map(|o| input::Outcome {
                kind: o.kind.into(),
                prompt: o.prompt.clone(),
                options: o.options.clone(),
                scale_min: o.scale_min,
                scale_max: o.scale_max,
                min_label: o.min_label.clone(),
                max_label: o.max_label.clone(),
            })
            .collect(),
        events: config
            .events
            .iter()
            .map(|e| input::Event {
                round: e.round,
                content: e.content.clone(),
            })
            .collect(),
        rounds: config.rounds,
        temperature: config.temperature,
        concurrency: config.concurrency,
        active_share: config.active_share,
        stability_check: config.stability_check,
        seed: config.seed,
    }
}

pub(super) async fn get_simulation(
    server: &Server,
    args: input::Get,
    context: &Context,
) -> Result<Reply, ToolError> {
    let state = follow(server, &args.id, args.wait_seconds.unwrap_or(0), context).await?;
    let simulation = server.core.simulation(&args.id)?;
    let names = space_names(server)?;
    let status = render::status(simulation.status);
    let next = match simulation.status {
        SimulationStatus::Draft => "Call run_simulation to run it.",
        SimulationStatus::Running => WAIT_MORE,
        SimulationStatus::Completed => "Call get_results.",
        SimulationStatus::Failed | SimulationStatus::Cancelled => {
            "get_results shows what was collected. run_simulation starts again from the beginning."
        }
    };
    let progress = progress_out(&state);
    let config = config_out(&simulation);
    let mut text = format!(
        "\"{}\" is {status}. Id `{}`.\nQuestion: {}",
        line(&simulation.name),
        simulation.id,
        line(&config.question)
    );
    if simulation.status == SimulationStatus::Running {
        text.push_str(&format!(
            "\nProgress: {} ({:.0}%).",
            progress.message, progress.percent
        ));
    }
    for factor in &config.factors {
        text.push_str(&format!(
            "\n- {}: {}",
            line(&factor.name),
            line(&factor.value)
        ));
    }
    text.push_str(&format!(
        "\n{} people, {} rounds.",
        config.population_size, config.rounds
    ));
    if let Some(error) = &simulation.error {
        text.push_str(&format!("\nError: {error}"));
    }
    text.push_str(&format!("\n\nNext: {next}"));
    let usage = &simulation.usage;
    let result = output::SimulationDetail {
        space: output::Ref {
            name: names.get(&simulation.space_id).cloned().unwrap_or_default(),
            id: simulation.space_id.clone(),
        },
        status: status.to_owned(),
        finished: !matches!(
            simulation.status,
            SimulationStatus::Running | SimulationStatus::Draft
        ),
        progress,
        config,
        usage: output::Usage {
            calls: usage.calls,
            failed_calls: usage.failed_calls,
            prompt_tokens: usage.prompt_tokens,
            completion_tokens: usage.completion_tokens,
            duration_ms: usage.duration_ms,
        },
        provider: simulation.provider_name.clone(),
        model: simulation.model.clone(),
        error: simulation.error.clone(),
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
    server.core.cancel_simulation(&args.id)?;
    let state = follow(server, &args.id, 10, context).await?;
    let status = render::status(state.status);
    let text = if state.status == SimulationStatus::Running {
        format!(
            "Asked the run to stop. It has not stopped yet; check get_simulation. Id `{}`.",
            args.id
        )
    } else {
        format!("The run is {status}. What was collected is kept.")
    };
    let result = output::Cancelled {
        status: status.to_owned(),
        progress: progress_out(&state),
        id: args.id,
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
