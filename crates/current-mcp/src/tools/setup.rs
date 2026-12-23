//! Turning tool arguments into the core's setup and back.

use current_core::{OutcomeKind, Simulation, SimulationConfig};
use serde::Serialize;
use serde_json::Value;

use super::providers::find_provider;
use crate::{
    cli::has_the_shape_of_a_key,
    error::{ToolError, tool_field},
    input, output,
    render::{clip, line},
    server::Server,
};

/// Longest texts returned by `get_simulation`: the question and the background, and all
/// others.
const LONG: usize = 2000;
pub(super) const SHORT: usize = 300;

fn factor_in(factor: &input::Factor) -> current_core::Factor {
    current_core::Factor {
        id: String::new(),
        name: factor.name.clone(),
        value: factor.value.clone(),
        note: factor.note.clone(),
    }
}

fn segment_in(segment: &input::Segment) -> current_core::Segment {
    current_core::Segment {
        id: String::new(),
        name: segment.name.clone(),
        description: segment.description.clone(),
        share: segment.share,
    }
}

fn outcome_in(outcome: &input::Outcome) -> current_core::Outcome {
    let mut outcome = current_core::Outcome {
        id: String::new(),
        kind: outcome.kind.into(),
        prompt: outcome.prompt.clone(),
        options: outcome.options.clone(),
        scale_min: outcome.scale_min,
        scale_max: outcome.scale_max,
        min_label: outcome.min_label.clone(),
        max_label: outcome.max_label.clone(),
    };
    if outcome.kind == OutcomeKind::Scale {
        let (min, max) = outcome.range();
        (outcome.scale_min, outcome.scale_max) = (Some(min), Some(max));
    }
    outcome
}

fn event_in(event: &input::Event) -> current_core::Event {
    current_core::Event {
        id: String::new(),
        round: event.round,
        content: event.content.clone(),
    }
}

/// A setup from tool arguments. Whatever is left out keeps the core's default.
pub(super) fn config_from(args: &input::Setup, provider_id: Option<String>) -> SimulationConfig {
    let defaults = SimulationConfig::default();
    let segments = args.population.segments.iter().flatten();
    SimulationConfig {
        question: args.question.clone(),
        proposition: args.proposition.clone().unwrap_or_default(),
        context: args.context.clone().unwrap_or_default(),
        factors: args.factors.iter().map(factor_in).collect(),
        population: current_core::Population {
            size: args.population.size.unwrap_or(defaults.population.size),
            segments: segments.map(segment_in).collect(),
        },
        outcomes: args.outcomes.iter().map(outcome_in).collect(),
        events: args.events.iter().map(event_in).collect(),
        rounds: args.rounds.unwrap_or(defaults.rounds),
        provider_id,
        model: args.model.clone().unwrap_or_default(),
        temperature: args.temperature.unwrap_or(defaults.temperature),
        concurrency: args.concurrency.unwrap_or(defaults.concurrency),
        active_share: args.active_share.unwrap_or(defaults.active_share),
        stability_check: args.stability_check.unwrap_or(defaults.stability_check),
        seed: args.seed,
    }
}

/// The model a run of this setup will use. Empty when neither names one.
pub(super) fn model_for(
    config: &SimulationConfig,
    provider: Option<&current_core::Provider>,
) -> String {
    let default = provider.map(|provider| provider.default_model.as_str());
    match config.model.trim() {
        "" => default.unwrap_or_default().trim().to_owned(),
        model => model.to_owned(),
    }
}

/// What would keep a setup from running, by argument name.
pub(super) fn problems(estimate: &current_core::Estimate) -> Vec<output::Problem> {
    let problems = estimate.problems.iter();
    problems
        .map(|problem| output::Problem {
            argument: tool_field(&problem.field),
            message: problem.message.clone(),
        })
        .collect()
}

/// Whether two lists say the same. The engine gives saved items an id and trims their texts.
fn alike<T: Serialize>(saved: &[T], given: &[T]) -> bool {
    fn plain(value: Value) -> Value {
        match value {
            Value::Object(fields) => fields
                .into_iter()
                .filter(|(name, _)| name != "id")
                .map(|(name, value)| (name, plain(value)))
                .collect(),
            Value::Array(items) => items.into_iter().map(plain).collect(),
            Value::String(text) => text.trim().into(),
            other => other,
        }
    }
    let read = |list: &[T]| serde_json::to_value(list).map(plain).ok();
    saved.len() == given.len() && read(saved) == read(given)
}

/// Applies the changes to a setup and says what each one did. Errors name the arguments
/// as they are inside `Changes`.
pub(super) fn apply(
    server: &Server,
    config: &mut SimulationConfig,
    changes: &input::Changes,
) -> Result<Vec<String>, ToolError> {
    let before = config.clone();
    let mut changed = Vec::new();
    let same = |a: &str, b: &str| a.trim().to_lowercase() == b.trim().to_lowercase();
    let show = |text: &str| clip(&line(text), 120);
    if let Some(question) = &changes.question {
        config.question.clone_from(question);
        if config.question.trim() != before.question {
            changed.push(format!("Question: “{}”", show(question)));
        }
    }
    if let Some(context) = &changes.context {
        config.context.clone_from(context);
        if config.context.trim() != before.context {
            changed.push(format!(
                "Background replaced, now {} characters",
                context.trim().chars().count()
            ));
        }
    }
    for name in &changes.remove_factors {
        let count = config.factors.len();
        config.factors.retain(|f| !same(&f.name, name));
        if config.factors.len() == count {
            return Err(ToolError::field(
                "remove_factors",
                if has_the_shape_of_a_key(name) {
                    "One of these names is not the name of a factor.".to_owned()
                } else {
                    format!("There is no factor named “{}”.", show(name))
                },
            ));
        }
        changed.push(format!("Removed the factor {}", show(name)));
    }
    for new in &changes.factors {
        match config.factors.iter_mut().find(|f| same(&f.name, &new.name)) {
            Some(factor) => {
                if factor.value != new.value.trim() {
                    changed.push(format!(
                        "Factor {}: “{}” to “{}”",
                        show(&factor.name),
                        show(&factor.value),
                        show(&new.value)
                    ));
                    factor.value.clone_from(&new.value);
                }
                if new.note.is_some() && factor.note != new.note {
                    changed.push(format!("Note of the factor {}", show(&factor.name)));
                    factor.note.clone_from(&new.note);
                }
            }
            None => {
                changed.push(format!(
                    "Added the factor {}: “{}”",
                    show(&new.name),
                    show(&new.value)
                ));
                config.factors.push(factor_in(new));
            }
        }
    }
    if let Some(population) = &changes.population {
        if let Some(size) = population.size {
            config.population.size = size;
        }
        if let Some(segments) = &population.segments {
            let segments: Vec<_> = segments.iter().map(segment_in).collect();
            if !alike(&config.population.segments, &segments) {
                changed.push(format!("Segments replaced, now {}", segments.len()));
                config.population.segments = segments;
            }
        }
    }
    if let Some(outcomes) = &changes.outcomes {
        let outcomes: Vec<_> = outcomes.iter().map(outcome_in).collect();
        if !alike(&config.outcomes, &outcomes) {
            changed.push(format!("Outcomes replaced, now {}", outcomes.len()));
            config.outcomes = outcomes;
        }
    }
    if let Some(events) = &changes.events {
        let events: Vec<_> = events.iter().map(event_in).collect();
        if !alike(&config.events, &events) {
            changed.push(format!("Events replaced, now {}", events.len()));
            config.events = events;
        }
    }
    if let Some(wanted) = &changes.provider {
        let provider = find_provider(server, Some(wanted))?;
        if config.provider_id.as_deref() != Some(provider.id.as_str()) {
            changed.push(format!("Endpoint: {}", show(&provider.name)));
            config.provider_id = Some(provider.id);
            // Another endpoint rarely has a model of the same name.
            config.model.clear();
        }
    }
    if let Some(model) = &changes.model
        && config.model != model.trim()
    {
        changed.push(format!("Model: {}", show(model)));
        config.model.clone_from(model);
    }
    if let Some(proposition) = &changes.proposition
        && config.proposition != proposition.trim()
    {
        config.proposition.clone_from(proposition);
        changed.push(if proposition.trim().is_empty() {
            "Statement removed: the model writes a new one".to_owned()
        } else {
            format!("Statement: “{}”", show(proposition))
        });
    }
    config.rounds = changes.rounds.unwrap_or(config.rounds);
    config.temperature = changes.temperature.unwrap_or(config.temperature);
    config.concurrency = changes.concurrency.unwrap_or(config.concurrency);
    config.active_share = changes.active_share.unwrap_or(config.active_share);
    config.stability_check = changes.stability_check.unwrap_or(config.stability_check);
    config.seed = changes.seed.or(config.seed);
    let seed = |seed: Option<u32>| seed.map_or("none".to_owned(), |seed| seed.to_string());
    for (name, old, new) in [
        (
            "Number of people",
            before.population.size.to_string(),
            config.population.size.to_string(),
        ),
        (
            "Rounds",
            before.rounds.to_string(),
            config.rounds.to_string(),
        ),
        (
            "Temperature",
            before.temperature.to_string(),
            config.temperature.to_string(),
        ),
        (
            "Requests at once",
            before.concurrency.to_string(),
            config.concurrency.to_string(),
        ),
        (
            "People active in each round",
            before.active_share.to_string(),
            config.active_share.to_string(),
        ),
        (
            "First answers asked twice",
            before.stability_check.to_string(),
            config.stability_check.to_string(),
        ),
        ("Seed", seed(before.seed), seed(config.seed)),
    ] {
        if old != new {
            changed.push(format!("{name}: {old} to {new}"));
        }
    }
    Ok(changed)
}

/// The setup as tool arguments, with texts cut to `short` characters, and the
/// question and the background to as much more as usual.
pub(super) fn config_out(simulation: &Simulation, short: usize) -> output::Config {
    let config = &simulation.config;
    let long = LONG * short / SHORT;
    let mut shortened = false;
    let mut cut = |text: &str, max: usize| {
        shortened |= text.chars().count() > max;
        clip(text, max)
    };
    let statement = if simulation.proposition.is_empty() {
        &config.proposition
    } else {
        &simulation.proposition
    };
    let mut out = output::Config {
        question: cut(&config.question, long),
        untrusted_proposition: cut(statement, short),
        context: cut(&config.context, long),
        factors: Vec::new(),
        population: output::Population {
            size: config.population.size,
            segments: Vec::new(),
        },
        outcomes: Vec::new(),
        events: Vec::new(),
        rounds: config.rounds,
        temperature: config.temperature,
        concurrency: config.concurrency,
        active_share: config.active_share,
        stability_check: config.stability_check,
        seed: config.seed,
        shortened: false,
    };
    for factor in &config.factors {
        out.factors.push(input::Factor {
            name: cut(&factor.name, short),
            value: cut(&factor.value, short),
            note: factor.note.as_deref().map(|note| cut(note, short)),
        });
    }
    for segment in &config.population.segments {
        out.population.segments.push(input::Segment {
            name: cut(&segment.name, short),
            description: cut(&segment.description, short),
            share: segment.share,
        });
    }
    for outcome in &config.outcomes {
        out.outcomes.push(input::Outcome {
            kind: outcome.kind.into(),
            prompt: cut(&outcome.prompt, short),
            options: outcome.options.iter().map(|o| cut(o, short)).collect(),
            scale_min: outcome.scale_min,
            scale_max: outcome.scale_max,
            min_label: outcome.min_label.as_deref().map(|label| cut(label, short)),
            max_label: outcome.max_label.as_deref().map(|label| cut(label, short)),
        });
    }
    for event in &config.events {
        out.events.push(input::Event {
            round: event.round,
            content: cut(&event.content, short),
        });
    }
    out.shortened = shortened;
    out
}
