//! Changing a setup as `update_simulation` and `duplicate_simulation` ask for it, and saying
//! what each change did.

use current_core::SimulationConfig;
use serde::Serialize;
use serde_json::Value;

use super::{event_in, factor_in, outcome_in, segment_in};
use crate::{
    cli::has_the_shape_of_a_key,
    error::ToolError,
    input,
    render::{clip, line},
    server::Server,
    tools::providers::find_provider,
};

/// Longest text of a setup that is repeated in what changed.
const SHOWN: usize = 120;

/// Applies the changes to a setup and says what each one did. Errors name the arguments
/// as they are inside `Changes`.
pub(in crate::tools) fn apply(
    server: &Server,
    config: &mut SimulationConfig,
    changes: &input::Changes,
) -> Result<Vec<String>, ToolError> {
    let mut changed = question_and_background(config, changes);
    changed.extend(remove_factors(config, &changes.remove_factors)?);
    changed.extend(set_factors(config, &changes.factors));
    changed.extend(replace_lists(config, changes));
    changed.extend(endpoint(server, config, changes)?);
    changed.extend(statement(config, changes));
    changed.extend(numbers(config, changes));
    Ok(changed)
}

/// What changed, as a list.
pub(in crate::tools) fn change_lines(changed: &[String]) -> String {
    changed
        .iter()
        .map(|change| format!("\n- {change}"))
        .collect()
}

/// Says that a saved setup has lost its statement, when the changes did not ask for that.
pub(in crate::tools) fn statement_gone(
    changes: &input::Changes,
    before: &SimulationConfig,
    after: &SimulationConfig,
) -> Option<String> {
    let gone = !before.proposition.is_empty() && after.proposition.is_empty();
    (gone && changes.proposition.is_none()).then(|| {
        "Statement removed, because it no longer fits: the model writes a new one".to_owned()
    })
}

fn show(text: &str) -> String {
    clip(&line(text), SHOWN)
}

fn question_and_background(config: &mut SimulationConfig, changes: &input::Changes) -> Vec<String> {
    let mut changed = Vec::new();
    if let Some(question) = &changes.question {
        if question.trim() != config.question {
            changed.push(format!("Question: “{}”", show(question)));
        }
        config.question.clone_from(question);
    }
    if let Some(context) = &changes.context {
        if context.trim() != config.context {
            changed.push(format!(
                "Background replaced, now {} characters",
                context.trim().chars().count()
            ));
        }
        config.context.clone_from(context);
    }
    changed
}

/// Whether two names mean the same factor.
fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

fn remove_factors(
    config: &mut SimulationConfig,
    names: &[String],
) -> Result<Vec<String>, ToolError> {
    let mut changed = Vec::new();
    for name in names {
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
    Ok(changed)
}

/// Gives factors that exist the new values, and adds the others.
fn set_factors(config: &mut SimulationConfig, factors: &[input::Factor]) -> Vec<String> {
    let mut changed = Vec::new();
    for new in factors {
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
    changed
}

/// Puts in the lists that are always replaced as a whole.
fn replace_lists(config: &mut SimulationConfig, changes: &input::Changes) -> Vec<String> {
    let segments = (changes.population.as_ref()).and_then(|people| people.segments.as_ref());
    let segments = segments.and_then(|new| {
        let new = new.iter().map(segment_in).collect();
        replace("Segments", &mut config.population.segments, new)
    });
    let outcomes = changes.outcomes.as_ref().and_then(|new| {
        let new = new.iter().map(outcome_in).collect();
        replace("Outcomes", &mut config.outcomes, new)
    });
    let events = changes.events.as_ref().and_then(|new| {
        let new = new.iter().map(event_in).collect();
        replace("Events", &mut config.events, new)
    });
    [segments, outcomes, events].into_iter().flatten().collect()
}

/// Replaces a list, unless the new one says the same.
fn replace<T: Serialize>(what: &str, list: &mut Vec<T>, new: Vec<T>) -> Option<String> {
    if alike(list, &new) {
        return None;
    }
    *list = new;
    Some(format!("{what} replaced, now {}", list.len()))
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

fn endpoint(
    server: &Server,
    config: &mut SimulationConfig,
    changes: &input::Changes,
) -> Result<Vec<String>, ToolError> {
    let mut changed = Vec::new();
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
    Ok(changed)
}

fn statement(config: &mut SimulationConfig, changes: &input::Changes) -> Option<String> {
    let new = changes.proposition.as_ref()?;
    if config.proposition == new.trim() {
        return None;
    }
    config.proposition.clone_from(new);
    Some(if new.trim().is_empty() {
        "Statement removed: the model writes a new one".to_owned()
    } else {
        format!("Statement: “{}”", show(new))
    })
}

/// Everything that is one number or one yes or no.
fn numbers(config: &mut SimulationConfig, changes: &input::Changes) -> Vec<String> {
    let before = config.clone();
    let size = changes.population.as_ref().and_then(|people| people.size);
    config.population.size = size.unwrap_or(config.population.size);
    config.rounds = changes.rounds.unwrap_or(config.rounds);
    config.temperature = changes.temperature.unwrap_or(config.temperature);
    config.concurrency = changes.concurrency.unwrap_or(config.concurrency);
    config.active_share = changes.active_share.unwrap_or(config.active_share);
    config.stability_check = changes.stability_check.unwrap_or(config.stability_check);
    config.seed = changes.seed.or(config.seed);
    let mut changed = Vec::new();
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
    changed
}
