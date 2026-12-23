//! `estimate_simulation`: what a run of a saved or unsaved setup would cost, how long it would
//! take and what stands in its way.

use current_core::{Estimate, Provider};
use serde_json::{Map, Value};

use super::{
    Reply,
    cost::{cost, over_limit},
    problems::{problem_lines, problems, warning_lines},
    providers::{find_provider, provider_of, untested},
    reply,
    setup::config_from,
};
use crate::{
    error::{ToolError, tool_field},
    input,
    ledger::set_aside,
    output,
    render::line,
    server::Server,
};

/// The setup an estimate is about, and what the engine says it needs.
struct Planned {
    id: Option<String>,
    /// What the text calls it.
    name: String,
    provider: Option<Provider>,
    concurrency: u32,
    estimate: Estimate,
}

pub(super) fn estimate(server: &Server, args: input::Estimate) -> Result<Reply, ToolError> {
    let planned = match (args.id, args.setup) {
        (Some(id), None) => saved(server, id)?,
        (None, Some(setup)) => unsaved(server, &setup)?,
        _ => {
            return Err(ToolError::field(
                "id",
                "Give either `id` or `setup`, not both and not neither.",
            ));
        }
    };
    let refusal = over_limit(server, &planned.estimate);
    let (total_left, total_set_aside) = server.ledger.left(&server.core);
    let estimate = planned.estimate;
    let result = output::Estimate {
        id: planned.id,
        cost: cost(&estimate),
        breakdown: breakdown(&estimate),
        run_limit: server.ledger.limits.calls,
        total_left,
        total_set_aside,
        within_limits: refusal.is_none(),
        problems: problems(&estimate),
        time: time(estimate.calls, planned.concurrency),
        segments: estimate
            .segments
            .into_iter()
            .map(|s| output::SegmentSize {
                name: s.name,
                size: s.size,
            })
            .collect(),
        warnings: (estimate.warnings.into_iter())
            .chain(planned.provider.as_ref().and_then(untested))
            .collect(),
    };
    reply(text(&planned.name, &result, refusal), &result)
}

fn saved(server: &Server, id: String) -> Result<Planned, ToolError> {
    let simulation = server.core.simulation(&id)?;
    Ok(Planned {
        name: format!("“{}”", line(&simulation.name)),
        provider: provider_of(server, &simulation.config)?,
        concurrency: simulation.config.concurrency,
        estimate: server.core.estimate_for(&id, simulation.config)?,
        id: Some(id),
    })
}

fn unsaved(server: &Server, setup: &input::Setup) -> Result<Planned, ToolError> {
    // Without an endpoint the numbers are the same. It is one more problem.
    let provider = match find_provider(server, setup.provider.as_deref()) {
        Err(error) if setup.provider.is_some() => return Err(error.inside("setup")),
        found => found.ok(),
    };
    let config = config_from(setup, provider.as_ref().map(|p| p.id.clone()));
    Ok(Planned {
        id: None,
        name: "This setup".to_owned(),
        provider,
        concurrency: config.concurrency,
        estimate: server
            .core
            .estimate(config)
            .map_err(|error| ToolError::from(error).inside("setup"))?,
    })
}

/// The planned requests by step, with names in the form of this server's fields.
fn breakdown(estimate: &Estimate) -> Map<String, Value> {
    match serde_json::to_value(&estimate.breakdown) {
        Ok(Value::Object(map)) => map
            .into_iter()
            .map(|(key, value)| (tool_field(&key), value))
            .collect(),
        _ => Map::new(),
    }
}

/// What the time of a run depends on. How long one reply takes is up to the endpoint.
fn time(calls: u32, concurrency: u32) -> String {
    format!(
        "Time: about {} times as long as one reply of the endpoint takes, with {concurrency} requests at once. A reply in a run takes longer than the one word that test_provider measures.",
        calls.div_ceil(concurrency.max(1))
    )
}

fn text(name: &str, result: &output::Estimate, refusal: Option<String>) -> String {
    let mut text = format!(
        "{name} plans {} requests to the endpoint and can send up to {}, with second questions after unclear answers. Requests that fail and are repeated count too, and the run ends when it has sent that many. That is roughly {} tokens sent and {} received. Limits compare with the upper number: this server allows {} for one run and has {} left in total{}.",
        result.cost.calls,
        result.cost.max_calls,
        result.cost.prompt_tokens,
        result.cost.completion_tokens,
        result.run_limit,
        result.total_left,
        set_aside(result.total_set_aside),
    );
    text.push_str(&format!("\n{}", result.time));
    if let Some(refusal) = refusal {
        text.push_str(&format!("\nWarning: {refusal}"));
    }
    if !result.segments.is_empty() {
        let sizes: Vec<_> = result
            .segments
            .iter()
            .map(|s| format!("{} {}", line(&s.name), s.size))
            .collect();
        text.push_str(&format!("\nPeople per segment: {}.", sizes.join(", ")));
    }
    text.push_str(&warning_lines(&result.warnings));
    if !result.problems.is_empty() {
        text.push_str(&format!(
            "\n\nIt cannot run yet:{}",
            problem_lines(&result.problems)
        ));
    }
    text
}
