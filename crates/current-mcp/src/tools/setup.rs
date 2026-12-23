//! Turning tool arguments into the core's setup and back, and checking whether it can run.

use std::collections::HashSet;

use current_core::{OutcomeKind, Simulation, SimulationConfig};

use super::providers::find_provider;
use crate::{
    error::ToolError,
    input, output,
    render::{clip, line},
    server::Server,
};

/// Longest texts returned by `get_simulation`.
const LONG: usize = 2000;
const SHORT: usize = 300;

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
    current_core::Outcome {
        id: String::new(),
        kind: outcome.kind.into(),
        prompt: outcome.prompt.clone(),
        options: outcome.options.clone(),
        scale_min: outcome.scale_min,
        scale_max: outcome.scale_max,
        min_label: outcome.min_label.clone(),
        max_label: outcome.max_label.clone(),
    }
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

/// Everything that would stop a run of this setup before it starts, by argument name.
///
/// The core makes the same checks when a run starts, but has no way to ask for them
/// before. A case missing here is still refused there.
pub(super) fn problems(
    config: &SimulationConfig,
    provider: Option<&current_core::Provider>,
) -> Vec<output::Problem> {
    let mut found = Vec::new();
    let mut add = |bad: bool, argument: String, message: &str| {
        if bad {
            found.push(output::Problem {
                argument,
                message: message.to_owned(),
            });
        }
    };
    let blank = |text: &str| text.trim().is_empty();
    add(
        blank(&config.question),
        "question".to_owned(),
        "Write the question you want answered.",
    );
    match provider {
        None => add(
            true,
            "provider".to_owned(),
            "Choose an endpoint from list_providers.",
        ),
        Some(_) => add(
            model_for(config, provider).is_empty(),
            "model".to_owned(),
            "Name a model. The endpoint has no default model.",
        ),
    }
    for (i, factor) in config.factors.iter().enumerate() {
        add(
            blank(&factor.name),
            format!("factors[{i}].name"),
            "Name this factor or remove it.",
        );
        add(
            blank(&factor.value),
            format!("factors[{i}].value"),
            "Enter a value for this factor or remove it.",
        );
    }
    let segments = &config.population.segments;
    let mut names = HashSet::new();
    for (i, segment) in segments.iter().enumerate() {
        let name = segment.name.trim().to_lowercase();
        let argument = format!("population.segments[{i}].name");
        if name.is_empty() {
            add(true, argument, "Name this segment or remove it.");
        } else {
            add(
                !names.insert(name),
                argument,
                "Give each segment a different name.",
            );
        }
    }
    add(
        !segments.is_empty() && segments.iter().all(|segment| segment.share <= 0.0),
        "population.segments".to_owned(),
        "Give at least one segment a share above 0.",
    );
    for (i, outcome) in config.outcomes.iter().enumerate() {
        let at = |name: &str| format!("outcomes[{i}].{name}");
        add(
            blank(&outcome.prompt),
            at("prompt"),
            "Write the question for this outcome or remove it.",
        );
        match outcome.kind {
            OutcomeKind::Choice => {
                add(
                    !(2..=10).contains(&outcome.options.len()),
                    at("options"),
                    "Add between 2 and 10 options.",
                );
                let mut seen = HashSet::new();
                add(
                    outcome.options.iter().any(|option| blank(option)),
                    at("options"),
                    "Give every option its own text.",
                );
                add(
                    !outcome
                        .options
                        .iter()
                        .filter(|option| !blank(option))
                        .all(|option| seen.insert(plain(option))),
                    at("options"),
                    "Two options cannot be told apart in an answer. Reword one of them.",
                );
            }
            OutcomeKind::Scale => {
                let (min, max) = (
                    outcome.scale_min.unwrap_or(0.0),
                    outcome.scale_max.unwrap_or(10.0),
                );
                add(
                    !(min.is_finite() && max.is_finite() && min < max),
                    at("scale_max"),
                    "Set the highest value above the lowest.",
                );
            }
            OutcomeKind::Open => {}
        }
    }
    for (i, event) in config.events.iter().enumerate() {
        add(
            blank(&event.content),
            format!("events[{i}].content"),
            "Write what happens or remove this event.",
        );
        let message = if config.rounds == 0 {
            "Events need at least one round. Add rounds or remove this event.".to_owned()
        } else {
            format!("Choose a round between 1 and {}.", config.rounds)
        };
        add(
            !(1..=config.rounds).contains(&event.round),
            format!("events[{i}].round"),
            &message,
        );
    }
    found
}

/// An option as the core compares it, as far as that is certain.
fn plain(option: &str) -> String {
    line(option)
        .to_lowercase()
        .trim_end_matches(['.', ',', ';', '!'])
        .to_owned()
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
            changed.push(format!("Question: \"{}\"", show(question)));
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
                format!("There is no factor named \"{}\".", show(name)),
            ));
        }
        changed.push(format!("Removed the factor {}", show(name)));
    }
    for new in &changes.factors {
        match config.factors.iter_mut().find(|f| same(&f.name, &new.name)) {
            Some(factor) => {
                if factor.value != new.value.trim() {
                    changed.push(format!(
                        "Factor {}: \"{}\" to \"{}\"",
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
                    "Added the factor {}: \"{}\"",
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
            config.population.segments = segments.iter().map(segment_in).collect();
            changed.push(format!("Segments replaced, now {}", segments.len()));
        }
    }
    if let Some(outcomes) = &changes.outcomes {
        config.outcomes = outcomes.iter().map(outcome_in).collect();
        changed.push(format!("Outcomes replaced, now {}", outcomes.len()));
    }
    if let Some(events) = &changes.events {
        config.events = events.iter().map(event_in).collect();
        changed.push(format!("Events replaced, now {}", events.len()));
    }
    if let Some(wanted) = &changes.provider {
        let provider = find_provider(server, Some(wanted))?;
        if config.provider_id.as_deref() != Some(provider.id.as_str()) {
            changed.push(format!("Provider: {}", show(&provider.name)));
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
            format!("Statement: \"{}\"", show(proposition))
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
            "Population size",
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
            "Concurrency",
            before.concurrency.to_string(),
            config.concurrency.to_string(),
        ),
        (
            "Active share",
            before.active_share.to_string(),
            config.active_share.to_string(),
        ),
        (
            "Stability check",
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

/// The setup as tool arguments, with long texts cut.
pub(super) fn config_out(simulation: &Simulation) -> output::Config {
    let config = &simulation.config;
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
        question: cut(&config.question, LONG),
        proposition: cut(statement, SHORT),
        context: cut(&config.context, LONG),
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
            name: cut(&factor.name, SHORT),
            value: cut(&factor.value, SHORT),
            note: factor.note.as_deref().map(|note| cut(note, SHORT)),
        });
    }
    for segment in &config.population.segments {
        out.population.segments.push(input::Segment {
            name: cut(&segment.name, SHORT),
            description: cut(&segment.description, SHORT),
            share: segment.share,
        });
    }
    for outcome in &config.outcomes {
        out.outcomes.push(input::Outcome {
            kind: outcome.kind.into(),
            prompt: cut(&outcome.prompt, SHORT),
            options: outcome.options.iter().map(|o| cut(o, SHORT)).collect(),
            scale_min: outcome.scale_min,
            scale_max: outcome.scale_max,
            min_label: outcome.min_label.as_deref().map(|label| cut(label, SHORT)),
            max_label: outcome.max_label.as_deref().map(|label| cut(label, SHORT)),
        });
    }
    for event in &config.events {
        out.events.push(input::Event {
            round: event.round,
            content: cut(&event.content, SHORT),
        });
    }
    out.shortened = shortened;
    out
}
