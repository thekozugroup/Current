//! Checks on what callers send, with messages that name the field and the fix.

use std::collections::HashSet;

use crate::{
    error::{ApiError, FieldError},
    matching,
    model::{OutcomeKind, SimulationConfig},
    util::new_id,
};

/// Longest texts that callers may send, in characters. `docs/api.md` lists them.
pub(crate) const QUESTION: usize = 2_000;
pub(crate) const BACKGROUND: usize = 200_000;
pub(crate) const DESCRIPTION: usize = 2_000;
pub(crate) const AUDIENCE: usize = 1_000;
pub(crate) const MODEL: usize = 200;
pub(crate) const MODELS: usize = 2_000;
pub(crate) const URL: usize = 2_000;
pub(crate) const HEADERS: usize = 32;
pub(crate) const HEADER_NAME: usize = 100;
/// Also the limit for a key. Tokens that carry claims can be long.
pub(crate) const HEADER_VALUE: usize = 8_000;
pub(crate) const VARIABLE: usize = 64;

/// Collects field problems.
#[derive(Default)]
pub(crate) struct Checker(Vec<FieldError>);

impl Checker {
    pub(crate) fn require(
        &mut self,
        ok: bool,
        field: impl Into<String>,
        message: impl Into<String>,
    ) {
        if !ok {
            self.0.push(FieldError {
                field: field.into(),
                message: message.into(),
            });
        }
    }

    /// Refuses a text that is too long. `what` names it, as in "the description".
    pub(crate) fn limit(&mut self, text: &str, max: usize, field: impl Into<String>, what: &str) {
        self.require(
            fits(text, max),
            field,
            format!("Shorten {what} to {} characters.", grouped(max)),
        );
    }

    pub(crate) fn problems(self) -> Vec<FieldError> {
        self.0
    }

    pub(crate) fn finish(self) -> Result<(), ApiError> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(ApiError::invalid(self.0))
        }
    }
}

fn fits(text: &str, max: usize) -> bool {
    // A character takes at least one byte, so most texts need no counting.
    text.len() <= max || text.chars().count() <= max
}

/// `2000` as `2,000`.
pub(crate) fn grouped(number: usize) -> String {
    match number {
        0..1000 => number.to_string(),
        _ => format!("{},{:03}", number / 1000, number % 1000),
    }
}

/// A trimmed name within a length limit.
pub(crate) fn name(value: &str, field: &str, max: usize) -> Result<String, ApiError> {
    let value = value.trim();
    let mut check = Checker::default();
    check.require(!value.is_empty(), field, "Enter a name.");
    check.require(
        value.chars().count() <= max,
        field,
        format!("Use at most {max} characters for the name."),
    );
    check.finish()?;
    Ok(value.to_owned())
}

/// Tidies a setup: trims text, drops empty optional values and fills in missing or
/// repeated ids.
pub(crate) fn normalize(config: &mut SimulationConfig) {
    fn trim(text: &mut String) {
        if text.trim().len() != text.len() {
            *text = text.trim().to_owned();
        }
    }
    fn trim_option(text: &mut Option<String>) {
        if let Some(inner) = text {
            trim(inner);
        }
        text.take_if(|text| text.is_empty());
    }
    fn identify(id: &mut String, taken: &mut HashSet<String>) {
        trim(id);
        if id.is_empty() || !taken.insert(id.clone()) {
            *id = new_id();
            taken.insert(id.clone());
        }
    }
    for text in [
        &mut config.question,
        &mut config.proposition,
        &mut config.context,
        &mut config.model,
    ] {
        trim(text);
    }
    trim_option(&mut config.provider_id);
    let mut taken = HashSet::new();
    for factor in &mut config.factors {
        identify(&mut factor.id, &mut taken);
        trim(&mut factor.name);
        trim(&mut factor.value);
        trim_option(&mut factor.note);
    }
    taken.clear();
    for segment in &mut config.population.segments {
        identify(&mut segment.id, &mut taken);
        trim(&mut segment.name);
        trim(&mut segment.description);
    }
    taken.clear();
    for outcome in &mut config.outcomes {
        identify(&mut outcome.id, &mut taken);
        trim(&mut outcome.prompt);
        outcome.options.iter_mut().for_each(trim);
        trim_option(&mut outcome.min_label);
        trim_option(&mut outcome.max_label);
        match outcome.kind {
            OutcomeKind::Scale => {
                let (min, max) = outcome.range();
                outcome.scale_min = Some(min);
                outcome.scale_max = Some(max);
                outcome.options.clear();
            }
            OutcomeKind::Choice => {
                outcome.scale_min = None;
                outcome.scale_max = None;
            }
            OutcomeKind::Open => {
                outcome.scale_min = None;
                outcome.scale_max = None;
                outcome.options.clear();
            }
        }
    }
    taken.clear();
    for event in &mut config.events {
        identify(&mut event.id, &mut taken);
        trim(&mut event.content);
    }
}

/// Checks a setup. A draft may be unfinished, but not out of range. `complete` adds
/// everything a run needs.
pub(crate) fn config(config: &SimulationConfig, complete: bool) -> Result<(), ApiError> {
    match problems(config, complete) {
        fields if fields.is_empty() => Ok(()),
        fields => Err(ApiError::invalid(fields)),
    }
}

/// Everything wrong with a setup, see [`config`].
pub(crate) fn problems(config: &SimulationConfig, complete: bool) -> Vec<FieldError> {
    let c = config;
    let mut check = Checker::default();

    check.limit(&c.question, QUESTION, "config.question", "the question");
    check.limit(&c.proposition, 240, "config.proposition", "the statement");
    check.limit(&c.context, BACKGROUND, "config.context", "the background");
    check.require(
        (4..=200).contains(&c.population.size),
        "config.population.size",
        "Choose between 4 and 200 people.",
    );
    check.require(
        c.rounds <= 20,
        "config.rounds",
        "Choose between 0 and 20 rounds.",
    );
    check.require(
        (0.0..=2.0).contains(&c.temperature),
        "config.temperature",
        "Choose a temperature between 0 and 2.",
    );
    check.require(
        (1..=32).contains(&c.concurrency),
        "config.concurrency",
        "Choose between 1 and 32 requests at once.",
    );
    check.require(
        (0.1..=1.0).contains(&c.active_share),
        "config.activeShare",
        "Choose an active share between 10% and 100%.",
    );
    check.require(
        c.factors.len() <= 20,
        "config.factors",
        "Use at most 20 factors.",
    );
    check.require(
        c.population.segments.len() <= 12,
        "config.population.segments",
        "Use at most 12 segments.",
    );
    check.require(
        c.outcomes.len() <= 8,
        "config.outcomes",
        "Use at most 8 outcomes.",
    );
    check.require(
        c.events.len() <= 20,
        "config.events",
        "Use at most 20 events.",
    );
    // These go into every prompt, so a pasted document would cost more than the run.
    let mut limit =
        |text: &str, max: usize, field: String, what: &str| check.limit(text, max, field, what);
    for (i, factor) in c.factors.iter().enumerate() {
        let field = |name: &str| format!("config.factors[{i}].{name}");
        limit(&factor.name, 120, field("name"), "the factor's name");
        limit(&factor.value, 500, field("value"), "the factor's value");
        let note = factor.note.as_deref().unwrap_or_default();
        limit(note, 1000, field("note"), "the factor's note");
    }
    for (i, segment) in c.population.segments.iter().enumerate() {
        let field = |name: &str| format!("config.population.segments[{i}].{name}");
        limit(&segment.name, 80, field("name"), "the segment's name");
        let text = &segment.description;
        limit(text, 1000, field("description"), "the description");
    }
    for (i, outcome) in c.outcomes.iter().enumerate() {
        let field = |name: &str| format!("config.outcomes[{i}].{name}");
        limit(&outcome.prompt, 1000, field("prompt"), "the question");
        for (j, option) in outcome.options.iter().enumerate() {
            limit(option, 200, field(&format!("options[{j}]")), "the option");
        }
        for (name, label) in [
            ("minLabel", &outcome.min_label),
            ("maxLabel", &outcome.max_label),
        ] {
            let label = label.as_deref().unwrap_or_default();
            limit(label, 100, field(name), "the label");
        }
    }
    for (i, event) in c.events.iter().enumerate() {
        let field = format!("config.events[{i}].content");
        limit(&event.content, 2000, field, "the event");
    }
    limit(&c.model, MODEL, "config.model".to_owned(), "the model name");
    for (i, segment) in c.population.segments.iter().enumerate() {
        check.require(
            segment.share.is_finite() && (0.0..=100.0).contains(&segment.share),
            format!("config.population.segments[{i}].share"),
            "Enter a share between 0 and 100.",
        );
    }

    if complete {
        check.require(
            !c.question.is_empty(),
            "config.question",
            "Write the question you want answered.",
        );
        check.require(
            c.provider_id.is_some(),
            "config.providerId",
            "Choose an endpoint to run on.",
        );
        for (i, factor) in c.factors.iter().enumerate() {
            check.require(
                !factor.name.is_empty(),
                format!("config.factors[{i}].name"),
                "Name this factor or remove it.",
            );
            check.require(
                !factor.value.is_empty(),
                format!("config.factors[{i}].value"),
                "Enter a value for this factor or remove it.",
            );
        }
        let segments = &c.population.segments;
        let mut names = HashSet::new();
        for (i, segment) in segments.iter().enumerate() {
            let field = format!("config.population.segments[{i}].name");
            check.require(
                !segment.name.is_empty(),
                field.clone(),
                "Name this segment or remove it.",
            );
            check.require(
                segment.name.is_empty() || names.insert(segment.name.to_lowercase()),
                field,
                "Give each segment a different name.",
            );
        }
        check.require(
            segments.is_empty() || segments.iter().map(|s| s.share).sum::<f64>() > 0.0,
            "config.population.segments",
            "Give at least one segment a share above 0.",
        );
        for (i, outcome) in c.outcomes.iter().enumerate() {
            let field = |name: &str| format!("config.outcomes[{i}].{name}");
            check.require(
                !outcome.prompt.is_empty(),
                field("prompt"),
                "Write the question for this outcome or remove it.",
            );
            match outcome.kind {
                OutcomeKind::Choice => {
                    check.require(
                        (2..=10).contains(&outcome.options.len()),
                        field("options"),
                        "Add between 2 and 10 options.",
                    );
                    if outcome.options.iter().any(String::is_empty) {
                        check.require(false, field("options"), "Give every option its own text.");
                    } else if let Some((first, second)) = matching::confusable(&outcome.options) {
                        let show = |at: usize| outcome.options.get(at).map_or("", String::as_str);
                        check.require(
                            false,
                            field("options"),
                            format!(
                                "\"{}\" and \"{}\" cannot be told apart in an answer. Reword one of them.",
                                show(first),
                                show(second)
                            ),
                        );
                    }
                }
                OutcomeKind::Scale => {
                    let (min, max) = outcome.range();
                    check.require(
                        min.is_finite() && max.is_finite() && min < max,
                        field("scaleMax"),
                        "Set the highest value above the lowest.",
                    );
                }
                OutcomeKind::Open => {}
            }
        }
        for (i, event) in c.events.iter().enumerate() {
            check.require(
                !event.content.is_empty(),
                format!("config.events[{i}].content"),
                "Write what happens or remove this event.",
            );
            check.require(
                (1..=c.rounds).contains(&event.round),
                format!("config.events[{i}].round"),
                if c.rounds == 0 {
                    "Events need at least one round. Add rounds or remove this event.".to_owned()
                } else {
                    format!("Choose a round between 1 and {}.", c.rounds)
                },
            );
        }
    }
    check.problems()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Event, Outcome, Segment};

    fn fields(result: Result<(), ApiError>) -> Vec<String> {
        result
            .err()
            .map(|e| e.fields.into_iter().map(|f| f.field).collect())
            .unwrap_or_default()
    }

    #[test]
    fn drafts_may_be_unfinished_but_not_out_of_range() {
        let mut draft = SimulationConfig::default();
        assert!(config(&draft, false).is_ok());
        draft.population.size = 3;
        draft.rounds = 21;
        assert_eq!(
            fields(config(&draft, false)),
            ["config.population.size", "config.rounds"]
        );
    }

    #[test]
    fn a_run_needs_everything_filled_in() {
        let mut c = SimulationConfig {
            rounds: 0,
            outcomes: vec![Outcome {
                options: vec!["Yes".into(), "yes".into()],
                ..Outcome::default()
            }],
            events: vec![Event {
                round: 1,
                content: "News".into(),
                ..Event::default()
            }],
            ..SimulationConfig::default()
        };
        c.population.segments = vec![Segment::default()];
        normalize(&mut c);
        assert_eq!(
            fields(config(&c, true)),
            [
                "config.question",
                "config.providerId",
                "config.population.segments[0].name",
                "config.population.segments",
                "config.outcomes[0].prompt",
                "config.outcomes[0].options",
                "config.events[0].round",
            ]
        );
    }

    #[test]
    fn normalize_fills_ids_and_scale_ranges() {
        let mut c = SimulationConfig {
            outcomes: vec![
                Outcome {
                    id: "same".into(),
                    kind: OutcomeKind::Scale,
                    ..Outcome::default()
                },
                Outcome {
                    id: "same".into(),
                    prompt: "  Why? ".into(),
                    ..Outcome::default()
                },
            ],
            ..SimulationConfig::default()
        };
        normalize(&mut c);
        assert_eq!(c.outcomes[0].id, "same");
        assert_ne!(c.outcomes[1].id, "same");
        assert_eq!(c.outcomes[1].prompt, "Why?");
        assert_eq!(
            (c.outcomes[0].scale_min, c.outcomes[0].scale_max),
            (Some(0.0), Some(10.0))
        );
    }
}
