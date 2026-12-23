//! Setting up simulations: list, create, duplicate and estimate.

use current_core::{
    Simulation, SimulationConfig, SimulationCreate, SimulationDuplicate, SimulationUpdate,
    SpaceCreate,
};
use serde_json::{Map, Value};

use super::{
    Reply,
    providers::find_provider,
    reply,
    spaces::{find_space, is_id, space_names},
};
use crate::{
    error::{ToolError, tool_field},
    input, output,
    render::{self, line, percent},
    server::Server,
};

pub(super) fn list_simulations(
    server: &Server,
    args: input::ListSimulations,
) -> Result<Reply, ToolError> {
    let space = match args.space.as_deref() {
        None => None,
        Some(wanted) => Some(find_space(server, wanted)?.ok_or_else(|| {
            ToolError::field("space", "There is no space with this id or name.")
                .next("Call list_spaces.")
        })?),
    };
    let names = space_names(server)?;
    let simulations: Vec<_> = server
        .core
        .simulations(space.as_ref().map(|s| s.id.as_str()))?
        .into_iter()
        .map(|s| output::SimulationRow {
            support: s.headline.as_ref().map(|h| h.support.share),
            status: render::status(s.status).to_owned(),
            space: output::Ref {
                name: names.get(&s.space_id).cloned().unwrap_or_default(),
                id: s.space_id,
            },
            id: s.id,
            name: s.name,
            question: s.question,
            rounds: s.rounds,
            population_size: s.population_size,
            created_at: s.created_at,
        })
        .collect();
    let mut text = if simulations.is_empty() {
        "No simulations yet.".to_owned()
    } else {
        "Simulations, newest first:".to_owned()
    };
    for s in &simulations {
        let support = s
            .support
            .map(|share| format!(", support {}", percent(share)))
            .unwrap_or_default();
        text.push_str(&format!(
            "\n- {} / {} ({}{support}), id `{}`",
            line(&s.space.name),
            line(&s.name),
            s.status,
            s.id
        ));
    }
    reply(text, &output::Simulations { simulations })
}

/// A setup from tool arguments. Whatever is left out keeps the core's default.
fn config_from(args: &input::NewSimulation, provider_id: String) -> SimulationConfig {
    let defaults = SimulationConfig::default();
    SimulationConfig {
        question: args.question.clone(),
        proposition: args.proposition.clone().unwrap_or_default(),
        context: args.context.clone().unwrap_or_default(),
        factors: args.factors.iter().map(factor_in).collect(),
        population: current_core::Population {
            size: args.population.size.unwrap_or(defaults.population.size),
            segments: args
                .population
                .segments
                .iter()
                .map(|s| current_core::Segment {
                    id: String::new(),
                    name: s.name.clone(),
                    description: s.description.clone(),
                    share: s.share,
                })
                .collect(),
        },
        outcomes: args
            .outcomes
            .iter()
            .map(|o| current_core::Outcome {
                id: String::new(),
                kind: o.kind.into(),
                prompt: o.prompt.clone(),
                options: o.options.clone(),
                scale_min: o.scale_min,
                scale_max: o.scale_max,
                min_label: o.min_label.clone(),
                max_label: o.max_label.clone(),
            })
            .collect(),
        events: args.events.iter().map(event_in).collect(),
        rounds: args.rounds.unwrap_or(defaults.rounds),
        provider_id: Some(provider_id),
        model: args.model.clone().unwrap_or_default(),
        temperature: args.temperature.unwrap_or(defaults.temperature),
        concurrency: args.concurrency.unwrap_or(defaults.concurrency),
        active_share: args.active_share.unwrap_or(defaults.active_share),
        stability_check: args.stability_check.unwrap_or(defaults.stability_check),
        seed: args.seed,
    }
}

pub(super) fn factor_in(factor: &input::Factor) -> current_core::Factor {
    current_core::Factor {
        id: String::new(),
        name: factor.name.clone(),
        value: factor.value.clone(),
        note: factor.note.clone(),
    }
}

pub(super) fn event_in(event: &input::Event) -> current_core::Event {
    current_core::Event {
        id: String::new(),
        round: event.round,
        content: event.content.clone(),
    }
}

/// The model a run of this setup will use.
fn model_for(config: &SimulationConfig, provider: &current_core::Provider) -> String {
    if config.model.is_empty() {
        provider.default_model.clone()
    } else {
        config.model.clone()
    }
}

pub(super) fn set_up(
    server: &Server,
    args: &input::NewSimulation,
) -> Result<output::Created, ToolError> {
    let provider = find_provider(server, args.provider.as_deref())?;
    let (space, space_created) = match find_space(server, &args.space)? {
        Some(space) => (space, false),
        None if is_id(args.space.trim()) => {
            return Err(ToolError::field("space", "There is no space with this id.")
                .next("Call list_spaces, or pass a name to create a space."));
        }
        None => {
            let created = server
                .core
                .create_space(SpaceCreate {
                    name: args.space.clone(),
                    description: None,
                })
                .map_err(|error| {
                    let mut error = error;
                    for field in &mut error.fields {
                        if field.field == "name" {
                            field.field = "space".to_owned();
                        }
                    }
                    ToolError::from(error)
                })?;
            (created, true)
        }
    };
    let made = server.core.create_simulation(SimulationCreate {
        space_id: space.id.clone(),
        name: args.name.clone(),
        config: Some(config_from(args, provider.id.clone())),
        external_key: None,
    });
    let made = match made {
        Ok(made) => made,
        Err(error) => {
            if space_created {
                server.core.delete_space(&space.id)?;
            }
            return Err(error.into());
        }
    };
    let estimate = server.core.estimate(made.config.clone())?;
    Ok(output::Created {
        model: model_for(&made.config, &provider),
        id: made.id,
        name: made.name,
        space: output::Ref {
            id: space.id,
            name: space.name,
        },
        space_created,
        status: render::status(made.status).to_owned(),
        provider: output::Ref {
            id: provider.id,
            name: provider.name,
        },
        population_size: made.config.population.size,
        rounds: made.config.rounds,
        estimated_calls: estimate.calls,
        warnings: estimate.warnings,
    })
}

/// Removes what `set_up` made, when the run could not start.
pub(super) fn undo(server: &Server, created: &output::Created) -> Result<(), ToolError> {
    server.core.delete_simulation(&created.id)?;
    if created.space_created {
        server.core.delete_space(&created.space.id)?;
    }
    Ok(())
}

fn warning_lines(warnings: &[String]) -> String {
    warnings
        .iter()
        .map(|warning| format!("\nWarning: {warning}"))
        .collect()
}

pub(super) fn create_simulation(
    server: &Server,
    args: input::NewSimulation,
) -> Result<Reply, ToolError> {
    let created = set_up(server, &args)?;
    let text = format!(
        "Created the draft \"{}\" in \"{}\"{}. Id `{}`.\n{} people, {} rounds, model {} on \"{}\", about {} model calls.{}\n\nNext: run_simulation with this id.",
        line(&created.name),
        line(&created.space.name),
        if created.space_created {
            " (new space)"
        } else {
            ""
        },
        created.id,
        created.population_size,
        created.rounds,
        created.model,
        line(&created.provider.name),
        created.estimated_calls,
        warning_lines(&created.warnings),
    );
    reply(text, &created)
}

pub(super) fn duplicate(server: &Server, args: input::Duplicate) -> Result<Reply, ToolError> {
    let source = server.core.simulation(&args.id)?;
    let mut config = source.config.clone();
    let mut changed = Vec::new();
    if let Some(changes) = &args.changes {
        apply_changes(server, &source, &mut config, changes, &mut changed)?;
    }
    if let Some(event) = config.events.iter().find(|e| e.round > config.rounds) {
        return Err(ToolError::field(
            "changes.events",
            format!(
                "An event is set in round {}, but there are {} rounds. Change the rounds or the events.",
                event.round, config.rounds
            ),
        ));
    }
    let copy = server.core.duplicate_simulation(SimulationDuplicate {
        id: args.id.clone(),
        name: args.name,
        space_id: None,
    })?;
    // The copy carries the statement and seed that make the two comparable.
    config.proposition = copy.config.proposition.clone();
    config.seed = copy.config.seed;
    let updated = server.core.update_simulation(SimulationUpdate {
        id: copy.id.clone(),
        name: None,
        space_id: None,
        config: Some(config),
    });
    let copy = match updated {
        Ok(copy) => copy,
        Err(error) => {
            server.core.delete_simulation(&copy.id)?;
            let mut error = error;
            for field in &mut error.fields {
                field.field = field.field.replacen("config.", "changes.", 1);
            }
            return Err(error.into());
        }
    };
    let estimate = server.core.estimate(copy.config.clone())?;
    let mut warnings = estimate.warnings;
    if copy.config.proposition.is_empty() || copy.config.seed.is_none() {
        warnings.push("The original has not run yet, so the two runs will write their own statement and seed. Run the original first, then duplicate it, to compare like with like.".to_owned());
    }
    let result = output::Duplicated {
        id: copy.id,
        name: copy.name,
        source_id: args.id,
        status: render::status(copy.status).to_owned(),
        changed,
        estimated_calls: estimate.calls,
        warnings,
    };
    let changes = if result.changed.is_empty() {
        "\nNo changes: the setup is the same.".to_owned()
    } else {
        result.changed.iter().map(|c| format!("\n- {c}")).collect()
    };
    let text = format!(
        "Created the draft \"{}\", id `{}`.{changes}{}\n\nNext: run_simulation with this id, then compare_simulations.",
        line(&result.name),
        result.id,
        warning_lines(&result.warnings),
    );
    reply(text, &result)
}

fn apply_changes(
    server: &Server,
    source: &Simulation,
    config: &mut SimulationConfig,
    changes: &input::Changes,
    changed: &mut Vec<String>,
) -> Result<(), ToolError> {
    let same = |a: &str, b: &str| a.trim().to_lowercase() == b.trim().to_lowercase();
    for name in &changes.remove_factors {
        let before = config.factors.len();
        config.factors.retain(|f| !same(&f.name, name));
        if config.factors.len() == before {
            return Err(ToolError::field(
                "changes.remove_factors",
                format!("There is no factor named \"{}\".", line(name)),
            ));
        }
        changed.push(format!("Removed the factor {}", line(name)));
    }
    for new in &changes.factors {
        match config.factors.iter_mut().find(|f| same(&f.name, &new.name)) {
            Some(factor) => {
                changed.push(format!(
                    "Factor {}: \"{}\" to \"{}\"",
                    line(&factor.name),
                    line(&factor.value),
                    line(&new.value)
                ));
                factor.value = new.value.clone();
                if new.note.is_some() {
                    factor.note = new.note.clone();
                }
            }
            None => {
                changed.push(format!(
                    "Added the factor {}: \"{}\"",
                    line(&new.name),
                    line(&new.value)
                ));
                config.factors.push(factor_in(new));
            }
        }
    }
    if let Some(events) = &changes.events {
        config.events = events.iter().map(event_in).collect();
        changed.push(format!("Events replaced, now {}", events.len()));
    }
    if let Some(rounds) = changes.rounds {
        changed.push(format!("Rounds: {} to {rounds}", config.rounds));
        config.rounds = rounds;
    }
    if let Some(size) = changes.population_size {
        changed.push(format!(
            "Population size: {} to {size}",
            config.population.size
        ));
        config.population.size = size;
    }
    if let Some(wanted) = &changes.provider {
        let provider = find_provider(server, Some(wanted))?;
        if config.provider_id.as_deref() != Some(provider.id.as_str()) {
            changed.push(format!(
                "Provider: {} to {}",
                source.provider_name.as_deref().unwrap_or("the original's"),
                line(&provider.name)
            ));
            config.provider_id = Some(provider.id);
            config.model.clear();
        }
    }
    if let Some(model) = &changes.model {
        changed.push(format!("Model: {}", line(model)));
        config.model = model.clone();
    }
    Ok(())
}

pub(super) fn estimate(server: &Server, args: input::ById) -> Result<Reply, ToolError> {
    let simulation = server.core.simulation(&args.id)?;
    let estimate = server.core.estimate(simulation.config)?;
    let breakdown: Map<String, Value> = match serde_json::to_value(&estimate.breakdown) {
        Ok(Value::Object(map)) => map
            .into_iter()
            .map(|(key, value)| (tool_field(&key), value))
            .collect(),
        _ => Map::new(),
    };
    let result = output::Estimate {
        id: simulation.id,
        calls: estimate.calls,
        breakdown,
        prompt_tokens: estimate.prompt_tokens,
        completion_tokens: estimate.completion_tokens,
        segments: estimate
            .segments
            .into_iter()
            .map(|s| output::SegmentSize {
                name: s.name,
                size: s.size,
            })
            .collect(),
        warnings: estimate.warnings,
    };
    let text = format!(
        "\"{}\" is expected to make {} model calls (before retries), with roughly {} tokens sent and {} received.{}",
        line(&simulation.name),
        result.calls,
        result.prompt_tokens,
        result.completion_tokens,
        warning_lines(&result.warnings),
    );
    reply(text, &result)
}
