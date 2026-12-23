//! Checks on what callers send, with messages that name the field and the fix.

use std::collections::HashSet;

use crate::{
    error::{ApiError, ErrorReason, FieldError},
    keys::{self, Look},
    limits, matching,
    model::{OutcomeKind, SimulationConfig},
    util::new_id,
};

/// Longest texts that callers may send, in characters. `docs/api.md` lists them.
pub(crate) use crate::limits::{BACKGROUND, DESCRIPTION, MODEL, QUESTION};
pub(crate) const AUDIENCE: usize = 1_000;
pub(crate) const MODELS: usize = 2_000;
pub(crate) const URL: usize = 2_000;
pub(crate) const HEADERS: usize = 32;
pub(crate) const HEADER_NAME: usize = 100;
/// Also the limit for a key. Tokens that carry claims can be long.
pub(crate) const HEADER_VALUE: usize = 8_000;
pub(crate) const VARIABLE: usize = 64;

/// Where a key goes, for a request about anything but an endpoint.
pub(crate) const KEEP_KEYS: &str = "Save keys with the endpoint.";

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
        self.require_or(None, ok, field, message);
    }

    /// Like [`Checker::require`], for a problem that code can tell from others.
    pub(crate) fn require_or(
        &mut self,
        reason: impl Into<Option<ErrorReason>>,
        ok: bool,
        field: impl Into<String>,
        message: impl Into<String>,
    ) {
        if !ok {
            self.0.push(FieldError {
                field: field.into(),
                message: message.into(),
                reason: reason.into(),
            });
        }
    }

    /// Checks the name of a model: its length, and that it is surely no key. `what_else`
    /// says where a key goes instead.
    pub(crate) fn model(&mut self, model: &str, field: impl Into<String>, what_else: &str) {
        let field = field.into();
        self.limit(model, MODEL, field.clone(), "the model name");
        // Other mixes of letters and digits can be the id of a deployment.
        self.require_or(
            ErrorReason::LooksLikeKey,
            keys::find(model) != Some(Look::Known),
            field,
            format!("This looks like a key, not a model name. {what_else}"),
        );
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

/// A trimmed external key within its limit. `None` when the caller gave none.
pub(crate) fn external_key(key: Option<&str>) -> Result<Option<&str>, ApiError> {
    let Some(key) = key.map(str::trim) else {
        return Ok(None);
    };
    let mut check = Checker::default();
    check.require(
        !key.is_empty(),
        "externalKey",
        "Enter a key, or leave this field out.",
    );
    check.require(
        key.chars().count() <= limits::EXTERNAL_KEY,
        "externalKey",
        format!(
            "Use at most {} characters for the key.",
            limits::EXTERNAL_KEY
        ),
    );
    check.finish()?;
    Ok(Some(key))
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
    check.limit(
        &c.proposition,
        limits::STATEMENT,
        "config.proposition",
        "the statement",
    );
    check.limit(&c.context, BACKGROUND, "config.context", "the background");
    check.require(
        (limits::MIN_PEOPLE..=limits::MAX_PEOPLE).contains(&c.population.size),
        "config.population.size",
        format!(
            "Choose between {} and {} people.",
            limits::MIN_PEOPLE,
            limits::MAX_PEOPLE
        ),
    );
    check.require(
        c.rounds <= limits::ROUNDS,
        "config.rounds",
        format!("Choose between 0 and {} rounds.", limits::ROUNDS),
    );
    check.require(
        (0.0..=limits::TEMPERATURE).contains(&c.temperature),
        "config.temperature",
        format!(
            "Choose a temperature between 0 and {}.",
            limits::TEMPERATURE
        ),
    );
    check.require(
        (1..=limits::CONCURRENCY).contains(&c.concurrency),
        "config.concurrency",
        format!(
            "Choose between 1 and {} requests at once.",
            limits::CONCURRENCY
        ),
    );
    check.require(
        (limits::MIN_ACTIVE_SHARE..=1.0).contains(&c.active_share),
        "config.activeShare",
        format!(
            "Choose a share between {:.0}% and 100%.",
            limits::MIN_ACTIVE_SHARE * 100.0
        ),
    );
    check.require(
        c.factors.len() <= limits::FACTORS,
        "config.factors",
        format!("Use at most {} factors.", limits::FACTORS),
    );
    check.require(
        c.population.segments.len() <= limits::SEGMENTS,
        "config.population.segments",
        format!("Use at most {} segments.", limits::SEGMENTS),
    );
    check.require(
        c.outcomes.len() <= limits::OUTCOMES,
        "config.outcomes",
        format!("Use at most {} outcomes.", limits::OUTCOMES),
    );
    check.require(
        c.events.len() <= limits::EVENTS,
        "config.events",
        format!("Use at most {} events.", limits::EVENTS),
    );
    // These go into every prompt, so a pasted document would cost more than the run.
    let mut limit =
        |text: &str, max: usize, field: String, what: &str| check.limit(text, max, field, what);
    for (i, factor) in c.factors.iter().enumerate() {
        let field = |name: &str| format!("config.factors[{i}].{name}");
        limit(
            &factor.name,
            limits::FACTOR_NAME,
            field("name"),
            "the factor’s name",
        );
        limit(
            &factor.value,
            limits::FACTOR_VALUE,
            field("value"),
            "the factor’s value",
        );
        let note = factor.note.as_deref().unwrap_or_default();
        limit(
            note,
            limits::FACTOR_NOTE,
            field("note"),
            "the factor’s note",
        );
    }
    for (i, segment) in c.population.segments.iter().enumerate() {
        let field = |name: &str| format!("config.population.segments[{i}].{name}");
        limit(
            &segment.name,
            limits::SEGMENT_NAME,
            field("name"),
            "the segment’s name",
        );
        let text = &segment.description;
        limit(
            text,
            limits::SEGMENT_DESCRIPTION,
            field("description"),
            "the description",
        );
    }
    for (i, outcome) in c.outcomes.iter().enumerate() {
        let field = |name: &str| format!("config.outcomes[{i}].{name}");
        limit(
            &outcome.prompt,
            limits::OUTCOME_PROMPT,
            field("prompt"),
            "the question",
        );
        for (j, option) in outcome.options.iter().enumerate() {
            limit(
                option,
                limits::OPTION,
                field(&format!("options[{j}]")),
                "the option",
            );
        }
        for (name, label) in [
            ("minLabel", &outcome.min_label),
            ("maxLabel", &outcome.max_label),
        ] {
            let label = label.as_deref().unwrap_or_default();
            limit(label, limits::LABEL, field(name), "the label");
        }
    }
    for (i, event) in c.events.iter().enumerate() {
        let field = format!("config.events[{i}].content");
        limit(&event.content, limits::EVENT, field, "the event");
    }
    check.model(&c.model, "config.model", KEEP_KEYS);
    for (i, segment) in c.population.segments.iter().enumerate() {
        check.require(
            segment.share.is_finite() && (0.0..=limits::SHARE).contains(&segment.share),
            format!("config.population.segments[{i}].share"),
            format!("Enter a share between 0 and {}.", limits::SHARE),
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
                        (2..=limits::OPTIONS).contains(&outcome.options.len()),
                        field("options"),
                        format!("Add between 2 and {} options.", limits::OPTIONS),
                    );
                    if outcome.options.iter().any(String::is_empty) {
                        check.require(false, field("options"), "Give every option its own text.");
                    } else if let Some((first, second)) = matching::confusable(&outcome.options) {
                        let show = |at: usize| outcome.options.get(at).map_or("", String::as_str);
                        check.require(
                            false,
                            field("options"),
                            format!(
                                "“{}” and “{}” cannot be told apart in an answer. Reword one of them.",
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
