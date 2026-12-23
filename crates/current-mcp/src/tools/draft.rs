//! A saved setup as `create_simulation`, `update_simulation` and `duplicate_simulation` answer
//! with it: what it would run on, what that costs, and what is still to do.

use current_core::{Simulation, SimulationStatus};

use super::{
    cost::{cost, over_limit},
    problems::{problem_lines, problems, warning_lines},
    providers::{provider_of, untested},
    setup::model_for,
    spaces::space_names,
};
use crate::{
    error::ToolError,
    output,
    render::{line, word},
    server::Server,
};

/// A saved simulation with everything to know before running it.
pub(super) fn draft(server: &Server, simulation: &Simulation) -> Result<output::Draft, ToolError> {
    let config = &simulation.config;
    let provider = provider_of(server, config)?;
    let estimate = server.core.estimate_for(&simulation.id, config.clone())?;
    let problems = problems(&estimate);
    let mut warnings = estimate.warnings.clone();
    warnings.extend(over_limit(server, &estimate));
    if simulation.status != SimulationStatus::Completed {
        warnings.extend(provider.as_ref().and_then(untested));
    }
    Ok(output::Draft {
        id: simulation.id.clone(),
        name: simulation.name.clone(),
        space: output::Ref {
            name: space_names(server)?
                .remove(&simulation.space_id)
                .unwrap_or_default(),
            id: simulation.space_id.clone(),
        },
        status: simulation.status.into(),
        revision: simulation.revision,
        ready: problems.is_empty(),
        problems,
        model: model_for(config, provider.as_ref()),
        provider: provider.map(|p| output::Ref {
            id: p.id,
            name: p.name,
        }),
        population_size: config.population.size,
        rounds: config.rounds,
        estimate: cost(&estimate),
        warnings,
    })
}

/// Size, cost, warnings, and either the problems or the next step.
pub(super) fn draft_text(draft: &output::Draft, next: &str) -> String {
    let provider = draft
        .provider
        .as_ref()
        .map_or("no endpoint".to_owned(), |p| format!("“{}”", line(&p.name)));
    let mut text = format!(
        "\n{} people, {} rounds, model {} on {provider}, {} requests to the endpoint planned, {} at most.{}",
        draft.population_size,
        draft.rounds,
        if draft.model.is_empty() {
            "not set".to_owned()
        } else {
            line(&draft.model)
        },
        draft.estimate.calls,
        draft.estimate.max_calls,
        warning_lines(&draft.warnings),
    );
    if draft.ready {
        text.push_str(&format!("\n\nNext: {next}"));
    } else {
        text.push_str(&format!(
            "\n\nIt cannot run yet:{}\n\nNext: Fix these with update_simulation.",
            problem_lines(&draft.problems)
        ));
    }
    text
}

/// What to say when an idempotency key was used before.
pub(super) fn existing_text(draft: &output::Draft, simulation: &Simulation) -> String {
    let next = match simulation.status {
        SimulationStatus::Draft => "run_simulation with this id.",
        _ => "get_simulation with this id.",
    };
    format!(
        "This idempotency key was used before, so nothing was created and the other arguments were ignored. It belongs to “{}”, id `{}`, which is {}.{}",
        line(&draft.name),
        draft.id,
        word(draft.status),
        draft_text(draft, next)
    )
}
