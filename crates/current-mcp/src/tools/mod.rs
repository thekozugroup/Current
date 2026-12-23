//! The tools: their definitions and what each one does.

mod providers;
mod results;
mod runs;
mod simulations;
mod spaces;

use rmcp::{
    RoleServer,
    model::{JsonObject, Tool, ToolAnnotations},
    service::RequestContext,
};
use serde::Serialize;
use serde_json::Value;

use crate::{error::ToolError, input, output, schema, server::Server};

/// A successful tool result: the text block and the structured content.
pub(crate) struct Reply {
    pub(crate) text: String,
    pub(crate) structured: Value,
}

fn reply(text: impl Into<String>, structured: &impl Serialize) -> Result<Reply, ToolError> {
    Ok(Reply {
        text: text.into(),
        structured: serde_json::to_value(structured).map_err(|error| {
            ToolError::new(format!("The result could not be written: {error}."))
        })?,
    })
}

#[derive(Clone, Copy)]
enum Effect {
    Read,
    /// Adds or changes local records.
    Write,
    /// Calls the model endpoint.
    Run,
    Delete,
}

fn tool<O: schemars::JsonSchema>(
    name: &'static str,
    effect: Effect,
    description: &'static str,
    input: std::sync::Arc<JsonObject>,
) -> Tool {
    let annotations = ToolAnnotations::new()
        .read_only(matches!(effect, Effect::Read))
        .destructive(matches!(effect, Effect::Delete))
        .open_world(matches!(effect, Effect::Run));
    Tool::new(name, description, input)
        .with_raw_output_schema(schema::output::<O>())
        .with_annotations(annotations)
}

pub(crate) fn definitions() -> Vec<Tool> {
    use Effect::{Delete, Read, Run, Write};
    use input as i;
    use output as o;
    vec![
        tool::<o::Spaces>(
            "list_spaces",
            Read,
            "List spaces. A space is a project that groups related simulations.",
            schema::input::<i::NoArgs>(),
        ),
        tool::<o::Space>(
            "create_space",
            Write,
            "Create a space (project) for simulations. create_simulation also creates a space when given a new name.",
            schema::input::<i::CreateSpace>(),
        ),
        tool::<o::Providers>(
            "list_providers",
            Read,
            "List the configured model endpoints (providers) that simulations can run on. Never returns API keys.",
            schema::input::<i::NoArgs>(),
        ),
        tool::<o::AddedProvider>(
            "add_provider",
            Write,
            "Configure a model endpoint: an OpenAI-compatible chat completions URL or the Anthropic Messages API. API keys must never be sent through MCP: pass only the NAME of an environment variable of this server in api_key_env, or leave it out for local endpoints. Only point a key at an endpoint the user has asked for.",
            schema::input::<i::AddProvider>(),
        ),
        tool::<o::Simulations>(
            "list_simulations",
            Read,
            "List simulations, newest first, with status and the share that supports the proposition.",
            schema::input::<i::ListSimulations>(),
        ),
        tool::<o::Created>(
            "create_simulation",
            Write,
            "Set up a simulation without running it: a question, the variables of the scenario (factors), who takes part, what to measure (outcomes) and timed news (events). Run it with run_simulation. Use `simulate` to do both at once.",
            schema::input::<i::NewSimulation>(),
        ),
        tool::<o::Duplicated>(
            "duplicate_simulation",
            Write,
            "Copy a simulation as a new draft, optionally changing factors, events, rounds, population size, provider or model, to test one variable. The copy keeps the original's proposition and seed, so duplicate after the original has run.",
            schema::input::<i::Duplicate>(),
        ),
        tool::<o::Estimate>(
            "estimate_simulation",
            Read,
            "Model calls and tokens a run is expected to need, segment head counts and warnings. Check this before a large run.",
            schema::input::<i::ById>(),
        ),
        tool::<o::RunResult>(
            "run_simulation",
            Run,
            "Run a draft, failed or cancelled simulation. It calls the model many times and can take minutes. By default it waits and returns the results; if the timeout passes first it returns the progress, and get_simulation with wait_seconds continues the wait. Cancelling this request stops waiting, not the run. A finished simulation cannot be run again: duplicate it.",
            schema::input::<i::Run>(),
        ),
        tool::<o::RunResult>(
            "simulate",
            Run,
            "Create a simulation, run it and wait for the results, in one call. A population of simulated people reacts to the scenario and discusses it. Takes the arguments of create_simulation plus timeout_seconds. The results are simulated reactions, not a forecast.",
            input::simulate_schema(),
        ),
        tool::<o::SimulationDetail>(
            "get_simulation",
            Read,
            "A simulation's setup, status and progress. With wait_seconds it blocks until a running simulation finishes or the time passes.",
            schema::input::<i::Get>(),
        ),
        tool::<o::Results>(
            "get_results",
            Read,
            "Results of a simulation. `summary` has the proposition, support with count, 95% interval and change from before discussion, sentiment, consensus, polarization, minds changed with answer noise, each outcome, themes with a quote, segments, reliability warnings and the written report. `full` adds every metric.",
            schema::input::<i::GetResults>(),
        ),
        tool::<o::Transcript>(
            "get_transcript",
            Read,
            "What the simulated people wrote, in order, optionally filtered by round, person or theme.",
            schema::input::<i::Transcript>(),
        ),
        tool::<o::Comparison>(
            "compare_simulations",
            Read,
            "Compare two finished simulations: which factors differ, and the change in support and in each shared choice outcome (b minus a) with a 95% interval.",
            schema::input::<i::Compare>(),
        ),
        tool::<o::Cancelled>(
            "cancel_simulation",
            Write,
            "Stop a running simulation. What was collected is kept.",
            schema::input::<i::ById>(),
        ),
        tool::<o::Deleted>(
            "delete_simulation",
            Delete,
            "Delete a simulation and its results for good. A running one is stopped first.",
            schema::input::<i::ById>(),
        ),
    ]
}

type Context = RequestContext<RoleServer>;

pub(crate) async fn call(
    server: &Server,
    name: &str,
    arguments: Option<JsonObject>,
    context: &Context,
) -> Result<Reply, ToolError> {
    use input::parse;
    match name {
        "list_spaces" => {
            parse::<input::NoArgs>(arguments)?;
            spaces::list_spaces(server)
        }
        "create_space" => spaces::create_space(server, parse(arguments)?),
        "list_providers" => {
            parse::<input::NoArgs>(arguments)?;
            providers::list_providers(server)
        }
        "add_provider" => providers::add_provider(server, parse(arguments)?),
        "list_simulations" => simulations::list_simulations(server, parse(arguments)?),
        "create_simulation" => simulations::create_simulation(server, parse(arguments)?),
        "duplicate_simulation" => simulations::duplicate(server, parse(arguments)?),
        "estimate_simulation" => simulations::estimate(server, parse(arguments)?),
        "run_simulation" => runs::run(server, parse(arguments)?, context).await,
        "simulate" => {
            let (simulation, timeout) = input::parse_simulate(arguments)?;
            runs::simulate(server, simulation, timeout, context).await
        }
        "get_simulation" => runs::get_simulation(server, parse(arguments)?, context).await,
        "get_results" => results::get_results(server, parse(arguments)?),
        "get_transcript" => results::transcript(server, parse(arguments)?),
        "compare_simulations" => results::compare(server, parse(arguments)?),
        "cancel_simulation" => runs::cancel(server, parse(arguments)?, context).await,
        "delete_simulation" => runs::delete(server, parse(arguments)?),
        _ => Err(ToolError::new(format!("Unknown tool: {name}."))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_a_description_and_object_schemas() {
        let tools = definitions();
        assert_eq!(tools.len(), 16);
        for tool in tools {
            assert!(tool.description.is_some(), "{}", tool.name);
            assert_eq!(tool.input_schema["type"], "object", "{}", tool.name);
            let output = tool.output_schema.expect("output schema");
            assert_eq!(output["type"], "object", "{}", tool.name);
            let text = serde_json::to_string(&(tool.input_schema, output)).unwrap();
            assert!(!text.contains("$ref"), "{}", tool.name);
        }
    }
}
