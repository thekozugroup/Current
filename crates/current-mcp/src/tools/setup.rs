//! Turning tool arguments into the core's setup and back. [`changes`] applies the arguments
//! that change a setup.

use current_core::{OutcomeKind, Simulation, SimulationConfig};

use crate::{input, output, render::clip};

mod changes;
pub(super) use changes::{apply, change_lines, statement_gone};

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
