//! `get_simulation`: the status of a simulation, its setup, and what to do next.

use current_core::{Estimate, RunState, Simulation, SimulationStatus};

use super::{
    Context, Reply, blocking,
    collected::run_again,
    cost::{cost, cost_text, usage_out},
    follow::{MAY_PAUSE, WAIT_MORE, follow, progress_out, seconds, unsaved},
    problems::{problem_lines, problems},
    providers::provider_of,
    reply,
    setup::{SHORT, config_out, model_for},
    spaces::space_of,
};
use crate::{
    error::ToolError,
    input, output,
    render::{ANSWER, AROUND, CUTS, line, percent, quoted, size, word},
    server::Server,
};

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
fn shown_setup(simulation: &Simulation) -> (output::Config, String) {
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
    let (status, unsaved) = (simulation.status, simulation.end_unsaved);
    let estimate = server.core.estimate(simulation.config.clone())?;
    let shown = with_setup || status != SimulationStatus::Running;
    let (config, setup) = shown.then(|| shown_setup(&simulation)).unzip();
    let result = found(server, simulation, state, &estimate, config)?;
    reply(
        text(status, unsaved, &result, &setup.unwrap_or_default()),
        &result,
    )
}

fn found(
    server: &Server,
    simulation: Simulation,
    state: &RunState,
    estimate: &Estimate,
    config: Option<output::Config>,
) -> Result<output::SimulationDetail, ToolError> {
    let provider = provider_of(server, &simulation.config)?;
    let status = simulation.status;
    let problems = if status == SimulationStatus::Draft {
        problems(estimate)
    } else {
        Vec::new()
    };
    let model = simulation.model.clone().or_else(|| {
        let model = model_for(&simulation.config, provider.as_ref());
        (!model.is_empty()).then_some(model)
    });
    Ok(output::SimulationDetail {
        next: Some(next_step(server, &simulation, !problems.is_empty())?),
        copied_from: simulation.copied_from.clone().map(output::Ref::from),
        space: space_of(server, &simulation)?,
        status: status.into(),
        finished: !matches!(status, SimulationStatus::Running | SimulationStatus::Draft),
        progress: progress_out(state),
        config,
        problems,
        estimate: cost(estimate),
        usage: usage_out(&simulation.usage),
        provider: simulation
            .provider_name
            .or(provider.map(|provider| provider.name)),
        model,
        revision: simulation.revision,
        error: simulation.error,
        untrusted_endpoint_text: simulation.remote_text,
        id: simulation.id,
        name: simulation.name,
    })
}

fn next_step(
    server: &Server,
    simulation: &Simulation,
    has_problems: bool,
) -> Result<String, ToolError> {
    Ok(match simulation.status {
        SimulationStatus::Draft if has_problems => {
            "Fix the problems with update_simulation.".to_owned()
        }
        SimulationStatus::Draft => "Call run_simulation to run it.".to_owned(),
        SimulationStatus::Running if simulation.end_unsaved => unsaved(simulation.error_reason),
        SimulationStatus::Running => format!("{WAIT_MORE} {MAY_PAUSE}"),
        SimulationStatus::Completed if simulation.copied_from.is_some() => {
            "Call get_results, or compare_simulations with the original.".to_owned()
        }
        SimulationStatus::Completed => "Call get_results.".to_owned(),
        status @ (SimulationStatus::Failed | SimulationStatus::Cancelled) => format!(
            "get_results shows what was collected. {}",
            run_again(status, server.core.results(&simulation.id)?.as_ref())
        ),
    })
}

/// `unsaved` says that the run is over and its end not saved yet. `setup` is the text of the
/// setup, empty when that is not shown.
fn text(
    status: SimulationStatus,
    unsaved: bool,
    result: &output::SimulationDetail,
    setup: &str,
) -> String {
    let mut text = format!(
        "“{}” is {}. Id `{}`.",
        line(&result.name),
        word(status),
        result.id,
    );
    if let Some(from) = &result.copied_from {
        text.push_str(&format!(
            "\nCopy of “{}”, id `{}`.",
            line(&from.name),
            from.id
        ));
    }
    if status == SimulationStatus::Running && !unsaved {
        text.push_str(&format!(
            "\nProgress: {} ({}).",
            result.progress.message,
            percent(result.progress.percent / 100.0)
        ));
    }
    if let Some(error) = &result.error {
        let failed = if unsaved { "" } else { "It failed. " };
        text.push_str(&format!("\n{failed}{error}"));
    }
    if let Some(said) = &result.untrusted_endpoint_text {
        text.push_str(&format!("\n\n{}\n", quoted([said])));
    }
    text.push_str(setup);
    text.push_str(&format!(
        "\n\n{}",
        cost_text(&result.estimate, &result.usage)
    ));
    if !result.problems.is_empty() {
        text.push_str(&format!(
            "\n\nIt cannot run yet:{}",
            problem_lines(&result.problems)
        ));
    }
    if let Some(next) = &result.next {
        text.push_str(&format!("\n\nNext: {next}"));
    }
    text
}
